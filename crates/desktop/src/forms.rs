use crate::app::App;
use focusflow_application::{Command, Form};
use focusflow_domain::{
    Reminder, Task,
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
                self.task = Task {
                    priority: "medium".into(),
                    repeat_type: "none".into(),
                    ..Default::default()
                }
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
                let mut current = self.learning.reading.clone();
                current.workspace_id = self.learning.selected.clone();
                if current == value {
                    self.learning.reading = Reading::default();
                }
            }
            Form::Card {
                question, answer, ..
            } if self.question == question && self.answer == answer => {
                self.question.clear();
                self.answer.clear();
            }
            Form::Folder(value) if self.folder_name == value => self.folder_name.clear(),
            _ => {}
        }
        self.info("Saved locally");
    }
}
