use crate::Command;
use focusflow_domain::{
    Card, Folder, GlossaryTerm, Reminder, Task, TaskCategory,
    study::{MoveStudyBlock, Project, Reading, StudyAvailability},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormKind {
    Task,
    QuickTask,
    TaskCategory,
    Reminder,
    Project,
    Reading,
    MoveStudyBlock,
    StudyAvailability,
    Card,
    Folder,
    EditFolder,
    Glossary,
    Setting,
}

/// Submission snapshots let the UI preserve typing performed while a save is pending.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Task(Task),
    QuickTask {
        title: String,
        category_id: Option<String>,
    },
    TaskCategory(TaskCategory),
    Reminder(Reminder),
    Project(Project),
    Reading(Reading),
    MoveStudyBlock(MoveStudyBlock),
    StudyAvailability {
        expected: StudyAvailability,
        value: StudyAvailability,
    },
    Card {
        question: String,
        answer: String,
        note_id: Option<i64>,
    },
    RecallCard(Card),
    Folder {
        name: String,
        parent: Option<i64>,
    },
    EditFolder(Folder),
    Glossary(GlossaryTerm),
    Setting {
        key: String,
        value: String,
    },
}
impl Form {
    pub fn kind(&self) -> FormKind {
        match self {
            Self::Task(_) => FormKind::Task,
            Self::QuickTask { .. } => FormKind::QuickTask,
            Self::TaskCategory(_) => FormKind::TaskCategory,
            Self::Reminder(_) => FormKind::Reminder,
            Self::Project(_) => FormKind::Project,
            Self::Reading(_) => FormKind::Reading,
            Self::MoveStudyBlock(_) => FormKind::MoveStudyBlock,
            Self::StudyAvailability { .. } => FormKind::StudyAvailability,
            Self::Card { .. } | Self::RecallCard(_) => FormKind::Card,
            Self::Folder { .. } => FormKind::Folder,
            Self::EditFolder(_) => FormKind::EditFolder,
            Self::Glossary(_) => FormKind::Glossary,
            Self::Setting { .. } => FormKind::Setting,
        }
    }
    pub(crate) fn command(&self) -> Command {
        match self.clone() {
            Self::Task(v) => Command::EditTask(v),
            Self::QuickTask { title, category_id } => Command::SaveTask(Task {
                title,
                category_id,
                ..Task::default()
            }),
            Self::TaskCategory(category) => Command::SaveTaskCategory(category),
            Self::Reminder(v) => Command::EditReminder(v),
            Self::Project(v) => Command::SaveProject(v),
            Self::Reading(v) => Command::SaveReading(v),
            Self::MoveStudyBlock(v) => Command::MoveStudyBlock(v),
            Self::StudyAvailability { expected, value } => {
                Command::SaveStudyAvailability { expected, value }
            }
            Self::Card {
                question,
                answer,
                note_id,
            } => Command::CreateCard {
                question,
                answer,
                note_id,
            },
            Self::RecallCard(card) => Command::SaveCard(card),
            Self::Folder { name, parent } => Command::CreateFolder { name, parent },
            Self::EditFolder(folder) => Command::UpdateFolder(folder),
            Self::Glossary(term) => Command::SaveGlossaryTerm(term),
            Self::Setting { key, value } => Command::SetSetting { key, value },
        }
    }
}
