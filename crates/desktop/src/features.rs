//! A searchable index with direct routes to real tools and read-only examples.
use crate::{
    app::{App, Page},
    intelligence::StudySubTab,
    theme,
    views::SettingsSection,
    widgets,
};
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct Features {
    query: String,
    category: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Destination {
    Example(&'static str),
    Tool(Page),
    Settings(SettingsSection),
    Study(usize),
    RecallTab(StudySubTab),
    Handwriting,
    Templates,
    Glossary,
    Shortcuts,
}

struct Category {
    title: &'static str,
    items: &'static [(&'static str, &'static str, Destination)],
}

use Destination::*;

const CATEGORIES: &[Category] = &[
    Category {
        title: "Writing",
        items: &[
            (
                "Markdown blocks",
                "Format text, nest tasks and lists, and move blocks with the mouse or keyboard.",
                Example("Text, lists and tasks"),
            ),
            (
                "Callouts and tables",
                "Highlight a key idea, add a warning and compare measurements in a table.",
                Example("Callouts"),
            ),
            (
                "Page design",
                "Choose from presets, 20 papers and 14 patterns, or set the type and tables yourself.",
                Example("Design your page"),
            ),
            (
                "Draw on a note",
                "Write, highlight, add shapes and sticky notes on the page. Ink moves with its paragraph.",
                Example("Draw on the page"),
            ),
            (
                "Properties, embeds and queries",
                "Describe a note with properties, show another note inside it and list notes as a table or board.",
                Example("Properties, embeds and live lists"),
            ),
            (
                "Connected notes",
                "Link to another page, name a section and find your way back with references.",
                Example("Links between notes"),
            ),
            (
                "Knowledge lifecycle & completion",
                "Advance notes from Captured to Mastered and use Tab/Esc/Ctrl+Space inline completion.",
                Example("Knowledge lifecycle & inline completion"),
            ),
            (
                "Built-in linter & problems",
                "Validate Markdown, LaTeX, TikZ, CircuiTikZ, code, references, and knowledge readiness.",
                Example("Built-in linter & problems"),
            ),
            (
                "Templates",
                "Start a clinical review, proof, research paper, lab or engineering project.",
                Templates,
            ),
            (
                "Note graph",
                "Follow links, inspect backlinks and find isolated notes in your workspace.",
                Tool(Page::Graph),
            ),
            (
                "Vim and editor",
                "Configure motions, key bindings and the size of your Markdown text.",
                Settings(SettingsSection::Editor),
            ),
        ],
    },
    Category {
        title: "Math",
        items: &[
            (
                "LaTeX equations",
                "Write inline formulas, matrices and multi-line derivations.",
                Example("Equations"),
            ),
            (
                "Step checker",
                "Inspect a deliberate algebra slip and see why the result changed.",
                Example("The step checker"),
            ),
            (
                "Graph an equation",
                "Select Visualize under an equation or table to explore it with sliders, best fits and 3D views.",
                Example("Graph an equation"),
            ),
            (
                "Interactive plots",
                "Find roots and turning points, pan the axes and zoom in on a curve.",
                Example("A simple curve"),
            ),
            (
                "Vectors",
                "Write 3i + 4j or a vector from any point and read its length.",
                Example("Vectors"),
            ),
            (
                "Measurements and best fits",
                "Plot readings and find the line, power, sine or exponential that suits them.",
                Example("Measurements and best fits"),
            ),
            (
                "Pieces, limits and sequences",
                "Draw a function in pieces, mark a limit and watch a sequence settle.",
                Example("Pieces and limits"),
            ),
            (
                "Matrices and complex numbers",
                "Watch a matrix bend the plane and place the roots of an equation.",
                Example("Matrices"),
            ),
            (
                "Contours and flow",
                "Read heights from lines, see the steepest climb and follow a point.",
                Example("Heights, slopes and flow"),
            ),
            (
                "Practice questions",
                "Put a checked question in a note, with a hint and a separate answer.",
                Example("Practise inside a note"),
            ),
            (
                "Sliders and animation",
                "Change amplitude and frequency, then play a sweep through both curves.",
                Example("Sliders and animation"),
            ),
            (
                "Calculus",
                "Compare a derivative, a moving tangent and a shaded integral.",
                Example("Calculus: slope, tangent and area"),
            ),
            (
                "Inequalities",
                "See where two shaded regions overlap.",
                Example("Inequalities"),
            ),
            (
                "Parametric and polar",
                "Adjust a rose curve and compare it with a Lissajous figure.",
                Example("Parametric and polar curves"),
            ),
            (
                "Vector fields",
                "Trace the direction and strength of a rotating field.",
                Example("Vector fields"),
            ),
            (
                "3D surfaces",
                "Rotate a surface and use a slider to reshape its waves.",
                Example("Surfaces in 3D"),
            ),
        ],
    },
    Category {
        title: "Engineering",
        items: &[
            (
                "Circuits",
                "Draw CircuiTikZ & Schemdraw schematics, and double-click to edit on an inline visual canvas.",
                Example("Circuits"),
            ),
            (
                "Geometry & force diagrams",
                "Build triangles, angle arcs, vectors, and dimension arrows with inline visual editing.",
                Example("Geometry & force diagrams"),
            ),
            (
                "Network topologies",
                "Sketch clients, routers, switches, servers, databases, and clouds directly in Markdown.",
                Example("Network topologies"),
            ),
            (
                "Timing and registers",
                "Describe digital waveforms and bit fields with WaveDrom.",
                Example("Timing diagrams and registers"),
            ),
            (
                "Flowcharts and charts",
                "Follow a Mermaid flowchart, sequence diagram and pie chart.",
                Example("Flowcharts, sequences and charts"),
            ),
            (
                "Database diagrams",
                "Connect tables and foreign keys in a DBML schema.",
                Example("Databases"),
            ),
            (
                "SVG and sketches",
                "Combine vector drawings and plain text sketches in a note.",
                Example("Drawings and sketches"),
            ),
            (
                "3D CAD",
                "Inspect an OpenSCAD part and adjust its dimensions.",
                Example("CAD parts"),
            ),
            (
                "Code cells",
                "Review and run a calculation with a local Python or JavaScript interpreter.",
                Example("Code that runs"),
            ),
            (
                "ASCII diagrams",
                "Search the catalog, edit a diagram and export plain text or SVG.",
                Tool(Page::Diagrams),
            ),
            (
                "Canvas",
                "Sketch, arrange text and images, then export a board.",
                Tool(Page::Canvas),
            ),
        ],
    },
    Category {
        title: "Study",
        items: &[
            (
                "Study plan",
                "Schedule study blocks around your deadlines and available time.",
                Study(1),
            ),
            (
                "Capacity & adaptive routine",
                "Protect sleep and fixed commitments, estimate workload, and generate clock-slotted routines.",
                Study(5),
            ),
            (
                "Knowledge debt",
                "Track unprocessed notes, weak concepts, overdue reviews, and daily recovery budget.",
                Study(6),
            ),
            (
                "Reading and sources",
                "Track papers and citations for your research workspace.",
                Study(2),
            ),
            (
                "Exam coach",
                "Set an exam date and protect time for revision.",
                Study(4),
            ),
            (
                "Recall and practice exams",
                "Review flashcards and practice questions from your weakest cards.",
                RecallTab(StudySubTab::Recall),
            ),
            (
                "Question bank & grader",
                "Drill multiple-choice, numeric, short-answer, and proof prompts with deterministic validation.",
                RecallTab(StudySubTab::QuestionBank),
            ),
            (
                "Concept mastery",
                "Track FSRS-decayed mastery strictly from validated attempts with weakest-first prompts.",
                RecallTab(StudySubTab::ConceptMastery),
            ),
            (
                "Mistake journal",
                "Review categorized misses, repetition counts, root causes, and one-click retries.",
                RecallTab(StudySubTab::MistakeJournal),
            ),
            (
                "Prerequisite graph",
                "Inspect directed concept dependencies and diagnose weak prerequisites first.",
                RecallTab(StudySubTab::PrerequisiteGraph),
            ),
            (
                "Progress",
                "Review focused time and study activity by workspace.",
                Study(3),
            ),
            (
                "Glossary",
                "Save definitions for important terms and see them in your notes.",
                Glossary,
            ),
            (
                "Handwriting",
                "Review a local transcription of handwritten notes, formulas or diagrams.",
                Handwriting,
            ),
            (
                "Tasks",
                "Organize assignments by category, priority and due date.",
                Tool(Page::Tasks),
            ),
            (
                "Focus timer",
                "Record study sessions and review reminders on your dashboard.",
                Tool(Page::Home),
            ),
        ],
    },
    Category {
        title: "Workspace",
        items: &[
            (
                "Calendar alerts",
                "Connect Canvas LMS or Google Calendar to track upcoming deadlines.",
                Settings(SettingsSection::Calendars),
            ),
            (
                "AI connections",
                "Choose a local model or configure a provider for study help.",
                Settings(SettingsSection::Ai),
            ),
            (
                "Notes folder",
                "Keep every note as a Markdown file too, and edit it with any other program.",
                Settings(SettingsSection::Updates),
            ),
            (
                "Share and back up",
                "Export selected notes or create an encrypted workspace backup.",
                Tool(Page::Sharing),
            ),
            (
                "Themes",
                "Choose a palette or follow your desktop theme.",
                Settings(SettingsSection::Appearance),
            ),
            (
                "Plugins",
                "Toggle built-in feature modules and presets, or load sandboxed WebAssembly extensions.",
                Tool(Page::Plugins),
            ),
            (
                "Keyboard shortcuts",
                "Search the command palette and see available shortcuts.",
                Shortcuts,
            ),
        ],
    },
];

impl Features {
    fn matches(&self, query: &str) -> Vec<(&'static Category, Vec<usize>)> {
        CATEGORIES
            .iter()
            .filter(|group| self.category.is_none_or(|name| name == group.title))
            .filter_map(|group| {
                let matches: Vec<_> = group
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(index, (name, summary, _))| {
                        let text = format!("{} {name} {summary}", group.title).to_lowercase();
                        query
                            .split_whitespace()
                            .all(|word| text.contains(word))
                            .then_some(index)
                    })
                    .collect();
                (!matches.is_empty()).then_some((group, matches))
            })
            .collect()
    }
}

impl App {
    fn launch_feature(&mut self, destination: Destination) {
        match destination {
            Example(section) => self.open_editor_tour(Some(section)),
            Tool(page) => self.page = page,
            Settings(section) => {
                self.settings_state.search.clear();
                self.settings_section = section;
                self.page = Page::Settings;
            }
            Study(tab) => {
                self.learning.tab = tab;
                self.page = Page::Learning;
            }
            RecallTab(tab) => {
                self.intelligence.tab = tab;
                self.page = Page::Study;
            }
            Templates => self.page = Page::Templates,
            Glossary => self.page = Page::Glossary,
            Handwriting => self.page = Page::Handwriting,
            Shortcuts => self.open_palette(false),
        }
    }

    pub fn feature_gallery(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width().min(1180.);
        let offset = (ui.available_width() - width) * 0.5;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            ui.add_space(offset);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.x = 10.;
                self.feature_contents(ui);
            });
        });
    }

    fn feature_contents(&mut self, ui: &mut egui::Ui) {
        let compact = ui.available_width() < 640.;
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::display(
                "Explore Flow State",
                if compact { 28. } else { 38. },
            ));
            if ui.button("Editor tour").clicked() {
                self.open_editor_tour(None);
            }
        });
        ui.add_space(6.);
        let search = ui.add(
            widgets::field(&mut self.features.query)
                .hint_text("Search features and examples")
                .desired_width(f32::INFINITY),
        );
        let mut reset = search.changed();
        ui.horizontal_wrapped(|ui| {
            reset |= ui
                .selectable_value(&mut self.features.category, None, "All")
                .changed();
            for group in CATEGORIES {
                reset |= ui
                    .selectable_value(&mut self.features.category, Some(group.title), group.title)
                    .changed();
            }
        });
        ui.separator();
        let groups = self.features.matches(&self.features.query.to_lowercase());
        let mut launch = None;
        if search.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter))
            && let Some((group, ids)) = groups.first()
        {
            launch = Some(group.items[ids[0]].2);
        }
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("features")
            .auto_shrink([false, false]);
        if reset {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            if groups.is_empty() {
                ui.label("No matching features.");
                if ui.button("Clear filters").clicked() {
                    self.features = Default::default();
                }
            }
            let count = ((ui.available_width() / 313.) as usize).clamp(1, 3);
            for (group, ids) in groups {
                ui.add_space(8.);
                theme::tracking(ui, &group.title.to_uppercase(), 11., 1.15);
                for row in ids.chunks(count) {
                    ui.columns(count, |columns| {
                        for (ui, &index) in columns.iter_mut().zip(row) {
                            let (name, summary, dest) = group.items[index];
                            ui.push_id(name, |ui| {
                                theme::card(ui, 14).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(theme::display(name, 18.));
                                    ui.vertical(|ui| {
                                        ui.set_min_height(50.);
                                        ui.label(RichText::new(summary).weak());
                                    });
                                    let verb = if matches!(dest, Example(_)) {
                                        "Try it"
                                    } else {
                                        "Open"
                                    };
                                    if ui.link(format!("{verb} →")).on_hover_text(name).clicked()
                                    {
                                        launch = Some(dest);
                                    }
                                });
                            });
                        }
                    });
                }
                ui.add_space(10.);
            }
        });
        if let Some(destination) = launch {
            self.launch_feature(destination);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use egui_kittest::{Harness, kittest::Queryable};
    use std::time::{Duration, Instant};

    #[test]
    fn every_example_points_to_a_unique_tour_heading() {
        let doc = Document::parse(include_str!("../assets/editor-tour.md"));
        for group in CATEGORIES {
            for (_, _, dest) in group.items {
                if let Example(section) = dest {
                    assert_eq!(
                        doc.headings()
                            .filter(|(_, _, title)| title == section)
                            .count(),
                        1,
                        "{section}"
                    );
                }
            }
        }
    }

    #[test]
    fn search_opens_the_right_example_and_back_preserves_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        let mut ui = Harness::builder()
            .with_size(egui::vec2(1100., 760.))
            .build_eframe(|cc| App::new(cc, dir.path().join("features.db")));
        let start = Instant::now();
        while !ui.state().ready {
            assert!(start.elapsed() < Duration::from_secs(5));
            ui.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        ui.state_mut().open_note(0);
        ui.state_mut().editor.content = "## My own note".into();
        ui.state_mut().reader.collapsed.insert(1);
        ui.step();
        ui.state_mut().page = Page::Features;
        ui.step();
        ui.step();
        ui.get_by_label("Math").click();
        ui.step();
        ui.state_mut().features.query = "vector fields".into();
        ui.step();
        ui.step();
        ui.get_by_label("Try it →").click();
        ui.step();
        assert_eq!(ui.state().page, Page::Tour);
        for _ in 0..25 {
            ui.step();
        }
        assert!(ui.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.job.text == "Vector fields" && t.pos.y >= s.clip_rect.top() - 1. && t.pos.y < 190.)));
        ui.state_mut().go_back();
        ui.step();
        assert_eq!(ui.state().page, Page::Features);
        assert_eq!(ui.state().features.query, "vector fields");
        ui.state_mut().go_back();
        ui.step();
        assert_eq!(ui.state().page, Page::Notes);
        assert!(ui.state().reader.editing);
        assert!(ui.state().reader.collapsed.contains(&1));
        assert_eq!(ui.state().editor.content, "## My own note");
    }
}
