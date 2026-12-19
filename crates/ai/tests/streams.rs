use flowstate_ai::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
fn server(body: &str) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
    let listener =
        TcpListener::bind("127.0.0.1:0").expect("local test server must be allowed to bind");
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let body = body.to_owned();
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let start = Instant::now();
        let mut socket = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(_) if start.elapsed() < Duration::from_secs(10) => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(e) => panic!("No request: {e}"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let n = socket.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..n]);
            if let Some(pos) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&request[..pos]).to_lowercase();
                let length = header
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length: "))
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(0);
                if request.len() >= pos + 4 + length {
                    break;
                }
            }
        }
        tx.send(String::from_utf8(request).unwrap()).unwrap();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
    });
    (endpoint, rx, handle)
}
#[test]
fn compatible_stream_sends_only_explicit_context() {
    let (url, rx, h) = server(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\" world\"}}]}\n\ndata: [DONE]\n\n",
    );
    let provider = Provider {
        name: "fixture".into(),
        base_url: format!("{url}/v1"),
        model: "fixture-model".into(),
        protocol: Protocol::OpenAiCompatible,
        key_env: String::new(),
    };
    let mut text = String::new();
    generate(
        &provider,
        &Request {
            prompt: "Summarize".into(),
            context: "Selected note only".into(),
            max_tokens: 128,
        },
        "fixture-key",
        &Cancellation::default(),
        |e| {
            if let Event::Text(t) = e {
                text.push_str(&t)
            }
        },
    )
    .unwrap();
    assert_eq!(text, "Hello world");
    let request = rx.recv().unwrap();
    assert!(request.contains("POST /v1/chat/completions"));
    assert!(request.contains("Selected note only"));
    assert!(request.contains("fixture-model"));
    h.join().unwrap();
}
#[test]
fn ollama_ndjson_and_anthropic_sse_are_supported() {
    for (protocol, body) in [
        (
            Protocol::Ollama,
            "{\"message\":{\"content\":\"Local\"},\"done\":false}\n{\"done\":true,\"eval_count\":2}\n",
        ),
        (
            Protocol::Anthropic,
            "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"Local\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
        ),
    ] {
        let (url, rx, h) = server(body);
        let mut text = String::new();
        generate(
            &Provider {
                name: "fixture".into(),
                base_url: url,
                model: "fixture".into(),
                protocol,
                key_env: String::new(),
            },
            &Request {
                prompt: "Hello".into(),
                context: String::new(),
                max_tokens: 10,
            },
            "fixture-key",
            &Cancellation::default(),
            |e| {
                if let Event::Text(t) = e {
                    text.push_str(&t)
                }
            },
        )
        .unwrap();
        assert_eq!(text, "Local");
        rx.recv().unwrap();
        h.join().unwrap();
    }
}
#[test]
fn truncated_stream_is_not_reported_as_success() {
    let (url, rx, h) = server("data: {\"choices\":[{\"delta\":{\"content\":\"Partial\"}}]}\n\n");
    let result = generate(
        &Provider {
            name: "fixture".into(),
            base_url: url,
            model: "fixture".into(),
            protocol: Protocol::OpenAiCompatible,
            key_env: String::new(),
        },
        &Request {
            prompt: "Hello".into(),
            context: String::new(),
            max_tokens: 10,
        },
        "",
        &Cancellation::default(),
        |_| {},
    );
    assert!(result.unwrap_err().to_string().contains("ended early"));
    rx.recv().unwrap();
    h.join().unwrap();
}

#[test]
fn handwriting_sends_one_explicit_png_to_loopback() {
    let (url, rx, server) =
        server("{\"message\":{\"content\":\"F = ma\"},\"done\":false}\n{\"done\":true}\n");
    let mut provider = Provider {
        base_url: url,
        model: "vision-fixture".into(),
        ..Default::default()
    };
    let mut output = String::new();
    // A 1×1 PNG fixture, not a user document.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/a9sAAAAASUVORK5CYII=";
    handwriting::transcribe(&provider, png, &Cancellation::default(), |event| {
        if let Event::Text(text) = event {
            output.push_str(&text)
        }
    })
    .unwrap();
    assert_eq!(output, "F = ma");
    let request = rx.recv().unwrap();
    let (headers, body) = request.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("POST /api/chat "));
    assert!(!headers.to_ascii_lowercase().contains("authorization:"));
    let json: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(json["messages"][0]["images"], serde_json::json!([png]));
    assert_eq!(json["messages"].as_array().unwrap().len(), 1);
    assert!(
        json["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("[unclear]")
    );
    server.join().unwrap();
    provider.base_url = "https://example.com".into();
    assert!(handwriting::local_endpoint(&provider).is_err());
    provider = Provider {
        model: "vision:cloud".into(),
        ..Default::default()
    };
    assert!(handwriting::local_endpoint(&provider).is_err());
}

#[test]
fn hosted_vision_sends_the_image_as_a_data_url_only_when_chosen() {
    let (url, rx, server) =
        server("data: {\"choices\":[{\"delta\":{\"content\":\"$x^2$\"}}]}\n\ndata: [DONE]\n\n");
    // The fixture server is plain HTTP on loopback, which the endpoint rules allow.
    let provider = Provider {
        name: "Hosted".into(),
        base_url: url,
        model: "vision-fixture".into(),
        protocol: Protocol::OpenAiCompatible,
        key_env: String::new(),
    };
    assert!(!handwriting::is_local(&provider));
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/a9sAAAAASUVORK5CYII=";
    let mut output = String::new();
    handwriting::recognize(
        &provider,
        png,
        handwriting::Mode::Math,
        "session-secret",
        &Cancellation::default(),
        |event| {
            if let Event::Text(text) = event {
                output.push_str(&text)
            }
        },
    )
    .unwrap();
    assert_eq!(output, "$x^2$");
    let request = rx.recv().unwrap();
    let (headers, body) = request.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("POST /chat/completions "));
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("authorization: bearer session-secret")
    );
    let json: serde_json::Value = serde_json::from_str(body).unwrap();
    let content = &json["messages"][0]["content"];
    assert_eq!(content[0]["type"], "text");
    assert_eq!(
        content[1]["image_url"]["url"],
        format!("data:image/png;base64,{png}")
    );
    server.join().unwrap();
}
