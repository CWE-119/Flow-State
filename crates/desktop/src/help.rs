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
        "Use Explorer to organize notes into folders. Open a note to read it and choose Edit for its Markdown source. Link related notes with [[Note title]], or use a folder path when titles repeat. Write equations as $x^2$ or $$ blocks; ∑ in the toolbar inserts LaTeX templates, and a preview appears while the cursor is inside an equation. Runs of display equations are step-checked: a slip gets a hint under it, and Why? shows the numbers. Fenced Python, JavaScript or Bash code gets a Run button, a ```plot block draws y = … curves, and Note → Export saves LaTeX or PDF. Right-click a note to open it beside the current one.",
    ),
    (
        Page::Learning,
        "Study",
        "Create a course or research workspace and link a deadline, note, or reading. Generate study blocks within your daily budget and start a focus session from the plan.",
    ),
    (
        Page::Study,
        "Recall",
        "Create cards from a saved note or the glossary. Reveal the answer before grading your recall. FocusFlow schedules the next review from that grade.",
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
        egui::Window::new("FocusFlow help")
            .open(&mut open)
            .default_width(520.)
            .show(ctx, |ui| {
                commands = ui.button("Commands & shortcuts").clicked();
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
