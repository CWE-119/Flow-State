//! Native desktop integration for the unified deterministic linter engine:
//! real RaTeX/DBML/Mermaid parser validation, cached note & workspace linting,
//! interactive Problems panel, and jump-to-line navigation.
use crate::app::{App, Page};
use eframe::egui::{self, Color32, RichText};
use flowstate_application::Command;
use flowstate_domain::{
    Folder, Note, Workspace,
    linter::{
        Diagnostic, ExternalValidators, LintContext, LintEngine, LinterCategory, Severity,
        line_col_to_char_offset,
    },
};
use std::collections::{HashMap, HashSet};

pub struct LinterUi {
    pub open: bool,
    pub workspace_scope: bool,
    pub engine: LintEngine,
    pub filter_category: Option<LinterCategory>,
    pub show_errors: bool,
    pub show_warnings: bool,
    pub show_suggestions: bool,
    rules_rev: u64,
    note_key: (u64, u64, u64),
    /// The note `note_diagnostics` belong to.
    checked_note: i64,
    /// Names a note can refer to, with the workspace revision they were gathered from.
    names: Option<(u64, WorkspaceIndex)>,
    note_diagnostics: Vec<Diagnostic>,
    workspace_key: (u64, u64, u64),
    workspace_diagnostics: Vec<Diagnostic>,
    /// Pending jump target `(note_id, 1-based line, 1-based col)` applied when editor renders.
    pub pending_jump: Option<(i64, usize, usize)>,
}

impl Default for LinterUi {
    fn default() -> Self {
        Self {
            open: false,
            workspace_scope: false,
            engine: LintEngine::with_builtin_rules(),
            filter_category: None,
            show_errors: true,
            show_warnings: true,
            show_suggestions: true,
            rules_rev: 1,
            note_key: (0, 0, 0),
            checked_note: 0,
            names: None,
            note_diagnostics: Vec::new(),
            workspace_key: (0, 0, 0),
            workspace_diagnostics: Vec::new(),
            pending_jump: None,
        }
    }
}

impl LinterUi {
    pub fn invalidate(&mut self) {
        self.rules_rev = self.rules_rev.wrapping_add(1);
        self.note_key = (0, 0, 0);
        self.workspace_key = (0, 0, 0);
    }

    pub fn restore_disabled(&mut self, json: &str) {
        if let Ok(disabled) = serde_json::from_str::<HashSet<LinterCategory>>(json) {
            self.engine.disabled = disabled;
            self.invalidate();
        }
    }

    pub fn serialize_disabled(&self) -> String {
        serde_json::to_string(&self.engine.disabled).unwrap_or_else(|_| "[]".into())
    }

    pub fn current_counts(&self) -> (usize, usize, usize) {
        count_severities(&self.note_diagnostics)
    }

    #[cfg(test)]
    pub fn note_diagnostics(&self) -> &[Diagnostic] {
        &self.note_diagnostics
    }
}

pub fn count_severities(diags: &[Diagnostic]) -> (usize, usize, usize) {
    let (mut e, mut w, mut s) = (0, 0, 0);
    for d in diags {
        match d.severity {
            Severity::Error => e += 1,
            Severity::Warning => w += 1,
            Severity::Suggestion => s += 1,
        }
    }
    (e, w, s)
}

struct WorkspaceIndex {
    known_notes: HashSet<String>,
    known_folders: HashSet<String>,
    known_citations: HashSet<String>,
    glossary_terms: HashMap<String, String>,
}

fn folder_paths(folders: &[Folder]) -> HashMap<i64, String> {
    let by_id: HashMap<i64, &Folder> = folders.iter().map(|f| (f.id, f)).collect();
    let mut out = HashMap::with_capacity(folders.len());
    for folder in folders {
        let mut parts = Vec::new();
        let mut cur = Some(folder.id);
        let mut seen = HashSet::new();
        while let Some(id) = cur {
            if !seen.insert(id) {
                break;
            }
            if let Some(f) = by_id.get(&id) {
                parts.push(f.name.as_str());
                cur = f.parent_id;
            } else {
                break;
            }
        }
        parts.reverse();
        out.insert(folder.id, parts.join("/"));
    }
    out
}

fn build_workspace_index(workspace: &Workspace, active: Option<&Note>) -> WorkspaceIndex {
    let paths = folder_paths(&workspace.folders);
    let mut known_folders = HashSet::new();
    for path in paths.values() {
        known_folders.insert(path.to_ascii_lowercase());
        if let Some(leaf) = path.rsplit('/').next() {
            known_folders.insert(leaf.to_ascii_lowercase());
        }
    }

    let mut known_notes = HashSet::new();
    let mut register_note = |note: &Note| {
        let title = note.title.trim();
        if !title.is_empty() {
            known_notes.insert(title.to_ascii_lowercase());
            if let Some(folder_id) = note.folder_id
                && let Some(path) = paths.get(&folder_id)
                && !path.is_empty()
            {
                known_notes.insert(format!("{path}/{title}").to_ascii_lowercase());
            }
        }
    };
    for note in &workspace.notes {
        register_note(note);
    }
    if let Some(note) = active {
        register_note(note);
    }

    let mut known_citations = HashSet::new();
    for reading in &workspace.readings {
        if let Some(cit) = &reading.citation
            && !cit.key.trim().is_empty()
        {
            known_citations.insert(cit.key.trim().to_ascii_lowercase());
        }
    }

    let mut glossary_terms = HashMap::new();
    for term in &workspace.glossary {
        let clean = term.term.trim();
        if !clean.is_empty() {
            glossary_terms.insert(clean.to_ascii_lowercase(), clean.to_owned());
        }
    }

    WorkspaceIndex {
        known_notes,
        known_folders,
        known_citations,
        glossary_terms,
    }
}

fn validate_math(source: &str) -> Result<(), String> {
    if source.len() > 2048 {
        return Err("Equation exceeds 2 KiB render limit".into());
    }
    ratex_parser::parse(source)
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn validate_dbml(source: &str) -> Result<(), String> {
    if source.len() > 32 * 1024 {
        return Err("DBML diagram exceeds 32 KiB limit".into());
    }
    dbml_rs::parse_dbml(source)
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn validate_mermaid(source: &str) -> Result<(), String> {
    if source.len() > 16 * 1024 {
        return Err("Mermaid diagram exceeds 16 KiB limit".into());
    }
    std::panic::catch_unwind(|| mermaid_rs_renderer::render(source))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("Mermaid parser rejected input")))
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn host_validators() -> ExternalValidators<'static> {
    ExternalValidators {
        math: Some(&validate_math),
        dbml: Some(&validate_dbml),
        mermaid: Some(&validate_mermaid),
    }
}

#[cfg(test)]
pub fn lint_note(engine: &LintEngine, workspace: &Workspace, note: &Note) -> Vec<Diagnostic> {
    lint_with(engine, &build_workspace_index(workspace, Some(note)), note)
}

fn lint_with(engine: &LintEngine, index: &WorkspaceIndex, note: &Note) -> Vec<Diagnostic> {
    let ctx = LintContext {
        note_id: note.id,
        note_title: &note.title,
        note_stage: note.stage,
        content: &note.content,
        known_notes: &index.known_notes,
        known_folders: &index.known_folders,
        known_citations: &index.known_citations,
        glossary_terms: &index.glossary_terms,
        validators: host_validators(),
    };
    engine.lint(&ctx)
}

pub fn lint_workspace(
    engine: &LintEngine,
    workspace: &Workspace,
    active_editor: Option<&Note>,
) -> Vec<Diagnostic> {
    let index = build_workspace_index(workspace, active_editor);
    let validators = host_validators();
    let mut all = Vec::new();
    let active_id = active_editor.map(|n| n.id);

    for note in &workspace.notes {
        let target = if active_id == Some(note.id) && note.id != 0 {
            active_editor.unwrap_or(note)
        } else {
            note
        };
        let ctx = LintContext {
            note_id: target.id,
            note_title: &target.title,
            note_stage: target.stage,
            content: &target.content,
            known_notes: &index.known_notes,
            known_folders: &index.known_folders,
            known_citations: &index.known_citations,
            glossary_terms: &index.glossary_terms,
            validators: ExternalValidators {
                math: validators.math,
                dbml: validators.dbml,
                mermaid: validators.mermaid,
            },
        };
        all.extend(engine.lint(&ctx));
    }
    if let Some(unsaved) = active_editor
        && unsaved.id == 0
    {
        let ctx = LintContext {
            note_id: 0,
            note_title: &unsaved.title,
            note_stage: unsaved.stage,
            content: &unsaved.content,
            known_notes: &index.known_notes,
            known_folders: &index.known_folders,
            known_citations: &index.known_citations,
            glossary_terms: &index.glossary_terms,
            validators,
        };
        all.extend(engine.lint(&ctx));
    }
    all.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then(a.note_title.cmp(&b.note_title))
            .then(a.line.cmp(&b.line))
            .then(a.column.cmp(&b.column))
    });
    all
}

impl App {
    /// O(1) cache freshness check using revision counters — zero per-frame hashing.
    pub fn refresh_current_note_lint(&mut self) {
        if !self.has_editor {
            self.linter.note_diagnostics.clear();
            self.linter.note_key = (0, 0, 0);
            return;
        }
        let key = (self.workspace_rev, self.editor_rev, self.linter.rules_rev);
        if self.linter.note_key == key {
            return;
        }
        // Checking a long note takes longer than a keystroke may, so it waits for a pause.
        if self.linter.checked_note == self.editor.id
            && self.linter.note_key != (0, 0, 0)
            && self.editor.content.len() > crate::reader::LONG_NOTE
            && self.last_edit.elapsed() < 2 * crate::reader::PAUSE
        {
            return;
        }
        if self
            .linter
            .names
            .as_ref()
            .is_none_or(|(rev, _)| *rev != self.workspace_rev)
        {
            let index = build_workspace_index(&self.workspace, None);
            self.linter.names = Some((self.workspace_rev, index));
        }
        if let Some((_, index)) = &mut self.linter.names {
            // The open note may have a title that isn't saved yet.
            let title = self.editor.title.trim();
            if !title.is_empty() {
                index.known_notes.insert(title.to_ascii_lowercase());
            }
            self.linter.note_diagnostics = lint_with(&self.linter.engine, index, &self.editor);
        }
        self.linter.checked_note = self.editor.id;
        self.linter.note_key = key;
    }

    fn refresh_workspace_lint(&mut self) {
        let key = (
            self.workspace_rev,
            if self.has_editor { self.editor_rev } else { 0 },
            self.linter.rules_rev,
        );
        if self.linter.workspace_key != key {
            self.linter.workspace_diagnostics = lint_workspace(
                &self.linter.engine,
                &self.workspace,
                self.has_editor.then_some(&self.editor),
            );
            self.linter.workspace_key = key;
        }
    }

    pub fn toggle_problems_panel(&mut self) {
        self.linter.open = !self.linter.open;
        if self.linter.open && !self.has_editor {
            self.linter.workspace_scope = true;
        }
    }

    pub fn problems_badge(&mut self, ui: &mut egui::Ui) {
        self.refresh_current_note_lint();
        let (errors, warnings, suggestions) = self.linter.current_counts();
        let label = if errors > 0 && warnings > 0 {
            format!("{errors} err · {warnings} warn")
        } else if errors > 0 {
            format!("{errors} err")
        } else if warnings > 0 {
            format!("{warnings} warn")
        } else if suggestions > 0 {
            format!("{suggestions} hint")
        } else {
            "Lint ✓".into()
        };
        let color = if errors > 0 {
            Color32::from_rgb(220, 76, 76)
        } else if warnings > 0 {
            Color32::from_rgb(214, 152, 42)
        } else {
            ui.visuals().weak_text_color()
        };
        let button =
            egui::Button::new(RichText::new(label).small().color(color)).selected(self.linter.open);
        if ui
            .add(button)
            .on_hover_text("Problems panel (Ctrl/Cmd+Shift+M)")
            .clicked()
        {
            self.linter.open = !self.linter.open;
            if self.linter.open {
                self.linter.workspace_scope = false;
            }
        }
    }

    pub fn problems_panel(&mut self, ctx: &egui::Context) {
        if !self.linter.open {
            return;
        }
        if self.linter.workspace_scope || !self.has_editor {
            self.refresh_workspace_lint();
        } else {
            self.refresh_current_note_lint();
        }

        let mut jump_to: Option<(i64, usize, usize)> = None;
        let mut open_canvas_at_line: Option<usize> = None;
        let mut rules_changed = false;

        egui::TopBottomPanel::bottom("problems-panel")
            .resizable(true)
            .default_height(210.0)
            .min_height(120.0)
            .max_height(460.0)
            .frame(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .fill(ctx.style().visuals.faint_bg_color)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        ctx.style().visuals.widgets.noninteractive.bg_stroke.color,
                    )),
            )
            .show(ctx, |ui| {
                let source = if self.linter.workspace_scope || !self.has_editor {
                    &self.linter.workspace_diagnostics
                } else {
                    &self.linter.note_diagnostics
                };
                let (errors, warnings, suggestions) = count_severities(source);

                ui.horizontal_wrapped(|ui| {
                    ui.strong("Problems");
                    ui.separator();
                    if self.has_editor {
                        ui.selectable_value(
                            &mut self.linter.workspace_scope,
                            false,
                            RichText::new("Current note").small(),
                        );
                    }
                    ui.selectable_value(
                        &mut self.linter.workspace_scope,
                        true,
                        RichText::new("All notes").small(),
                    );
                    ui.separator();
                    ui.toggle_value(
                        &mut self.linter.show_errors,
                        RichText::new(format!("Errors ({errors})"))
                            .small()
                            .color(if errors > 0 {
                                Color32::from_rgb(220, 76, 76)
                            } else {
                                ui.visuals().weak_text_color()
                            }),
                    );
                    ui.toggle_value(
                        &mut self.linter.show_warnings,
                        RichText::new(format!("Warnings ({warnings})"))
                            .small()
                            .color(if warnings > 0 {
                                Color32::from_rgb(214, 152, 42)
                            } else {
                                ui.visuals().weak_text_color()
                            }),
                    );
                    ui.toggle_value(
                        &mut self.linter.show_suggestions,
                        RichText::new(format!("Suggestions ({suggestions})")).small(),
                    );

                    egui::ComboBox::from_id_salt("problems-category-filter")
                        .width(106.0)
                        .selected_text(
                            self.linter
                                .filter_category
                                .map(LinterCategory::label)
                                .unwrap_or("All linters"),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.linter.filter_category,
                                None,
                                "All linters",
                            );
                            for &cat in LinterCategory::ALL {
                                ui.selectable_value(
                                    &mut self.linter.filter_category,
                                    Some(cat),
                                    cat.label(),
                                );
                            }
                        });

                    ui.menu_button("Linters", |ui| {
                        for &cat in LinterCategory::ALL {
                            let mut enabled = !self.linter.engine.disabled.contains(&cat);
                            if ui.checkbox(&mut enabled, cat.label()).changed() {
                                if enabled {
                                    self.linter.engine.disabled.remove(&cat);
                                } else {
                                    self.linter.engine.disabled.insert(cat);
                                }
                                rules_changed = true;
                            }
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::small_button(ui, "Close").clicked() {
                            self.linter.open = false;
                        }
                    });
                });

                ui.separator();

                let filtered: Vec<Diagnostic> = source
                    .iter()
                    .filter(|d| match d.severity {
                        Severity::Error => self.linter.show_errors,
                        Severity::Warning => self.linter.show_warnings,
                        Severity::Suggestion => self.linter.show_suggestions,
                    })
                    .filter(|d| {
                        self.linter
                            .filter_category
                            .is_none_or(|cat| d.category == cat)
                    })
                    .cloned()
                    .collect();

                if filtered.is_empty() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("No matching problems found.")
                            .color(ui.visuals().weak_text_color()),
                    );
                    return;
                }

                egui::ScrollArea::vertical()
                    .id_salt("problems-list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for diag in &filtered {
                            let (tag, color) = match diag.severity {
                                Severity::Error => ("ERR", Color32::from_rgb(220, 76, 76)),
                                Severity::Warning => ("WARN", Color32::from_rgb(214, 152, 42)),
                                Severity::Suggestion => ("HINT", ui.visuals().hyperlink_color),
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(tag).small().strong().color(color));
                                ui.label(RichText::new(&diag.code).monospace().small().weak());
                                ui.label(RichText::new(diag.category.label()).small().weak());
                                if ui
                                    .add(egui::Button::new(&diag.message).frame(false).wrap())
                                    .on_hover_text(
                                        diag.hint
                                            .as_deref()
                                            .unwrap_or("Jump to line in note editor"),
                                    )
                                    .clicked()
                                {
                                    jump_to = Some((diag.note_id, diag.line, diag.column));
                                }
                                if self.has_editor
                                    && diag.note_id == self.editor.id
                                    && matches!(
                                        diag.category,
                                        LinterCategory::CircuitTikZ | LinterCategory::TikZ
                                    )
                                    && crate::widgets::small_button(ui, "Canvas")
                                        .on_hover_text("Open this diagram in the inline canvas")
                                        .clicked()
                                {
                                    open_canvas_at_line = Some(diag.line);
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let loc = format!(
                                            "{} · L{}:{}",
                                            diag.note_title, diag.line, diag.column
                                        );
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(loc).monospace().small().weak(),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            jump_to = Some((diag.note_id, diag.line, diag.column));
                                        }
                                    },
                                );
                            });
                            if let Some(hint) = &diag.hint {
                                ui.horizontal(|ui| {
                                    ui.add_space(46.0);
                                    ui.label(RichText::new(hint).small().weak());
                                });
                            }
                        }
                    });
            });

        if rules_changed {
            self.linter.invalidate();
            let value = self.linter.serialize_disabled();
            self.send(Command::SetSetting {
                key: "ui.linter.disabled".into(),
                value,
            });
        }
        if let Some((note_id, line, col)) = jump_to {
            self.jump_to_diagnostic(note_id, line, col);
        } else if let Some(line) = open_canvas_at_line {
            self.open_circuit_canvas_at_line(line);
        }
    }

    pub fn jump_to_diagnostic(&mut self, note_id: i64, line: usize, col: usize) {
        self.page = Page::Notes;
        if !self.has_editor || (note_id != 0 && self.editor.id != note_id) {
            self.open_note(note_id);
        }
        self.linter.pending_jump = Some((note_id, line, col));
        if self.has_editor && (note_id == 0 || self.editor.id == note_id) {
            self.start_editing();
        }
    }

    fn open_circuit_canvas_at_line(&mut self, line: usize) {
        if !self.has_editor {
            return;
        }
        let char_offset = line_col_to_char_offset(&self.editor.content, line, 1);
        if let Some(block) = flowstate_domain::circuitikz::find_fenced_diagram_at_char(
            &self.editor.content,
            char_offset,
        ) {
            self.page = Page::Notes;
            if self.reader.editing {
                self.reader.editing = false;
            }
            let doc = self.note_document();
            if let Some(idx) = doc.circuit_block_index_for_text(&block.body) {
                let diagram =
                    flowstate_domain::circuitikz::CircuitDiagram::parse(block.kind, &block.body);
                self.reader.circuit.open_preview_block(
                    idx,
                    block.block_range,
                    diagram,
                    &block.body,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_linter_validates_latex_and_dbml_with_real_parsers() {
        let workspace = Workspace::default();
        let engine = LintEngine::with_builtin_rules();
        let note = Note {
            id: 1,
            title: "Parser Check".into(),
            content: "# Math\n\n$$\\frac{1}{$$\n\n```dbml\nTable broken {\n```\n".into(),
            ..Default::default()
        };
        let diags = lint_note(&engine, &workspace, &note);
        assert!(diags.iter().any(|d| d.category == LinterCategory::LaTeX));
        assert!(diags.iter().any(|d| d.code == "CODE004"));
    }

    #[test]
    fn problems_panel_renders_diagnostics_and_jumps_to_exact_line() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("linter.db"),
        );
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1280., 840.);
        let mut render = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            )
        };
        let started = Instant::now();
        while !app.ready {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }

        let content = "# Circuit\n\nSee [[Missing]].\n\n```circuitikz\n\\begin{circuitikz}\n  \\draw (0,0) to[badcomp] (2,0);\n\\end{circuitikz}\n```\n";
        app.workspace = Workspace {
            notes: vec![Note {
                id: 7,
                title: "Circuit".into(),
                content: content.into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        app.open_note(7);
        let _ = render(&mut app, vec![]);

        // Ctrl/Cmd+Shift+M toggles the Problems panel open.
        let _ = render(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::M,
                physical_key: Some(egui::Key::M),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            }],
        );
        assert!(app.linter.open);
        let output = render(&mut app, vec![]);
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Problems")
        }));
        assert!(
            app.linter
                .note_diagnostics()
                .iter()
                .any(|d| d.code == "CKZ001")
        );
        assert!(
            app.linter
                .note_diagnostics()
                .iter()
                .any(|d| d.code == "REF001")
        );

        // Jumping to diagnostic line 7 opens Edit mode and moves the editor cursor to line 7.
        app.jump_to_diagnostic(7, 7, 1);
        let _ = render(&mut app, vec![]);
        assert!(app.reader.editing);
        let expected_offset = line_col_to_char_offset(content, 7, 1);
        let source_id = egui::Id::new("note-pane").with("source");
        let state = egui::TextEdit::load_state(&ctx, source_id).unwrap();
        assert_eq!(
            state.cursor.char_range().unwrap().primary.index,
            expected_offset
        );
    }
}
