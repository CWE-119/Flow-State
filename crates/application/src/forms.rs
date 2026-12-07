use crate::Command;
use focusflow_domain::{
    Reminder, Task,
    study::{Project, Reading},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormKind {
    Task,
    Reminder,
    Project,
    Reading,
    Card,
    Folder,
}

/// Submission snapshots let the UI preserve typing performed while a save is pending.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Task(Task),
    Reminder(Reminder),
    Project(Project),
    Reading(Reading),
    Card {
        question: String,
        answer: String,
        note_id: Option<i64>,
    },
    Folder {
        name: String,
        parent: Option<i64>,
    },
}
impl Form {
    pub fn kind(&self) -> FormKind {
        match self {
            Self::Task(_) => FormKind::Task,
            Self::Reminder(_) => FormKind::Reminder,
            Self::Project(_) => FormKind::Project,
            Self::Reading(_) => FormKind::Reading,
            Self::Card { .. } => FormKind::Card,
            Self::Folder { .. } => FormKind::Folder,
        }
    }
    pub(crate) fn command(&self) -> Command {
        match self.clone() {
            Self::Task(v) => Command::SaveTask(v),
            Self::Reminder(v) => Command::SaveReminder(v),
            Self::Project(v) => Command::SaveProject(v),
            Self::Reading(v) => Command::SaveReading(v),
            Self::Card {
                question,
                answer,
                note_id,
            } => Command::CreateCard {
                question,
                answer,
                note_id,
            },
            Self::Folder { name, parent } => Command::CreateFolder { name, parent },
        }
    }
}
