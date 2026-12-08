use super::*;
use chrono::{Datelike, Days, Months};
use rusqlite::{Row, TransactionBehavior};

const TASK_COLUMNS: &str = "
    id, title, COALESCE(completed,0), COALESCE(priority,'medium'), COALESCE(dueDate,''),
    COALESCE(repeatType,'none'), COALESCE(repeatInterval,1), repeatDays, repeatLimit,
    COALESCE(repeatCount,0), COALESCE(repeatEndDate,''),
    (SELECT id FROM categories WHERE id=todos.categoryId)";

fn task(row: &Row<'_>) -> rusqlite::Result<Task> {
    let days: Option<String> = row.get(7)?;
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        completed: row.get(2)?,
        priority: row.get(3)?,
        due_date: row.get(4)?,
        repeat_type: row.get(5)?,
        repeat_interval: u32::try_from(row.get::<_, i64>(6)?).unwrap_or(1).max(1),
        repeat_days: days
            .and_then(|days| serde_json::from_str(&days).ok())
            .unwrap_or_default(),
        repeat_limit: row
            .get::<_, Option<i64>>(8)?
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0),
        repeat_count: u32::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
        repeat_end_date: row.get(10)?,
        category_id: row.get(11)?,
    })
}

pub(super) fn initialize(tx: &Transaction<'_>) -> Result<()> {
    // Recognize the React migration marker so intentionally deleted defaults stay deleted.
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_todos_categoryId ON todos(categoryId);
         INSERT OR IGNORE INTO categories(id,name,color)
           SELECT 'cat-work','Work','#5ca8e0'
           WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE id='004_task_categories')
           UNION ALL
           SELECT 'cat-personal','Personal','#9b7ed9'
           WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE id='004_task_categories')
           UNION ALL
           SELECT 'cat-study','Study','#e09746'
           WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE id='004_task_categories');
         INSERT OR IGNORE INTO schema_migrations(id) VALUES ('004_task_categories');",
    )?;
    Ok(())
}

impl Store {
    pub(super) fn task_list(&self) -> Result<Vec<Task>> {
        Ok(self
            .db
            .prepare(&format!(
                "SELECT {TASK_COLUMNS} FROM todos ORDER BY completed, COALESCE(dueDate,'')='', dueDate, CASE priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END, id DESC"
            ))?
            .query_map([], task)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn task_categories(&self) -> Result<Vec<TaskCategory>> {
        Ok(self.db.prepare(
            "SELECT id,name,color FROM categories ORDER BY
             CASE id WHEN 'cat-work' THEN 0 WHEN 'cat-personal' THEN 1 WHEN 'cat-study' THEN 2 ELSE 3 END,
             createdAt,name COLLATE NOCASE,id",
        )?.query_map([], |row| {
            Ok(TaskCategory { id: row.get(0)?, name: row.get(1)?, color: row.get(2)? })
        })?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_task_category(&mut self, category: &TaskCategory) -> Result<()> {
        let name = category.name.trim();
        let color = category.color.trim();
        ensure!(
            (1..=80).contains(&name.chars().count()),
            "Use a category name between 1 and 80 characters"
        );
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),
            "Use a six-digit category color such as #5ca8e0",
        );
        let tx = self.db.transaction()?;
        let id = if category.id.is_empty() {
            let id = format!("cat-{}", Uuid::new_v4());
            tx.execute(
                "INSERT INTO categories(id,name,color) VALUES(?1,?2,?3)",
                params![id, name, color],
            )?;
            id
        } else {
            ensure!(
                tx.execute(
                    "UPDATE categories SET name=?1,color=?2,updatedAt=CURRENT_TIMESTAMP WHERE id=?3",
                    params![name, color, category.id],
                )? == 1,
                "Category no longer exists",
            );
            category.id.clone()
        };
        record(&tx, "task_category", id, "save")?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_task_category(&mut self, id: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        // Older copies can have categoryId without a foreign key.
        tx.execute(
            "UPDATE todos SET categoryId=NULL,updatedAt=CURRENT_TIMESTAMP WHERE categoryId=?1",
            [id],
        )?;
        ensure!(
            tx.execute("DELETE FROM categories WHERE id=?1", [id])? == 1,
            "Category no longer exists"
        );
        record(&tx, "task_category", id, "delete")?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_task(&mut self, task: &Task) -> Result<()> {
        self.save_task_fields(task, false)
    }

    pub fn edit_task(&mut self, task: &Task) -> Result<()> {
        self.save_task_fields(task, true)
    }

    fn save_task_fields(&mut self, task: &Task, preserve_completion: bool) -> Result<()> {
        validate_task(task)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(category) = &task.category_id {
            ensure!(
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE id=?1)",
                    [category],
                    |r| r.get::<_, bool>(0)
                )?,
                "Category no longer exists",
            );
        }
        let id = if task.id == 0 {
            insert_task(&tx, task)?
        } else {
            let existing = load_task(&tx, task.id)?;
            let completed = if preserve_completion {
                existing.completed
            } else {
                task.completed
            };
            tx.execute(
                "UPDATE todos SET title=?1,completed=?2,priority=?3,dueDate=?4,repeatType=?5,
                 repeatInterval=?6,repeatDays=?7,repeatLimit=?8,repeatEndDate=?9,categoryId=?10,
                 updatedAt=CURRENT_TIMESTAMP WHERE id=?11",
                params![
                    task.title,
                    completed,
                    task.priority,
                    task.due_date,
                    task.repeat_type,
                    task.repeat_interval.max(1),
                    serde_json::to_string(&task.repeat_days)?,
                    task.repeat_limit,
                    task.repeat_end_date,
                    task.category_id,
                    task.id,
                ],
            )?;
            if completed && !existing.completed {
                let mut completed = task.clone();
                completed.repeat_count = existing.repeat_count;
                repeat_task(&tx, &completed)?;
            }
            task.id
        };
        record(&tx, "task", id, "save")?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_task_completed(&mut self, id: i64, completed: bool) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let task = load_task(&tx, id)?;
        if task.completed == completed {
            return Ok(());
        }
        tx.execute(
            "UPDATE todos SET completed=?1,updatedAt=CURRENT_TIMESTAMP WHERE id=?2",
            params![completed, id],
        )?;
        if completed {
            repeat_task(&tx, &task)?;
        }
        record(
            &tx,
            "task",
            id,
            if completed { "complete" } else { "reopen" },
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_task(&mut self, id: i64) -> Result<()> {
        let tx = self.db.transaction()?;
        ensure!(
            tx.execute("DELETE FROM todos WHERE id=?1", [id])? == 1,
            "Task no longer exists"
        );
        record(&tx, "task", id, "delete")?;
        tx.commit()?;
        Ok(())
    }
}

fn load_task(tx: &Transaction<'_>, id: i64) -> Result<Task> {
    tx.query_row(
        &format!("SELECT {TASK_COLUMNS} FROM todos WHERE id=?1"),
        [id],
        task,
    )
    .context("Task no longer exists")
}

fn validate_task(task: &Task) -> Result<()> {
    validate_title(&task.title)?;
    ensure!(
        ["low", "medium", "high"].contains(&task.priority.as_str()),
        "Invalid priority"
    );
    ensure!(
        ["none", "daily", "weekly", "monthly", "yearly"].contains(&task.repeat_type.as_str()),
        "Invalid recurrence"
    );
    ensure!(
        task.due_date.is_empty() || task.due_day().is_some(),
        "Use YYYY-MM-DD or an ISO timestamp for the due date"
    );
    ensure!(
        task.repeat_end_date.is_empty() || local_day(&task.repeat_end_date).is_some(),
        "Use YYYY-MM-DD or an ISO timestamp for the end date"
    );
    ensure!(
        task.repeat_days.iter().all(|&day| day < 7),
        "Invalid recurrence weekday"
    );
    ensure!(
        task.repeat_limit != Some(0),
        "The recurrence limit must be positive"
    );
    Ok(())
}

fn insert_task(tx: &Transaction<'_>, task: &Task) -> Result<i64> {
    tx.execute(
        "INSERT INTO todos(title,completed,priority,dueDate,repeatType,repeatInterval,repeatDays,
         repeatLimit,repeatCount,repeatEndDate,categoryId) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            task.title, task.completed, task.priority, task.due_date, task.repeat_type,
            task.repeat_interval.max(1), serde_json::to_string(&task.repeat_days)?,
            task.repeat_limit, task.repeat_count, task.repeat_end_date, task.category_id,
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

fn repeat_task(tx: &Transaction<'_>, completed: &Task) -> Result<()> {
    let Some(date) = completed.due_day() else {
        return Ok(());
    };
    let Some(count) = completed.repeat_count.checked_add(1) else {
        return Ok(());
    };
    if completed.repeat_limit.is_some_and(|limit| count >= limit) {
        return Ok(());
    }
    let interval = completed.repeat_interval.max(1);
    let next = match completed.repeat_type.as_str() {
        "daily" => date.checked_add_days(Days::new(interval.into())),
        "weekly" => {
            let weekday = date.weekday().num_days_from_sunday();
            let days = completed
                .repeat_days
                .iter()
                .copied()
                .filter(|&day| day < 7)
                .map(u32::from);
            let offset = if let Some(next) = days.clone().filter(|&day| day > weekday).min() {
                u64::from(next - weekday)
            } else if let Some(first) = days.min() {
                u64::from(interval) * 7 - u64::from(weekday) + u64::from(first)
            } else {
                u64::from(interval) * 7
            };
            date.checked_add_days(Days::new(offset))
        }
        "monthly" => date.checked_add_months(Months::new(interval)),
        "yearly" => interval
            .checked_mul(12)
            .and_then(|months| date.checked_add_months(Months::new(months))),
        _ => None,
    };
    let Some(next) = next else { return Ok(()) };
    if local_day(&completed.repeat_end_date).is_some_and(|end| next > end) {
        return Ok(());
    }
    // A retry or uncheck/recheck cannot emit a second occurrence for the same task and date.
    let key = format!("task.occurrence.{}.{date}", completed.id);
    if tx.execute(
        "INSERT OR IGNORE INTO native_settings VALUES(?1,'true')",
        [key],
    )? == 1
    {
        let next = Task {
            completed: false,
            due_date: next.to_string(),
            repeat_count: count,
            ..completed.clone()
        };
        let id = insert_task(tx, &next)?;
        record(tx, "task", id, "repeat")?;
    }
    Ok(())
}
