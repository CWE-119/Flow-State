//! Everything that opens beside or under a page: one side pane at the right edge and one bar
//! above the status line. Both are part of the window's layout, so nothing floats over the work.
use crate::{
    app::{App, Page},
    theme,
    widgets::{self, Icon},
};
use eframe::egui::{self, Align, Layout, RichText};
use flowstate_application::Command;
use flowstate_domain::{FeaturePlugin, Reminder, Task, study::StudyItem};

/// Narrower windows give the whole page to an open pane.
const SHARED: f32 = 860.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    History,
    References,
    Citation,
    MoveBlock,
    StudyLinks,
    Cards,
    Assistant,
}

impl Pane {
    /// Panes that belong to one page. They come before the assistant.
    const OWN: [Self; 6] = [
        Self::History,
        Self::References,
        Self::Citation,
        Self::MoveBlock,
        Self::StudyLinks,
        Self::Cards,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::History => "Note history",
            Self::References => "References",
            Self::Citation => "Look up DOI",
            Self::MoveBlock => "Move study block",
            Self::StudyLinks => "Linked study items",
            Self::Cards => "Recall cards",
            Self::Assistant => "Assistant",
        }
    }
}

#[derive(Default)]
pub struct Dock {
    /// Whether the assistant was open last frame, to notice when it is asked for.
    assistant: bool,
    /// A question is on screen above the status line.
    pub asking: bool,
}

/// Lays out `add` in `ui` without letting wide contents push a side panel wider.
fn contained(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let rect = ui.max_rect();
    let mut inside = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    inside.shrink_clip_rect(rect.expand(6.));
    add(&mut inside);
    let used = inside.min_rect().intersect(rect);
    ui.advance_cursor_after_rect(used);
}

impl App {
    fn pane_open(&self, pane: Pane) -> bool {
        match pane {
            Pane::History => self.page == Page::Notes && self.has_editor && self.versions_open,
            Pane::References => {
                self.page == Page::Notes && self.has_editor && self.reader.links_open
            }
            Pane::Citation => self.page == Page::Learning && self.learning.citation_lookup.open(),
            Pane::MoveBlock => self.page == Page::Learning && self.learning.block_move.is_some(),
            Pane::StudyLinks => {
                self.page == Page::Learning
                    && self.learning.resources_open
                    && !self.learning.selected.is_empty()
            }
            Pane::Cards => self.page == Page::Study && self.learning.manage_cards,
            Pane::Assistant => {
                self.assistant.open
                    && self.plugin_enabled(FeaturePlugin::AiAssistant)
                    && !self.reading_focus()
            }
        }
    }

    /// The one pane beside the page.
    pub fn pane(&self) -> Option<Pane> {
        Pane::OWN
            .into_iter()
            .chain([Pane::Assistant])
            .find(|pane| self.pane_open(*pane))
    }

    pub fn close_pane(&mut self, pane: Pane) {
        match pane {
            Pane::History => self.versions_open = false,
            Pane::References => self.reader.links_open = false,
            Pane::Citation => self.learning.citation_lookup = Default::default(),
            Pane::MoveBlock => self.learning.block_move = None,
            Pane::StudyLinks => self.learning.resources_open = false,
            Pane::Cards => self.learning.manage_cards = false,
            Pane::Assistant => self.assistant.open = false,
        }
    }

    /// Draws the open pane. True means it has the whole page, so the page itself is skipped.
    pub fn side_pane(&mut self, ctx: &egui::Context) -> bool {
        // Asking for the assistant puts it in front of whatever the page had open.
        let asked = self.assistant.open && !self.dock.assistant;
        self.dock.assistant = self.assistant.open;
        if asked {
            for pane in Pane::OWN {
                if self.pane_open(pane) {
                    self.close_pane(pane);
                }
            }
        }
        let Some(pane) = self.pane() else {
            return false;
        };
        let width = ctx.content_rect().width();
        let visuals = &ctx.style().visuals;
        let fill = theme::surface(visuals.panel_fill, visuals.text_color(), 0.028);
        let frame = egui::Frame::new().inner_margin(14).fill(fill);
        if width < SHARED {
            egui::CentralPanel::default()
                .frame(frame)
                .show(ctx, |ui| self.pane_contents(ui, pane));
            return true;
        }
        egui::SidePanel::right("side-pane")
            .default_width(350.)
            .width_range(290.0..=(width * 0.38).clamp(325., 520.))
            .frame(frame)
            .show(ctx, |ui| {
                contained(ui, |ui| self.pane_contents(ui, pane));
            });
        false
    }

    fn pane_contents(&mut self, ui: &mut egui::Ui, pane: Pane) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(pane.title()).strong().size(15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = format!("Close {}", pane.title().to_lowercase());
                if widgets::icon_button(ui, Icon::Close, &hint).clicked() {
                    self.close_pane(pane);
                }
            });
        });
        ui.add_space(2.);
        match pane {
            Pane::History => self.note_history(ui),
            Pane::References => self.references(ui),
            Pane::Citation => self.citation_lookup(ui),
            Pane::MoveBlock => self.move_study_block(ui),
            Pane::StudyLinks => self.study_links(ui),
            Pane::Cards => self.card_library(ui),
            Pane::Assistant => self.assistant_contents(ui),
        }
    }

    /// Whatever needs an answer before it happens. One question at a time.
    pub fn questions(&mut self, ctx: &egui::Context) {
        let first = !self.dock.asking;
        self.dock.asking = self.ask_to_leave(ctx)
            || self.ask_about_folder(ctx, first)
            || self.ask_about_note(ctx, first)
            || self.ask_about_reminder(ctx, first)
            || self.ask_about_task(ctx, first)
            || self.ask_about_category(ctx, first)
            || self.ask_about_study_item(ctx, first)
            || self.ask_about_term(ctx, first);
    }

    /// Escape answers every open question with no.
    pub fn dismiss_questions(&mut self) {
        if self.want_close {
            self.keep_working();
        }
        self.explorer.remove_folder = None;
        self.explorer.delete_note = None;
        self.dashboard.delete_reminder = None;
        self.task_ui.delete_task = None;
        self.task_ui.delete_category = None;
        self.learning.remove = None;
        self.glossary.remove = None;
    }

    fn keep_working(&mut self) {
        self.want_close = false;
        crate::updates::cancel_restart();
    }

    fn ask_to_leave(&mut self, ctx: &egui::Context) -> bool {
        if !self.want_close {
            return false;
        }
        let mut detail =
            "There are unsaved changes. Notes also have a recoverable local draft.".to_owned();
        if self.board_dirty {
            detail.push_str(" Save your canvas before exiting to keep its changes.");
        }
        if self.annotations.dirty() {
            detail.push_str(
                " Some ink could not be saved. Open its note to try again or to copy the ink.",
            );
        }
        let timer = self.timer_seconds();
        if timer > 0 {
            detail.push_str(&format!(
                " The focus timer has {} min {} s that are not in your history yet.",
                timer / 60,
                timer % 60
            ));
        }
        let can_save = !self.board_dirty;
        let (mut save, mut stay, mut leave) = (false, false, false);
        bar(ctx, theme::IMPORTANT, "Keep your work", "", &detail, |ui| {
            save = ui
                .add_enabled(can_save, tall_button("Save and exit"))
                .clicked();
            stay = ui.add(tall_button("Keep working")).clicked();
            leave = ui.add(tall_button("Exit without saving")).clicked();
        });
        if save {
            self.close_after_save = true;
            // Sent before the note so its result arrives first; the worker is FIFO.
            self.save_timer();
            self.annotations.retry();
            self.flush_annotations();
            if self.dirty() {
                self.save();
            } else if !self.saving && !self.session_saving {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if stay {
            self.keep_working();
        }
        if leave {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        true
    }

    fn ask_about_folder(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.explorer.remove_folder else {
            return false;
        };
        let Some((name, notes)) = self.explorer.folder_summary(id) else {
            self.explorer.remove_folder = None;
            return false;
        };
        let detail = match notes {
            0 => "The folder and its subfolders will be removed. This can't be undone.".into(),
            1 => "The folder and its subfolders will be removed. Its note moves to Trash, and restoring it returns it to the workspace root.".into(),
            n => format!("The folder and its subfolders will be removed. Its {n} notes move to Trash, and restoring them returns them to the workspace root."),
        };
        let question = Question {
            title: "Delete folder?",
            subject: &name,
            detail: &detail,
            confirm: "Delete folder",
            enabled: self.can_replace_editor(),
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.explorer.remove_folder = None;
                self.deleting_note = true;
                self.send(Command::RemoveFolder(id));
            }
            Some(false) => self.explorer.remove_folder = None,
            None => {}
        }
        true
    }

    fn ask_about_note(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.explorer.delete_note else {
            return false;
        };
        let open = self.has_editor && self.editor.id == id;
        let note = if open {
            Some((self.editor.title.clone(), self.editor.revision))
        } else {
            self.workspace
                .notes
                .iter()
                .find(|note| note.id == id)
                .map(|note| (note.title.clone(), note.revision))
        };
        let Some((title, revision)) = note else {
            self.explorer.delete_note = None;
            return false;
        };
        let busy = open && (self.dirty() || self.saving);
        let question = Question {
            title: "Delete note?",
            subject: &title,
            detail: if busy {
                "Wait for the note to finish saving, then delete it."
            } else {
                "It moves to Trash with its links, cards and annotations, and you can restore it from there."
            },
            confirm: "Move to Trash",
            enabled: !busy && !self.deleting_note,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.explorer.delete_note = None;
                self.deleting_note |= open;
                self.send(Command::DeleteNote { id, revision });
            }
            Some(false) => self.explorer.delete_note = None,
            None => {}
        }
        true
    }

    fn ask_about_reminder(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.dashboard.delete_reminder else {
            return false;
        };
        let Some(title) = self
            .workspace
            .reminders
            .iter()
            .find(|reminder| reminder.id == id)
            .map(|reminder| reminder.title.clone())
        else {
            self.dashboard.delete_reminder = None;
            return false;
        };
        let question = Question {
            title: "Delete reminder?",
            subject: &title,
            detail: "This can't be undone.",
            confirm: "Delete reminder",
            enabled: true,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.dashboard.delete_reminder = None;
                self.send(Command::DeleteReminder(id));
                if self.reminder.id == id {
                    self.reminder = Reminder::default();
                    self.reminder_open = false;
                }
            }
            Some(false) => self.dashboard.delete_reminder = None,
            None => {}
        }
        true
    }

    fn ask_about_task(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.task_ui.delete_task else {
            return false;
        };
        let Some(title) = self
            .workspace
            .tasks
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.title.clone())
        else {
            self.task_ui.delete_task = None;
            return false;
        };
        let question = Question {
            title: "Delete task?",
            subject: &title,
            detail: "This can't be undone.",
            confirm: "Delete task",
            enabled: true,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.task_ui.delete_task = None;
                self.send(Command::DeleteTask(id));
                if self.task.id == id {
                    self.task = Task::default();
                }
            }
            Some(false) => self.task_ui.delete_task = None,
            None => {}
        }
        true
    }

    fn ask_about_category(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.task_ui.delete_category.clone() else {
            return false;
        };
        let Some(name) = self
            .workspace
            .task_categories
            .iter()
            .find(|category| category.id == id)
            .map(|category| category.name.clone())
        else {
            self.task_ui.delete_category = None;
            return false;
        };
        let question = Question {
            title: "Remove category?",
            subject: &name,
            detail: "Its tasks will become uncategorized.",
            confirm: "Remove category",
            enabled: true,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.task_ui.delete_category = None;
                if self.task_ui.category.id == id {
                    self.task_ui.category = Default::default();
                }
                self.send(Command::DeleteTaskCategory(id));
            }
            Some(false) => self.task_ui.delete_category = None,
            None => {}
        }
        true
    }

    fn ask_about_study_item(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some((item, name)) = self.learning.remove.clone() else {
            return false;
        };
        let question = Question {
            title: "Remove study item?",
            subject: &name,
            detail: if matches!(&item, StudyItem::Workspace(_)) {
                "Readings and planned blocks in this workspace will be removed. Source notes and recorded focus sessions stay available."
            } else {
                "This can't be undone."
            },
            confirm: "Remove",
            enabled: true,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.learning.remove = None;
                if let StudyItem::Workspace(id) = &item
                    && *id == self.learning.selected
                {
                    self.learning.selected.clear();
                    self.learning.resources_open = false;
                    self.learning.note_ids.clear();
                }
                self.send(Command::RemoveStudyItem(item));
            }
            Some(false) => self.learning.remove = None,
            None => {}
        }
        true
    }

    fn ask_about_term(&mut self, ctx: &egui::Context, first: bool) -> bool {
        let Some(id) = self.glossary.remove.clone() else {
            return false;
        };
        let Some(term) = self
            .workspace
            .glossary
            .iter()
            .find(|term| term.id == id)
            .map(|term| term.term.clone())
        else {
            self.glossary.remove = None;
            return false;
        };
        let question = Question {
            title: "Remove term?",
            subject: &term,
            detail: "Notes stop showing its definition. This can't be undone.",
            confirm: "Remove term",
            enabled: true,
        };
        match question.ask(ctx, first) {
            Some(true) => {
                self.glossary.remove = None;
                if self.glossary.draft.id == id {
                    self.glossary.draft = Default::default();
                }
                self.send(Command::RemoveGlossaryTerm(id));
            }
            Some(false) => self.glossary.remove = None,
            None => {}
        }
        true
    }
}

fn tall_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text).min_size(egui::vec2(0., 32.))
}

/// A yes or no question about something that can't simply be undone.
struct Question<'a> {
    title: &'a str,
    subject: &'a str,
    detail: &'a str,
    confirm: &'a str,
    enabled: bool,
}

impl Question<'_> {
    /// `Some(true)` goes ahead, `Some(false)` cancels, `None` is still undecided.
    fn ask(&self, ctx: &egui::Context, first: bool) -> Option<bool> {
        let mut answer = None;
        let danger = ctx.style().visuals.error_fg_color;
        bar(ctx, danger, self.title, self.subject, self.detail, |ui| {
            if widgets::danger_button(ui, self.confirm, self.enabled).clicked() {
                answer = Some(true);
            }
            let cancel = ui.add(tall_button("Cancel"));
            if cancel.clicked() {
                answer = Some(false);
            }
            // Keyboard users land on the safe choice.
            if first {
                cancel.request_focus();
            }
        });
        answer
    }
}

/// The bar itself: an icon and the words at the left, the choices at the right.
fn bar(
    ctx: &egui::Context,
    color: egui::Color32,
    title: &str,
    subject: &str,
    detail: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    let visuals = &ctx.style().visuals;
    let fill = theme::surface(visuals.panel_fill, color, 0.1);
    egui::TopBottomPanel::bottom("question-bar")
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(16, 12)),
        )
        .show(ctx, |ui| {
            let edge = ui.max_rect().expand2(egui::vec2(16., 12.));
            ui.painter().hline(
                edge.x_range(),
                edge.top() + 1.,
                egui::Stroke::new(2.0_f32, color),
            );
            let words = |ui: &mut egui::Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.;
                    widgets::inline_icon(ui, Icon::Warning, color);
                    ui.label(RichText::new(title).strong().size(15.).color(color));
                    if !subject.is_empty() {
                        ui.label(RichText::new(subject).strong().size(15.));
                    }
                });
                ui.add(egui::Label::new(RichText::new(detail).weak()).wrap());
            };
            if ui.available_width() < 720. {
                words(ui);
                ui.add_space(4.);
                ui.horizontal_wrapped(actions);
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                actions(ui);
                ui.add_space(12.);
                ui.with_layout(Layout::top_down(Align::Min), words);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    /// Windows and modals float over the page. Panes, pages, bars and dropdowns do not.
    #[test]
    fn nothing_in_the_app_opens_a_floating_window() {
        fn scan(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    scan(&path, found);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    for (number, line) in source.lines().enumerate() {
                        let float = ["Window", "Modal"]
                            .iter()
                            .any(|kind| line.contains(&format!("egui::{kind}::new(")));
                        if float {
                            found.push(format!("{}:{}", path.display(), number + 1));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.is_empty(), "floating windows at {found:?}");
    }

    fn harness(width: f32) -> (tempfile::TempDir, Harness<'static, App>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dock.db");
        flowstate_storage::Store::open(&path)
            .unwrap()
            .save_note(&flowstate_domain::Note {
                title: "Kinematics".into(),
                content: "Speed is distance over time.".into(),
                ..Default::default()
            })
            .unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, 720.))
            .build_eframe(|cc| App::new(cc, path));
        let start = std::time::Instant::now();
        while !harness.state().ready || harness.state().workspace.notes.is_empty() {
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let id = harness.state().workspace.notes[0].id;
        harness.state_mut().open_note(id);
        harness.step();
        harness.step();
        (dir, harness)
    }

    #[test]
    fn a_pane_shares_wide_windows_and_takes_over_narrow_ones() {
        for (width, shared) in [(1280., true), (600., false)] {
            let (_dir, mut harness) = harness(width);
            harness.state_mut().versions_open = true;
            harness.step();
            harness.step();
            assert_eq!(harness.state().pane(), Some(Pane::History));
            assert!(
                harness
                    .query_by_label("No previous revisions yet.")
                    .is_some()
            );
            assert_eq!(harness.query_by_label("Edit").is_some(), shared, "{width}");
            // The assistant replaces the page's own pane instead of stacking up beside it.
            harness.state_mut().assistant.open = true;
            harness.step();
            harness.step();
            assert_eq!(harness.state().pane(), Some(Pane::Assistant));
            harness.get_by_label("Close assistant").click();
            harness.step();
            harness.step();
            assert_eq!(harness.state().pane(), None);
            assert!(harness.query_by_label("Edit").is_some());
        }
    }

    #[test]
    fn deleting_a_note_asks_in_the_bar_and_escape_says_no() {
        let (_dir, mut harness) = harness(900.);
        let id = harness.state().editor.id;
        harness.state_mut().explorer.delete_note = Some(id);
        harness.step();
        harness.step();
        assert!(harness.query_by_label("Delete note?").is_some());
        harness.key_press(egui::Key::Escape);
        harness.step();
        harness.step();
        assert!(harness.state().explorer.delete_note.is_none());
        assert!(harness.query_by_label("Delete note?").is_none());

        harness.state_mut().explorer.delete_note = Some(id);
        harness.step();
        harness.step();
        harness.get_by_label("Move to Trash").click();
        let start = std::time::Instant::now();
        while harness.state().has_editor {
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(harness.state().explorer.delete_note.is_none());
    }
}
