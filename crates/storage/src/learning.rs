use super::*;
use flowstate_domain::study::{
    FocusSession, MoveStudyBlock, PlanRequest, Project, Reading, StudyAvailability, StudyItem,
    StudyLink, StudyResources, StudyStep,
};

const STUDY_AVAILABILITY_KEY: &str = "study.availability.v1";

pub(crate) fn study_availability(db: &Connection) -> Result<StudyAvailability> {
    let raw: Option<String> = db
        .query_row(
            "SELECT value FROM native_settings WHERE key=?1",
            [STUDY_AVAILABILITY_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(raw) = raw else {
        return Ok(StudyAvailability::default());
    };
    let availability: StudyAvailability =
        serde_json::from_str(&raw).context("Could not read saved study availability")?;
    availability.validate()?;
    Ok(availability)
}

impl Store {
    pub fn save_study_availability(
        &mut self,
        expected: &StudyAvailability,
        value: &StudyAvailability,
    ) -> Result<()> {
        value.validate()?;
        let raw = serde_json::to_string(value)?;
        ensure!(raw.len() <= MAX_TEXT, "Study availability is too large");
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(
            &study_availability(&tx)? == expected,
            "Study availability changed in another window. Review the saved settings before retrying."
        );
        tx.execute(
            "INSERT OR REPLACE INTO native_settings VALUES(?1,?2)",
            params![STUDY_AVAILABILITY_KEY, raw],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        Ok(self.db.prepare("SELECT id,title,COALESCE(description,''),COALESCE(dueDate,''),completed FROM reminders ORDER BY completed,dueDate")?.query_map([],|r|Ok(Reminder{id:r.get(0)?,title:r.get(1)?,description:r.get(2)?,due_date:r.get(3)?,completed:r.get(4)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn save_reminder(&mut self, value: &Reminder) -> Result<()> {
        self.save_reminder_fields(value, false)
    }

    pub fn edit_reminder(&mut self, value: &Reminder) -> Result<()> {
        self.save_reminder_fields(value, true)
    }

    fn save_reminder_fields(&mut self, value: &Reminder, preserve_completion: bool) -> Result<()> {
        validate_title(&value.title)?;
        ensure!(value.description.len() <= 4000, "Description too long");
        ensure!(
            Deadline {
                end: value.due_date.clone(),
                ..Default::default()
            }
            .due_at()
            .is_some(),
            "Use YYYY-MM-DD or an ISO timestamp for the reminder"
        );
        if value.id == 0 {
            self.db.execute(
                "INSERT INTO reminders(title,description,dueDate,completed) VALUES(?1,?2,?3,?4)",
                params![
                    value.title,
                    value.description,
                    value.due_date,
                    value.completed
                ],
            )?;
        } else {
            ensure!(
                self.db.execute(
                    "UPDATE reminders SET title=?1,description=?2,dueDate=?3,
                     completed=CASE WHEN ?5 THEN completed ELSE ?4 END WHERE id=?6",
                    params![
                        value.title,
                        value.description,
                        value.due_date,
                        value.completed,
                        preserve_completion,
                        value.id
                    ],
                )? == 1,
                "Reminder no longer exists",
            );
        }
        Ok(())
    }

    pub fn set_reminder_completed(&mut self, id: i64, completed: bool) -> Result<()> {
        ensure!(
            self.db.execute(
                "UPDATE reminders SET completed=?1 WHERE id=?2",
                params![completed, id]
            )? == 1,
            "Reminder no longer exists",
        );
        Ok(())
    }

    pub fn delete_reminder(&mut self, id: i64) -> Result<()> {
        ensure!(
            self.db.execute("DELETE FROM reminders WHERE id=?1", [id])? == 1,
            "Reminder no longer exists",
        );
        Ok(())
    }
    pub fn deadlines(&self) -> Result<Vec<Deadline>> {
        Ok(self.db.prepare("SELECT id,title,COALESCE(context,''),source,start,end,url FROM deadlines ORDER BY end")?.query_map([],|r|Ok(Deadline{id:r.get(0)?,title:r.get(1)?,context:r.get(2)?,source:r.get(3)?,start:r.get(4)?,end:r.get(5)?,url:r.get(6)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn import_deadlines(&mut self, scope: &str, items: &[Deadline]) -> Result<()> {
        ensure!(
            !scope.is_empty() && scope.len() <= 1000 && items.len() <= 100_000,
            "Invalid sync batch"
        );
        let mut ids = std::collections::HashSet::new();
        for item in items {
            validate_title(&item.title)?;
            ensure!(item.due_at().is_some(), "Invalid deadline date");
            ensure!(
                ["canvas", "google"].contains(&item.source.as_str()),
                "Invalid provider"
            );
            ensure!(ids.insert(&item.id), "Duplicate provider event");
        }
        let tx = self.db.transaction()?;
        let previous = tx
            .prepare("SELECT deadline_id FROM native_provider_items WHERE scope=?1")?
            .query_map([scope], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for id in previous {
            if !ids.contains(&id) {
                tx.execute(
                    "DELETE FROM native_provider_items WHERE scope=?1 AND deadline_id=?2",
                    params![scope, id],
                )?;
                tx.execute("DELETE FROM deadlines WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM native_provider_items WHERE deadline_id=?1)", [id])?;
            }
        }
        for item in items {
            tx.execute("INSERT INTO deadlines(id,title,context,source,start,end,url) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET title=excluded.title,context=excluded.context,start=excluded.start,end=excluded.end,url=excluded.url,updatedAt=CURRENT_TIMESTAMP",params![item.id,item.title,item.context,item.source,item.start,item.end,item.url])?;
            tx.execute(
                "INSERT OR IGNORE INTO native_provider_items VALUES(?1,?2)",
                params![scope, item.id],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO native_settings VALUES(?1,?2)",
            params![format!("sync.last.{scope}"), Utc::now().to_rfc3339()],
        )?;
        record(&tx, "deadlines", scope, "sync")?;
        tx.commit()?;
        Ok(())
    }
    pub fn activity(&self) -> Result<Vec<FocusDay>> {
        Ok(self.db.prepare("SELECT date,COALESCE(SUM(duration),0),COUNT(*) FROM history WHERE action IN ('focus_session','note_session') AND date IS NOT NULL GROUP BY date ORDER BY date")?.query_map([],|r|Ok(FocusDay{date:r.get(0)?,minutes:r.get(1)?,sessions:r.get(2)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn learning(&self) -> Result<(Vec<Project>, Vec<StudyStep>, Vec<Reading>)> {
        let projects = self
            .db
            .prepare("SELECT id,name,kind,description FROM workspaces ORDER BY name")?
            .query_map([], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    description: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let steps=self.db.prepare("SELECT id,workspaceId,COALESCE(deadlineId,(SELECT deadline_id FROM native_study_sources WHERE step_id=study_steps.id)),title,date,minutes,completed,targetEnd FROM study_steps ORDER BY date")?.query_map([],|r|Ok(StudyStep{id:r.get(0)?,workspace_id:r.get(1)?,deadline_id:r.get(2)?,title:r.get(3)?,date:r.get(4)?,minutes:r.get(5)?,completed:r.get(6)?,target_end:r.get(7)?}))?.collect::<rusqlite::Result<_>>()?;
        Ok((projects, steps, super::citations::readings(&self.db, None)?))
    }
    pub fn save_project(&mut self, value: &Project) -> Result<()> {
        validate_title(&value.name)?;
        ensure!(
            ["course", "research", "engineering"].contains(&value.kind.as_str()),
            "Choose course, research, or engineering"
        );
        ensure!(value.description.len() <= 4000, "Description too long");
        let id = if value.id.is_empty() {
            Uuid::new_v4().to_string()
        } else {
            value.id.clone()
        };
        self.db.execute("INSERT INTO workspaces(id,name,kind,description,createdAt) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET name=excluded.name,kind=excluded.kind,description=excluded.description",params![id,value.name,value.kind,value.description,Utc::now().to_rfc3339()])?;
        Ok(())
    }
    pub fn plan_study(
        &mut self,
        workspace: &str,
        deadline_id: Option<&str>,
        title: &str,
        end: &str,
        minutes: i64,
        budget: i64,
    ) -> Result<()> {
        self.plan_study_window(&PlanRequest {
            workspace: workspace.into(),
            deadline: deadline_id.map(str::to_owned),
            title: title.into(),
            start: None,
            end: end.into(),
            minutes,
            budget,
        })
    }

    pub fn plan_study_window(&mut self, plan: &PlanRequest) -> Result<()> {
        let PlanRequest {
            workspace,
            deadline,
            title,
            start,
            end,
            minutes,
            budget,
        } = plan;
        validate_title(title)?;
        let end_date = NaiveDate::parse_from_str(end, "%Y-%m-%d")
            .context("Use YYYY-MM-DD for the study deadline")?;
        let today = chrono::Local::now().date_naive();
        let start = start
            .as_deref()
            .map(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d"))
            .transpose()
            .context("Use YYYY-MM-DD for the study start")?
            .unwrap_or(today);
        ensure!(start >= today, "Start the study plan today or later");
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let availability = study_availability(&tx)?;
        let existing=tx.prepare("SELECT date,SUM(minutes) FROM study_steps WHERE completed=0 AND date>=?1 AND date<?2 GROUP BY date")?.query_map(params![start.to_string(), end_date.to_string()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let existing = existing
            .into_iter()
            .map(|(d, m)| Ok((NaiveDate::parse_from_str(&d, "%Y-%m-%d")?, m)))
            .collect::<Result<Vec<_>>>()?;
        let plan = study::plan_with_availability(
            start,
            end_date,
            *minutes,
            *budget,
            &availability,
            &existing,
        )?;
        for (date, amount) in plan {
            let id = Uuid::new_v4().to_string();
            tx.execute("INSERT INTO study_steps(id,workspaceId,deadlineId,title,date,minutes,targetEnd) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,workspace,deadline,title,date.to_string(),amount,end])?;
            if let Some(deadline) = deadline {
                tx.execute(
                    "INSERT INTO native_study_sources VALUES(?1,?2)",
                    params![id, deadline],
                )?;
            }
        }
        if let Some(deadline) = deadline {
            tx.execute(
                "INSERT OR IGNORE INTO workspace_deadlines(workspaceId,deadlineId) VALUES(?1,?2)",
                params![workspace, deadline],
            )?;
        }
        record(&tx, "study_plan", workspace, "create")?;
        tx.commit()?;
        Ok(())
    }
    /// Moves the unfinished minutes of `title` blocks dated before today into the days from
    /// today until `until` (exclusive), keeping the same title and deadline. All or nothing.
    pub fn rebalance_study(
        &mut self,
        workspace: &str,
        title: &str,
        until: &str,
        budget: i64,
    ) -> Result<i64> {
        let end = NaiveDate::parse_from_str(until, "%Y-%m-%d")
            .context("Use YYYY-MM-DD for the end of the learning phase")?;
        let today = chrono::Local::now().date_naive();
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let missed = tx
            .prepare(
                "SELECT id,minutes,deadlineId,targetEnd FROM study_steps
                 WHERE workspaceId=?1 AND title=?2 AND completed=0 AND date<?3",
            )?
            .query_map(params![workspace, title, today.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let minutes: i64 = missed.iter().map(|(_, m, _, _)| m).sum();
        if minutes == 0 {
            return Ok(0);
        }
        let deadline = missed.iter().find_map(|(_, _, d, _)| d.clone());
        let target = missed[0].3.clone();
        for (id, ..) in &missed {
            tx.execute("DELETE FROM native_study_sources WHERE step_id=?1", [id])?;
            tx.execute("DELETE FROM study_steps WHERE id=?1", [id])?;
        }
        let availability = study_availability(&tx)?;
        let existing = tx
            .prepare(
                "SELECT date,SUM(minutes) FROM study_steps
                 WHERE completed=0 AND date>=?1 AND date<?2 GROUP BY date",
            )?
            .query_map(params![today.to_string(), end.to_string()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|(d, m)| Ok((NaiveDate::parse_from_str(&d, "%Y-%m-%d")?, m)))
            .collect::<Result<Vec<_>>>()?;
        let plan =
            study::plan_with_availability(today, end, minutes, budget, &availability, &existing)?;
        for (date, amount) in plan {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO study_steps(id,workspaceId,deadlineId,title,date,minutes,targetEnd) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![id, workspace, deadline, title, date.to_string(), amount, target],
            )?;
            if let Some(deadline) = &deadline {
                tx.execute(
                    "INSERT INTO native_study_sources VALUES(?1,?2)",
                    params![id, deadline],
                )?;
            }
        }
        record(&tx, "study_plan", workspace, "rebalance")?;
        tx.commit()?;
        Ok(minutes)
    }

    /// Focus minutes by the local hour each session started, since `since` (YYYY-MM-DD).
    pub fn focus_hours(&self, since: &str) -> Result<[i64; 24]> {
        let mut hours = [0i64; 24];
        let rows = self
            .db
            .prepare(
                "SELECT COALESCE(startTime,''),COALESCE(duration,0) FROM history
                 WHERE action IN ('focus_session','note_session') AND date>=?1",
            )?
            .query_map([since], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (start, minutes) in rows {
            if let Ok(start) = chrono::DateTime::parse_from_rfc3339(&start) {
                let hour = chrono::Timelike::hour(&start.with_timezone(&chrono::Local)) as usize;
                hours[hour] += minutes.max(0);
            }
        }
        Ok(hours)
    }

    pub fn complete_step(&mut self, id: &str, completed: bool) -> Result<()> {
        ensure!(
            self.db.execute(
                "UPDATE study_steps SET completed=?1 WHERE id=?2",
                params![completed, id]
            )? == 1,
            "Study block no longer exists"
        );
        Ok(())
    }

    pub fn move_study_block(&mut self, request: &MoveStudyBlock) -> Result<()> {
        let date = NaiveDate::parse_from_str(request.date.trim(), "%Y-%m-%d")
            .context("Use YYYY-MM-DD for the new study date")?;
        ensure!(
            date >= chrono::Local::now().date_naive(),
            "Choose today or a later date"
        );
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let availability = study_availability(&tx)?;
        availability.validate_budget(request.budget)?;
        let budget = availability.budget_on(date, request.budget);
        let (planned, minutes, completed, deadline): (String, i64, bool, String) = tx
            .query_row(
                "SELECT s.date, s.minutes, s.completed, COALESCE(d.end, s.targetEnd)
             FROM study_steps s
             LEFT JOIN native_study_sources n ON n.step_id=s.id
             LEFT JOIN deadlines d ON d.id=COALESCE(s.deadlineId,n.deadline_id)
             WHERE s.id=?1",
                [&request.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
            .context("Study block no longer exists")?;
        ensure!(!completed, "This block has already been completed");
        ensure!(
            planned == request.original_date,
            "This block was moved elsewhere. Reopen it to pick another date."
        );
        let deadline = local_day(&deadline).context("This block has no valid deadline")?;
        ensure!(
            date < deadline,
            "Choose a date before the deadline on {deadline}"
        );
        let date = date.to_string();
        let used: i64 = tx.query_row(
            "SELECT COALESCE(SUM(minutes),0) FROM study_steps WHERE date=?1 AND completed=0 AND id<>?2",
            params![date, request.id],
            |row| row.get(0),
        )?;
        let available = (budget - used.max(0)).max(0);
        ensure!(
            minutes <= available,
            "This date has {available} minutes available and the block needs {minutes}"
        );
        tx.execute(
            "UPDATE study_steps SET date=?1,targetEnd=?2 WHERE id=?3",
            params![date, deadline.to_string(), request.id],
        )?;
        record(&tx, "study_step", &request.id, "update")?;
        tx.commit()?;
        Ok(())
    }
    pub fn link_note(&mut self, workspace: &str, note: i64) -> Result<()> {
        self.set_study_link(workspace, &StudyLink::Note(note), true)
    }
    pub fn project_notes(&self, workspace: &str) -> Result<Vec<i64>> {
        Ok(self
            .db
            .prepare("SELECT noteId FROM workspace_notes WHERE workspaceId=?1")?
            .query_map([workspace], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_study_link(
        &mut self,
        workspace: &str,
        target: &StudyLink,
        linked: bool,
    ) -> Result<()> {
        let (table, column, id) = match target {
            StudyLink::Note(id) => {
                if linked {
                    self.note(*id)?;
                }
                (
                    "workspace_notes",
                    "noteId",
                    rusqlite::types::Value::Integer(*id),
                )
            }
            StudyLink::Deadline(id) => (
                "workspace_deadlines",
                "deadlineId",
                rusqlite::types::Value::Text(id.clone()),
            ),
            StudyLink::Session(id) => (
                "workspace_sessions",
                "historyId",
                rusqlite::types::Value::Integer(*id),
            ),
        };
        let tx = self.db.transaction()?;
        let sql = if linked {
            format!("INSERT OR IGNORE INTO {table}(workspaceId,{column}) VALUES(?1,?2)")
        } else {
            format!("DELETE FROM {table} WHERE workspaceId=?1 AND {column}=?2")
        };
        if tx.execute(&sql, params![workspace, id])? > 0 {
            record(
                &tx,
                "workspace",
                workspace,
                if linked { "link" } else { "unlink" },
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_study_item(&mut self, item: &StudyItem) -> Result<()> {
        let (table, id, revision) = match item {
            StudyItem::Workspace(id) => ("workspaces", id, None),
            StudyItem::Reading(id) => ("readings", id, None),
            StudyItem::Step(id) => ("study_steps", id, None),
            StudyItem::Card { id, revision } => ("flashcards", id, Some(*revision)),
        };
        let tx = self.db.transaction()?;
        let changed = if let Some(revision) = revision {
            tx.execute(
                "DELETE FROM flashcards WHERE id=?1 AND revision=?2",
                params![id, revision],
            )?
        } else {
            tx.execute(&format!("DELETE FROM {table} WHERE id=?1"), [id])?
        };
        ensure!(changed == 1, "Study item changed or no longer exists");
        record(&tx, table, id, "delete")?;
        tx.commit()?;
        Ok(())
    }

    pub fn project_resources(&self, workspace: &str) -> Result<StudyResources> {
        let deadlines = self
            .db
            .prepare("SELECT deadlineId FROM workspace_deadlines WHERE workspaceId=?1")?
            .query_map([workspace], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let sessions = self
            .db
            .prepare("SELECT historyId FROM workspace_sessions WHERE workspaceId=?1")?
            .query_map([workspace], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let recent_sessions = self.focus_sessions(None)?;
        Ok(StudyResources {
            deadlines,
            sessions,
            recent_sessions,
        })
    }

    pub fn focus_sessions(&self, date: Option<&str>) -> Result<Vec<FocusSession>> {
        Ok(self.db.prepare(
            "SELECT id,COALESCE(date,''),COALESCE(duration,0),COALESCE(data,''),COALESCE(startTime,'')
             FROM history WHERE action IN ('focus_session','note_session') AND (?1 IS NULL OR date=?1) ORDER BY id DESC LIMIT 300"
        )?.query_map([date], |row| {
            let raw: String = row.get(3)?;
            let title = serde_json::from_str::<Value>(&raw).ok()
                .and_then(|value| value["details"].as_str().map(str::to_owned))
                .unwrap_or_else(|| if raw.is_empty() { "Focus session".into() } else { raw });
            Ok(FocusSession {
                id: row.get(0)?, date: row.get(1)?, minutes: row.get(2)?, title, started_at: row.get(4)?,
            })
        })?.collect::<rusqlite::Result<_>>()?)
    }
}
