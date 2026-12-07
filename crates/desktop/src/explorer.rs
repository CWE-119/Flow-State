use crate::{
    app::App,
    theme,
    widgets::{self, Icon, icon_button},
};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use focusflow_application::{Command, Form, FormKind};
use focusflow_domain::{Folder, Workspace};
use std::collections::{HashMap, HashSet};

const COMPACT_WIDTH: f32 = 680.;
const ROW_HEIGHT: f32 = 28.;
const INDENT: f32 = 16.;
const MAX_VISIBLE_INDENT: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Entry {
    Folder(i64),
    Note(i64),
}

#[derive(Clone, Copy)]
struct Row {
    entry: Entry,
    depth: usize,
    guides: u16,
    last: bool,
}

#[derive(Default)]
struct Tree {
    folders: HashMap<i64, Folder>,
    notes: HashMap<i64, (String, Option<i64>, bool)>,
    children: HashMap<Option<i64>, Vec<Entry>>,
}

impl Tree {
    fn new(workspace: &Workspace) -> Self {
        let mut tree = Self {
            folders: workspace
                .folders
                .iter()
                .map(|f| (f.id, f.clone()))
                .collect(),
            ..Default::default()
        };
        let folder_ids: HashSet<_> = tree.folders.keys().copied().collect();
        for folder in tree.folders.values_mut() {
            folder.parent_id = folder.parent_id.filter(|id| folder_ids.contains(id));
        }
        // Imported workspaces can have orphaned or cyclic parents. Make every folder reachable.
        let mut seen = HashSet::new();
        for folder in &workspace.folders {
            let mut current = Some(folder.id);
            let mut path = HashSet::new();
            while let Some(id) = current {
                if seen.contains(&id) {
                    break;
                }
                if !path.insert(id) {
                    tree.folders.get_mut(&id).unwrap().parent_id = None;
                    break;
                }
                current = tree.folders[&id].parent_id;
            }
            seen.extend(path);
        }
        let mut folders: Vec<_> = tree.folders.values().collect();
        folders.sort_by_cached_key(|folder| {
            (
                folder.position.is_none(),
                folder.position,
                folder.name.to_lowercase(),
                folder.id,
            )
        });
        for folder in folders {
            tree.children
                .entry(folder.parent_id)
                .or_default()
                .push(Entry::Folder(folder.id));
        }
        let mut notes: Vec<_> = workspace.notes.iter().collect();
        notes.sort_by_cached_key(|note| (!note.pinned, note.title.to_lowercase(), note.id));
        for note in notes {
            let parent = note.folder_id.filter(|id| folder_ids.contains(id));
            tree.notes
                .insert(note.id, (note.title.clone(), parent, note.pinned));
            tree.children
                .entry(parent)
                .or_default()
                .push(Entry::Note(note.id));
        }
        tree
    }

    fn ancestors(&self, folder: Option<i64>) -> impl Iterator<Item = &Folder> {
        std::iter::successors(folder.and_then(|id| self.folders.get(&id)), |folder| {
            folder.parent_id.and_then(|id| self.folders.get(&id))
        })
    }

    fn title(&self, entry: Entry) -> &str {
        match entry {
            Entry::Folder(id) => &self.folders[&id].name,
            Entry::Note(id) => &self.notes[&id].0,
        }
    }

    fn visible(&self, closed: &HashSet<i64>, matches: Option<&HashSet<i64>>) -> Vec<Row> {
        let mut ancestors = HashSet::new();
        if let Some(matches) = matches {
            for id in matches {
                let parent = self.notes.get(id).and_then(|note| note.1);
                for folder in self.ancestors(parent) {
                    if !ancestors.insert(folder.id) {
                        break;
                    }
                }
            }
        }
        let mut stack = Vec::new();
        let mut rows = Vec::new();
        let add_children = |stack: &mut Vec<Row>, parent, depth, guides| {
            let Some(children) = self.children.get(&parent) else {
                return;
            };
            let mut last = true;
            for &entry in children.iter().rev() {
                if matches.is_some_and(|notes| match entry {
                    Entry::Folder(id) => !ancestors.contains(&id),
                    Entry::Note(id) => !notes.contains(&id),
                }) {
                    continue;
                }
                stack.push(Row {
                    entry,
                    depth,
                    guides,
                    last,
                });
                last = false;
            }
        };
        add_children(&mut stack, None, 0, 0);
        while let Some(row) = stack.pop() {
            rows.push(row);
            if let Entry::Folder(id) = row.entry
                && (matches.is_some() || !closed.contains(&id))
            {
                let guide = if !row.last && row.depth > 0 && row.depth <= MAX_VISIBLE_INDENT {
                    1 << (row.depth - 1)
                } else {
                    0
                };
                add_children(&mut stack, Some(id), row.depth + 1, row.guides | guide);
            }
        }
        rows
    }
}

pub struct Explorer {
    open: bool,
    compact_open: bool,
    tree: Tree,
    rows: Option<Vec<Row>>,
    closed: HashSet<i64>,
    new_folder: Option<(Option<i64>, String)>,
    focus_new_folder: bool,
    focus_search: bool,
    cursor: Option<Entry>,
    reveal_note: Option<i64>,
    scroll_offset: f32,
    edit_folder: Option<Folder>,
    remove_folder: Option<i64>,
}
impl Default for Explorer {
    fn default() -> Self {
        Self {
            open: true,
            compact_open: false,
            tree: Tree::default(),
            rows: None,
            closed: HashSet::new(),
            new_folder: None,
            focus_new_folder: false,
            focus_search: false,
            cursor: None,
            reveal_note: None,
            scroll_offset: 0.,
            edit_folder: None,
            remove_folder: None,
        }
    }
}
impl Explorer {
    pub fn rebuild(&mut self, workspace: &Workspace) {
        self.tree = Tree::new(workspace);
        self.invalidate_rows();
    }
    pub fn invalidate_rows(&mut self) {
        self.rows = None;
    }
    pub fn reveal(&mut self, folder: Option<i64>) {
        let mut changed = false;
        for ancestor in self.tree.ancestors(folder) {
            changed |= self.closed.remove(&ancestor.id);
        }
        if changed {
            self.invalidate_rows();
        }
    }
    pub fn reveal_note(&mut self, note: i64) {
        if self.cursor != Some(Entry::Note(note)) {
            self.reveal_note = Some(note);
        }
    }
    pub fn folder_path(&self, folder: Option<i64>) -> String {
        let mut parts: Vec<_> = self
            .tree
            .ancestors(folder)
            .map(|folder| folder.name.as_str())
            .collect();
        parts.reverse();
        parts.join(" / ")
    }
    pub fn focus_search(&mut self, width: f32) {
        if width < COMPACT_WIDTH {
            self.compact_open = true;
        } else {
            self.open = true;
        }
        self.focus_search = true;
    }

    pub fn open_folder(&mut self, width: f32, id: i64) {
        if width < COMPACT_WIDTH {
            self.compact_open = true;
        } else {
            self.open = true;
        }
        self.reveal(Some(id));
        self.cursor = Some(Entry::Folder(id));
    }
    pub fn toggle_panel(&mut self, width: f32) {
        if width < COMPACT_WIDTH {
            self.compact_open = !self.compact_open;
        } else {
            self.open = !self.open;
        }
    }
    pub fn close_drawer(&mut self) {
        self.compact_open = false;
    }
    fn start_folder(&mut self, parent: Option<i64>) {
        self.reveal(parent);
        self.new_folder = Some((parent, String::new()));
        self.focus_new_folder = true;
    }
    pub fn folder_saved(&mut self, name: &str, parent: Option<i64>) {
        if self
            .new_folder
            .as_ref()
            .is_some_and(|(p, value)| *p == parent && value == name)
        {
            self.new_folder = None;
        }
    }
    pub fn edit_saved(&mut self, folder: &Folder) {
        if self.edit_folder.as_ref() == Some(folder) {
            self.edit_folder = None;
        }
    }
    fn toggle(&mut self, id: i64) {
        if !self.closed.remove(&id) {
            self.closed.insert(id);
        }
        self.invalidate_rows();
    }
}

#[derive(Clone, Copy)]
enum Action {
    Open(i64),
    Toggle(i64),
    NewNote(Option<i64>),
    NewFolder(i64),
    CopyLink(i64),
    EditFolder(i64),
    ShiftFolder(i64, bool),
    RemoveFolder(i64),
    MoveNote(i64, Option<i64>),
}

#[derive(Clone, Copy)]
struct DraggedNote(i64);

impl App {
    pub fn folder_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(mut folder) = self.explorer.edit_folder.take() {
            let mut open = true;
            let mut submit = false;
            egui::Window::new("Folder properties")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut folder.name)
                            .hint_text("Folder name")
                            .desired_width(250.),
                    );
                    ui.horizontal(|ui| {
                        let mut color = folder
                            .color
                            .as_deref()
                            .and_then(|value| Color32::from_hex(value).ok())
                            .unwrap_or(ui.visuals().hyperlink_color);
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut color,
                            egui::color_picker::Alpha::Opaque,
                        )
                        .changed()
                        {
                            folder.color = Some(format!(
                                "#{:02x}{:02x}{:02x}",
                                color.r(),
                                color.g(),
                                color.b()
                            ));
                        }
                        if folder.color.is_some() && ui.button("Default color").clicked() {
                            folder.color = None;
                        }
                    });
                    let path = self.explorer.folder_path(folder.parent_id);
                    egui::ComboBox::from_id_salt("folder-parent")
                        .selected_text(if path.is_empty() {
                            "Workspace root".into()
                        } else {
                            path
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut folder.parent_id, None, "Workspace root");
                            for candidate in &self.workspace.folders {
                                if !self
                                    .explorer
                                    .tree
                                    .ancestors(Some(candidate.id))
                                    .any(|a| a.id == folder.id)
                                {
                                    ui.selectable_value(
                                        &mut folder.parent_id,
                                        Some(candidate.id),
                                        self.explorer.folder_path(Some(candidate.id)),
                                    );
                                }
                            }
                        });
                    submit = ui
                        .add_enabled(
                            !self.pending_forms.contains(&FormKind::EditFolder),
                            egui::Button::new("Save folder"),
                        )
                        .clicked();
                });
            if submit {
                self.submit_form(Form::EditFolder(folder.clone()));
            }
            if open {
                self.explorer.edit_folder = Some(folder);
            }
        }
        if let Some(id) = self.explorer.remove_folder {
            let Some(title) = self
                .explorer
                .tree
                .folders
                .get(&id)
                .map(|folder| folder.name.clone())
            else {
                self.explorer.remove_folder = None;
                return;
            };
            egui::Window::new("Remove folder?").resizable(false).show(ctx, |ui| {
                ui.strong(title);
                ui.label("Notes in this folder and its subfolders will move to Trash. Restored notes return to the workspace root.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.explorer.remove_folder = None;
                    }
                    if ui.add_enabled(self.can_replace_editor(), egui::Button::new("Remove folder")).clicked() {
                        self.explorer.remove_folder = None;
                        self.deleting_note = true;
                        self.send(Command::RemoveFolder(id));
                    }
                });
            });
        }
    }

    pub fn notes_sidebar(&mut self, ctx: &egui::Context) {
        let width = ctx.content_rect().width();
        if width < COMPACT_WIDTH {
            if self.explorer.compact_open {
                let mut open = true;
                egui::Window::new("Explorer")
                    .open(&mut open)
                    .collapsible(false)
                    .default_pos(egui::pos2(8., 52.))
                    .default_width((width - 32.).clamp(210., 320.))
                    .default_height((ctx.content_rect().height() - 110.).max(190.))
                    .show(ctx, |ui| self.explorer_contents(ui));
                self.explorer.compact_open &= open;
            }
            return;
        }
        if !self.explorer.open {
            return;
        }
        let fill = theme::surface(
            ctx.style().visuals.panel_fill,
            ctx.style().visuals.text_color(),
            0.028,
        );
        egui::SidePanel::left("workspace-explorer")
            .default_width(280.)
            .width_range(214.0..=(width * 0.4).clamp(250., 390.))
            .frame(egui::Frame::new().inner_margin(12).fill(fill))
            .show(ctx, |ui| self.explorer_contents(ui));
    }
    fn explorer_contents(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            theme::tracking(ui, "EXPLORER", 11., 1.1);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::FolderPlus, "New folder").clicked() {
                    self.explorer.start_folder(None);
                }
                if icon_button(ui, Icon::FilePlus, "New note").clicked() {
                    self.open_note(0);
                }
            });
        });
        let mut changed = false;
        ui.horizontal(|ui| {
            widgets::inline_icon(ui, Icon::Search, ui.visuals().weak_text_color());
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search notes")
                    .char_limit(240)
                    .desired_width(ui.available_width() - 31.),
            );
            changed |= search.changed();
            if std::mem::take(&mut self.explorer.focus_search) {
                search.request_focus();
            }
            if !self.search.is_empty() && icon_button(ui, Icon::Close, "Clear search").clicked() {
                self.search.clear();
                changed = true;
                search.request_focus();
            }
        });
        if changed {
            self.results = None;
            self.explorer.invalidate_rows();
            if !self.search.trim().is_empty() {
                self.send(Command::Search(self.search.clone()));
            }
        }
        ui.add_space(10.);
        self.explorer_folder_form(ui);
        ui.horizontal(|ui| {
            theme::tracking(ui, "WORKSPACE", 10., 1.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Collapse").small()).frame(false))
                    .on_hover_text("Collapse all folders")
                    .clicked()
                {
                    self.explorer.closed = self.explorer.tree.folders.keys().copied().collect();
                    self.explorer.invalidate_rows();
                }
            });
        });
        self.explorer_tree(ui);
        ui.add_space(6.);
        ui.separator();
        if !self.drafts.is_empty() {
            let mut recover = None;
            ui.menu_button(format!("Recover drafts ({})", self.drafts.len()), |ui| {
                for draft in &self.drafts {
                    if ui.button(&draft.title).clicked() {
                        recover = Some(draft.clone());
                        ui.close();
                    }
                }
            });
            if let Some(draft) = recover {
                self.recover_draft(draft);
            }
        }
        if ui.add(egui::Button::new("Trash").frame(false)).clicked() {
            self.trash_open = true;
            self.send(Command::Trash);
        }
    }

    fn explorer_folder_form(&mut self, ui: &mut egui::Ui) {
        let pending = self.pending_forms.contains(&FormKind::Folder);
        let Some((parent, name)) = &mut self.explorer.new_folder else {
            return;
        };
        let parent = *parent;
        let mut submit = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let label = if parent.is_some() {
                "Subfolder name"
            } else {
                "Folder name"
            };
            let input = ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text(label)
                    .desired_width(ui.available_width() - 66.),
            );
            if std::mem::take(&mut self.explorer.focus_new_folder) {
                input.request_focus();
            }
            let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let save = ui
                .add_enabled(
                    !pending && !name.trim().is_empty(),
                    egui::Button::new("Add"),
                )
                .clicked();
            submit = !pending && !name.trim().is_empty() && (enter || save);
            cancel = icon_button(ui, Icon::Close, "Cancel new folder").clicked()
                || (input.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)));
        });
        if cancel && !pending {
            self.explorer.new_folder = None;
        } else if submit {
            let form = Form::Folder {
                name: name.clone(),
                parent,
            };
            self.submit_form(form);
        }
    }

    fn explorer_tree(&mut self, ui: &mut egui::Ui) {
        let searching = !self.search.trim().is_empty();
        if searching && self.results.is_none() {
            ui.label(RichText::new("Searching…").weak());
            return;
        }
        let explorer = &mut self.explorer;
        let tree = &explorer.tree;
        let rows = explorer.rows.get_or_insert_with(|| {
            tree.visible(
                &explorer.closed,
                self.results.as_ref().filter(|_| searching),
            )
        });
        if rows.is_empty() {
            ui.label(
                RichText::new(if searching {
                    "No matching notes"
                } else {
                    "No notes yet"
                })
                .weak(),
            );
            return;
        }
        let mut action = None;
        let mut jump = None;
        let viewport_height = (ui.available_height() - 80.).max(100.);
        let mut area = egui::ScrollArea::vertical()
            .id_salt("explorer-tree")
            .auto_shrink([false, false])
            .max_height(viewport_height);
        if let Some(note) = explorer.reveal_note.take()
            && let Some(index) = rows.iter().position(|row| row.entry == Entry::Note(note))
        {
            // Opening from search, the graph or a workspace keeps the active entry in view.
            area = area.vertical_scroll_offset(offset_to_show_row(
                index,
                explorer.scroll_offset,
                viewport_height,
            ));
        }
        if let Some(cursor) = explorer.cursor
            && ui.memory(|m| m.has_focus(row_id(cursor)))
            && let Some(index) = rows.iter().position(|row| row.entry == cursor)
        {
            let key = ui.input_mut(|i| {
                [
                    egui::Key::ArrowUp,
                    egui::Key::ArrowDown,
                    egui::Key::ArrowLeft,
                    egui::Key::ArrowRight,
                ]
                .into_iter()
                .find(|key| i.consume_key(egui::Modifiers::NONE, *key))
            });
            match key {
                Some(egui::Key::ArrowUp) => jump = Some(index.saturating_sub(1)),
                Some(egui::Key::ArrowDown) => jump = Some((index + 1).min(rows.len() - 1)),
                Some(egui::Key::ArrowRight) if !searching => {
                    if let Entry::Folder(id) = cursor
                        && explorer.closed.contains(&id)
                    {
                        action = Some(Action::Toggle(id));
                    } else if rows
                        .get(index + 1)
                        .is_some_and(|next| next.depth > rows[index].depth)
                    {
                        jump = Some(index + 1);
                    }
                }
                Some(egui::Key::ArrowLeft) => {
                    if let Entry::Folder(id) = cursor
                        && !searching
                        && !explorer.closed.contains(&id)
                    {
                        action = Some(Action::Toggle(id));
                    } else if let Some(parent) = rows[..index]
                        .iter()
                        .rposition(|row| row.depth < rows[index].depth)
                    {
                        jump = Some(parent);
                    }
                }
                _ => {}
            }
        }
        if let Some(index) = jump {
            explorer.cursor = Some(rows[index].entry);
            ui.memory_mut(|memory| memory.request_focus(row_id(rows[index].entry)));
            area = area.vertical_scroll_offset(offset_to_show_row(
                index,
                explorer.scroll_offset,
                viewport_height,
            ));
        }
        let vertical_spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.;
        let scroll = area.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
            for &row in &rows[range] {
                let expanded = searching
                    || matches!(row.entry, Entry::Folder(id) if !explorer.closed.contains(&id));
                let selected = self.has_editor && row.entry == Entry::Note(self.editor.id);
                let title = tree.title(row.entry);
                let color = if let Entry::Folder(id) = row.entry {
                    tree.folders[&id]
                        .color
                        .as_deref()
                        .and_then(|value| Color32::from_hex(value).ok())
                } else {
                    None
                };
                let response = paint_row(ui, row, title, expanded, selected, color);
                match row.entry {
                    Entry::Note(id) => response.dnd_set_drag_payload(DraggedNote(id)),
                    Entry::Folder(id) => {
                        if response.dnd_hover_payload::<DraggedNote>().is_some() {
                            ui.painter().rect_stroke(
                                response.rect,
                                4.,
                                ui.visuals().selection.stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        if let Some(note) = response.dnd_release_payload::<DraggedNote>() {
                            action = Some(Action::MoveNote(note.0, Some(id)));
                        }
                    }
                }
                if response.has_focus() {
                    explorer.cursor = Some(row.entry);
                }
                if response.clicked() {
                    response.request_focus();
                    explorer.cursor = Some(row.entry);
                    action = match row.entry {
                        Entry::Folder(id) if !searching => Some(Action::Toggle(id)),
                        Entry::Note(id) => Some(Action::Open(id)),
                        _ => None,
                    };
                }
                response.context_menu(|ui| match row.entry {
                    Entry::Folder(id) => {
                        if ui.button("New note here").clicked() {
                            action = Some(Action::NewNote(Some(id)));
                            ui.close();
                        }
                        if ui.button("New subfolder").clicked() {
                            action = Some(Action::NewFolder(id));
                            ui.close();
                        }
                        ui.separator();
                        for (label, command) in [
                            ("Name, color and location…", Action::EditFolder(id)),
                            ("Move up", Action::ShiftFolder(id, false)),
                            ("Move down", Action::ShiftFolder(id, true)),
                            ("Remove folder…", Action::RemoveFolder(id)),
                        ] {
                            if ui.button(label).clicked() {
                                action = Some(command);
                                ui.close();
                            }
                        }
                    }
                    Entry::Note(id) => {
                        if ui.button("Open note").clicked() {
                            action = Some(Action::Open(id));
                            ui.close();
                        }
                        if ui.button("Copy note link").clicked() {
                            action = Some(Action::CopyLink(id));
                            ui.close();
                        }
                        if tree.notes[&id].1.is_some() && ui.button("Move to root").clicked() {
                            action = Some(Action::MoveNote(id, None));
                            ui.close();
                        }
                    }
                });
            }
        });
        explorer.scroll_offset = scroll.state.offset.y;
        ui.spacing_mut().item_spacing.y = vertical_spacing;
        match action {
            Some(Action::Open(id)) => {
                self.explorer.close_drawer();
                self.open_note(id);
            }
            Some(Action::Toggle(id)) => self.explorer.toggle(id),
            Some(Action::NewNote(folder)) => self.open_note_in_folder(0, folder),
            Some(Action::NewFolder(id)) => self.explorer.start_folder(Some(id)),
            Some(Action::CopyLink(id)) => ui
                .ctx()
                .copy_text(format!("[[{}]]", self.explorer.tree.title(Entry::Note(id)))),
            Some(Action::EditFolder(id)) => {
                self.explorer.edit_folder = self.explorer.tree.folders.get(&id).cloned()
            }
            Some(Action::ShiftFolder(id, later)) => self.send(Command::ShiftFolder { id, later }),
            Some(Action::RemoveFolder(id)) => self.explorer.remove_folder = Some(id),
            Some(Action::MoveNote(id, folder)) => {
                if self.has_editor && self.editor.id == id && !self.deleting_note {
                    self.editor.folder_id = folder;
                    self.changed();
                    self.save();
                } else if let Some(note) = self.workspace.notes.iter().find(|note| note.id == id) {
                    self.send(Command::MoveNote {
                        id,
                        revision: note.revision,
                        folder,
                    });
                }
                self.explorer.reveal(folder);
            }
            None => {}
        }
    }
}

fn offset_to_show_row(index: usize, current: f32, height: f32) -> f32 {
    let top = index as f32 * ROW_HEIGHT;
    current.clamp((top + ROW_HEIGHT - height).max(0.), top)
}

fn row_id(entry: Entry) -> egui::Id {
    egui::Id::new(("explorer-entry", entry))
}

fn paint_row(
    ui: &mut egui::Ui,
    row: Row,
    title: &str,
    expanded: bool,
    selected: bool,
    folder_color: Option<Color32>,
) -> egui::Response {
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), ROW_HEIGHT));
    let sense = if matches!(row.entry, Entry::Note(_)) {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let response = ui.interact(rect, row_id(row.entry), sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, title)
    });
    let painter = ui.painter();
    let fg = ui.visuals().text_color();
    let muted = ui.visuals().weak_text_color();
    let fill = ui.visuals().panel_fill;
    if selected || response.hovered() || response.has_focus() {
        painter.rect_filled(
            rect,
            5.,
            theme::surface(fill, fg, if selected { 0.12 } else { 0.065 }),
        );
    }
    if selected {
        painter.rect_filled(
            Rect::from_min_size(
                rect.left_top() + Vec2::new(0., 5.),
                Vec2::new(2., ROW_HEIGHT - 10.),
            ),
            1.,
            ui.visuals().hyperlink_color,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            5.,
            Stroke::new(1.0_f32, muted),
            egui::StrokeKind::Inside,
        );
    }
    let visible_indent =
        (((rect.width() - 122.) / INDENT).max(0.) as usize).min(MAX_VISIBLE_INDENT);
    let depth = row.depth.min(visible_indent);
    let guide = Stroke::new(
        1.0_f32,
        theme::surface(fill, muted, if selected { 0.84 } else { 0.45 }),
    );
    let left = rect.left() + 11.;
    let mid = rect.center().y;
    for level in 0..depth.saturating_sub(1) {
        if row.guides & (1 << level) != 0 {
            let x = left + level as f32 * INDENT;
            painter.vline(x, rect.y_range(), guide);
        }
    }
    if depth > 0 {
        let x = left + (depth - 1) as f32 * INDENT;
        painter.vline(
            x,
            rect.top()..=if row.last { mid - 6. } else { rect.bottom() },
            guide,
        );
        if row.last {
            painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                [
                    Pos2::new(x, mid - 6.),
                    Pos2::new(x, mid),
                    Pos2::new(x + 6., mid),
                ],
                false,
                Color32::TRANSPARENT,
                guide,
            ));
            painter.hline(x + 6. ..=x + 12., mid, guide);
        } else {
            painter.hline(x..=x + 12., mid, guide);
        }
    }
    let x = left + depth as f32 * INDENT;
    let glyph = match row.entry {
        Entry::Folder(_) => {
            let caret = if expanded {
                [(x - 3., mid - 2.), (x, mid + 2.), (x + 3., mid - 2.)]
            } else {
                [(x - 2., mid - 4.), (x + 2., mid), (x - 2., mid + 4.)]
            };
            painter.add(egui::Shape::line(
                caret.map(|(x, y)| Pos2::new(x, y)).to_vec(),
                Stroke::new(1.25_f32, muted),
            ));
            Icon::Folder
        }
        Entry::Note(_) => Icon::File,
    };
    widgets::draw(
        ui,
        Rect::from_center_size(Pos2::new(x + 17., mid), Vec2::splat(16.)),
        glyph,
        folder_color.unwrap_or(if selected { fg } else { muted }),
    );
    let text_pos = Pos2::new(x + 30., mid);
    let mut job =
        egui::text::LayoutJob::simple_singleline(title.into(), egui::FontId::proportional(13.), fg);
    job.wrap.max_width = (rect.right() - text_pos.x - 5.).max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let truncated = galley.elided;
    painter
        .with_clip_rect(rect.shrink2(Vec2::new(5., 0.)))
        .galley(text_pos - Vec2::new(0., galley.size().y * 0.5), galley, fg);
    if truncated {
        response.on_hover_text(title)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use focusflow_domain::Note;

    #[test]
    fn collapsed_and_filtered_subtrees_keep_the_correct_branches() {
        let tree = Tree::new(&Workspace {
            folders: vec![
                Folder {
                    id: 1,
                    name: "Research".into(),
                    parent_id: None,
                    ..Default::default()
                },
                Folder {
                    id: 2,
                    name: "Sources".into(),
                    parent_id: Some(1),
                    ..Default::default()
                },
                Folder {
                    id: 3,
                    name: "Experiments".into(),
                    parent_id: Some(1),
                    ..Default::default()
                },
            ],
            notes: vec![
                Note {
                    id: 4,
                    title: "Paper".into(),
                    folder_id: Some(2),
                    ..Default::default()
                },
                Note {
                    id: 5,
                    title: "Lab notes".into(),
                    folder_id: Some(3),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        let rows = tree.visible(&HashSet::new(), None);
        assert_eq!(
            rows.iter().map(|r| (r.entry, r.depth)).collect::<Vec<_>>(),
            [
                (Entry::Folder(1), 0),
                (Entry::Folder(3), 1),
                (Entry::Note(5), 2),
                (Entry::Folder(2), 1),
                (Entry::Note(4), 2),
            ]
        );
        assert_ne!(rows[2].guides & 1, 0);
        assert_eq!(tree.visible(&HashSet::from([1]), None).len(), 1);
        let filtered = tree.visible(&HashSet::from([1, 2]), Some(&HashSet::from([4])));
        assert_eq!(
            filtered.iter().map(|r| r.entry).collect::<Vec<_>>(),
            [Entry::Folder(1), Entry::Folder(2), Entry::Note(4)]
        );
        assert!(filtered[1].last);
        assert_eq!(filtered[2].guides, 0);
        assert_eq!(offset_to_show_row(2, 0., 140.), 0.);
        assert_eq!(offset_to_show_row(5, 0., 140.), 28.);
    }

    #[test]
    fn malformed_imported_parents_never_hide_folders_or_notes() {
        let tree = Tree::new(&Workspace {
            folders: vec![
                Folder {
                    id: 1,
                    name: "A".into(),
                    parent_id: Some(2),
                    ..Default::default()
                },
                Folder {
                    id: 2,
                    name: "B".into(),
                    parent_id: Some(1),
                    ..Default::default()
                },
                Folder {
                    id: 3,
                    name: "Orphan".into(),
                    parent_id: Some(42),
                    ..Default::default()
                },
            ],
            notes: vec![Note {
                id: 4,
                title: "Unfiled".into(),
                folder_id: Some(99),
                ..Default::default()
            }],
            ..Default::default()
        });
        let rows = tree.visible(&HashSet::new(), None);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows.iter().filter(|row| row.depth == 0).count(), 3);
        assert!(rows.iter().any(|row| row.entry == Entry::Note(4)));
    }
}
