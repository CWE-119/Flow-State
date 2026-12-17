use crate::app::{App, Page};
use eframe::egui;

const WORKFLOWS: [(Page, &str, &str); 6] = [
    (
        Page::Home,
        "Focus",
        "Start the timer and capture a task. Expand Tasks or Reminders to work through the list. Select a date in Activity to see its deadlines, reminders, and sessions.",
    ),
    (
        Page::Notes,
        "Notes",
        "Open a note in Preview. Choose Edit or press Ctrl/Cmd+E to write. Wide windows show the Markdown and its live preview together. Use Split or Ctrl/Cmd+Shift+E while editing to switch layouts. On smaller windows, Edit and Preview share one pane. Press F1 and search for editor tour to try a worked example.",
    ),
    (
        Page::Learning,
        "Study",
        "Create a course or research workspace and link a deadline, note, or reading. Generate study blocks within your daily budget and start a focus session from the plan.",
    ),
    (
        Page::Study,
        "Recall",
        "Create cards from a saved note or the glossary. Reveal the answer before grading your recall. Flow State schedules the next review from that grade.",
    ),
    (
        Page::Canvas,
        "Canvas",
        "Use D for ink, E for the eraser, T for text, and V for selection. Shift-click several objects to move or transform them together. Export a PNG, SVG, or editable board.",
    ),
    (
        Page::Sharing,
        "Sharing and backup",
        "Export selected notes to send to someone else. Use an encrypted portable backup to move a full workspace or preview a React backup before restoring.",
    ),
];

impl App {
    pub fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let mut open = true;
        let mut navigate = None;
        let mut commands = false;
        egui::Window::new("Flow State help")
            .open(&mut open)
            .default_width(520.)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Explore features").clicked() {
                        navigate = Some(Page::Features);
                    }
                    commands = ui.button("Commands & shortcuts").clicked();
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(440.)
                    .show(ui, |ui| {
                        for (page, label, description) in WORKFLOWS {
                            ui.horizontal(|ui| {
                                ui.strong(label);
                                if ui
                                    .small_button("Open")
                                    .on_hover_text(format!("Open {label}"))
                                    .clicked()
                                {
                                    navigate = Some(page);
                                }
                            });
                            ui.label(description);
                            if page == Page::Notes {
                                ui.collapsing("Links, equations and code", |ui| {
                                    ui.label("Link notes with [[Note title]] or a folder path. Right-click a note in Explorer to open a reference beside it.");
                                    ui.label("Write inline math as $x^2$ or \\(x^2\\) and display math in $$ or \\[ \\] blocks. Use ∑ to insert LaTeX. The step checker flags possible slips and Why? shows the numbers.");
                                    ui.label("Explore interactive graphs in More → Features → Math. Add a plot block for curves, sliders, calculus, vector fields or 3D surfaces. Run code with an installed interpreter using the Run button. Note → Export saves LaTeX or PDF.");
                                });
                                ui.collapsing("Diagrams and engineering drawings", |ui| {
                                    ui.label("Fenced blocks draw without a browser or TeX: circuitikz circuits, schemdraw circuits, wavedrom timing diagrams and bit fields, svg, mermaid and dbml. Insert lists a starting example for each.");
                                    ui.label("A schemdraw block is read, never run. Render with Python runs it with the real package when python3 and schemdraw are installed.");
                                });
                                ui.collapsing("CAD models (OpenSCAD)", |ui| {
                                    ui.label("An openscad block becomes a 3D part: drag to turn it, pinch or Ctrl+scroll to zoom, double-click to reset. Top-level numbers with a // [min:max] comment become sliders; Apply to note writes the values back.");
                                    ui.label("The panel shows the size, volume and mass for the material in a // material: line or a density = … variable (g/cm³). Save STL… and Save drawing… export the part; Render with OpenSCAD builds the exact mesh when OpenSCAD is installed.");
                                    ui.label("Start one from Insert (OpenSCAD part), or choose New from template, then New engineering project.");
                                });
                                ui.collapsing("Block actions and Vim", |ui| {
                                    ui.label("In Edit, type / on a blank line to insert a block. Drag the six dots beside a block to move it. Click them to copy, duplicate or draft a recall card.");
                                    ui.label("Alt+Up and Alt+Down move a block. Alt+Shift+Down duplicates it. F1 lists the commands.");
                                    ui.label("Enable Vim in Settings under Editor and save your bindings. With the default keys, i starts typing, Esc returns to Normal, and ciw replaces the current word. Ctrl/Cmd+E switches to Preview.");
                                });
                            }
                            ui.add_space(8.);
                        }
                    });
            });
        self.help_open = open && !commands && navigate.is_none();
        if commands {
            self.open_palette(false);
        }
        if let Some(page) = navigate {
            self.page = page;
        }
    }
}
