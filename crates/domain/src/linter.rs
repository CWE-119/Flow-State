//! Unified deterministic linter engine covering Markdown, LaTeX, TikZ, CircuiTikZ,
//! Code, References, Knowledge consistency, and Accessibility.
use crate::circuitikz::{CircuitDiagram, ComponentKind, DiagramKind};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Suggestion,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Suggestion => "Suggestion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LinterCategory {
    Markdown,
    LaTeX,
    TikZ,
    CircuitTikZ,
    Code,
    References,
    Knowledge,
    Accessibility,
}

impl LinterCategory {
    pub const ALL: &'static [Self] = &[
        Self::Markdown,
        Self::LaTeX,
        Self::TikZ,
        Self::CircuitTikZ,
        Self::Code,
        Self::References,
        Self::Knowledge,
        Self::Accessibility,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::LaTeX => "LaTeX",
            Self::TikZ => "TikZ",
            Self::CircuitTikZ => "CircuiTikZ",
            Self::Code => "Code",
            Self::References => "References",
            Self::Knowledge => "Knowledge",
            Self::Accessibility => "Accessibility",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub note_id: i64,
    pub note_title: String,
    /// 1-indexed line number in the note.
    pub line: usize,
    /// 1-indexed character column on `line`.
    pub column: usize,
    pub severity: Severity,
    pub category: LinterCategory,
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
}

pub type SourceValidator<'a> = &'a dyn Fn(&str) -> Result<(), String>;

/// Optional deterministic parser hooks supplied by the host crate (e.g. RaTeX, DBML, Mermaid).
#[derive(Default)]
pub struct ExternalValidators<'a> {
    pub math: Option<SourceValidator<'a>>,
    pub dbml: Option<SourceValidator<'a>>,
    pub mermaid: Option<SourceValidator<'a>>,
}

pub struct LintContext<'a> {
    pub note_id: i64,
    pub note_title: &'a str,
    pub note_stage: crate::KnowledgeStage,
    pub content: &'a str,
    /// Known lowercase note titles and `folder/title` paths for wikilink validation.
    pub known_notes: &'a HashSet<String>,
    /// Known lowercase folder paths for wikilink validation.
    pub known_folders: &'a HashSet<String>,
    /// Known lowercase BibTeX/RIS citation keys from workspace readings.
    pub known_citations: &'a HashSet<String>,
    /// Lowercase glossary term -> canonical spelling.
    pub glossary_terms: &'a HashMap<String, String>,
    pub validators: ExternalValidators<'a>,
}

impl<'a> LintContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn emit(
        &self,
        out: &mut Vec<Diagnostic>,
        line: usize,
        column: usize,
        severity: Severity,
        category: LinterCategory,
        code: impl Into<String>,
        message: impl Into<String>,
        hint: Option<String>,
    ) {
        out.push(Diagnostic {
            note_id: self.note_id,
            note_title: self.note_title.to_owned(),
            line: line.max(1),
            column: column.max(1),
            severity,
            category,
            code: code.into(),
            message: message.into(),
            hint,
        });
    }
}

/// Extensible linter rule interface. Custom rules can be registered on `LintEngine`.
pub trait LintRule: Send + Sync {
    fn category(&self) -> LinterCategory;
    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>);
}

#[derive(Debug, Clone)]
pub struct FencedBlock<'a> {
    pub language: &'a str,
    pub fence_char: char,
    pub fence_len: usize,
    /// 1-indexed opening fence line number.
    pub start_line: usize,
    /// 1-indexed first body line number.
    pub body_start_line: usize,
    pub closed: bool,
    pub body: String,
    /// Parsed once for `circuitikz` / `tikz` fences so both TikZ & CircuiTikZ rules share it.
    pub circuit: Option<CircuitDiagram>,
}

#[derive(Debug, Clone)]
pub struct MathSpan {
    pub line: usize,
    pub column: usize,
    pub display: bool,
    pub source: String,
}

/// Shared structural scan computed once per note and passed to all registered rules.
pub struct ParsedNote<'a> {
    pub lines: Vec<&'a str>,
    /// Lines with inline `` `...` `` spans masked once (`Cow::Borrowed` when no backtick exists).
    pub masked_lines: Vec<Cow<'a, str>>,
    /// True when the corresponding 0-indexed line is inside a fenced code block (including fence lines).
    pub in_code_fence: Vec<bool>,
    pub fences: Vec<FencedBlock<'a>>,
    pub math_spans: Vec<MathSpan>,
    pub unclosed_display_math_line: Option<usize>,
    /// 1-indexed headings: `(line, level, raw_title, normalized_anchor)`.
    pub headings: Vec<(usize, usize, String, String)>,
}

impl<'a> ParsedNote<'a> {
    pub fn scan(content: &'a str) -> Self {
        let lines: Vec<&'a str> = content.lines().collect();
        let mut in_code_fence = vec![false; lines.len()];
        let mut fences = Vec::new();
        let mut headings = Vec::new();

        // Pass 1: fenced code blocks and ATX headings outside fences.
        let mut open_fence: Option<(char, usize, &'a str, usize, Vec<&'a str>)> = None;
        for (idx, &raw_line) in lines.iter().enumerate() {
            let line_no = idx + 1;
            let trimmed_start = raw_line.trim_start();
            if let Some((fchar, flen, lang, start_line, mut body_lines)) = open_fence.take() {
                in_code_fence[idx] = true;
                let trimmed = trimmed_start.trim_end();
                let is_close = trimmed.len() >= flen && trimmed.chars().all(|c| c == fchar);
                if is_close {
                    let body = body_lines.join("\n");
                    let circuit = DiagramKind::from_fence(lang)
                        .filter(|_| !body.trim().is_empty())
                        .map(|kind| CircuitDiagram::parse(kind, &body));
                    fences.push(FencedBlock {
                        language: lang,
                        fence_char: fchar,
                        fence_len: flen,
                        start_line,
                        body_start_line: start_line + 1,
                        closed: true,
                        body,
                        circuit,
                    });
                } else {
                    body_lines.push(raw_line);
                    open_fence = Some((fchar, flen, lang, start_line, body_lines));
                }
                continue;
            }

            if let Some((fchar, flen, info)) = parse_fence_open(trimmed_start) {
                in_code_fence[idx] = true;
                let lang = info.split_whitespace().next().unwrap_or("");
                open_fence = Some((fchar, flen, lang, line_no, Vec::new()));
                continue;
            }

            if let Some((level, title)) = parse_atx_heading(trimmed_start) {
                headings.push((line_no, level, title.to_owned(), heading_anchor(title)));
            }
        }
        if let Some((fchar, flen, lang, start_line, body_lines)) = open_fence {
            let body = body_lines.join("\n");
            let circuit = DiagramKind::from_fence(lang)
                .filter(|_| !body.trim().is_empty())
                .map(|kind| CircuitDiagram::parse(kind, &body));
            fences.push(FencedBlock {
                language: lang,
                fence_char: fchar,
                fence_len: flen,
                start_line,
                body_start_line: start_line + 1,
                closed: false,
                body,
                circuit,
            });
        }

        // Mask inline code once per non-fence line (zero allocation when no backtick is present).
        let masked_lines: Vec<Cow<'a, str>> = lines
            .iter()
            .enumerate()
            .map(|(idx, &line)| {
                if in_code_fence[idx] || !line.contains('`') {
                    Cow::Borrowed(line)
                } else {
                    Cow::Owned(mask_inline_code(line))
                }
            })
            .collect();

        // Pass 2: display `$$...$$` and inline `$...$` math spans outside code fences & inline code.
        let (math_spans, unclosed_display_math_line) =
            scan_math_spans(&masked_lines, &in_code_fence);

        Self {
            lines,
            masked_lines,
            in_code_fence,
            fences,
            math_spans,
            unclosed_display_math_line,
            headings,
        }
    }
}

pub struct LintEngine {
    rules: Vec<Box<dyn LintRule>>,
    pub disabled: HashSet<LinterCategory>,
}

impl Default for LintEngine {
    fn default() -> Self {
        Self::with_builtin_rules()
    }
}

impl LintEngine {
    pub fn with_builtin_rules() -> Self {
        let mut engine = Self {
            rules: Vec::new(),
            disabled: HashSet::new(),
        };
        engine.register(MarkdownRule);
        engine.register(LaTeXRule);
        engine.register(TikZRule);
        engine.register(CircuitTikZRule);
        engine.register(CodeRule);
        engine.register(ReferencesRule);
        engine.register(KnowledgeRule);
        engine.register(AccessibilityRule);
        engine
    }

    pub fn register(&mut self, rule: impl LintRule + 'static) {
        self.rules.push(Box::new(rule));
    }

    pub fn lint(&self, ctx: &LintContext<'_>) -> Vec<Diagnostic> {
        // Properties aren't prose; blank lines keep every position the same.
        let content = crate::note_query::blank_front_matter(ctx.content);
        let parsed = ParsedNote::scan(&content);
        let mut diagnostics = Vec::new();
        for rule in &self.rules {
            if !self.disabled.contains(&rule.category()) {
                rule.check(ctx, &parsed, &mut diagnostics);
            }
        }
        diagnostics.sort_by(|a, b| {
            a.severity
                .cmp(&b.severity)
                .then(a.line.cmp(&b.line))
                .then(a.column.cmp(&b.column))
                .then(a.code.cmp(&b.code))
        });
        diagnostics
    }
}

/// Convert a 1-indexed `(line, column)` back into a 0-indexed character offset in `text`.
pub fn line_col_to_char_offset(text: &str, line: usize, column: usize) -> usize {
    let target_line = line.max(1);
    let target_col = column.max(1);
    let mut cur_line = 1usize;
    let mut cur_col = 1usize;
    for (char_idx, ch) in text.chars().enumerate() {
        if cur_line == target_line && cur_col == target_col {
            return char_idx;
        }
        if ch == '\n' {
            if cur_line == target_line {
                return char_idx;
            }
            cur_line += 1;
            cur_col = 1;
        } else {
            cur_col += 1;
        }
    }
    text.chars().count()
}

// ---------------------------------------------------------------------------
// 1. Markdown Linter
// ---------------------------------------------------------------------------

struct MarkdownRule;

impl LintRule for MarkdownRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::Markdown
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        // MD003: Unclosed fenced code block
        for fence in &doc.fences {
            if !fence.closed {
                let close = fence.fence_char.to_string().repeat(fence.fence_len);
                ctx.emit(
                    out,
                    fence.start_line,
                    1,
                    Severity::Error,
                    LinterCategory::Markdown,
                    "MD003",
                    format!(
                        "Unclosed fenced code block starting at line {}",
                        fence.start_line
                    ),
                    Some(format!("Add a closing `{close}` line.")),
                );
            }
        }

        // MD004: Unclosed display math fence
        if let Some(line) = doc.unclosed_display_math_line {
            ctx.emit(
                out,
                line,
                1,
                Severity::Error,
                LinterCategory::Markdown,
                "MD004",
                "Unclosed display math block `$$`",
                Some("Close the equation block with a matching `$$`.".into()),
            );
        }

        // MD001 (heading hierarchy skip), MD002 (duplicate heading), MD005 (empty heading)
        let mut prev_level: Option<usize> = None;
        let mut seen_headings: HashSet<(usize, String)> = HashSet::new();
        for (line, level, title, anchor) in &doc.headings {
            if title.trim().is_empty() {
                ctx.emit(
                    out,
                    *line,
                    1,
                    Severity::Warning,
                    LinterCategory::Markdown,
                    "MD005",
                    "Empty heading has no title text",
                    Some("Add a descriptive heading title or remove the stray `#` line.".into()),
                );
                continue;
            }
            if let Some(prev) = prev_level
                && *level > prev + 1
            {
                ctx.emit(
                    out,
                    *line,
                    1,
                    Severity::Warning,
                    LinterCategory::Markdown,
                    "MD001",
                    format!("Heading level skipped from H{prev} to H{level}"),
                    Some(format!(
                        "Use {} instead of {}.",
                        "#".repeat(prev + 1),
                        "#".repeat(*level)
                    )),
                );
            }
            prev_level = Some(*level);
            if !anchor.is_empty() && !seen_headings.insert((*level, anchor.clone())) {
                ctx.emit(
                    out,
                    *line,
                    1,
                    Severity::Warning,
                    LinterCategory::Markdown,
                    "MD002",
                    format!("Duplicate H{level} heading \"{title}\""),
                    Some("Duplicate headings make `#anchor` section links ambiguous.".into()),
                );
            }
        }

        // MD006: Markdown table column count consistency
        let mut expected_cols: Option<usize> = None;
        for (idx, &raw_line) in doc.lines.iter().enumerate() {
            if doc.in_code_fence[idx] {
                expected_cols = None;
                continue;
            }
            let trimmed = raw_line.trim();
            if is_table_row(trimmed) {
                let cols = table_cell_count(trimmed);
                if let Some(expected) = expected_cols {
                    if cols != expected && !is_table_separator(trimmed) {
                        ctx.emit(
                            out,
                            idx + 1,
                            1,
                            Severity::Suggestion,
                            LinterCategory::Markdown,
                            "MD006",
                            format!("Table row has {cols} columns, expected {expected}"),
                            Some("Align `|` separators with the table header.".into()),
                        );
                    }
                } else if idx + 1 < doc.lines.len()
                    && !doc.in_code_fence[idx + 1]
                    && is_table_separator(doc.lines[idx + 1].trim())
                {
                    expected_cols = Some(cols);
                }
            } else {
                expected_cols = None;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2. LaTeX Linter
// ---------------------------------------------------------------------------

struct LaTeXRule;

impl LintRule for LaTeXRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::LaTeX
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        for span in &doc.math_spans {
            if span.source.trim().is_empty() {
                ctx.emit(
                    out,
                    span.line,
                    span.column,
                    Severity::Warning,
                    LinterCategory::LaTeX,
                    "TEX005",
                    if span.display {
                        "Empty display math block `$$ $$`"
                    } else {
                        "Empty inline math expression"
                    },
                    Some("Add an expression or remove the empty math delimiters.".into()),
                );
                continue;
            }

            let mut had_structural_error = false;
            if let Some(msg) = check_latex_braces(&span.source) {
                had_structural_error = true;
                ctx.emit(
                    out,
                    span.line,
                    span.column,
                    Severity::Error,
                    LinterCategory::LaTeX,
                    "TEX001",
                    msg,
                    Some("Ensure every `{` has a matching `}`.".into()),
                );
            }
            if let Some(msg) = check_latex_environments(&span.source) {
                had_structural_error = true;
                ctx.emit(
                    out,
                    span.line,
                    span.column,
                    Severity::Error,
                    LinterCategory::LaTeX,
                    "TEX002",
                    msg,
                    None,
                );
            }
            if let Some(msg) = check_left_right(&span.source) {
                had_structural_error = true;
                ctx.emit(
                    out,
                    span.line,
                    span.column,
                    Severity::Error,
                    LinterCategory::LaTeX,
                    "TEX003",
                    msg,
                    Some("Pair every `\\left` with a matching `\\right` (or `\\right.`).".into()),
                );
            }
            if !had_structural_error
                && let Some(validator) = ctx.validators.math
                && let Err(err) = validator(&span.source)
            {
                ctx.emit(
                    out,
                    span.line,
                    span.column,
                    Severity::Error,
                    LinterCategory::LaTeX,
                    "TEX004",
                    format!("LaTeX math parse error: {err}"),
                    None,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. TikZ Linter
// ---------------------------------------------------------------------------

struct TikZRule;

impl LintRule for TikZRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::TikZ
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        for fence in &doc.fences {
            let Some(kind) = DiagramKind::from_fence(fence.language) else {
                continue;
            };
            if fence.body.trim().is_empty() {
                ctx.emit(
                    out,
                    fence.start_line,
                    1,
                    Severity::Warning,
                    LinterCategory::TikZ,
                    "TIKZ004",
                    format!("Empty `{}` diagram block", fence.language),
                    Some(
                        "Click the diagram block to draw on the inline canvas or add a template."
                            .into(),
                    ),
                );
                continue;
            }

            // TIKZ003: Environment begin/end match
            if let Some(msg) = check_latex_environments(&fence.body) {
                ctx.emit(
                    out,
                    fence.body_start_line,
                    1,
                    Severity::Error,
                    LinterCategory::TikZ,
                    "TIKZ003",
                    msg,
                    Some(format!(
                        "Wrap commands in `\\begin{{{0}}} ... \\end{{{0}}}`.",
                        kind.env_name()
                    )),
                );
            }

            // TIKZ002: Balanced {}, [], () ignoring `%` comments
            if let Some((rel_line, msg)) = check_tikz_delimiters(&fence.body) {
                ctx.emit(
                    out,
                    fence.body_start_line + rel_line,
                    1,
                    Severity::Error,
                    LinterCategory::TikZ,
                    "TIKZ002",
                    msg,
                    None,
                );
            }

            // TIKZ001: Missing `;` terminator on TikZ drawing statements
            for (rel_line, cmd_name) in find_missing_tikz_semicolons(&fence.body) {
                ctx.emit(
                    out,
                    fence.body_start_line + rel_line,
                    1,
                    Severity::Error,
                    LinterCategory::TikZ,
                    "TIKZ001",
                    format!("TikZ statement `{cmd_name}` is missing a terminating `;`"),
                    Some("End every `\\draw`, `\\node`, `\\path`, or `\\coordinate` command with `;`.".into()),
                );
            }

            // TIKZ005: Extreme coordinate warning (reuses pre-parsed CircuitDiagram)
            if let Some(parsed) = &fence.circuit {
                for comp in &parsed.components {
                    for pt in [comp.from, comp.to] {
                        if pt[0].abs() > 50.0 || pt[1].abs() > 50.0 {
                            ctx.emit(
                                out,
                                fence.body_start_line,
                                1,
                                Severity::Suggestion,
                                LinterCategory::TikZ,
                                "TIKZ005",
                                format!("Coordinate ({}, {}) is far from the origin", pt[0], pt[1]),
                                Some(
                                    "Keep TikZ coordinates compact (typically within -20..20 cm)."
                                        .into(),
                                ),
                            );
                            break;
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 4. CircuiTikZ Linter
// ---------------------------------------------------------------------------

struct CircuitTikZRule;

impl LintRule for CircuitTikZRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::CircuitTikZ
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        for fence in &doc.fences {
            if DiagramKind::from_fence(fence.language) != Some(DiagramKind::Circuitikz) {
                continue;
            }
            if fence.body.trim().is_empty() {
                continue;
            }

            // CKZ001: Unknown / invalid component token inside `to[...]`
            for (rel_line, token) in find_invalid_circuitikz_tokens(&fence.body) {
                ctx.emit(
                    out,
                    fence.body_start_line + rel_line,
                    1,
                    Severity::Error,
                    LinterCategory::CircuitTikZ,
                    "CKZ001",
                    format!("Unknown CircuiTikZ component `{token}` in `to[...]`"),
                    Some(
                        "Use a standard token such as `R`, `C`, `L`, `V`, `sV`, `I`, `D`, `leD`, `battery1`, `cspst`, or `short`."
                            .into(),
                    ),
                );
            }

            let Some(diagram) = &fence.circuit else {
                continue;
            };
            if diagram.components.is_empty() && diagram.nodes.is_empty() {
                continue;
            }

            // Build endpoint degree map (quantized to 0.01 units) for connectivity checks.
            let quant = |p: [f32; 2]| -> (i32, i32) {
                ((p[0] * 100.0).round() as i32, (p[1] * 100.0).round() as i32)
            };
            let mut point_degree: HashMap<(i32, i32), usize> = HashMap::new();
            for comp in &diagram.components {
                *point_degree.entry(quant(comp.from)).or_insert(0) += 1;
                *point_degree.entry(quant(comp.to)).or_insert(0) += 1;
            }
            for node in &diagram.nodes {
                for pin in node.pin_points() {
                    *point_degree.entry(quant(pin)).or_insert(0) += 1;
                }
            }

            // CKZ002: Zero-length component & CKZ003: Overlapping duplicate components
            let mut seen_edges: HashSet<((i32, i32), (i32, i32))> = HashSet::new();
            let mut has_source = false;
            let mut has_ground = diagram
                .nodes
                .iter()
                .any(|n| n.kind == crate::circuitikz::NodeKind::Ground);
            let mut unlabeled_count = 0usize;

            for comp in &diagram.components {
                let a = quant(comp.from);
                let b = quant(comp.to);
                if a == b {
                    ctx.emit(
                        out,
                        fence.body_start_line,
                        1,
                        Severity::Error,
                        LinterCategory::CircuitTikZ,
                        "CKZ002",
                        format!(
                            "Zero-length {} at ({}, {})",
                            comp.kind.label(),
                            comp.from[0],
                            comp.from[1]
                        ),
                        Some("Give the component two distinct endpoints.".into()),
                    );
                    continue;
                }
                let canonical_edge = if a <= b { (a, b) } else { (b, a) };
                if !seen_edges.insert(canonical_edge) {
                    ctx.emit(
                        out,
                        fence.body_start_line,
                        1,
                        Severity::Warning,
                        LinterCategory::CircuitTikZ,
                        "CKZ003",
                        format!(
                            "Overlapping {} between ({}, {}) and ({}, {})",
                            comp.kind.label(),
                            comp.from[0],
                            comp.from[1],
                            comp.to[0],
                            comp.to[1]
                        ),
                        Some("Two components occupy the exact same segment; separate or remove the duplicate.".into()),
                    );
                }

                // CKZ004: Completely floating component in a multi-element circuit
                if diagram.components.len() >= 2
                    && point_degree.get(&a).copied().unwrap_or(0) <= 1
                    && point_degree.get(&b).copied().unwrap_or(0) <= 1
                {
                    ctx.emit(
                        out,
                        fence.body_start_line,
                        1,
                        Severity::Warning,
                        LinterCategory::CircuitTikZ,
                        "CKZ004",
                        format!(
                            "Disconnected {}: neither endpoint connects to the rest of the circuit",
                            comp.kind.label()
                        ),
                        Some(
                            "Snap endpoints onto shared grid coordinates to connect nodes.".into(),
                        ),
                    );
                }

                if matches!(
                    comp.kind,
                    ComponentKind::VoltageSource
                        | ComponentKind::SinusoidalSource
                        | ComponentKind::CurrentSource
                        | ComponentKind::Battery
                ) {
                    has_source = true;
                }

                if matches!(
                    comp.kind,
                    ComponentKind::Resistor
                        | ComponentKind::Capacitor
                        | ComponentKind::Inductor
                        | ComponentKind::VoltageSource
                        | ComponentKind::SinusoidalSource
                        | ComponentKind::CurrentSource
                        | ComponentKind::Diode
                ) && comp.label.trim().is_empty()
                {
                    unlabeled_count += 1;
                }
            }

            if diagram.raw_lines.iter().any(|l| l.contains("ground")) {
                has_ground = true;
            }
            if has_source && !has_ground {
                ctx.emit(
                    out,
                    fence.body_start_line,
                    1,
                    Severity::Suggestion,
                    LinterCategory::CircuitTikZ,
                    "CKZ005",
                    "Circuit has a source but no ground reference node",
                    Some("Add a `ground` node on the reference rail (press `G` in the inline canvas).".into()),
                );
            }
            if unlabeled_count > 0 {
                ctx.emit(
                    out,
                    fence.body_start_line,
                    1,
                    Severity::Suggestion,
                    LinterCategory::CircuitTikZ,
                    "CKZ006",
                    format!(
                        "{unlabeled_count} circuit component{} missing a label (`l=...`)",
                        if unlabeled_count == 1 { " is" } else { "s are" }
                    ),
                    Some("Double-click a component in the inline canvas to label its designator or value.".into()),
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Code Linter
// ---------------------------------------------------------------------------

struct CodeRule;

impl LintRule for CodeRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::Code
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        for fence in &doc.fences {
            if DiagramKind::from_fence(fence.language).is_some() {
                continue;
            }
            let lang = fence.language.trim().to_ascii_lowercase();
            if lang.is_empty() {
                ctx.emit(
                    out,
                    fence.start_line,
                    1,
                    Severity::Suggestion,
                    LinterCategory::Code,
                    "CODE001",
                    "Fenced code block has no language identifier",
                    Some("Specify a language after ``` (for example ```rust, ```python, or ```circuitikz).".into()),
                );
                continue;
            }
            if lang == "json" {
                if let Err(err) = serde_json::from_str::<serde_json::Value>(&fence.body) {
                    let rel = err.line().saturating_sub(1);
                    ctx.emit(
                        out,
                        fence.body_start_line + rel,
                        err.column().max(1),
                        Severity::Error,
                        LinterCategory::Code,
                        "CODE002",
                        format!("Invalid JSON: {err}"),
                        None,
                    );
                }
            } else if lang == "dbml" {
                if let Some(validator) = ctx.validators.dbml
                    && let Err(err) = validator(&fence.body)
                {
                    ctx.emit(
                        out,
                        fence.body_start_line,
                        1,
                        Severity::Error,
                        LinterCategory::Code,
                        "CODE004",
                        format!("DBML syntax error: {err}"),
                        None,
                    );
                }
            } else if lang == "mermaid" {
                if let Some(validator) = ctx.validators.mermaid
                    && let Err(err) = validator(&fence.body)
                {
                    ctx.emit(
                        out,
                        fence.body_start_line,
                        1,
                        Severity::Warning,
                        LinterCategory::Code,
                        "CODE004",
                        format!("Mermaid syntax issue: {err}"),
                        None,
                    );
                }
            } else if matches!(
                lang.as_str(),
                "rust"
                    | "rs"
                    | "c"
                    | "cpp"
                    | "c++"
                    | "h"
                    | "hpp"
                    | "java"
                    | "js"
                    | "javascript"
                    | "ts"
                    | "typescript"
                    | "go"
                    | "python"
                    | "py"
            ) {
                let hash_comments = matches!(lang.as_str(), "python" | "py");
                if let Some((rel_line, col, msg)) = check_code_brackets(&fence.body, hash_comments)
                {
                    ctx.emit(
                        out,
                        fence.body_start_line + rel_line,
                        col,
                        Severity::Error,
                        LinterCategory::Code,
                        "CODE003",
                        format!("Unbalanced delimiter in `{}` block: {msg}", fence.language),
                        None,
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 6. References Linter (Wikilinks, Anchors, Citations, Markdown Links)
// ---------------------------------------------------------------------------

struct ReferencesRule;

impl LintRule for ReferencesRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::References
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        let local_anchors: HashSet<&str> =
            doc.headings.iter().map(|(_, _, _, a)| a.as_str()).collect();

        for (idx, masked) in doc.masked_lines.iter().enumerate() {
            if doc.in_code_fence[idx] {
                continue;
            }
            let line_no = idx + 1;
            let stripped = masked.as_ref();

            // REF001 / REF002: Wikilinks `[[Target|Alias]]` and `[[#Anchor]]`
            for (col, raw_target) in find_wikilinks(stripped) {
                let target_no_alias = raw_target.split('|').next().unwrap_or("").trim();
                let (dest, anchor) = target_no_alias
                    .split_once('#')
                    .unwrap_or((target_no_alias, ""));
                let dest = dest.trim();
                let anchor = anchor.trim();
                if dest.is_empty() {
                    if !anchor.is_empty()
                        && !local_anchors.contains(heading_anchor(anchor).as_str())
                    {
                        ctx.emit(
                            out,
                            line_no,
                            col,
                            Severity::Warning,
                            LinterCategory::References,
                            "REF002",
                            format!("Broken section anchor `[[#{anchor}]]`"),
                            Some("No heading in this note matches this anchor.".into()),
                        );
                    }
                    continue;
                }
                let lower = dest.to_ascii_lowercase();
                let exists = ctx.known_notes.contains(&lower)
                    || ctx.known_folders.contains(&lower)
                    || lower == ctx.note_title.trim().to_ascii_lowercase();
                if !exists {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Warning,
                        LinterCategory::References,
                        "REF001",
                        format!("Broken wikilink `[[{dest}]]` — target note or folder not found"),
                        Some("Create the note or fix the wikilink spelling.".into()),
                    );
                } else if lower == ctx.note_title.trim().to_ascii_lowercase()
                    && !anchor.is_empty()
                    && !local_anchors.contains(heading_anchor(anchor).as_str())
                {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Warning,
                        LinterCategory::References,
                        "REF002",
                        format!("Heading `#{anchor}` not found in this note"),
                        None,
                    );
                }
            }

            // REF003: Citations `[@key]` and `\cite{key1, key2}`
            for (col, key) in find_citations(stripped) {
                if !ctx.known_citations.contains(&key.to_ascii_lowercase()) {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Warning,
                        LinterCategory::References,
                        "REF003",
                        format!("Unresolved citation key `{key}`"),
                        Some(
                            "Import the reference in Study → Reading & sources → Bibliography."
                                .into(),
                        ),
                    );
                }
            }

            // REF004: Empty Markdown links `[text]()` or `file://` links
            for (col, is_image, _label, url) in find_markdown_links(stripped) {
                let u = url.trim();
                if u.is_empty() {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Warning,
                        LinterCategory::References,
                        "REF004",
                        if is_image {
                            "Image link has an empty destination URL"
                        } else {
                            "Markdown link has an empty destination URL"
                        },
                        Some("Provide a valid URL or remove the empty link.".into()),
                    );
                } else if u.to_ascii_lowercase().starts_with("file://") {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Warning,
                        LinterCategory::References,
                        "REF004",
                        "Local `file://` link is not portable across devices",
                        Some("Use an embedded image or workspace note link instead.".into()),
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 7. Knowledge Linter (Unresolved markers, undefined acronyms, glossary drift)
// ---------------------------------------------------------------------------

struct KnowledgeRule;

impl LintRule for KnowledgeRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::Knowledge
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        // Track acronyms used repeatedly without definition in note or glossary.
        let mut acronym_counts: HashMap<String, (usize, usize, usize)> = HashMap::new();
        let mut defined_acronyms: HashSet<String> = HashSet::new();
        let mut has_unresolved_marker = false;
        for key in ctx.glossary_terms.keys() {
            defined_acronyms.insert(key.to_ascii_uppercase());
        }

        for (idx, masked_cow) in doc.masked_lines.iter().enumerate() {
            if doc.in_code_fence[idx] {
                continue;
            }
            let line_no = idx + 1;
            let masked = masked_cow.as_ref();

            // KNOW001: Unresolved TODO / FIXME / TBD placeholders
            for marker in ["TODO", "FIXME", "TBD"] {
                if let Some(col) = find_whole_word(masked, marker) {
                    has_unresolved_marker = true;
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Suggestion,
                        LinterCategory::Knowledge,
                        "KNOW001",
                        format!("Unresolved `{marker}` marker in note"),
                        Some("Resolve or move unfinished items to Tasks before publishing knowledge.".into()),
                    );
                }
            }

            // Detect inline acronym definitions like `(MOSFET)` or `MOSFET:` or `MOSFET —`
            for (word, col) in iter_words(masked) {
                if is_acronym(word) {
                    // Check if surrounded by parentheses `(ACR)` or followed by `:` / `=` / `—`
                    let byte_end = col_to_byte(masked, col + word.len() - 1);
                    let byte_start = col_to_byte(masked, col - 1);
                    let before_paren = byte_start > 0 && masked.as_bytes()[byte_start - 1] == b'(';
                    let after_slice = masked.get(byte_end..).unwrap_or("");
                    if (before_paren && after_slice.starts_with(')'))
                        || after_slice.starts_with(':')
                        || after_slice.starts_with(" =")
                        || after_slice.starts_with(" —")
                        || after_slice.starts_with(" - ")
                    {
                        defined_acronyms.insert(word.to_owned());
                    }
                    let entry = acronym_counts
                        .entry(word.to_owned())
                        .or_insert((0, line_no, col));
                    entry.0 += 1;
                }

                // KNOW003: Terminology casing drift vs workspace Glossary
                if word.len() >= 3 {
                    let lower = word.to_ascii_lowercase();
                    if let Some(canonical) = ctx.glossary_terms.get(&lower) {
                        let has_internal_caps =
                            canonical.chars().skip(1).any(|c| c.is_ascii_uppercase());
                        if has_internal_caps && word != canonical {
                            ctx.emit(
                                out,
                                line_no,
                                col,
                                Severity::Suggestion,
                                LinterCategory::Knowledge,
                                "KNOW003",
                                format!(
                                    "Inconsistent terminology `{word}` (glossary defines `{canonical}`)"
                                ),
                                Some(format!("Use `{canonical}` for consistent terminology.")),
                            );
                        }
                    }
                }
            }
        }

        // KNOW002: Repeated undefined acronyms (>= 3 occurrences without definition)
        let common_ignore: HashSet<&str> = [
            "TODO", "FIXME", "TBD", "NOTE", "TIP", "API", "URL", "PDF", "PNG", "SVG", "JPG",
            "JPEG", "HTML", "CSS", "JSON", "SQL", "HTTP", "HTTPS", "DOI", "USB", "CPU", "GPU",
            "RAM", "ROM", "LED", "GND", "VCC", "RMS", "AC", "DC",
        ]
        .into_iter()
        .collect();
        let mut undefined: Vec<_> = acronym_counts
            .into_iter()
            .filter(|(acr, (count, _, _))| {
                *count >= 3
                    && !defined_acronyms.contains(acr)
                    && !common_ignore.contains(acr.as_str())
            })
            .collect();
        undefined.sort_by_key(|(_, (_, line, col))| (*line, *col));
        for (acr, (count, line, col)) in undefined.into_iter().take(6) {
            ctx.emit(
                out,
                line,
                col,
                Severity::Suggestion,
                LinterCategory::Knowledge,
                "KNOW002",
                format!("Acronym `{acr}` is used {count} times without a definition"),
                Some(
                    "Define it on first use (e.g. `Full Name (ACR)`) or add it to the Glossary."
                        .into(),
                ),
            );
        }

        // KNOW004: Lifecycle readiness check for Validated / Mastered notes
        if ctx.note_stage >= crate::KnowledgeStage::Validated {
            if has_unresolved_marker {
                ctx.emit(
                    out,
                    1,
                    1,
                    Severity::Warning,
                    LinterCategory::Knowledge,
                    "KNOW004",
                    format!(
                        "Note is marked {} but still contains unresolved TODO/FIXME/TBD markers",
                        ctx.note_stage.label()
                    ),
                    Some(
                        "Resolve open markers or move the note back to Processing/Structured."
                            .into(),
                    ),
                );
            } else if ctx.content.trim().len() < 40 {
                ctx.emit(
                    out,
                    1,
                    1,
                    Severity::Warning,
                    LinterCategory::Knowledge,
                    "KNOW004",
                    format!(
                        "Note is marked {} with minimal content",
                        ctx.note_stage.label()
                    ),
                    Some(
                        "Expand your reconstruction or move the note to Captured/Processing."
                            .into(),
                    ),
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 8. Accessibility Linter
// ---------------------------------------------------------------------------

struct AccessibilityRule;

impl LintRule for AccessibilityRule {
    fn category(&self) -> LinterCategory {
        LinterCategory::Accessibility
    }

    fn check(&self, ctx: &LintContext<'_>, doc: &ParsedNote<'_>, out: &mut Vec<Diagnostic>) {
        let mut para_start_line: Option<usize> = None;
        let mut para_words = 0usize;

        let flush_para =
            |start: &mut Option<usize>, words: &mut usize, out: &mut Vec<Diagnostic>| {
                if let Some(line) = start.take()
                    && *words > 160
                {
                    ctx.emit(
                    out,
                    line,
                    1,
                    Severity::Suggestion,
                    LinterCategory::Accessibility,
                    "A11Y003",
                    format!("Long paragraph ({words} words) reduces readability"),
                    Some(
                        "Split into shorter paragraphs, bullet points, or a subsection heading."
                            .into(),
                    ),
                );
                }
                *words = 0;
            };

        for (idx, &raw_line) in doc.lines.iter().enumerate() {
            if doc.in_code_fence[idx] {
                flush_para(&mut para_start_line, &mut para_words, out);
                continue;
            }
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with('#')
                || trimmed.starts_with('-')
                || trimmed.starts_with('*')
                || trimmed.starts_with('>')
                || trimmed.starts_with('|')
                || trimmed.starts_with("$$")
            {
                flush_para(&mut para_start_line, &mut para_words, out);
            } else {
                para_start_line.get_or_insert(line_no);
                para_words += trimmed.split_whitespace().count();
            }

            let masked = doc.masked_lines[idx].as_ref();
            for (col, is_image, label, _url) in find_markdown_links(masked) {
                let clean = label.trim();
                if is_image {
                    if clean.is_empty() {
                        ctx.emit(
                            out,
                            line_no,
                            col,
                            Severity::Warning,
                            LinterCategory::Accessibility,
                            "A11Y001",
                            "Image is missing alternative text",
                            Some("Describe the image inside `![description](url)` for accessibility and search.".into()),
                        );
                    }
                } else if matches!(
                    clean.to_ascii_lowercase().as_str(),
                    "click here" | "here" | "link" | "this link" | "read more" | "more"
                ) {
                    ctx.emit(
                        out,
                        line_no,
                        col,
                        Severity::Suggestion,
                        LinterCategory::Accessibility,
                        "A11Y002",
                        format!("Non-descriptive link label `[{clean}]`"),
                        Some("Use link text that names the destination or resource.".into()),
                    );
                }
            }
        }
        flush_para(&mut para_start_line, &mut para_words, out);
    }
}

// ---------------------------------------------------------------------------
// Deterministic Scanning Helpers
// ---------------------------------------------------------------------------

fn parse_fence_open(trimmed_start: &str) -> Option<(char, usize, &str)> {
    let first = trimmed_start.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed_start.chars().take_while(|&c| c == first).count();
    if count < 3 {
        return None;
    }
    let info = trimmed_start[count..].trim();
    // CommonMark: backtick fence info string cannot contain backticks.
    if first == '`' && info.contains('`') {
        return None;
    }
    Some((first, count, info))
}

fn parse_atx_heading(trimmed_start: &str) -> Option<(usize, &str)> {
    let level = trimmed_start.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &trimmed_start[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim();
    Some((level, title))
}

fn heading_anchor(value: &str) -> String {
    value
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

fn is_table_row(trimmed: &str) -> bool {
    trimmed.contains('|') && (trimmed.starts_with('|') || trimmed.ends_with('|'))
}

fn is_table_separator(trimmed: &str) -> bool {
    is_table_row(trimmed)
        && trimmed
            .chars()
            .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
        && trimmed.contains('-')
}

fn table_cell_count(trimmed: &str) -> usize {
    let inner = trimmed
        .strip_prefix('|')
        .unwrap_or(trimmed)
        .strip_suffix('|')
        .unwrap_or(trimmed);
    inner.split('|').count()
}

fn mask_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            let mut ticks = 0;
            while i + ticks < chars.len() && chars[i + ticks] == '`' {
                ticks += 1;
            }
            // Find matching closing ticks
            let mut j = i + ticks;
            let mut found = None;
            while j < chars.len() {
                if chars[j] == '`' {
                    let mut close = 0;
                    while j + close < chars.len() && chars[j + close] == '`' {
                        close += 1;
                    }
                    if close == ticks {
                        found = Some(j + close);
                        break;
                    }
                    j += close;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = found {
                for _ in i..end {
                    out.push(' ');
                }
                i = end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn scan_math_spans(
    lines: &[Cow<'_, str>],
    in_code_fence: &[bool],
) -> (Vec<MathSpan>, Option<usize>) {
    let mut spans = Vec::new();
    let mut display_open: Option<(usize, usize, String)> = None;

    for (idx, masked) in lines.iter().enumerate() {
        if in_code_fence[idx] {
            continue;
        }
        let line_no = idx + 1;
        let chars: Vec<char> = masked.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '$' {
                if let Some((_, _, buf)) = &mut display_open {
                    buf.push_str("\\$");
                }
                i += 2;
                continue;
            }
            if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '$' {
                if let Some((start_line, start_col, buf)) = display_open.take() {
                    spans.push(MathSpan {
                        line: start_line,
                        column: start_col,
                        display: true,
                        source: buf,
                    });
                } else {
                    display_open = Some((line_no, i + 1, String::new()));
                }
                i += 2;
                continue;
            }
            if let Some((_, _, buf)) = &mut display_open {
                buf.push(chars[i]);
                i += 1;
                continue;
            }
            if chars[i] == '$' {
                // Inline math `$...$` on same line (not currency like `$5` followed by space).
                let start_col = i + 1;
                let mut j = i + 1;
                let mut content = String::new();
                let mut closed = false;
                while j < chars.len() {
                    if chars[j] == '\\' && j + 1 < chars.len() && chars[j + 1] == '$' {
                        content.push_str("\\$");
                        j += 2;
                        continue;
                    }
                    if chars[j] == '$' {
                        closed = true;
                        break;
                    }
                    content.push(chars[j]);
                    j += 1;
                }
                if closed {
                    let starts_space = content.starts_with(' ');
                    let ends_space = content.ends_with(' ');
                    // Avoid false positives on two currency amounts in one line (`$5 and $10`).
                    let looks_like_currency = starts_space
                        || ends_space
                        || (content.chars().next().is_some_and(|c| c.is_ascii_digit())
                            && content.contains(" and "));
                    if !looks_like_currency {
                        spans.push(MathSpan {
                            line: line_no,
                            column: start_col,
                            display: false,
                            source: content,
                        });
                    }
                    i = j + 1;
                    continue;
                }
            }
            i += 1;
        }
        if let Some((_, _, buf)) = &mut display_open {
            buf.push('\n');
        }
    }

    let unclosed = display_open.map(|(line, _, _)| line);
    (spans, unclosed)
}

fn check_latex_braces(src: &str) -> Option<String> {
    let mut depth = 0i32;
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            i += 2;
            continue;
        }
        match chars[i] {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Some("Unexpected closing `}` with no matching `{`".into());
                }
            }
            _ => {}
        }
        i += 1;
    }
    if depth > 0 {
        Some(format!(
            "Missing {depth} closing `}}` brace{}",
            if depth == 1 { "" } else { "s" }
        ))
    } else {
        None
    }
}

fn check_latex_environments(src: &str) -> Option<String> {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = src;
    while let Some(pos) = rest.find('\\') {
        rest = &rest[pos + 1..];
        if let Some(after) = rest.strip_prefix("begin{")
            && let Some(end) = after.find('}')
        {
            stack.push(after[..end].trim().to_owned());
            rest = &after[end + 1..];
        } else if let Some(after) = rest.strip_prefix("end{")
            && let Some(end) = after.find('}')
        {
            let name = after[..end].trim();
            match stack.pop() {
                Some(open) if open == name => {}
                Some(open) => {
                    return Some(format!(
                        "Mismatched environment: `\\begin{{{open}}}` closed by `\\end{{{name}}}`"
                    ));
                }
                None => {
                    return Some(format!(
                        "Unexpected `\\end{{{name}}}` without matching `\\begin{{{name}}}`"
                    ));
                }
            }
            rest = &after[end + 1..];
        }
    }
    stack
        .pop()
        .map(|open| format!("Unclosed LaTeX environment `\\begin{{{open}}}`"))
}

fn check_left_right(src: &str) -> Option<String> {
    let mut balance = 0i32;
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let tail = &src[i + 1..];
            let cmd_len = tail.bytes().take_while(|b| b.is_ascii_alphabetic()).count();
            let cmd = &tail[..cmd_len];
            if cmd == "left" {
                balance += 1;
            } else if cmd == "right" {
                balance -= 1;
                if balance < 0 {
                    return Some("`\\right` has no matching `\\left`".into());
                }
            }
            i += 1 + cmd_len.max(1);
        } else {
            i += 1;
        }
    }
    if balance > 0 {
        Some("Missing `\\right` delimiter for `\\left`".into())
    } else {
        None
    }
}

fn check_tikz_delimiters(body: &str) -> Option<(usize, String)> {
    let mut stack: Vec<(char, usize)> = Vec::new();
    for (rel_line, raw_line) in body.lines().enumerate() {
        let chars: Vec<char> = raw_line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '%' {
                break;
            }
            if chars[i] == '\\' && i + 1 < chars.len() {
                i += 2;
                continue;
            }
            match chars[i] {
                '{' | '[' | '(' => stack.push((chars[i], rel_line)),
                '}' | ']' | ')' => {
                    let expected = match chars[i] {
                        '}' => '{',
                        ']' => '[',
                        _ => '(',
                    };
                    match stack.pop() {
                        Some((open, _)) if open == expected => {}
                        Some((open, open_line)) => {
                            return Some((
                                rel_line,
                                format!(
                                    "Mismatched `{}` (expected closing delimiter for `{open}` opened on line +{})",
                                    chars[i],
                                    open_line + 1
                                ),
                            ));
                        }
                        None => {
                            return Some((
                                rel_line,
                                format!(
                                    "Unexpected closing `{}` with no matching opening delimiter",
                                    chars[i]
                                ),
                            ));
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    stack.pop().map(|(open, rel_line)| {
        (
            rel_line,
            format!("Unclosed `{open}` delimiter inside TikZ/CircuiTikZ block"),
        )
    })
}

fn find_missing_tikz_semicolons(body: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut pending: Option<(usize, &'static str)> = None;
    let commands = [
        "\\draw",
        "\\node",
        "\\path",
        "\\coordinate",
        "\\fill",
        "\\filldraw",
    ];

    for (rel_line, raw_line) in body.lines().enumerate() {
        let line = raw_line.split('%').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("\\end{") {
            if let Some(item) = pending.take() {
                out.push(item);
            }
            continue;
        }
        let started_cmd = commands.iter().copied().find(|&cmd| {
            line.strip_prefix(cmd).is_some_and(|after| {
                after
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_alphabetic())
            })
        });
        if let Some(cmd) = started_cmd {
            if let Some(prev) = pending.take() {
                out.push(prev);
            }
            if !line.ends_with(';') {
                pending = Some((rel_line, cmd));
            }
        } else if line.contains(';') {
            pending = None;
        }
    }
    if let Some(item) = pending {
        out.push(item);
    }
    out
}

fn find_invalid_circuitikz_tokens(body: &str) -> Vec<(usize, String)> {
    let mut invalid = Vec::new();
    let known_style_flags: HashSet<&str> = [
        "invert",
        "mirror",
        "cute",
        "american",
        "european",
        "straight",
        "bipole",
        "dashed",
        "dotted",
        "thick",
        "thin",
        "semithick",
        "very thick",
        "->",
        "<-",
        "<->",
        "-",
        "*-*",
        "*-",
        "-*",
        "o-o",
        "o-",
        "-o",
        "*-o",
        "o-*",
        "d-d",
        "d-",
        "-d",
    ]
    .into_iter()
    .collect();

    for (rel_line, raw_line) in body.lines().enumerate() {
        let line = raw_line.split('%').next().unwrap_or("");
        let mut rest = line;
        while let Some(pos) = rest.find("to[") {
            // Ensure word boundary before `to[` (not `auto[` or `into[`).
            let boundary = pos == 0
                || !rest[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            let after = &rest[pos + 3..];
            if !boundary {
                rest = after;
                continue;
            }
            let Some(close) = find_bracket_close(after) else {
                break;
            };
            let spec = &after[..close];
            let mut found_valid_kind = false;
            for part in split_top_commas(spec) {
                let p = part.trim();
                if p.is_empty() || p.contains('=') || known_style_flags.contains(p) {
                    continue;
                }
                if ComponentKind::from_token(p).is_some() {
                    found_valid_kind = true;
                } else if !found_valid_kind {
                    invalid.push((rel_line, p.to_owned()));
                    break;
                }
            }
            rest = &after[close + 1..];
        }
    }
    invalid
}

fn find_bracket_close(s: &str) -> Option<usize> {
    let mut b_depth = 1usize;
    let mut brace_depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '[' if brace_depth == 0 => b_depth += 1,
            ']' if brace_depth == 0 => {
                b_depth -= 1;
                if b_depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut brace = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => brace += 1,
            '}' => brace = brace.saturating_sub(1),
            ',' if brace == 0 => {
                out.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn check_code_brackets(body: &str, hash_comments: bool) -> Option<(usize, usize, String)> {
    let mut stack: Vec<(char, usize, usize)> = Vec::new();
    for (rel_line, line) in body.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut in_str: Option<char> = None;
        while i < chars.len() {
            let ch = chars[i];
            if let Some(quote) = in_str {
                if ch == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if ch == quote {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if !hash_comments && ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                break;
            }
            if hash_comments && ch == '#' {
                break;
            }
            if ch == '"' || (hash_comments && ch == '\'') {
                in_str = Some(ch);
                i += 1;
                continue;
            }
            match ch {
                '(' | '[' | '{' => stack.push((ch, rel_line, i + 1)),
                ')' | ']' | '}' => {
                    let expected = match ch {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    match stack.pop() {
                        Some((open, _, _)) if open == expected => {}
                        Some((open, _, _)) => {
                            return Some((
                                rel_line,
                                i + 1,
                                format!("found `{ch}` while `{open}` is still open"),
                            ));
                        }
                        None => {
                            return Some((rel_line, i + 1, format!("unexpected closing `{ch}`")));
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    stack
        .pop()
        .map(|(open, rel_line, col)| (rel_line, col, format!("unclosed `{open}`")))
}

fn find_wikilinks(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = line[search_from..].find("[[") {
        let start = search_from + rel;
        let after = start + 2;
        if let Some(end_rel) = line[after..].find("]]") {
            let col = line[..start].chars().count() + 1;
            out.push((col, &line[after..after + end_rel]));
            search_from = after + end_rel + 2;
        } else {
            break;
        }
    }
    out
}

fn find_citations(line: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    // Pandoc style `[@key]` or `[@key1; @key2]`
    let mut pos = 0usize;
    while let Some(rel) = line[pos..].find("[@") {
        let start = pos + rel;
        if let Some(end_rel) = line[start + 1..].find(']') {
            let inner = &line[start + 1..start + 1 + end_rel];
            let col = line[..start].chars().count() + 1;
            for piece in inner.split(';') {
                let piece = piece.trim();
                if let Some(rest) = piece.strip_prefix('@') {
                    let key: String = rest
                        .chars()
                        .take_while(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')
                        })
                        .collect();
                    if !key.is_empty() {
                        out.push((col, key));
                    }
                }
            }
            pos = start + 1 + end_rel + 1;
        } else {
            break;
        }
    }
    // LaTeX style `\cite{key1, key2}`
    let mut cpos = 0usize;
    while let Some(rel) = line[cpos..].find("\\cite{") {
        let start = cpos + rel;
        let after = start + 6;
        if let Some(end_rel) = line[after..].find('}') {
            let col = line[..start].chars().count() + 1;
            for key in line[after..after + end_rel].split(',') {
                let key = key.trim();
                if !key.is_empty() {
                    out.push((col, key.to_owned()));
                }
            }
            cpos = after + end_rel + 1;
        } else {
            break;
        }
    }
    out
}

fn find_markdown_links(line: &str) -> Vec<(usize, bool, &str, &str)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let is_image = bytes[i] == b'!' && i + 1 < bytes.len() && bytes[i + 1] == b'[';
        let bracket_start = if is_image {
            i + 1
        } else if bytes[i] == b'[' {
            // Skip wikilinks `[[...]]`
            if i + 1 < bytes.len() && bytes[i + 1] == b'[' {
                i += 2;
                continue;
            }
            i
        } else {
            i += 1;
            continue;
        };
        if let Some(close_rel) = line[bracket_start + 1..].find(']') {
            let close = bracket_start + 1 + close_rel;
            if close + 1 < bytes.len()
                && bytes[close + 1] == b'('
                && let Some(paren_rel) = line[close + 2..].find(')')
            {
                let col = line[..i].chars().count() + 1;
                let label = &line[bracket_start + 1..close];
                let url = &line[close + 2..close + 2 + paren_rel];
                out.push((col, is_image, label, url));
                i = close + 2 + paren_rel + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn find_whole_word(line: &str, needle: &str) -> Option<usize> {
    let mut from = 0usize;
    while let Some(rel) = line[from..].find(needle) {
        let start = from + rel;
        let end = start + needle.len();
        let before_ok = start == 0
            || !line[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let after_ok = end == line.len()
            || !line[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if before_ok && after_ok {
            return Some(line[..start].chars().count() + 1);
        }
        from = end;
    }
    None
}

fn iter_words(line: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut start: Option<(usize, usize)> = None;
    for (char_idx, (byte_idx, ch)) in line.char_indices().enumerate() {
        if ch.is_ascii_alphanumeric() {
            if start.is_none() {
                start = Some((byte_idx, char_idx + 1));
            }
        } else if let Some((sb, col)) = start.take() {
            out.push((&line[sb..byte_idx], col));
        }
    }
    if let Some((sb, col)) = start {
        out.push((&line[sb..], col));
    }
    out
}

fn col_to_byte(s: &str, zero_based_char: usize) -> usize {
    s.char_indices()
        .nth(zero_based_char)
        .map_or(s.len(), |(b, _)| b)
}

fn is_acronym(word: &str) -> bool {
    let len = word.len();
    (3..=6).contains(&len) && word.bytes().all(|b| b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_sets() -> (
        HashSet<String>,
        HashSet<String>,
        HashSet<String>,
        HashMap<String, String>,
    ) {
        (
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashMap::new(),
        )
    }

    #[test]
    fn lints_all_eight_categories_deterministically() {
        let notes: HashSet<String> = ["existing note".into()].into_iter().collect();
        let folders = HashSet::new();
        let citations: HashSet<String> = ["knuth1984".into()].into_iter().collect();
        let glossary: HashMap<String, String> =
            [("sqlite".into(), "SQLite".into())].into_iter().collect();

        let md = r#"# Main Title

### Skipped Level

Here is broken math $x + {1$ and $\left(a + b$.

```circuitikz
\begin{circuitikz}
  \draw (0,0) to[resisstor] (3,0);
  \draw (5,5) to[R] (5,5);
  \draw (0,0) -- (2,0)
\end{circuitikz}
```

```json
{"bad": }
```

See [[Missing Note]], [@unknown2026], ![](https://example.com/fig.png), and [click here](https://example.com).
We use sqlite and TODO check FSRS, FSRS, FSRS soon.
"#;

        let engine = LintEngine::with_builtin_rules();
        let ctx = LintContext {
            note_id: 42,
            note_title: "Main Title",
            note_stage: crate::KnowledgeStage::Captured,
            content: md,
            known_notes: &notes,
            known_folders: &folders,
            known_citations: &citations,
            glossary_terms: &glossary,
            validators: ExternalValidators::default(),
        };
        let diags = engine.lint(&ctx);
        let codes: HashSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();

        assert!(codes.contains("MD001"), "missing MD001 in {codes:?}");
        assert!(codes.contains("TEX001"), "missing TEX001 in {codes:?}");
        assert!(codes.contains("TEX003"), "missing TEX003 in {codes:?}");
        assert!(codes.contains("TIKZ001"), "missing TIKZ001 in {codes:?}");
        assert!(codes.contains("CKZ001"), "missing CKZ001 in {codes:?}");
        assert!(codes.contains("CKZ002"), "missing CKZ002 in {codes:?}");
        assert!(codes.contains("CODE002"), "missing CODE002 in {codes:?}");
        assert!(codes.contains("REF001"), "missing REF001 in {codes:?}");
        assert!(codes.contains("REF003"), "missing REF003 in {codes:?}");
        assert!(codes.contains("KNOW001"), "missing KNOW001 in {codes:?}");
        assert!(codes.contains("KNOW002"), "missing KNOW002 in {codes:?}");
        assert!(codes.contains("KNOW003"), "missing KNOW003 in {codes:?}");
        assert!(codes.contains("A11Y001"), "missing A11Y001 in {codes:?}");
        assert!(codes.contains("A11Y002"), "missing A11Y002 in {codes:?}");
    }

    #[test]
    fn clean_well_formed_note_produces_zero_errors_or_warnings() {
        let notes: HashSet<String> = ["ohm's law".into()].into_iter().collect();
        let folders = HashSet::new();
        let citations: HashSet<String> = ["horowitz2015".into()].into_iter().collect();
        let glossary: HashMap<String, String> =
            [("mosfet".into(), "MOSFET".into())].into_iter().collect();

        let md = r#"# RC Filter Lab

## Theory

The cutoff frequency is $$f_c = \frac{1}{2\pi R C}$$ as noted in [[Ohm's Law]] [@horowitz2015].
The Metal-Oxide-Semiconductor Field-Effect Transistor (MOSFET) buffers the stage.

```circuitikz
\begin{circuitikz}
  \draw (0,0) to[sV, l=$V_{in}$] (0,3);
  \draw (0,3) to[R, l=$R_1$] (4,3);
  \draw (4,3) to[C, l=$C_1$, *-*] (4,0);
  \draw (4,0) -- (0,0);
  \draw (4,0) node[ground] {};
\end{circuitikz}
```

![Measured RC Bode plot](https://example.com/bode.png)
"#;

        let engine = LintEngine::with_builtin_rules();
        let ctx = LintContext {
            note_id: 1,
            note_title: "RC Filter Lab",
            note_stage: crate::KnowledgeStage::Mastered,
            content: md,
            known_notes: &notes,
            known_folders: &folders,
            known_citations: &citations,
            glossary_terms: &glossary,
            validators: ExternalValidators::default(),
        };
        let diags = engine.lint(&ctx);
        assert!(diags.is_empty(), "expected clean note, got: {diags:#?}");
    }

    #[test]
    fn disabled_categories_and_line_col_offset_work_with_unicode() {
        let (n, f, c, g) = empty_sets();
        let mut engine = LintEngine::with_builtin_rules();
        engine.disabled.insert(LinterCategory::Accessibility);
        let ctx = LintContext {
            note_id: 1,
            note_title: "Test",
            note_stage: crate::KnowledgeStage::Captured,
            content: "Line α\n![](https://example.com/a.png)\n",
            known_notes: &n,
            known_folders: &f,
            known_citations: &c,
            glossary_terms: &g,
            validators: ExternalValidators::default(),
        };
        assert!(engine.lint(&ctx).is_empty());
        assert_eq!(line_col_to_char_offset("Line α\nNext", 2, 3), 9);
    }

    #[test]
    fn lifecycle_linter_warns_when_validated_note_has_todos() {
        let (n, f, c, g) = empty_sets();
        let engine = LintEngine::with_builtin_rules();
        let ctx = LintContext {
            note_id: 1,
            note_title: "Eigenvalues",
            note_stage: crate::KnowledgeStage::Validated,
            content: "# Eigenvalues\n\nTODO finish proof.\n",
            known_notes: &n,
            known_folders: &f,
            known_citations: &c,
            glossary_terms: &g,
            validators: ExternalValidators::default(),
        };
        let diags = engine.lint(&ctx);
        assert!(diags.iter().any(|d| d.code == "KNOW004"));
    }
}
