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
    use crate::plots::{
        sketch::{self, Part, Weight},
        spec::{self, Shape},
    };
    let figure = spec::parse(source);
    if figure.items.is_empty() {
        return None;
    }
    let mut values = figure.start();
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
    let three = figure.in_space();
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
    let view = sketch::natural(&figure, &values, 1.5);
    let (xmin, xmax) = (view.x.low, view.x.high);
    let (ymin, ymax) = (view.y.low, view.y.high);
    if !three {
        let mut extras = String::new();
        if view.x.log {
            extras.push_str(", xmode=log");
        }
        if view.y.log {
            extras.push_str(", ymode=log");
        }
        if figure.y_range.is_some()
            || figure.items.iter().any(|item| {
                matches!(
                    item.shape,
                    Shape::Field { .. }
                        | Shape::Region { .. }
                        | Shape::Implicit { .. }
                        | Shape::Vector { .. }
                        | Shape::Motion { .. }
                        | Shape::Levels { .. }
                )
            })
        {
            extras.push_str(&format!(
                ", xmin={xmin}, xmax={xmax}, ymin={ymin}, ymax={ymax}"
            ));
        }
        if !extras.is_empty() {
            out = out.replacen("grid=major", &format!("grid=major{extras}"), 1);
        }
    }
    let drawn = (!three).then(|| sketch::sketch(&figure, &values, &view, [420., 280.]));
    let fmt_coord = |v: f64| -> String {
        if (v - v.round()).abs() < 1e-9 && v.abs() < 1e9 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        }
    };
    for (idx, item) in figure.items.iter().enumerate() {
        let legend = escape(&item.label.replace('∫', "Integral of"));
        let plot = match &item.shape {
            Shape::Curve { f, .. } => {
                let raw = if item.label.contains('=') && !item.label.contains('{') {
                    formula(&item.label)
                } else {
                    figure.text(f)
                };
                format!("\\addplot[thick] {{{}}};\n", tex(&raw))
            }
            Shape::Region { above, f, .. } => {
                // Close the polygon along the corresponding edge, not along y=0.
                let edge = if *above { ymax } else { ymin };
                let mut points = format!("({},{})", fmt_coord(xmin), fmt_coord(edge));
                for i in 0..=200 {
                    let x = xmin + (xmax - xmin) * f64::from(i) / 200.;
                    values[figure.x] = x;
                    let y = f.eval(&values);
                    if y.is_finite() {
                        points.push_str(&format!(" ({x},{})", y.clamp(ymin, ymax)));
                    }
                }
                format!(
                    "\\addplot[fill, fill opacity=0.2, no marks] coordinates {{{points} ({},{})}} \\closedcycle;\n",
                    fmt_coord(xmax),
                    fmt_coord(edge)
                )
            }
            Shape::Surface { f } => {
                let raw = if item.label.contains('=') {
                    formula(&item.label)
                } else {
                    figure.text(f)
                };
                format!("\\addplot3[surf, shader=interp] {{{}}};\n", tex(&raw))
            }
            Shape::Point { at } if at.len() == 2 => format!(
                "\\addplot[only marks] coordinates {{({},{})}} node[above right] {{{}}};\n",
                at[0].eval(&values),
                at[1].eval(&values),
                escape(&item.label)
            ),
            _ => {
                let Some(drawn) = &drawn else {
                    continue;
                };
                let mut wrote_plot = false;
                for (part_idx, part) in &drawn.parts {
                    if *part_idx != idx {
                        continue;
                    }
                    match part {
                        Part::Line { points, weight } if points.len() >= 2 => {
                            let style = match weight {
                                Weight::Strong => "thick, no marks, unbounded coords=jump",
                                Weight::Thin => "no marks, unbounded coords=jump",
                                Weight::Dashed => "thick, dashed, no marks, unbounded coords=jump",
                                Weight::Faint => "thin, gray, no marks, unbounded coords=jump",
                            };
                            let coords = points
                                .iter()
                                .map(|p| {
                                    if p[0].is_finite() && p[1].is_finite() {
                                        format!("({},{})", fmt_coord(p[0]), fmt_coord(p[1]))
                                    } else {
                                        "(nan,nan)".into()
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join(" ");
                            out.push_str(&format!(
                                "\\addplot[{style}] coordinates {{{coords}}};\n"
                            ));
                            wrote_plot = true;
                        }
                        Part::Band { points, base }
                            if points.len() >= 2 && points.len() == base.len() =>
                        {
                            let mut coords = String::new();
                            for p in points {
                                coords.push_str(&format!(
                                    "({},{}) ",
                                    fmt_coord(p[0]),
                                    fmt_coord(p[1])
                                ));
                            }
                            for (p, b) in points.iter().zip(base).rev() {
                                coords.push_str(&format!(
                                    "({},{}) ",
                                    fmt_coord(p[0]),
                                    fmt_coord(*b)
                                ));
                            }
                            out.push_str(&format!(
                                "\\addplot[fill=blue!20, draw=none, fill opacity=0.35, no marks] coordinates {{{coords}}} \\closedcycle;\n"
                            ));
                            wrote_plot = true;
                        }
                        Part::Fill(rects) => {
                            for [a, b, c, d] in rects {
                                out.push_str(&format!(
                                    "\\fill[blue, opacity=0.15] (axis cs:{a:.4},{c:.4}) rectangle (axis cs:{b:.4},{d:.4});\n"
                                ));
                            }
                        }
                        Part::Dot { at, open } if at[0].is_finite() && at[1].is_finite() => {
                            let mark = if *open {
                                "only marks, mark=o"
                            } else {
                                "only marks"
                            };
                            out.push_str(&format!(
                                "\\addplot[{mark}] coordinates {{({},{})}};\n",
                                fmt_coord(at[0]),
                                fmt_coord(at[1])
                            ));
                            wrote_plot = true;
                        }
                        Part::Stem(at) if at[0].is_finite() && at[1].is_finite() => {
                            out.push_str(&format!(
                                "\\draw[thick, blue] (axis cs:{:.4},0) -- (axis cs:{:.4},{:.4});\n",
                                at[0], at[0], at[1]
                            ));
                        }
                        Part::Arrow { from, to, text }
                            if from.iter().chain(to).all(|v| v.is_finite()) =>
                        {
                            out.push_str(&format!(
                                "\\draw[->, very thick] (axis cs:{},{}) -- (axis cs:{},{}) node[above right] {{{}}};\n",
                                fmt_coord(from[0]),
                                fmt_coord(from[1]),
                                fmt_coord(to[0]),
                                fmt_coord(to[1]),
                                escape(if text.is_empty() { &item.label } else { text })
                            ));
                        }
                        Part::Arrows(arrows) => {
                            let scale = 0.04 * (xmax - xmin).min(ymax - ymin);
                            for (place, [u, v], _) in arrows {
                                let len = u.hypot(*v);
                                if len > 1e-12 && len.is_finite() {
                                    let s = scale / len;
                                    out.push_str(&format!(
                                        "\\draw[->, blue] (axis cs:{:.4},{:.4}) -- (axis cs:{:.4},{:.4});\n",
                                        place[0],
                                        place[1],
                                        place[0] + u * s,
                                        place[1] + v * s
                                    ));
                                }
                            }
                        }
                        Part::Slopes(strokes) => {
                            let dx = 0.025 * (xmax - xmin);
                            for (place, slope) in strokes {
                                let dy =
                                    (slope * dx).clamp(-0.04 * (ymax - ymin), 0.04 * (ymax - ymin));
                                out.push_str(&format!(
                                    "\\draw[blue!60] (axis cs:{:.4},{:.4}) -- (axis cs:{:.4},{:.4});\n",
                                    place[0] - dx * 0.5,
                                    place[1] - dy * 0.5,
                                    place[0] + dx * 0.5,
                                    place[1] + dy * 0.5
                                ));
                            }
                        }
                        Part::Text { at, text } if at[0].is_finite() && at[1].is_finite() => {
                            out.push_str(&format!(
                                "\\node[above right] at (axis cs:{:.4},{:.4}) {{{}}};\n",
                                at[0],
                                at[1],
                                escape(text)
                            ));
                        }
                        _ => {}
                    }
                }
                if wrote_plot {
                    out.push_str(&format!("\\addlegendentry{{{legend}}}\n"));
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
/// Rewrites what only Flow State reads (properties, callout headers, questions and
/// embeds) as plain Markdown. Returns the author and date from the properties too.
fn plain_markdown(source: &str) -> (String, String, String) {
    let (properties, end) = flowstate_domain::note_query::front_matter(source);
    let (mut author, mut date) = (String::new(), String::new());
    let mut out = String::new();
    let mut rest = Vec::new();
    for (key, value) in properties {
        match key.to_lowercase().as_str() {
            "author" | "authors" => author = value.replace(", ", " and "),
            "date" => date = value,
            "title" => {}
            _ => rest.push((key, value)),
        }
    }
    if !rest.is_empty() {
        out.push_str("| Property | Value |\n| --- | --- |\n");
        for (key, value) in rest {
            let value = value.replace("[[", "").replace("]]", "");
            out.push_str(&format!("| {key} | {} |\n", value.replace('|', "\\|")));
        }
        out.push('\n');
    }
    let mut fence: Option<String> = None;
    let (mut question, mut answered) = (false, false);
    for line in source[end..].lines() {
        let text = line.trim_start();
        let mark = text.chars().next().filter(|c| matches!(c, '`' | '~'));
        let run = mark.map_or(0, |mark| text.chars().take_while(|c| *c == mark).count());
        if let Some(open) = &fence {
            let closes =
                run >= open.len() && text.starts_with(open) && text.trim_end().len() == run;
            if closes {
                fence = None;
            }
            if question {
                if closes {
                    question = false;
                    out.push('\n');
                    continue;
                }
                // The answer stays out of a printed sheet.
                let field = text
                    .split_once(':')
                    .map(|(key, _)| key.trim().to_lowercase())
                    .unwrap_or_default();
                answered |= ["answer", "tolerance", "keywords", "hint", "why"].contains(&&*field);
                if !answered {
                    let line = text.replace("- [x]", "- [ ]").replace("- [X]", "- [ ]");
                    out.push_str(&format!("> {line}\n"));
                }
                continue;
            }
        } else if run >= 3 {
            fence = Some(text[..run].to_owned());
            if text[run..].trim() == "question" {
                question = true;
                answered = false;
                out.push_str("> **Question.**\n");
                continue;
            }
        } else if let Some((head, tail)) = text.strip_prefix('>').and_then(|quote| {
            let (name, title) = quote.trim_start().strip_prefix("[!")?.split_once(']')?;
            let title = title.trim_start_matches(['+', '-']).trim();
            let name = name.trim_end_matches(['+', '-']).trim();
            let mut letters = name.chars();
            let first = letters.next()?.to_uppercase().to_string();
            Some((first + &letters.as_str().to_lowercase(), title.to_owned()))
        }) {
            let side = matches!(head.as_str(), "Side" | "Margin" | "Aside");
            match (side, tail.is_empty()) {
                (true, true) => out.push_str(">\n"),
                (_, true) => out.push_str(&format!("> **{head}.**\n")),
                _ => out.push_str(&format!("> **{tail}.**\n")),
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    (out, author, date)
}

/// `==text==` as an underline, which works in every TeX engine.
fn underline_marks(text: &str) -> std::borrow::Cow<'_, str> {
    static MARK: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    MARK.get_or_init(|| {
        regex::Regex::new(r"==([^=\s](?:[^=]*[^=\s])?)==").expect("highlight pattern")
    })
    .replace_all(text, "\\uline{$1}")
}

pub fn latex(title: &str, markdown: &str) -> String {
    let (markdown, author, date) = plain_markdown(markdown);
    let markdown = crate::circuit::fence_environments(&markdown);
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
    let mut picture = false;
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
                    } else if matches!(
                        label.as_str(),
                        "mermaid" | "dbml" | "wavedrom" | "svg" | "notes"
                    ) {
                        body.push_str(&format!(
                            "% {label} block omitted; it renders in Flow State.\n\n"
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
                        CodeBlockKind::Fenced(label) => {
                            flowstate_domain::fence_language(label.trim()).to_owned()
                        }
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
                Tag::Image {
                    link_type: LinkType::WikiLink { .. },
                    ..
                } => body.push_str("See \\emph{"),
                Tag::Image { dest_url, .. } => {
                    picture = true;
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
                TagEnd::Image if !std::mem::take(&mut picture) => body.push('}'),
                _ => {}
            },
            Event::Text(text) => body.push_str(&underline_marks(&escape(&text))),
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
        "% Exported from Flow State.\n\\documentclass[11pt]{{article}}\n\\usepackage{{iftex}}\n\\ifPDFTeX\n  \\usepackage[utf8]{{inputenc}}\n  \\usepackage[T1]{{fontenc}}\n\\else\n  \\usepackage{{fontspec}}\n\\fi\n\\usepackage{{amsmath,amssymb}}\n\\usepackage[margin=2.5cm]{{geometry}}\n\\usepackage[normalem]{{ulem}}\n\\usepackage{{listings,xcolor}}\n\\lstset{{basicstyle=\\ttfamily\\small,breaklines=true,frame=single,rulecolor=\\color{{gray!40}}}}\n\\usepackage{{pgfplots}}\n\\pgfplotsset{{compat=1.17}}\n{circuitikz}\\usepackage{{hyperref}}\n\n\\title{{{}}}\n\\author{{{}}}\n\\date{{{}}}\n\n\\begin{{document}}\n\\maketitle\n\n{}\\end{{document}}\n",
        escape(title),
        escape(&author),
        escape(&date),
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

pub(crate) enum PdfSource {
    Latex(String),
    DiagramSvg(String),
}

pub(crate) fn has_svg_converter() -> bool {
    on_path("rsvg-convert")
}

impl PdfSource {
    pub(crate) fn save(&self, path: &Path) -> Result<(), String> {
        match self {
            Self::Latex(source) => pdf(source, path),
            Self::DiagramSvg(svg) => svg_pdf(svg, path).map_err(|e| e.to_string()),
        }
    }
}

// Only pass SVG generated from the canvas primitives. A diagram never needs
// to run imported LaTeX to produce a PDF of what is visible on screen.
fn svg_pdf(svg: &str, path: &Path) -> anyhow::Result<()> {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new("rsvg-convert")
        .arg("--format=pdf")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = child.stdin.take().unwrap();
    let output = std::thread::scope(|scope| -> anyhow::Result<_> {
        let writer = scope.spawn(move || {
            let mut input = input;
            input.write_all(svg.as_bytes())
        });
        let output = child.wait_with_output()?;
        writer
            .join()
            .map_err(|_| anyhow::anyhow!("Could not send the diagram to rsvg-convert"))??;
        Ok(output)
    })?;
    anyhow::ensure!(
        output.status.success() && output.stdout.starts_with(b"%PDF-"),
        "PDF conversion failed. {}",
        String::from_utf8_lossy(&output.stderr)
    );
    flowstate_storage::write_new_file(path, &output.stdout)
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

    #[test]
    fn note_only_syntax_exports_as_plain_latex() {
        let tex = latex(
            "T",
            "---\nauthor: Ada\ncourse: \"[[EE1]]\"\n---\nA ==marked== word.\n\n![[Lab]]\n\n> [!tip]- Short way\n> Body\n\n```question\nHow much is $2+2$?\nanswer: 4\nwhy: secret\n```\n\n```notes\ntable tags\n```\n\n```plot\nx^2 + y^2 <= 4\n3i + 4j\n```\n",
        );
        for wanted in [
            "\\author{Ada}",
            "EE1",
            "\\uline{marked}",
            "See \\emph{Lab}",
            "\\textbf{Short way.}",
            "$2+2$",
            "% notes block omitted",
            "\\fill[blue",
            "\\draw[->, very thick]",
        ] {
            assert!(tex.contains(wanted), "{wanted} missing in {tex}");
        }
        for hidden in ["[!tip]", "secret", "answer", "[["] {
            assert!(!tex.contains(hidden), "{hidden} leaked");
        }
    }
}
