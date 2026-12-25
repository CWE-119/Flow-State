use eframe::egui::{self, Color32, FontId};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock, mpsc},
};
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};

/// Coloured code by its key; `None` while the worker is still colouring it.
type Cached = HashMap<u64, Option<Arc<egui::text::LayoutJob>>>;

/// How many pieces of code stay coloured. More than fit on a screen, or they would push each
/// other out and be coloured over and over.
const KEPT: usize = 256;

struct Request {
    ctx: egui::Context,
    key: u64,
    language: String,
    source: String,
    dark: bool,
    plain: Arc<egui::text::LayoutJob>,
}

fn cache_id() -> egui::Id {
    egui::Id::new("note-code-highlighting")
}

/// Colours code on a thread of its own: the first use of a language compiles its patterns, which
/// takes long enough to notice.
fn worker() -> &'static mpsc::Sender<Request> {
    static WORKER: OnceLock<mpsc::Sender<Request>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (sender, requests) = mpsc::channel::<Request>();
        std::thread::spawn(move || {
            for request in requests {
                let job = highlight(&request.language, &request.source, request.dark)
                    .map_or(request.plain, Arc::new);
                request.ctx.data_mut(|data| {
                    data.get_temp_mut_or_default::<Cached>(cache_id())
                        .insert(request.key, Some(job));
                });
                request.ctx.request_repaint();
            }
        });
        sender
    })
}

fn cache_key(language: &str, source: &str, dark: bool) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    language.hash(&mut h);
    source.len().hash(&mut h);
    source.hash(&mut h);
    dark.hash(&mut h);
    h.finish()
}

pub fn job(ui: &egui::Ui, language: &str, source: &str) -> Arc<egui::text::LayoutJob> {
    let plain = || {
        Arc::new(egui::text::LayoutJob::simple(
            source.into(),
            FontId::monospace(14.),
            ui.visuals().text_color(),
            f32::INFINITY,
        ))
    };
    if language.is_empty() || source.len() > 32 * 1024 {
        return plain();
    }
    let dark = ui.visuals().dark_mode;
    let key = cache_key(language, source, dark);
    let cached = ui.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cached>(cache_id());
        let found = cache.get(&key).cloned();
        if found.is_none() {
            if cache.len() >= KEPT {
                cache.retain(|_, job| job.is_none());
            }
            cache.insert(key, None);
        }
        found
    });
    match cached {
        Some(Some(job)) => job,
        // The plain text takes up the same room, so nothing moves when the colours arrive.
        Some(None) => plain(),
        None => {
            let plain = plain();
            let request = Request {
                ctx: ui.ctx().clone(),
                key,
                language: language.into(),
                source: source.into(),
                dark,
                plain: plain.clone(),
            };
            // Without a worker the code stays plain.
            let _ = worker().send(request);
            plain
        }
    }
}

fn highlight(language: &str, source: &str, dark: bool) -> Option<egui::text::LayoutJob> {
    static SYNTAX: OnceLock<SyntaxSet> = OnceLock::new();
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    let definitions = SYNTAX.get_or_init(SyntaxSet::load_defaults_newlines);
    let token = match language.to_ascii_lowercase().as_str() {
        "circuitikz" | "circuit" | "tikz" | "tikzpicture" | "geometry" | "network" => "tex",
        "schemdraw" => "py",
        "wavedrom" => "json",
        // Close enough for comments, numbers and names.
        "hdl" | "verilog" | "systemverilog" | "sv" | "v" | "arduino" | "ino" => "c",
        "ts" | "typescript" | "jsx" | "tsx" => "js",
        "shell" | "zsh" | "console" => "bash",
        "kotlin" | "kt" | "dart" => "java",
        _ => language,
    };
    let syntax = definitions.find_syntax_by_token(token)?;
    let themes = THEMES.get_or_init(ThemeSet::load_defaults);
    let mode = if dark {
        "base16-ocean.dark"
    } else {
        "InspiredGitHub"
    };
    let theme = themes.themes.get(mode)?;
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut job = egui::text::LayoutJob::default();
    for line in LinesWithEndings::from(source) {
        for (style, text) in highlighter.highlight_line(line, definitions).ok()? {
            let color = style.foreground;
            job.append(
                text,
                0.,
                egui::TextFormat::simple(
                    FontId::monospace(14.),
                    Color32::from_rgb(color.r, color.g, color.b),
                ),
            );
        }
    }
    Some(job)
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    #[test]
    fn code_is_shown_at_once_and_gets_its_colors_later() {
        let ctx = egui::Context::default();
        let sections = || {
            let mut sections = 0;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let job = super::job(ui, "rust", "fn main() {}");
                    assert_eq!(job.text, "fn main() {}");
                    sections = job.sections.len();
                });
            });
            sections
        };
        assert_eq!(sections(), 1);
        let start = std::time::Instant::now();
        while sections() == 1 {
            assert!(start.elapsed().as_secs() < 20, "never colored");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn rust_code_retains_text_and_gets_distinct_colors() {
        let source = "fn main() {\n    println!(\"hi\");\n}";
        let job = super::highlight("rust", source, true).unwrap();
        assert_eq!(job.text, source);
        assert!(
            job.sections
                .windows(2)
                .any(|pair| pair[0].format.color != pair[1].format.color)
        );
    }
}
