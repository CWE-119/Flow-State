//! Lightweight Tier-0 deterministic + Tier-1 AI prompt builder for inline editor completion.
//!
//! Tier-0 runs completely offline in microseconds on every keystroke for LaTeX commands,
//! CircuiTikZ/TikZ/Geometry/Network syntax, `[[wiki links]]`, `[@citations]`, Markdown fences,
//! and workspace glossary terms. Tier-1 AI completion is explicitly triggered (`Ctrl/Cmd+Space`)
//! when the `ai-assistant` feature plugin is enabled.

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Latex,
    Circuitikz,
    Tikz,
    WikiLink,
    Citation,
    Markdown,
    Glossary,
    Ai,
}

impl CompletionKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Latex => "LaTeX",
            Self::Circuitikz => "CircuiTikZ",
            Self::Tikz => "TikZ",
            Self::WikiLink => "Link",
            Self::Citation => "Cite",
            Self::Markdown => "Block",
            Self::Glossary => "Term",
            Self::Ai => "AI",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineSuggestion {
    /// Text to insert at the cursor (after removing `replace_chars` chars immediately before cursor).
    pub insert_text: String,
    /// Number of characters before the cursor that `insert_text` replaces (usually 0 for suffix completion).
    pub replace_chars: usize,
    /// Human-readable preview shown in the floating inline pill.
    pub preview: String,
    pub kind: CompletionKind,
}

const LATEX_COMMANDS: &[(&str, &str)] = &[
    ("\\frac", "\\frac{a}{b}"),
    ("\\dfrac", "\\dfrac{a}{b}"),
    ("\\sqrt", "\\sqrt{x}"),
    ("\\sum", "\\sum_{i=1}^{n} "),
    ("\\prod", "\\prod_{i=1}^{n} "),
    ("\\int", "\\int_{a}^{b} "),
    ("\\iint", "\\iint_{D} "),
    ("\\oint", "\\oint_{C} "),
    ("\\lim", "\\lim_{x \\to 0} "),
    ("\\partial", "\\partial"),
    ("\\nabla", "\\nabla"),
    ("\\infty", "\\infty"),
    ("\\alpha", "\\alpha"),
    ("\\beta", "\\beta"),
    ("\\gamma", "\\gamma"),
    ("\\delta", "\\delta"),
    ("\\Delta", "\\Delta"),
    ("\\epsilon", "\\varepsilon"),
    ("\\theta", "\\theta"),
    ("\\lambda", "\\lambda"),
    ("\\mu", "\\mu"),
    ("\\pi", "\\pi"),
    ("\\sigma", "\\sigma"),
    ("\\Sigma", "\\Sigma"),
    ("\\tau", "\\tau"),
    ("\\phi", "\\phi"),
    ("\\omega", "\\omega"),
    ("\\Omega", "\\Omega"),
    ("\\approx", "\\approx "),
    ("\\equiv", "\\equiv "),
    ("\\neq", "\\neq "),
    ("\\leq", "\\leq "),
    ("\\geq", "\\geq "),
    ("\\times", "\\times "),
    ("\\cdot", "\\cdot "),
    ("\\pm", "\\pm "),
    ("\\to", "\\to "),
    ("\\Rightarrow", "\\Rightarrow "),
    ("\\vec", "\\vec{v}"),
    ("\\hat", "\\hat{u}"),
    ("\\overline", "\\overline{x}"),
    ("\\mathbb", "\\mathbb{R}"),
    ("\\mathrm", "\\mathrm{d}"),
    ("\\text", "\\text{}"),
    (
        "\\begin{pmatrix}",
        "\\begin{pmatrix}\n  a & b \\\\\n  c & d\n\\end{pmatrix}",
    ),
    (
        "\\begin{cases}",
        "\\begin{cases}\n  x, & x \\ge 0 \\\\\n  -x, & x < 0\n\\end{cases}",
    ),
    (
        "\\begin{aligned}",
        "\\begin{aligned}\n  y &= mx + b\n\\end{aligned}",
    ),
];

const CIRCUIT_TO_PARTS: &[(&str, &str)] = &[
    ("R", "R, l=$R_1$] (3,0);"),
    ("C", "C, l=$C_1$] (3,0);"),
    ("L", "L, l=$L_1$] (3,0);"),
    ("V", "V, l=$V_s$] (0,3);"),
    ("sV", "sV, l=$v_s$] (0,3);"),
    ("I", "I, l=$I_s$] (0,3);"),
    ("battery1", "battery1, l=$V$] (0,3);"),
    ("D", "D, l=$D_1$] (3,0);"),
    ("leD", "leD, l=$D_1$] (3,0);"),
    ("cspst", "cspst, l=$S_1$] (3,0);"),
    ("lamp", "lamp, l=$L_1$] (3,0);"),
    ("ammeter", "ammeter, l=$A$] (3,0);"),
    ("voltmeter", "voltmeter, l=$V$] (3,0);"),
    ("short", "short] (3,0);"),
];

const DIAGRAM_NODES: &[(&str, &str)] = &[
    ("ground", "ground] {};"),
    ("vcc", "vcc] {};"),
    ("op amp", "op amp] (op1) {};"),
    ("and port", "and port] (g1) {};"),
    ("or port", "or port] (g1) {};"),
    ("not port", "not port] (g1) {};"),
    ("nand port", "nand port] (g1) {};"),
    ("nor port", "nor port] (g1) {};"),
    ("xor port", "xor port] (g1) {};"),
    ("xnor port", "xnor port] (g1) {};"),
    ("npn", "npn] (q1) {};"),
    ("nmos", "nmos] (m1) {};"),
    ("router", "router] (r1) {Router};"),
    ("switch", "switch] (sw1) {Switch};"),
    ("server", "server] (s1) {Server};"),
    ("database", "database] (db1) {DB};"),
    ("cloud", "cloud] (c1) {Internet};"),
    ("client", "client] (h1) {Client};"),
    ("triangle", "triangle] (t1) {};"),
    ("right angle", "right angle] {};"),
    ("angle arc", "angle arc] {$\\theta$};"),
    ("point", "point] (P) {$P$};"),
];

const FENCE_SNIPPETS: &[(&str, &str, &str)] = &[
    (
        "```cir",
        "```circuitikz\n\\begin{circuitikz}\n  \\draw (0,0) to[V, l=$V_s$] (0,3)\n        (0,3) to[R, l=$R_1$] (3,3)\n        (3,3) to[R, l=$R_2$] (3,0)\n        (3,0) -- (0,0);\n\\end{circuitikz}\n```",
        "circuitikz block",
    ),
    (
        "```ti",
        "```tikz\n\\begin{tikzpicture}\n  \\draw[->] (0,0) -- (3,0);\n\\end{tikzpicture}\n```",
        "tikz block",
    ),
    (
        "```ge",
        "```geometry\n\\begin{tikzpicture}\n  \\draw (0,0) -- (4,0) -- (4,3) -- (0,0);\n  \\draw (4,0) node[right angle] {};\n  \\draw (0,0) node[angle arc] {$\\theta$};\n\\end{tikzpicture}\n```",
        "geometry diagram",
    ),
    (
        "```ne",
        "```network\n\\begin{tikzpicture}\n  \\draw (0,0) node[client] (c1) {Client};\n  \\draw (3,0) node[router] (r1) {Router};\n  \\draw (6,0) node[server] (s1) {Server};\n  \\draw[->] (c1) -- (r1);\n  \\draw[->] (r1) -- (s1);\n\\end{tikzpicture}\n```",
        "network topology",
    ),
    (
        "```pl",
        "```plot\na = 1 from 0 to 4\ny = a*sin(x)\nx from -6 to 6\n```",
        "interactive plot",
    ),
    (
        "```op",
        "```openscad\n// material: PLA\ncube([20, 20, 10]);\n```",
        "OpenSCAD 3D model",
    ),
    (
        "```wa",
        "```wavedrom\n{ signal: [\n  { name: 'clk', wave: 'p.....' },\n  { name: 'data', wave: 'x.34.x', data: ['A', 'B'] }\n]}\n```",
        "WaveDrom timing diagram",
    ),
    (
        "```me",
        "```mermaid\nflowchart LR\n  A[Start] --> B[End]\n```",
        "Mermaid flowchart",
    ),
    ("> [!", "> [!NOTE]\n> ", "Callout block"),
];

/// Compute an instant Tier-0 deterministic completion at `cursor_char` inside `content`.
pub fn suggest(
    content: &str,
    cursor_char: usize,
    note_titles: &[String],
    citation_keys: &[String],
    glossary_terms: &[String],
) -> Option<InlineSuggestion> {
    let cursor_byte = content
        .char_indices()
        .nth(cursor_char)
        .map_or(content.len(), |(b, _)| b);
    let before = &content[..cursor_byte];
    let after = &content[cursor_byte..];
    // Do not interrupt mid-word edits when the cursor is right before an alphanumeric character.
    if after
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }

    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line_before = &before[line_start..];
    let active_fence = active_fence_language(&before[..line_start]);

    // 1) Wiki link completion: `[[prefix`
    if active_fence.is_none()
        && let Some(open) = line_before.rfind("[[")
    {
        let typed = &line_before[open + 2..];
        if !typed.contains("]]") && !typed.contains('|') && !typed.is_empty() {
            let lower = typed.to_ascii_lowercase();
            let candidate = note_titles
                .iter()
                .find(|t| t.to_ascii_lowercase().starts_with(&lower) && t.len() > typed.len())
                .or_else(|| {
                    note_titles
                        .iter()
                        .find(|t| t.to_ascii_lowercase().contains(&lower))
                });
            if let Some(title) = candidate {
                let closing = if after.starts_with("]]") { "" } else { "]]" };
                let insert_text = format!("{title}{closing}");
                return Some(InlineSuggestion {
                    preview: format!("[[{title}]]"),
                    insert_text,
                    replace_chars: typed.chars().count(),
                    kind: CompletionKind::WikiLink,
                });
            }
        }
    }

    // 2) Citation completion: `[@prefix`
    if active_fence.is_none()
        && let Some(open) = line_before.rfind("[@")
    {
        let typed = &line_before[open + 2..];
        if !typed.contains(']') && !typed.contains(char::is_whitespace) && !typed.is_empty() {
            let lower = typed.to_ascii_lowercase();
            if let Some(key) = citation_keys
                .iter()
                .find(|k| k.to_ascii_lowercase().starts_with(&lower) && k.len() > typed.len())
            {
                let closing = if after.starts_with(']') { "" } else { "]" };
                return Some(InlineSuggestion {
                    preview: format!("[@{key}]"),
                    insert_text: format!("{key}{closing}"),
                    replace_chars: typed.chars().count(),
                    kind: CompletionKind::Citation,
                });
            }
        }
    }

    // 3) Fenced block & callout snippets at start of line
    if active_fence.is_none() {
        let trimmed = line_before.trim_start();
        for &(trigger, full, label) in FENCE_SNIPPETS {
            if trimmed.starts_with(trigger)
                && trimmed.len() < full.len()
                && full.starts_with(trimmed)
            {
                return Some(InlineSuggestion {
                    insert_text: full[trimmed.len()..].to_owned(),
                    replace_chars: 0,
                    preview: label.to_owned(),
                    kind: CompletionKind::Markdown,
                });
            }
        }
    }

    // 4) Inside CircuiTikZ / TikZ / Geometry / Network blocks
    if let Some(lang) = active_fence
        && matches!(
            lang.to_ascii_lowercase().as_str(),
            "circuitikz" | "circuit" | "tikz" | "tikzpicture" | "geometry" | "network"
        )
    {
        let kind = if matches!(lang.to_ascii_lowercase().as_str(), "circuitikz" | "circuit") {
            CompletionKind::Circuitikz
        } else {
            CompletionKind::Tikz
        };
        if let Some(pos) = line_before.rfind("to[") {
            let typed = &line_before[pos + 3..];
            if !typed.contains(']') {
                let lower = typed.to_ascii_lowercase();
                if let Some(&(tok, full)) = CIRCUIT_TO_PARTS.iter().find(|(t, _)| {
                    if typed.is_empty() {
                        *t == "R"
                    } else {
                        t.to_ascii_lowercase().starts_with(&lower)
                    }
                }) {
                    let _ = tok;
                    return Some(InlineSuggestion {
                        preview: format!("to[{full}"),
                        insert_text: full.to_owned(),
                        replace_chars: typed.chars().count(),
                        kind: CompletionKind::Circuitikz,
                    });
                }
            }
        }
        if let Some(pos) = line_before.rfind("node[") {
            let typed = &line_before[pos + 5..];
            if !typed.contains(']') && !typed.is_empty() {
                let lower = typed.to_ascii_lowercase();
                if let Some(&(_, full)) = DIAGRAM_NODES
                    .iter()
                    .find(|(t, _)| t.to_ascii_lowercase().starts_with(&lower))
                {
                    return Some(InlineSuggestion {
                        preview: format!("node[{full}"),
                        insert_text: full.to_owned(),
                        replace_chars: typed.chars().count(),
                        kind,
                    });
                }
            }
        }
        let trimmed = line_before.trim_start();
        for &(prefix, full) in &[
            ("\\dra", "\\draw (0,0) -- (3,0);"),
            ("\\nod", "\\node[draw] (n1) at (0,0) {Label};"),
            ("\\coo", "\\coordinate (A) at (0,0);"),
        ] {
            if trimmed.starts_with(prefix)
                && full.starts_with(trimmed)
                && trimmed.len() < full.len()
            {
                return Some(InlineSuggestion {
                    insert_text: full[trimmed.len()..].to_owned(),
                    replace_chars: 0,
                    preview: full.to_owned(),
                    kind,
                });
            }
        }
    }

    // 5) LaTeX command completion (`\prefix` >= 3 chars including `\`)
    if active_fence.is_none()
        && let Some(slash) = line_before.rfind('\\')
    {
        let token = &line_before[slash..];
        if token.len() >= 3
            && token[1..]
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '{')
            && let Some(&(_, full)) = LATEX_COMMANDS
                .iter()
                .find(|(cmd, _)| cmd.starts_with(token) && full_differs(cmd, token))
        {
            return Some(InlineSuggestion {
                preview: full.replace('\n', " "),
                insert_text: full.to_owned(),
                replace_chars: token.chars().count(),
                kind: CompletionKind::Latex,
            });
        }
    }

    // 6) Glossary term completion (4+ letter word prefix outside code fences)
    if active_fence.is_none() && !glossary_terms.is_empty() {
        let word_start = line_before
            .rfind(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
            .map_or(0, |i| i + 1);
        let word = &line_before[word_start..];
        if word.len() >= 4 {
            let lower = word.to_ascii_lowercase();
            let mut seen = HashSet::new();
            if let Some(term) = glossary_terms.iter().find(|t| {
                seen.insert(t.as_str())
                    && t.len() > word.len()
                    && t.to_ascii_lowercase().starts_with(&lower)
            }) {
                return Some(InlineSuggestion {
                    preview: term.clone(),
                    insert_text: term.clone(),
                    replace_chars: word.chars().count(),
                    kind: CompletionKind::Glossary,
                });
            }
        }
    }

    None
}

fn full_differs(cmd: &str, token: &str) -> bool {
    cmd.len() > token.len() || matches!(cmd, "\\frac" | "\\sqrt" | "\\sum" | "\\int" | "\\lim")
}

/// Returns the opening fence language if `before` is currently inside an unclosed fenced code block.
fn active_fence_language(before: &str) -> Option<&str> {
    let mut active: Option<(char, usize, &str)> = None;
    for line in before.lines() {
        let trimmed = line.trim_start();
        if let Some((ch, len, _)) = active {
            let count = trimmed.chars().take_while(|&c| c == ch).count();
            if count >= len && trimmed[count..].trim().is_empty() {
                active = None;
            }
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let ch = trimmed.chars().next().unwrap();
            let len = trimmed.chars().take_while(|&c| c == ch).count();
            let lang = trimmed[len..].split_whitespace().next().unwrap_or("");
            active = Some((ch, len, lang));
        }
    }
    active.map(|(_, _, lang)| lang)
}

/// Build a concise prompt + bounded context for Tier-1 inline AI completion (`Ctrl/Cmd+Space`).
pub fn build_ai_completion_prompt(
    title: &str,
    content: &str,
    cursor_char: usize,
) -> (String, String) {
    let cursor_byte = content
        .char_indices()
        .nth(cursor_char)
        .map_or(content.len(), |(b, _)| b);
    let before = &content[..cursor_byte];
    let after = &content[cursor_byte..];
    let before_tail: String = before
        .chars()
        .rev()
        .take(1200)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let after_head: String = after.chars().take(400).collect();

    let prompt = "Continue the note directly at <CURSOR>. Return ONLY the short inline continuation text (1–2 sentences, equation, or diagram line). Do not repeat text before <CURSOR>, do not add explanations, and do not wrap in extra markdown fences unless continuing code.".to_owned();
    let context = format!("Note title: {title}\n\n{before_tail}<CURSOR>{after_head}");
    (prompt, context)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_latex_wikilinks_citations_diagrams_and_glossary() {
        let notes = vec!["Laplace Transform".into(), "Linear Algebra".into()];
        let cites = vec!["horowitz2015".into()];
        let glossary = vec!["Eigenvalue".into()];

        let s = suggest("See [[Lap", 9, &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::WikiLink);
        assert_eq!(s.insert_text, "Laplace Transform]]");
        assert_eq!(s.replace_chars, 3);

        let s = suggest("Ref [@hor", 9, &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Citation);
        assert_eq!(s.insert_text, "horowitz2015]");

        let s = suggest("$$\\fra", 6, &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Latex);
        assert_eq!(s.insert_text, "\\frac{a}{b}");

        let ckz = "```circuitikz\n\\draw (0,0) to[R";
        let s = suggest(ckz, ckz.chars().count(), &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Circuitikz);
        assert!(s.insert_text.starts_with("R, l="));

        let net = "```network\n\\draw (0,0) node[rou";
        let s = suggest(net, net.chars().count(), &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Tikz);
        assert!(s.insert_text.contains("router"));

        let s = suggest("The Eige", 8, &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Glossary);
        assert_eq!(s.insert_text, "Eigenvalue");

        let s = suggest("```ge", 5, &notes, &cites, &glossary).unwrap();
        assert_eq!(s.kind, CompletionKind::Markdown);
        assert!(s.insert_text.contains("right angle"));
    }
}
