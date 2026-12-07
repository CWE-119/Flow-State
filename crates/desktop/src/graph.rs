use crate::{app::App, explorer::Explorer};
use eframe::egui::{self, Pos2, RichText, Stroke, Vec2};
use focusflow_domain::{Note, Workspace, study::wiki_targets};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Note(i64),
    Folder(i64),
    Ambiguous,
    Missing,
}

#[derive(Default)]
struct Index {
    titles: HashMap<String, Option<i64>>,
    notes: HashMap<String, Option<i64>>,
    folders: HashMap<String, Option<i64>>,
}

fn index(map: &mut HashMap<String, Option<i64>>, label: &str, id: i64) {
    map.entry(label.trim().trim_start_matches('/').to_lowercase())
        .and_modify(|previous| {
            if *previous != Some(id) {
                *previous = None;
            }
        })
        .or_insert(Some(id));
}

impl Index {
    fn new(workspace: &Workspace, explorer: &Explorer) -> Self {
        let mut result = Self::default();
        for folder in &workspace.folders {
            let path = explorer.folder_path(Some(folder.id)).replace(" / ", "/");
            index(&mut result.folders, &path, folder.id);
            index(&mut result.folders, &folder.name, folder.id);
        }
        for note in &workspace.notes {
            index(&mut result.titles, &note.title, note.id);
            let parent = explorer.folder_path(note.folder_id).replace(" / ", "/");
            let full = format!("{parent}/{}", note.title);
            index(&mut result.notes, &full, note.id);
        }
        result
    }

    fn resolve(&self, target: &str) -> Destination {
        let path = target.trim().trim_start_matches('/').to_lowercase();
        let notes = if target.contains('/') {
            &self.notes
        } else {
            &self.titles
        };
        match notes.get(&path) {
            Some(Some(id)) => Destination::Note(*id),
            Some(None) => Destination::Ambiguous,
            None => match self.folders.get(&path) {
                Some(Some(id)) => Destination::Folder(*id),
                Some(None) => Destination::Ambiguous,
                None => Destination::Missing,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Node {
    Note(i64),
    Missing(String),
}

#[derive(Default)]
pub struct Graph {
    index: Option<Index>,
    targets: HashMap<i64, (i64, Vec<String>)>,
    query: String,
    folder: Option<i64>,
    local: bool,
    hide_isolated: bool,
    hide_missing: bool,
    pinned: Option<Node>,
    zoom: f32,
    pan: Vec2,
}

impl Graph {
    pub fn invalidate(&mut self) {
        self.index = None;
    }

    pub fn resolve(
        &mut self,
        workspace: &Workspace,
        explorer: &Explorer,
        target: &str,
    ) -> Destination {
        self.index
            .get_or_insert_with(|| Index::new(workspace, explorer))
            .resolve(target)
    }

    pub fn resolve_folder(
        &mut self,
        workspace: &Workspace,
        explorer: &Explorer,
        target: &str,
    ) -> Option<i64> {
        self.index
            .get_or_insert_with(|| Index::new(workspace, explorer))
            .folders
            .get(&target.trim().trim_start_matches('/').to_lowercase())
            .copied()
            .flatten()
    }

    fn targets(&mut self, note: &Note) -> &[String] {
        if self.targets.len() >= 1500 && !self.targets.contains_key(&note.id) {
            self.targets.clear();
        }
        let cached = self.targets.entry(note.id).or_default();
        if cached.0 != note.revision || cached.0 == 0 {
            *cached = (note.revision, wiki_targets(&note.content));
        }
        &cached.1
    }
}

impl App {
    pub fn graph_view(&mut self, ui: &mut egui::Ui) {
        ui.label("Connected notes · Double-click to open");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.graph.query)
                    .hint_text("Find graph nodes")
                    .desired_width(146.),
            );
            ui.checkbox(&mut self.graph.local, "Current note");
            ui.checkbox(&mut self.graph.hide_isolated, "Hide orphans");
            ui.checkbox(&mut self.graph.hide_missing, "Hide missing links");
            egui::ComboBox::from_id_salt("graph-folder")
                .selected_text(
                    self.workspace
                        .folders
                        .iter()
                        .find(|folder| Some(folder.id) == self.graph.folder)
                        .map_or("All folders", |folder| folder.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.graph.folder, None, "All folders");
                    for folder in &self.workspace.folders {
                        ui.selectable_value(
                            &mut self.graph.folder,
                            Some(folder.id),
                            self.explorer.folder_path(Some(folder.id)),
                        );
                    }
                });
            if ui.button("Reset view").clicked() {
                self.graph.zoom = 1.;
                self.graph.pan = Vec2::ZERO;
                self.graph.pinned = None;
            }
        });
        let query = self.graph.query.trim().to_lowercase();
        let folder = self.graph.folder;
        let selected =
            (self.graph.local && self.has_editor && self.editor.id != 0).then_some(self.editor.id);
        self.graph
            .index
            .get_or_insert_with(|| Index::new(&self.workspace, &self.explorer));
        let mut nodes = HashMap::new();
        let mut edges = Vec::new();
        let mut visible = HashSet::new();
        let notes: HashMap<_, _> = self
            .workspace
            .notes
            .iter()
            .map(|note| (note.id, note))
            .collect();
        let maximum = 250;
        let mut truncated = false;
        for note in &self.workspace.notes {
            if !folder.is_none_or(|folder| note.folder_id == Some(folder))
                || (!query.is_empty() && !note.title.to_lowercase().contains(&query))
            {
                continue;
            }
            if visible.len() >= maximum {
                truncated = true;
                break;
            }
            visible.insert(note.id);
        }
        if let Some(id) = selected {
            visible.insert(id);
        }
        for note in self
            .workspace
            .notes
            .iter()
            .filter(|note| visible.contains(&note.id))
        {
            let raw = self.graph.targets(note).to_vec();
            let source = Node::Note(note.id);
            nodes.insert(source.clone(), note.title.as_str());
            for target in raw {
                let destination = self.graph.index.as_ref().unwrap().resolve(&target);
                let target = match destination {
                    Destination::Note(id) if visible.contains(&id) && source != Node::Note(id) => {
                        Node::Note(id)
                    }
                    Destination::Missing | Destination::Ambiguous
                        if !self.graph.hide_missing && nodes.len() < maximum =>
                    {
                        Node::Missing(target)
                    }
                    _ => continue,
                };
                if !edges.contains(&(source.clone(), target.clone())) {
                    edges.push((source.clone(), target));
                }
                if edges.len() >= 1800 {
                    break;
                }
            }
        }
        let mut keys: Vec<_> = nodes.keys().cloned().collect();
        let neighbors: HashSet<_> = edges
            .iter()
            .flat_map(|(source, target)| [source.clone(), target.clone()])
            .collect();
        if self.graph.hide_isolated {
            keys.retain(|key| {
                neighbors.contains(key) || selected.is_some_and(|id| *key == Node::Note(id))
            });
        }
        if let Some(id) = selected {
            let root = Node::Note(id);
            edges.retain(|(from, to)| *from == root || *to == root);
            keys.retain(|key| {
                *key == root || edges.iter().any(|(from, to)| key == from || key == to)
            });
        }
        for (_, target) in &edges {
            if matches!(target, Node::Missing(_)) && !keys.contains(target) && keys.len() < maximum
            {
                keys.push(target.clone());
            }
        }
        keys.sort_by(|a, b| match (a, b) {
            (Node::Note(a), Node::Note(b)) => a.cmp(b),
            (Node::Note(_), Node::Missing(_)) => std::cmp::Ordering::Less,
            (Node::Missing(_), Node::Note(_)) => std::cmp::Ordering::Greater,
            (Node::Missing(a), Node::Missing(b)) => a.cmp(b),
        });
        if truncated {
            ui.label(
                RichText::new(
                    "Showing up to 250 notes. Use search or a folder to narrow the graph.",
                )
                .weak(),
            );
        }
        let (canvas, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::drag());
        let rect = canvas.rect;
        if self.graph.zoom <= 0. {
            self.graph.zoom = 1.;
        }
        if canvas.dragged() {
            self.graph.pan += ui.input(|i| i.pointer.delta());
        }
        if canvas.hovered() {
            let zoom = ui.input(|i| i.smooth_scroll_delta.y);
            let previous = self.graph.zoom;
            self.graph.zoom = (previous * (zoom * 0.002).exp()).clamp(0.15, 5.);
            if let Some(pointer) = canvas.hover_pos() {
                let offset = pointer - rect.center() - self.graph.pan;
                self.graph.pan += offset * (1. - self.graph.zoom / previous);
            }
        }
        let mut positions = HashMap::new();
        let center = rect.center() + self.graph.pan;
        let radius = rect.width().min(rect.height()) * 0.36 * self.graph.zoom;
        for (index, key) in keys.iter().enumerate() {
            let angle = index as f32 / keys.len().max(1) as f32 * std::f32::consts::TAU;
            let position = if selected.is_some_and(|id| *key == Node::Note(id)) {
                center
            } else {
                center + Vec2::new(angle.cos() * radius, angle.sin() * radius)
            };
            positions.insert(key, position);
        }
        let linked = |node: &Node| {
            self.graph.pinned.as_ref().is_none_or(|pinned| {
                pinned == node
                    || edges
                        .iter()
                        .any(|(a, b)| (a == pinned && b == node) || (b == pinned && a == node))
            })
        };
        let connection = ui.visuals().widgets.noninteractive.bg_stroke.color;
        for (a, b) in &edges {
            if let (Some(a_pos), Some(b_pos)) = (positions.get(a), positions.get(b)) {
                painter.line_segment(
                    [*a_pos, *b_pos],
                    Stroke::new(
                        if linked(a) && linked(b) {
                            1.45_f32
                        } else {
                            0.65_f32
                        },
                        connection,
                    ),
                );
            }
        }
        let mut open = None;
        let mut pin = None;
        for key in &keys {
            let pos: Pos2 = positions[key];
            let (label, preview) = match key {
                Node::Note(id) => (
                    nodes[key],
                    notes[id]
                        .content
                        .lines()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or(""),
                ),
                Node::Missing(title) => (title.as_str(), "Missing or ambiguous link"),
            };
            let strength = if linked(key) { 1. } else { 0.45 };
            let color = if matches!(key, Node::Note(_)) {
                ui.visuals().hyperlink_color
            } else {
                ui.visuals().weak_text_color()
            };
            painter.circle_filled(
                pos,
                if self.graph.pinned.as_ref() == Some(key) {
                    9.
                } else {
                    5.5
                },
                color.gamma_multiply(strength),
            );
            painter.text(
                pos + Vec2::new(0., 9.),
                egui::Align2::CENTER_TOP,
                label,
                egui::FontId::proportional(12.),
                ui.visuals().text_color().gamma_multiply(strength),
            );
            let response = ui
                .interact(
                    egui::Rect::from_center_size(pos, Vec2::splat(21.)),
                    egui::Id::new(("graph-node", key)),
                    egui::Sense::click(),
                )
                .on_hover_text(preview.chars().take(180).collect::<String>());
            if response.double_clicked() {
                if let Node::Note(id) = key {
                    open = Some(*id);
                }
            } else if response.clicked() {
                pin = Some(key.clone());
            }
        }
        if let Some(node) = pin {
            self.graph.pinned = if self.graph.pinned.as_ref() == Some(&node) {
                None
            } else {
                Some(node)
            };
        }
        if let Some(id) = open {
            self.open_note(id);
        }
        if keys.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No notes match the graph filters",
                egui::FontId::proportional(14.),
                ui.visuals().weak_text_color(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use focusflow_domain::Folder;

    #[test]
    fn qualified_links_and_folders_resolve_without_choosing_an_ambiguous_title() {
        let workspace = Workspace {
            folders: vec![
                Folder {
                    id: 1,
                    name: "Physics".into(),
                    ..Default::default()
                },
                Folder {
                    id: 2,
                    name: "Research".into(),
                    ..Default::default()
                },
            ],
            notes: vec![
                Note {
                    id: 3,
                    title: "Lab".into(),
                    folder_id: Some(1),
                    ..Default::default()
                },
                Note {
                    id: 4,
                    title: "Lab".into(),
                    folder_id: Some(2),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut explorer = Explorer::default();
        explorer.rebuild(&workspace);
        let index = Index::new(&workspace, &explorer);
        assert_eq!(index.resolve("LAB"), Destination::Ambiguous);
        assert_eq!(index.resolve("Physics/Lab"), Destination::Note(3));
        assert_eq!(index.resolve("Research"), Destination::Folder(2));
        assert_eq!(index.resolve("Absent"), Destination::Missing);
    }
}
