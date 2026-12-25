use crate::{
    app::{App, Page},
    theme,
};
use eframe::egui::{self, Align, Layout, RichText};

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
        "Study & Academic Planner",
        "Create course/research workspaces, protect sleep and recurring fixed commitments, estimate syllabus workload, generate adaptive clock-slotted routines, and clear Knowledge Debt with a realistic daily budget.",
    ),
    (
        Page::Study,
        "Learning Intelligence",
        "Drill SM-2 flashcards, structured multi-type questions (MCQ, numeric, short answer, proof), FSRS-decayed concept mastery, automatic Mistake Journal entries, and a cycle-safe prerequisite dependency graph.",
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

/// Longer answers, folded until asked for.
const TOPICS: [(&str, &[&str]); 7] = [
    (
        "Links, equations and code",
        &[
            "Link notes with [[Note title]] or a folder path. Right-click a note in Explorer to open a reference beside it.",
            "Write inline math as $x^2$ or \\(x^2\\) and display math in $$ or \\[ \\] blocks. Use ∑ to insert LaTeX. The step checker flags possible slips and Why? shows the numbers.",
            "Select Visualize under an equation to graph it: each letter gets a slider, and Keep in note writes the graph below. A table of numbers offers Plot & fit.",
            "Add a plot block for curves, sliders, calculus, vector fields or 3D surfaces. Run code with an installed interpreter using the Run button. Note → Export saves LaTeX or PDF.",
        ],
    ),
    (
        "Page design, embeds and queries",
        &[
            "Settings → Notes sets the typeface, paper colour, pattern, grain, numbered headings and table style. The grid button above an open note, or Ctrl/Cmd+G, drops down the presets and papers. Paper covers the whole Preview; Edit stays plain.",
            "Write ==highlight==, #tag, [!tip]- for a folded callout and [!side] for a margin note. Properties go between --- lines at the top of a note.",
            "![[Note#Heading]] on its own line shows that section. A notes block lists notes as a table, list or board. A question block checks your answer on this device.",
            "Point at a paragraph and select the ? beside it to ask the AI tutor about it.",
        ],
    ),
    (
        "Diagrams and engineering drawings",
        &[
            "Fenced blocks draw without a browser or TeX: circuitikz, tikz, geometry, network, schemdraw, wavedrom, svg, mermaid, and dbml. Insert lists a starting example for each.",
            "Double-click any circuitikz, tikz, geometry, or network diagram in Preview to edit it in place.",
            "Press W to wire. Click two pins or drag between them. Space changes the bend, Shift continues a run. End on a wire to make a junction. Crossings stay separate.",
            "Press V to select. Move a device with its leads or drag a handle to reconnect. R rotates, arrows nudge, Ctrl/Cmd+D duplicates, F fits. Adjust pin attraction in Snap and choose the grid and label visibility in View.",
            "Drag a box or Shift-click to select several parts. Copy, cut, paste, duplicate, rotate and move work on the group. Check finds wiring problems and solves the DC voltages and currents.",
            "Templates includes diagram examples and TeX import. Export copies an image or source and saves SVG, PNG, TeX, or PDF with a local converter.",
            "A schemdraw block is read, never run. Render with Python runs it with the real package when python3 and schemdraw are installed.",
        ],
    ),
    (
        "CAD models (OpenSCAD)",
        &[
            "An openscad block becomes a 3D part: drag to turn it, pinch or Ctrl+scroll to zoom, double-click to reset. Top-level numbers with a // [min:max] comment become sliders; Apply to note writes the values back.",
            "The panel shows the size, volume and mass for the material in a // material: line or a density = … variable (g/cm³). Save STL… and Save drawing… export the part; Render with OpenSCAD builds the exact mesh when OpenSCAD is installed.",
            "Start one from Insert (OpenSCAD part), or choose Templates, then New engineering project.",
        ],
    ),
    (
        "Linter, completion and plugins",
        &[
            "Press Ctrl/Cmd+Shift+M to open the 8-category Problems panel (Markdown, LaTeX, TikZ, CircuiTikZ, Code, References, Knowledge lifecycle, Accessibility).",
            "Press Tab to accept offline inline completions (wiki links, citations, LaTeX, diagram syntax, glossary), Esc to dismiss, or Ctrl+Space for AI continuation.",
            "Open More → Plugins to toggle heavy built-in feature modules (CAD, Plots, Diagrams, AI, Linter, Learning Intelligence, Academic Planner) or pick a preset.",
        ],
    ),
    (
        "Block actions and Vim",
        &[
            "In Edit, type / on a blank line to insert a block. Drag the six dots beside a block to move it. Click them to copy, duplicate or draft a recall card.",
            "Alt+Up and Alt+Down move a block. Alt+Shift+Down duplicates it. F1 lists the commands.",
            "Enable Vim in Settings under Editor and save your bindings. With the default keys, i starts typing, Esc returns to Normal, and ciw replaces the current word. Ctrl/Cmd+E switches to Preview.",
        ],
    ),
    (
        "Backups and privacy",
        &[
            "Everything stays in one database on this device. Share & backups exports encrypted copies and compares them with a private GitHub repository when you ask.",
            "Settings → Updates & data can keep every note as a Markdown file in a folder you choose and follow changes made there. Storage shows what the workspace takes up and clears old versions.",
            "AI runs offline unless you choose another connection. The assistant shows what it would send before you send it.",
        ],
    ),
];

impl App {
    pub fn help(&mut self, ui: &mut egui::Ui) {
        let mut navigate = None;
        ui.heading("Help");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Explore features").clicked() {
                navigate = Some(Page::Features);
            }
            if ui.button("Editor tour").clicked() {
                self.open_editor_tour(None);
            }
            if ui.button("Commands & shortcuts").clicked() {
                self.open_palette(false);
            }
        });
        ui.add_space(8.);
        egui::ScrollArea::vertical()
            .id_salt("help-page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let columns = if ui.available_width() < 760. { 1 } else { 2 };
                let gap = 12.;
                let width = ((ui.available_width().min(1180.) - gap * (columns - 1) as f32)
                    / columns as f32)
                    .floor();
                for row in WORKFLOWS.chunks(columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (page, label, description) in row {
                            ui.allocate_ui_with_layout(
                                egui::vec2(width, 0.),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    theme::card(ui, 14).show(ui, |ui| {
                                        ui.set_width(width - 30.);
                                        ui.set_min_height(if columns == 1 { 0. } else { 112. });
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(*label).strong().size(15.));
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if crate::widgets::small_button(ui, "Open")
                                                        .on_hover_text(format!("Open {label}"))
                                                        .clicked()
                                                    {
                                                        navigate = Some(*page);
                                                    }
                                                },
                                            );
                                        });
                                        ui.label(RichText::new(*description).weak());
                                    });
                                },
                            );
                        }
                    });
                    ui.add_space(4.);
                }
                ui.set_max_width(ui.available_width().min(1180.));
                ui.add_space(10.);
                theme::tracking(ui, "IN DETAIL", 11., 1.1);
                for (title, lines) in TOPICS {
                    ui.collapsing(title, |ui| {
                        for line in lines {
                            ui.label(*line);
                        }
                    });
                }
                ui.add_space(14.);
                theme::tracking(ui, "SHORTCUTS", 11., 1.1);
                let shortcuts = crate::shortcuts::table(ui.ctx());
                let per_row = if columns == 1 { 1 } else { 2 };
                egui::Grid::new("help-shortcuts")
                    .num_columns(per_row * 2)
                    .spacing([28., 6.])
                    .show(ui, |ui| {
                        for (index, (label, keys)) in shortcuts.iter().enumerate() {
                            ui.label(RichText::new(keys).monospace().small());
                            ui.label(*label);
                            if (index + 1) % per_row == 0 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(24.);
            });
        if let Some(page) = navigate {
            self.page = page;
        }
    }
}
