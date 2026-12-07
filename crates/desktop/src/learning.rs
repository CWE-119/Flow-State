use crate::{
    app::{App, Page},
    theme,
};
use eframe::egui::{self, RichText};
use focusflow_application::Command;
use focusflow_domain::study::{Project, Reading};
#[derive(Default)]
pub struct Learning {
    pub selected: String,
    pub project: Project,
    pub reading: Reading,
    pub plan_title: String,
    pub plan_end: String,
    pub plan_minutes: i64,
    pub daily_budget: i64,
    pub note_ids: Vec<i64>,
    pub tab: usize,
}
impl App {
    pub fn learning_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("Study & research");
        ui.label("Connect your sources, notes, deadlines, practice, and focused work.");
        ui.horizontal(|ui| {
            for (i, name) in ["Workspaces", "Study plan", "Reading & sources", "Progress"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.learning.tab, i, *name);
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for p in self.workspace.projects.clone() {
                if ui
                    .selectable_value(&mut self.learning.selected, p.id.clone(), &p.name)
                    .clicked()
                {
                    self.send(Command::ProjectNotes(p.id));
                }
            }
        });
        ui.add_space(12.);
        egui::ScrollArea::vertical().show(ui,|ui|{
            match self.learning.tab {
                0=>{
                    ui.collapsing("Create or edit a workspace",|ui|{
                        ui.add(egui::TextEdit::singleline(&mut self.learning.project.name).hint_text("Course, research topic, or engineering project"));
                        if self.learning.project.kind.is_empty(){self.learning.project.kind="course".into();}
                        egui::ComboBox::from_id_salt("project_kind").selected_text(&self.learning.project.kind).show_ui(ui,|ui|{for kind in ["course","research","engineering"]{ui.selectable_value(&mut self.learning.project.kind,kind.into(),kind);}});
                        ui.add(egui::TextEdit::multiline(&mut self.learning.project.description).desired_rows(3).hint_text("Learning goals, research questions, or project outcomes"));
                        if ui.button("Save workspace").clicked(){if self.learning.project.id.is_empty(){self.learning.project.id=uuid::Uuid::new_v4().to_string();}self.submit_form(focusflow_application::Form::Project(self.learning.project.clone()));}
                    });
                    if let Some(project)=self.workspace.projects.iter().find(|p|p.id==self.learning.selected).cloned(){
                        ui.add_space(18.);ui.heading(&project.name);ui.label(&project.description);if ui.button("Edit workspace").clicked(){self.learning.project=project;}
                        if self.has_editor&&self.editor.id!=0&&ui.button(format!("Link current note: {}",self.editor.title)).clicked(){self.send(Command::LinkNote{workspace:self.learning.selected.clone(),note:self.editor.id});self.send(Command::ProjectNotes(self.learning.selected.clone()));}
                        ui.heading("Connected notes");for id in self.learning.note_ids.clone(){if let Some(n)=self.workspace.notes.iter().find(|n|n.id==id).cloned()&& ui.link(&n.title).clicked(){self.open_note(id);}}
                        ui.add_space(12.);ui.label("Use source-linked notes for derivations, experiment logs, design decisions, and literature synthesis.");
                    }else{ui.label("Create or select a workspace to organize your learning.");}
                },
                1=>{
                    ui.heading("Plan backwards from a deadline");ui.label("Existing unfinished blocks across all workspaces count against your daily budget.");
                    if self.learning.plan_minutes==0{self.learning.plan_minutes=120;}
if self.learning.daily_budget==0{self.learning.daily_budget=60;}
                    ui.text_edit_singleline(&mut self.learning.plan_title);ui.add(egui::TextEdit::singleline(&mut self.learning.plan_end).hint_text("Deadline: YYYY-MM-DD"));
                    ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut self.learning.plan_minutes).range(1..=60000).suffix(" minutes total"));ui.add(egui::DragValue::new(&mut self.learning.daily_budget).range(15..=480).suffix(" minutes/day"));});
                    ui.collapsing("Use an imported deadline",|ui|{for d in self.workspace.deadlines.clone(){if ui.button(&d.title).clicked(){self.learning.plan_title=d.title.clone();self.learning.plan_end=d.due_at().map(|t|t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default();}}});
                    if ui.add_enabled(!self.learning.selected.is_empty(),egui::Button::new("Generate study blocks")).clicked(){self.send(Command::PlanStudy{workspace:self.learning.selected.clone(),deadline_id:None,title:self.learning.plan_title.clone(),end:self.learning.plan_end.clone(),minutes:self.learning.plan_minutes,budget:self.learning.daily_budget});}
                    ui.separator();for step in self.workspace.study_steps.clone().into_iter().filter(|s|self.learning.selected.is_empty()||s.workspace_id==self.learning.selected).collect::<Vec<_>>(){let mut done=step.completed;ui.horizontal(|ui|{if ui.checkbox(&mut done,format!("{} · {} · {} min",step.date,step.title,step.minutes)).changed(){self.send(Command::CompleteStep{id:step.id.clone(),completed:done});}
if ui.add_enabled(!self.session_saving && self.timer_started.is_none() && self.timer_elapsed.is_zero(), egui::Button::new("Focus")).on_hover_text("Save or reset any existing session before starting a different study block").clicked(){self.timer_workspace=Some(step.workspace_id.clone());self.page=Page::Home;self.timer_started=Some(std::time::Instant::now());}});}
                },
                2=>{
                    ui.heading("Reading & sources");ui.label("Keep the original source beside your notes. DOI links can use https://doi.org/…");
                    ui.add(egui::TextEdit::singleline(&mut self.learning.reading.title).hint_text("Paper, textbook chapter, specification, or tutorial"));
                    ui.add(egui::TextEdit::singleline(&mut self.learning.reading.url).hint_text("Source URL / DOI URL"));
                    if ui.add_enabled(!self.learning.selected.is_empty(),egui::Button::new("Add reading")).clicked(){let mut r=self.learning.reading.clone();r.workspace_id=self.learning.selected.clone();self.submit_form(focusflow_application::Form::Reading(r));}
                    ui.separator();for mut reading in self.workspace.readings.clone().into_iter().filter(|r|self.learning.selected.is_empty()||r.workspace_id==self.learning.selected).collect::<Vec<_>>(){theme::card(ui,12).show(ui,|ui|{ui.horizontal(|ui|{if ui.checkbox(&mut reading.completed,&reading.title).changed(){self.send(Command::SaveReading(reading.clone()));}ui.hyperlink_to("Open source",&reading.url);if ui.add_enabled(self.can_replace_editor(),egui::Button::new("Take notes")).clicked(){self.open_note(0);self.editor.title=reading.title.clone();self.editor.content=format!("Source: {}\n\n## Key ideas\n\n## Evidence and page references\n\n## Questions\n\n## My synthesis\n",reading.url);self.changed();}});});}
                },
                _=>{
                    let steps:Vec<_>=self.workspace.study_steps.iter().filter(|s|self.learning.selected.is_empty()||s.workspace_id==self.learning.selected).collect();
                    let planned:i64=steps.iter().map(|s|s.minutes).sum();let completed:i64=steps.iter().filter(|s|s.completed).map(|s|s.minutes).sum();
                    ui.heading("Learning progress");
                    if !self.learning.selected.is_empty() { ui.label(format!("{} measured focus minutes in this workspace", self.workspace.project_minutes.get(&self.learning.selected).copied().unwrap_or(0))); }ui.label(theme::display(format!("{completed} / {planned} min"),36.));ui.label("Planned blocks marked complete");ui.add(egui::ProgressBar::new(if planned>0{completed as f32/planned as f32}else{0.}));
                    ui.add_space(16.);ui.label(RichText::new(format!("{} focused minutes · {} recorded sessions",self.workspace.focus_minutes,self.workspace.sessions)).size(20.));
                    ui.label("Focus time is measured separately from completed plans and recall reviews. Marking a block complete does not invent a focus session.");
                    if ui.button("Review recall cards").clicked(){self.page=Page::Study;}
                }
            }
        });
    }
    pub fn graph_view(&mut self, ui: &mut egui::Ui) {
        ui.label("Connected notes · Click a node to open it");
        // Bound layout cost; full-text search remains available for the whole library.
        let notes: Vec<_> = self.workspace.notes.iter().take(200).cloned().collect();
        if self.workspace.notes.len() > notes.len() {
            ui.label("Showing the first 200 notes. Use note search to navigate the full library.");
        }
        let titles: std::collections::HashMap<_, _> = notes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.title.to_lowercase(), i))
            .collect();
        let (response, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        let rect = response.rect;
        let radius = rect.width().min(rect.height()) * 0.36;
        let positions: Vec<_> = notes
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let angle = i as f32 / notes.len().max(1) as f32 * std::f32::consts::TAU;
                rect.center() + egui::vec2(angle.cos() * radius, angle.sin() * radius)
            })
            .collect();
        for (i, n) in notes.iter().enumerate() {
            for target in focusflow_domain::study::wiki_targets(&n.content) {
                if let Some(&j) = titles.get(&target.to_lowercase())
                    && i != j
                {
                    painter.line_segment(
                        [positions[i], positions[j]],
                        egui::Stroke::new(
                            1.0_f32,
                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                        ),
                    );
                }
            }
        }
        for (i, n) in notes.iter().enumerate() {
            let p = positions[i];
            let color = ui.visuals().hyperlink_color;
            painter.circle_filled(p, 7., color);
            painter.text(
                p + egui::vec2(0., 13.),
                egui::Align2::CENTER_TOP,
                &n.title,
                egui::FontId::proportional(12.),
                ui.visuals().text_color(),
            );
            if ui
                .interact(
                    egui::Rect::from_center_size(p, egui::vec2(90., 40.)),
                    egui::Id::new(("graph", n.id)),
                    egui::Sense::click(),
                )
                .clicked()
            {
                self.open_note(n.id);
            }
        }
        if notes.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Create notes and connect them with [[Note title]]",
                egui::FontId::proportional(16.),
                ui.visuals().weak_text_color(),
            );
        }
    }
}
