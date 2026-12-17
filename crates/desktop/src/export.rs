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

/// A pgfplots figure for a ```plot block, or `None` when it doesn't parse. Sliders keep
/// their starting values. Sampled coordinates use the preview evaluator.
fn plot_figure(source: &str) -> Option<String> {
    use crate::plots::spec::{self, Item, integral, slope};
    let figure = spec::parse(source).ok()?;
    let mut values = figure.values(&figure.params.iter().map(|p| p.value).collect::<Vec<_>>());
    // Substitute the saved defaults, independent of temporary slider positions.
    let words = regex::Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").ok()?;
    let tex = |text: &str| -> String {
        let text = text
            .replace("**", "^")
            .replace('θ', "theta")
            .replace('π', "pi");
        words
            .replace_all(&text, |found: &regex::Captures| {
                let word = &found[0];
                if let Some(param) = figure.params.iter().find(|param| param.name == word) {
                    format!("({})", param.value)
                } else {
                    word.to_owned()
                }
            })
            .into_owned()
    };
    let formula = |label: &str| {
        label
            .split_once('=')
            .map_or(label, |(_, right)| right)
            .trim()
            .to_owned()
    };
    let (low, high) = figure.x_range;
    let three = figure.is_3d();
    let mut out = format!(
        "\\begin{{center}}\n\\begin{{tikzpicture}}\n\\begin{{axis}}[width=0.8\\linewidth, height=6cm, {}grid=major, samples={}, domain={low}:{high}, {}trig format plots=rad, legend pos=outer north east]\n",
        if three { "" } else { "axis lines=middle, " },
        if three { 30 } else { 200 },
        figure
            .y_range
            .filter(|_| three)
            .map(|(a, b)| format!("y domain={a}:{b}, view={{35}}{{30}}, "))
            .unwrap_or_default(),
    );
    let [xmin, xmax, ymin, ymax] = crate::plots::fit(&figure, &mut values, 1.5);
    if !three
        && (figure.y_range.is_some()
            || figure
                .items
                .iter()
                .any(|item| matches!(item, Item::Field { .. } | Item::Region { .. })))
    {
        out = out.replacen(
            "grid=major",
            &format!("grid=major, xmin={xmin}, xmax={xmax}, ymin={ymin}, ymax={ymax}"),
            1,
        );
    }
    for item in &figure.items {
        let legend = escape(&item.label().replace('∫', "Integral of"));
        let plot = match item {
            Item::Curve { label, .. } => {
                format!("\\addplot[thick] {{{}}};\n", tex(&formula(label)))
            }
            Item::Region { above, f, .. } => {
                // Close the polygon along the corresponding edge, not along y=0.
                let edge = if *above { ymax } else { ymin };
                let mut points = format!("({xmin},{edge})");
                for i in 0..=200 {
                    let x = xmin + (xmax - xmin) * f64::from(i) / 200.;
                    values[figure.x] = x;
                    let y = f.eval(&values);
                    if y.is_finite() {
                        points.push_str(&format!(" ({x},{})", y.clamp(ymin, ymax)));
                    }
                }
                format!(
                    "\\addplot[fill, fill opacity=0.2, no marks] coordinates {{{points} ({xmax},{edge})}} \\closedcycle;\n"
                )
            }
            Item::Surface { label, .. } => {
                format!(
                    "\\addplot3[surf, shader=interp] {{{}}};\n",
                    tex(&formula(label))
                )
            }
            Item::Area { f, from, to, label } => {
                let (a, b) = (from.eval(&values), to.eval(&values));
                let area = integral(f, &mut values, figure.x, a, b);
                let inner = label
                    .trim_start_matches("∫ ")
                    .split(" dx from ")
                    .next()
                    .unwrap_or_default();
                format!(
                    "\\addplot[thick, fill=blue!20, domain={a}:{b}] {{{}}} \\closedcycle;\n% area = {area}\n",
                    tex(inner)
                )
            }
            Item::Tangent { f, at, .. } => {
                let at = at.eval(&values);
                values[figure.x] = at;
                let y = f.eval(&values);
                let m = slope(f, &mut values, figure.x, at);
                format!("\\addplot[thick, dashed] {{{y} + {m}*(x - {at})}};\n")
            }
            Item::Derivative { f, .. } => {
                let points: Vec<String> = (0..=100)
                    .filter_map(|i| {
                        let x = low + (high - low) * f64::from(i) / 100.;
                        let y = slope(f, &mut values, figure.x, x);
                        y.is_finite().then(|| format!("({x},{y})"))
                    })
                    .collect();
                format!("\\addplot[thick] coordinates {{{}}};\n", points.join(" "))
            }
            Item::Parametric { .. } | Item::Polar { .. } => {
                let points = crate::plots::trace(&figure, item, &mut values)
                    .into_iter()
                    .map(|(x, y)| {
                        if x.is_finite() && y.is_finite() {
                            format!("({x},{y})")
                        } else {
                            "(nan,nan)".into()
                        }
                    })
                    .collect::<Vec<String>>();
                format!(
                    "\\addplot[thick, no marks, unbounded coords=jump] coordinates {{{}}};\n",
                    points.join(" ")
                )
            }
            Item::Point { x, y, label } => format!(
                "\\addplot[only marks] coordinates {{({},{})}} node[above right] {{{}}};\n",
                x.eval(&values),
                y.eval(&values),
                escape(label)
            ),
            Item::Field { p, q, .. } => {
                // Draw unit arrows in data coordinates. Axis limits are set above.
                for row in 0..10 {
                    for col in 0..15 {
                        let dx = (xmax - xmin) / 15.;
                        let dy = (ymax - ymin) / 10.;
                        let x = xmin + (f64::from(col) + 0.5) * dx;
                        let y = ymin + (f64::from(row) + 0.5) * dy;
                        values[figure.x] = x;
                        values[figure.y] = y;
                        let (u, v) = (p.eval(&values), q.eval(&values));
                        let length = u.hypot(v);
                        if length.is_finite() && length > 0. {
                            let scale = 0.5 * dx.min(dy) / length;
                            out.push_str(&format!(
                                "\\draw[->, blue] (axis cs:{x},{y}) -- (axis cs:{},{});\n",
                                x + u * scale,
                                y + v * scale
                            ));
                        }
                    }
                }
                continue;
            }
        };
        out.push_str(&plot);
        out.push_str(&format!("\\addlegendentry{{{legend}}}\n"));
    }
    out.push_str("\\end{axis}\n\\end{tikzpicture}\n\\end{center}\n\n");
    Some(out)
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
                            "% {label} diagram omitted; it renders in Flow State.\n\n"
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
        "% Exported from Flow State.\n\\documentclass[11pt]{{article}}\n\\usepackage{{iftex}}\n\\ifPDFTeX\n  \\usepackage[utf8]{{inputenc}}\n  \\usepackage[T1]{{fontenc}}\n\\else\n  \\usepackage{{fontspec}}\n\\fi\n\\usepackage{{amsmath,amssymb}}\n\\usepackage[margin=2.5cm]{{geometry}}\n\\usepackage[normalem]{{ulem}}\n\\usepackage{{listings,xcolor}}\n\\lstset{{basicstyle=\\ttfamily\\small,breaklines=true,frame=single,rulecolor=\\color{{gray!40}}}}\n\\usepackage{{pgfplots}}\n\\pgfplotsset{{compat=1.17}}\n{circuitikz}\\usepackage{{hyperref}}\n\n\\title{{{}}}\n\\date{{}}\n\n\\begin{{document}}\n\\maketitle\n\n{}\\end{{document}}\n",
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

    #[test]
    fn plot_exports_keep_data_and_escape_point_labels() {
        let curves =
            plot_figure("a=2 from 1 to 3\ny=a*x\n(2*cos(t),sin(t))\n(1,2) A_1 & B").unwrap();
        assert!(curves.contains("{(2)*x}"));
        assert!(curves.contains("coordinates {(2,0)"));
        assert!(curves.contains(r"A\_1 \& B"));
        let field = plot_figure("field (-y, x)\nx from -3 to 3\ny from -3 to 3").unwrap();
        assert!(field.contains("axis cs:") && field.contains("ymin=-3"));
        let region = plot_figure("y > x\ny from -4 to 4").unwrap();
        assert!(region.contains("fill opacity") && region.contains("(-10,4)"));
        assert!(
            plot_figure("z=sin(x)*cos(y)")
                .unwrap()
                .contains(r"\addplot3")
        );
    }
}
