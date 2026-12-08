use crate::app::App;
use focusflow_application::{Command, Form};
use focusflow_domain::{
    Reminder, Task, TaskCategory,
    study::{Project, Reading},
};
impl App {
    pub fn submit_form(&mut self, form: Form) {
        self.info("Saving…");
        if self.pending_forms.insert(form.kind())
            && self
                .worker
                .commands
                .send(Command::SubmitForm(form.clone()))
                .is_err()
        {
            self.pending_forms.remove(&form.kind());
            self.fail("Workspace worker stopped. Your form has been kept; restart the app before retrying.");
        }
    }
    pub fn form_saved(&mut self, form: Form) {
        self.pending_forms.remove(&form.kind());
        match form {
            Form::Task(value) if self.task == value => {
                self.task = Task::default();
            }
            Form::QuickTask { title, .. } if self.dashboard.quick_task == title => {
                self.dashboard.quick_task.clear();
            }
            Form::TaskCategory(value) if self.task_ui.category == value => {
                self.task_ui.category = TaskCategory::default();
            }
            Form::Reminder(value) if self.reminder == value => {
                self.reminder = Reminder::default();
                self.reminder_open = false;
            }
            Form::Project(value) if self.learning.project == value => {
                self.learning.selected = value.id;
                self.send(Command::ProjectNotes(self.learning.selected.clone()));
                self.learning.project = Project::default();
            }
            Form::Reading(value) => {
                self.learning.citation_lookup.saved(&value);
                let mut current = self.learning.reading.clone();
                current.workspace_id = self.learning.selected.clone();
                if current == value {
                    self.learning.reading = Reading::default();
                }
            }
            Form::MoveStudyBlock(value) if self.learning.block_move.as_ref() == Some(&value) => {
                self.learning.block_move = None;
            }
            Form::Card {
                question, answer, ..
            } if self.question == question && self.answer == answer => {
                self.question.clear();
                self.answer.clear();
            }
            Form::RecallCard(card)
                if card.id.is_empty()
                    && self.question == card.question
                    && self.answer == card.answer =>
            {
                self.question.clear();
                self.answer.clear();
            }
            Form::RecallCard(card) if self.learning.card_edit.as_ref() == Some(&card) => {
                self.learning.card_edit = None;
            }
            Form::Folder { name, parent } => self.explorer.folder_saved(&name, parent),
            Form::EditFolder(folder) => self.explorer.edit_saved(&folder),
            Form::Glossary(term) if self.glossary.draft == term => {
                self.glossary.draft = Default::default()
            }
            Form::Setting { key, value } if key == crate::vim::SETTING => {
                if let Err(error) = self.reader.vim.restore(&value) {
                    self.fail(error);
                    return;
                }
            }
            _ => {}
        }
        self.info("Saved locally");
    }
}
