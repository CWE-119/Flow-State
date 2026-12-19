use eframe::egui::{self, Color32, FontId};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};

type Cached = HashMap<u64, Arc<egui::text::LayoutJob>>;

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
    let cache_id = egui::Id::new("note-code-highlighting");
    let cached = ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Cached>(cache_id)
            .get(&key)
            .cloned()
    });
    if let Some(cached) = cached {
        return cached;
    }
    let result = highlight(language, source, dark)
        .map(Arc::new)
        .unwrap_or_else(plain);
    ui.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cached>(cache_id);
        if cache.len() >= 32 {
            cache.clear();
        }
        cache.insert(key, result.clone());
    });
    result
}

fn highlight(language: &str, source: &str, dark: bool) -> Option<egui::text::LayoutJob> {
    static SYNTAX: OnceLock<SyntaxSet> = OnceLock::new();
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    let definitions = SYNTAX.get_or_init(SyntaxSet::load_defaults_newlines);
    let token = match language.to_ascii_lowercase().as_str() {
        "circuitikz" | "circuit" | "tikz" | "tikzpicture" | "geometry" | "network" => "tex",
        "schemdraw" => "py",
        "wavedrom" => "json",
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
