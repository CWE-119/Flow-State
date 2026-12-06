use focusflow_ai::*;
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
