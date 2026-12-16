//! Note export: clean LaTeX for papers, a PDF through a local TeX engine, or Markdown.

use pulldown_cmark::{
    BlockQuoteKind, CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '☑' => out.push_str("$\\boxtimes$"),
            '☐' => out.push_str("$\\square$"),
            _ => out.push(c),
        }
    }
    out
}

/// A listings language name for a fenced-code label.
fn listing_language(label: &str) -> Option<&'static str> {
    Some(match label.to_ascii_lowercase().as_str() {
        "python" | "py" => "Python",
        "c" => "C",
        "cpp" | "c++" => "C++",
        "java" => "Java",
        "bash" | "sh" | "shell" => "bash",
        "r" => "R",
        "matlab" => "Matlab",
        "sql" => "SQL",
        "ruby" => "Ruby",
        "rust" | "javascript" | "js" | "ts" | "typescript" => return None,
        "haskell" => "Haskell",
        "lua" => "Lua",
        "perl" => "Perl",
        "html" => "HTML",
        "xml" => "XML",
        _ => return None,
    })
}

/// A pgfplots figure for a ```plot block, or `None` when it doesn't parse.
fn plot_figure(source: &str) -> Option<String> {
    let plot = crate::checker::plot(source).ok()?;
    let (low, high) = plot.range;
    let mut figure = format!(
        "\\begin{{center}}\n\\begin{{tikzpicture}}\n\\begin{{axis}}[width=0.8\\linewidth, height=6cm, axis lines=middle, grid=major, samples=200, domain={low}:{high}, trig format plots=rad, legend pos=outer north east]\n"
    );
    for (formula, _) in &plot.curves {
        let expression = formula.replace("**", "^");
        figure.push_str(&format!("\\addplot[thick] {{{expression}}};\n"));
        figure.push_str(&format!(
            "\\addlegendentry{{$y = {}$}}\n",
            formula.replace('*', "\\cdot ")
        ));
    }
    figure.push_str("\\end{axis}\n\\end{tikzpicture}\n\\end{center}\n\n");
    Some(figure)
}

/// The note as a standalone LaTeX article.
pub fn latex(title: &str, markdown: &str) -> String {
    let markdown = crate::circuit::fence_environments(markdown);
    let markdown = crate::math::normalize_delimiters(&markdown);
    let markdown = markdown.as_ref();
    let mut circuits = false;
    let parser = || {
        Parser::new_ext(
            markdown,
            Options::ENABLE_TABLES
                | Options::ENABLE_TASKLISTS
                | Options::ENABLE_STRIKETHROUGH
                | Options::ENABLE_MATH
                | Options::ENABLE_WIKILINKS
                | Options::ENABLE_GFM,
        )
    };
    // The shallowest heading becomes \section.
    let top = parser()
        .filter_map(|event| match event {
            Event::Start(Tag::Heading { level, .. }) => Some(level as usize),
            _ => None,
        })
        .min()
        .unwrap_or(1);
    let mut body = String::new();
    let mut code: Option<(String, String)> = None;
    let mut table_cell = 0;
    let mut in_head = false;
    for event in parser() {
        if let Some((_, text)) = &mut code {
            match event {
                Event::Text(value) => text.push_str(&value),
                Event::End(TagEnd::CodeBlock) => {
                    let (label, text) = code.take().unwrap_or_default();
                    if label == "plot"
                        && let Some(figure) = plot_figure(&text)
                    {
                        body.push_str(&figure);
                    } else if crate::circuit::is_circuit(&label, &text) {
                        circuits = true;
                        body.push_str("\\begin{center}\n");
                        body.push_str(&crate::circuit::latex_environment(&text));
                        body.push_str("\\end{center}\n\n");
                    } else if crate::schemdraw::is_schemdraw(&label, &text)
                        && let Ok(figure) = crate::schemdraw::circuitikz(&text)
                    {
                        circuits = true;
                        body.push_str("\\begin{center}\n");
                        body.push_str(&figure);
                        body.push_str("\\end{center}\n\n");
                    } else if matches!(label.as_str(), "mermaid" | "dbml" | "wavedrom" | "svg") {
                        body.push_str(&format!(
                            "% {label} diagram omitted; it renders in FlowState.\n\n"
                        ));
                    } else {
                        let language = listing_language(&label)
                            .map(|name| format!("[language={name}]"))
                            .unwrap_or_default();
                        body.push_str(&format!(
                            "\\begin{{lstlisting}}{language}\n{}\\end{{lstlisting}}\n\n",
                            text
                        ));
                    }
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {}
                Tag::Heading { level, .. } => {
                    let command = match level as usize - top {
                        0 => "section",
                        1 => "subsection",
                        2 => "subsubsection",
                        _ => "paragraph",
                    };
                    body.push_str(&format!("\\{command}{{"));
                }
                Tag::BlockQuote(kind) => {
                    body.push_str("\\begin{quote}\n");
                    if let Some(kind) = kind {
                        let name = match kind {
                            BlockQuoteKind::Note => "Note",
                            BlockQuoteKind::Tip => "Tip",
                            BlockQuoteKind::Important => "Important",
                            BlockQuoteKind::Warning => "Warning",
                            BlockQuoteKind::Caution => "Caution",
                        };
                        body.push_str(&format!("\\textbf{{{name}.}} "));
                    }
                }
                Tag::CodeBlock(kind) => {
                    let label = match kind {
                        CodeBlockKind::Fenced(label) => label.trim().to_owned(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    code = Some((label, String::new()));
                }
                Tag::List(Some(start)) => {
                    body.push_str(&format!(
                        "\\begin{{enumerate}}\\setcounter{{enumi}}{{{}}}\n",
                        start.saturating_sub(1)
                    ));
                }
                Tag::List(None) => body.push_str("\\begin{itemize}\n"),
                Tag::Item => body.push_str("\\item "),
                Tag::Table(alignments) => {
                    body.push_str(&format!(
                        "\\begin{{center}}\n\\begin{{tabular}}{{|{}}}\n\\hline\n",
                        "l|".repeat(alignments.len().max(1))
                    ));
                }
                Tag::TableHead => {
                    in_head = true;
                    table_cell = 0;
                }
                Tag::TableRow => table_cell = 0,
                Tag::TableCell => {
                    if table_cell > 0 {
                        body.push_str(" & ");
                    }
                    table_cell += 1;
                    if in_head {
                        body.push_str("\\textbf{");
                    }
                }
                Tag::Emphasis => body.push_str("\\emph{"),
                Tag::Strong => body.push_str("\\textbf{"),
                Tag::Strikethrough => body.push_str("\\sout{"),
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                } => {
                    if matches!(link_type, LinkType::WikiLink { .. }) || dest_url.is_empty() {
                        body.push_str("\\emph{");
                    } else {
                        body.push_str(&format!(
                            "\\href{{{}}}{{",
                            dest_url.replace('%', "\\%").replace('#', "\\#")
                        ));
                    }
                }
                Tag::Image { dest_url, .. } => {
                    body.push_str(&format!(
                        "[Image: \\url{{{}}}] ",
                        if dest_url.starts_with("data:") {
                            "embedded".into()
                        } else {
                            dest_url.to_string()
                        }
                    ));
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => body.push_str("\n\n"),
                TagEnd::Heading(_) => body.push_str("}\n\n"),
                TagEnd::BlockQuote(_) => body.push_str("\\end{quote}\n\n"),
                TagEnd::List(true) => body.push_str("\\end{enumerate}\n\n"),
                TagEnd::List(false) => body.push_str("\\end{itemize}\n\n"),
                TagEnd::Item => body.push('\n'),
                TagEnd::Table => body.push_str("\\end{tabular}\n\\end{center}\n\n"),
                TagEnd::TableHead => {
                    in_head = false;
                    body.push_str(" \\\\\n\\hline\n");
                }
                TagEnd::TableRow => body.push_str(" \\\\\n\\hline\n"),
                TagEnd::TableCell => {
                    if in_head {
                        body.push('}');
                    }
                }
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => body.push('}'),
                TagEnd::Link => body.push('}'),
                _ => {}
            },
            Event::Text(text) => body.push_str(&escape(&text)),
            Event::Code(text) => body.push_str(&format!("\\texttt{{{}}}", escape(&text))),
            Event::InlineMath(math) => body.push_str(&format!("${math}$")),
            Event::DisplayMath(math) => {
                let math = math.trim();
                if math.starts_with("\\begin{") {
                    // aligned, cases… need a display context around them.
                    body.push_str(&format!("\n\\[\n{math}\n\\]\n"));
                } else {
                    body.push_str(&format!("\n\\[ {math} \\]\n"));
                }
            }
            Event::SoftBreak => body.push(' '),
            Event::HardBreak => body.push_str("\\\\\n"),
            Event::Rule => body.push_str("\\noindent\\rule{\\linewidth}{0.4pt}\n\n"),
            Event::TaskListMarker(done) => {
                // Replace the "\item " just written with a box marker.
                if body.ends_with("\\item ") {
                    body.truncate(body.len() - "\\item ".len());
                }
                body.push_str(if done {
                    "\\item[$\\boxtimes$] "
                } else {
                    "\\item[$\\square$] "
                });
            }
            Event::FootnoteReference(name) => body.push_str(&format!("[{}]", escape(&name))),
            _ => {}
        }
    }
    let circuitikz = if circuits {
        "\\usepackage{circuitikz}\n"
    } else {
        ""
    };
    format!(
        "% Exported from FlowState.\n\\documentclass[11pt]{{article}}\n\\usepackage{{iftex}}\n\\ifPDFTeX\n  \\usepackage[utf8]{{inputenc}}\n  \\usepackage[T1]{{fontenc}}\n\\else\n  \\usepackage{{fontspec}}\n\\fi\n\\usepackage{{amsmath,amssymb}}\n\\usepackage[margin=2.5cm]{{geometry}}\n\\usepackage[normalem]{{ulem}}\n\\usepackage{{listings,xcolor}}\n\\lstset{{basicstyle=\\ttfamily\\small,breaklines=true,frame=single,rulecolor=\\color{{gray!40}}}}\n\\usepackage{{pgfplots}}\n\\pgfplotsset{{compat=1.17}}\n{circuitikz}\\usepackage{{hyperref}}\n\n\\title{{{}}}\n\\date{{}}\n\n\\begin{{document}}\n\\maketitle\n\n{}\\end{{document}}\n",
        escape(title),
        body
    )
}

/// TeX engines that can turn the export into a PDF, in order of preference.
const ENGINES: [(&str, &[&str]); 4] = [
    ("tectonic", &["--chatter", "minimal"]),
    (
        "latexmk",
        &["-pdf", "-interaction=nonstopmode", "-halt-on-error"],
    ),
    ("xelatex", &["-interaction=nonstopmode", "-halt-on-error"]),
    ("pdflatex", &["-interaction=nonstopmode", "-halt-on-error"]),
];

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let path = dir.join(program);
            path.is_file() || path.with_extension("exe").is_file()
        })
    })
}

/// The first installed TeX engine.
pub fn engine() -> Option<&'static str> {
    ENGINES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| on_path(name))
}

/// Compiles `source` to a PDF at `destination`; returns the engine's log tail on failure.
pub fn pdf(source: &str, destination: &Path) -> Result<(), String> {
    let (name, args) = ENGINES
        .iter()
        .find(|(name, _)| on_path(name))
        .ok_or("No TeX engine found. Install tectonic, TeX Live or MiKTeX to export PDFs.")?;
    let directory = std::env::temp_dir().join(format!(
        "flowstate-export-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
    ));
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let tex = directory.join("note.tex");
    std::fs::write(&tex, source).map_err(|e| e.to_string())?;
    let output = Command::new(name)
        .args(*args)
        .arg("note.tex")
        .current_dir(&directory)
        .output()
        .map_err(|e| format!("Couldn't start {name}: {e}"))?;
    let built: PathBuf = directory.join("note.pdf");
    let result = if built.is_file() && output.status.success() {
        std::fs::copy(&built, destination)
            .map(|_| ())
            .map_err(|e| e.to_string())
    } else {
        let log = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = log.lines().rev().take(12).collect();
        Err(format!(
            "{name} couldn't build the PDF:\n{}",
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        ))
    };
    let _ = std::fs::remove_dir_all(&directory);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_becomes_a_latex_article() {
        let tex = latex(
            "Circuits & more",
            "## Ohm's law\n\nThe *current* is $I = V/R$ for 100% of [[Kirchhoff laws]].\n\n$$\\begin{aligned}a &= b\\end{aligned}$$\n\n- [x] done\n- todo\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n```python\nprint(1)\n```\n\n```plot\ny = x^2\nx from 0 to 2\n```\n",
        );
        assert!(tex.contains("\\title{Circuits \\& more}"));
        assert!(tex.contains("\\section{Ohm's law}"));
        assert!(tex.contains("\\emph{current}"));
        assert!(tex.contains("$I = V/R$"));
        assert!(tex.contains("100\\%"));
        assert!(tex.contains("\\emph{Kirchhoff laws}"));
        assert!(tex.contains("\\[\n\\begin{aligned}a &= b\\end{aligned}\n\\]"));
        assert!(tex.contains("\\item[$\\boxtimes$] done"));
        assert!(tex.contains("\\begin{tabular}{|l|l|}"));
        assert!(tex.contains("\\textbf{A} & \\textbf{B}"));
        assert!(tex.contains("\\begin{lstlisting}[language=Python]\nprint(1)\n\\end{lstlisting}"));
        assert!(!tex.contains("circuitikz"));
        let circuit = latex(
            "RC",
            "Text\n\n\\begin{circuitikz}\n\\draw (0,0) to[R=$R$] (2,0);\n\\end{circuitikz}\n\n```circuitikz\n\\draw (0,0) to[C] (2,0);\n```\n",
        );
        assert!(circuit.contains("\\usepackage{circuitikz}"));
        assert!(
            circuit
                .contains("\\begin{circuitikz}\n\\draw (0,0) to[R=$R$] (2,0);\n\\end{circuitikz}")
        );
        assert!(
            circuit.contains("\\begin{circuitikz}\n\\draw (0,0) to[C] (2,0);\n\\end{circuitikz}")
        );
        assert!(tex.contains("\\addplot[thick] {x^2};"));
        assert!(tex.contains("domain=0:2"));
    }
}
