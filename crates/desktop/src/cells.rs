//! Runnable code cells: a note's fenced code runs in a local interpreter, and the output
//! shows under the block. Nothing runs until the Run button is pressed.

use eframe::egui::{self, RichText};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const TIME_LIMIT: Duration = Duration::from_secs(20);
const OUTPUT_LIMIT: u64 = 64 * 1024;

/// The interpreter for a fenced-code language, reading the program from standard input.
fn interpreter(language: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match language.trim().to_ascii_lowercase().as_str() {
        "python" | "py" | "python3" => ("python3", &["-"]),
        "javascript" | "js" | "node" => ("node", &["-"]),
        "bash" | "sh" | "shell" => ("bash", &["-s"]),
        "ruby" | "rb" => ("ruby", &["-"]),
        "lua" => ("lua", &["-"]),
        "perl" => ("perl", &["-"]),
        "r" => ("Rscript", &["-"]),
        "julia" | "jl" => ("julia", &["-"]),
        _ => return None,
    })
}

/// Whether `program` is on PATH; looked up once per program.
pub(crate) fn installed(program: &'static str) -> bool {
    static FOUND: OnceLock<Mutex<HashMap<&'static str, bool>>> = OnceLock::new();
    let found = FOUND.get_or_init(Default::default);
    if let Some(known) = found.lock().ok().and_then(|map| map.get(program).copied()) {
        return known;
    }
    let present = std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let path = dir.join(program);
            path.is_file() || path.with_extension("exe").is_file()
        })
    });
    if let Ok(mut map) = found.lock() {
        map.insert(program, present);
    }
    present
}

#[derive(Clone)]
pub(crate) enum Run {
    Running {
        started: Instant,
        stop: Arc<AtomicBool>,
    },
    Done {
        stdout: String,
        stderr: String,
        status: Option<i32>,
        elapsed: Duration,
        stopped: bool,
    },
}

type Runs = Arc<Mutex<HashMap<u64, Run>>>;

fn runs(ctx: &egui::Context) -> Runs {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::new("code-cell-runs"), Runs::default)
            .clone()
    })
}

fn key(language: &str, code: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (language, code).hash(&mut hasher);
    hasher.finish()
}

fn read_capped(
    stream: Option<impl Read + Send + 'static>,
    limit: u64,
) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let Some(mut stream) = stream else {
            return String::new();
        };
        let mut text = Vec::new();
        let _ = (&mut stream).take(limit).read_to_end(&mut text);
        // Keep draining so a chatty program doesn't block on a full pipe.
        let _ = std::io::copy(&mut stream, &mut std::io::sink());
        decode(&text)
    })
}

/// Program output as text. Some Windows tools, such as the WSL launcher behind `bash.exe`,
/// write UTF-16; read that as UTF-16 rather than showing a NUL after every letter.
fn decode(bytes: &[u8]) -> String {
    let utf16 = bytes.len() >= 4
        && bytes.len().is_multiple_of(2)
        && bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count() * 4 >= bytes.len();
    if utf16 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        String::from_utf16_lossy(&units)
            .trim_start_matches('\u{feff}')
            .to_string()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Runs `program` with `code` on standard input, keeping at most `limit` bytes of output.
pub(crate) fn execute(
    program: &str,
    args: &[&str],
    code: &str,
    stop: &AtomicBool,
    limit: u64,
) -> Run {
    execute_for(program, args, code, stop, limit, TIME_LIMIT)
}

/// [`execute`] with its own time limit.
pub(crate) fn execute_for(
    program: &str,
    args: &[&str],
    code: &str,
    stop: &AtomicBool,
    limit: u64,
    time_limit: Duration,
) -> Run {
    let started = Instant::now();
    let failed = |message: String| Run::Done {
        stdout: String::new(),
        stderr: message,
        status: None,
        elapsed: started.elapsed(),
        stopped: false,
    };
    let mut child = match Command::new(program)
        .args(args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return failed(format!("Couldn't start {program}: {error}")),
    };
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(code.as_bytes());
    }
    let stdout = read_capped(child.stdout.take(), limit);
    let stderr = read_capped(child.stderr.take(), OUTPUT_LIMIT);
    let mut stopped = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {}
            Err(error) => return failed(error.to_string()),
        }
        if stop.load(Ordering::Relaxed) || started.elapsed() > time_limit {
            let _ = child.kill();
            let _ = child.wait();
            stopped = true;
            break None;
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let mut stderr = stderr.join().unwrap_or_default();
    if stopped && !stop.load(Ordering::Relaxed) {
        stderr.push_str(&format!(
            "\nStopped after {} seconds.",
            time_limit.as_secs()
        ));
    }
    Run::Done {
        stdout: stdout.join().unwrap_or_default(),
        stderr,
        status,
        elapsed: started.elapsed(),
        stopped,
    }
}

fn start(ctx: &egui::Context, language: &str, code: &str) {
    let Some((program, args)) = interpreter(language) else {
        return;
    };
    let runs = runs(ctx);
    let key = key(language, code);
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = runs.lock() {
        map.insert(
            key,
            Run::Running {
                started: Instant::now(),
                stop: stop.clone(),
            },
        );
    }
    let ctx = ctx.clone();
    let code = code.to_owned();
    std::thread::spawn(move || {
        let result = execute(program, args, &code, &stop, OUTPUT_LIMIT);
        if let Ok(mut map) = runs.lock() {
            map.insert(key, result);
        }
        ctx.request_repaint();
    });
}

/// Run, Stop and Clear buttons for a code block's header.
pub fn controls(ui: &mut egui::Ui, language: &str, code: &str) {
    let Some((program, _)) = interpreter(language) else {
        return;
    };
    if !installed(program) {
        ui.label(
            RichText::new(format!("Install {program} to run"))
                .small()
                .weak(),
        );
        return;
    }
    let runs = runs(ui.ctx());
    let key = key(language, code);
    let state = runs.lock().ok().and_then(|map| map.get(&key).cloned());
    match state {
        Some(Run::Running { started, stop }) => {
            ui.spinner();
            ui.label(
                RichText::new(format!("{:.1} s", started.elapsed().as_secs_f32()))
                    .small()
                    .weak(),
            );
            if crate::widgets::small_button(ui, "Stop").clicked() {
                stop.store(true, Ordering::Relaxed);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        state => {
            if crate::widgets::small_button(ui, "Run")
                .on_hover_text(format!(
                    "Runs this cell on this computer with {program} (stops after {} s)",
                    TIME_LIMIT.as_secs()
                ))
                .clicked()
            {
                start(ui.ctx(), language, code);
            }
            if state.is_some()
                && crate::widgets::small_button(ui, "Clear").clicked()
                && let Ok(mut map) = runs.lock()
            {
                map.remove(&key);
            }
        }
    }
}

/// The last run's output, under the code.
pub fn output(ui: &mut egui::Ui, language: &str, code: &str) {
    let runs = runs(ui.ctx());
    let Some(Run::Done {
        stdout,
        stderr,
        status,
        elapsed,
        stopped,
    }) = runs
        .lock()
        .ok()
        .and_then(|map| map.get(&key(language, code)).cloned())
    else {
        return;
    };
    let visuals = ui.visuals();
    let ok = status == Some(0) && !stopped;
    let accent = if ok {
        egui::Color32::from_rgb(70, 150, 90)
    } else {
        visuals.error_fg_color
    };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .fill(crate::theme::surface(visuals.panel_fill, accent, 0.07))
        .stroke(egui::Stroke::new(
            1.0_f32,
            crate::theme::surface(visuals.panel_fill, accent, 0.35),
        ))
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let summary = match (status, stopped) {
                (_, true) => "Stopped".to_owned(),
                (Some(0), _) => "Output".to_owned(),
                (Some(code), _) => format!("Exited with code {code}"),
                (None, _) => "Didn't run".to_owned(),
            };
            ui.label(
                RichText::new(format!("{summary} · {:.2} s", elapsed.as_secs_f32()))
                    .small()
                    .color(accent),
            );
            if stdout.is_empty() && stderr.is_empty() {
                ui.label(RichText::new("No output").small().weak());
            }
            let font = egui::FontId::monospace(13.);
            if !stdout.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(stdout.trim_end()).font(font.clone()))
                        .selectable(true)
                        .wrap(),
                );
            }
            if !stderr.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(stderr.trim_end())
                            .font(font)
                            .color(ui.visuals().error_fg_color),
                    )
                    .selectable(true)
                    .wrap(),
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_run_with_a_time_limit_and_report_errors() {
        let stop = AtomicBool::new(false);
        // Windows has a `bash.exe` that only starts WSL, which may have no Linux installed.
        let works = installed("bash")
            && matches!(
                execute("bash", &["-s"], "exit 0", &stop, OUTPUT_LIMIT),
                Run::Done {
                    status: Some(0),
                    ..
                }
            );
        if !works {
            return;
        }
        let Run::Done { stdout, status, .. } = execute(
            "bash",
            &["-s"],
            "echo hello; echo oops >&2",
            &stop,
            OUTPUT_LIMIT,
        ) else {
            panic!("finished run expected");
        };
        assert_eq!((stdout.trim(), status), ("hello", Some(0)));
        let Run::Done { status, stderr, .. } =
            execute("bash", &["-s"], "exit 3", &stop, OUTPUT_LIMIT)
        else {
            panic!("finished run expected");
        };
        assert_eq!(status, Some(3));
        assert!(stderr.is_empty());
        let Run::Done { stderr, .. } =
            execute("no-such-interpreter-xyz", &[], "", &stop, OUTPUT_LIMIT)
        else {
            panic!("finished run expected");
        };
        assert!(stderr.starts_with("Couldn't start"));
        assert!(interpreter("Python").is_some() && interpreter("rust").is_none());
    }

    #[test]
    fn utf16_output_is_read_as_text() {
        let wide: Vec<u8> = "\u{feff}No distribution.\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode(&wide), "No distribution.\r\n");
        assert_eq!(decode("hello\n".as_bytes()), "hello\n");
        assert_eq!(decode("Grüße, π ≈ 3.14".as_bytes()), "Grüße, π ≈ 3.14");
    }
}
