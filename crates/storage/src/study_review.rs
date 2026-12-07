use super::*;
use chrono::{Datelike, Weekday};
use focusflow_domain::study::StudyWeek;

impl Store {
    pub fn study_week(&self, workspace: Option<&str>, monday: NaiveDate) -> Result<StudyWeek> {
        self.study_week_at(workspace, monday, chrono::Local::now().date_naive())
    }

    fn study_week_at(
        &self,
        workspace: Option<&str>,
        monday: NaiveDate,
        today: NaiveDate,
    ) -> Result<StudyWeek> {
        ensure!(
            monday.weekday() == Weekday::Mon,
            "Choose the Monday of the week to review"
        );
        let end = monday
            .checked_add_days(chrono::Days::new(7))
            .context("Invalid study week")?;
        let start = monday.to_string();
        let end = end.to_string();
        let tx = self.db.unchecked_transaction()?;
        let mut stats = StudyWeek::default();
        let day_index = |value: &str| -> Result<usize> {
            let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")?;
            let offset = (date - monday).num_days();
            ensure!(
                (0..7).contains(&offset),
                "Study date outside the requested week"
            );
            Ok(offset as usize)
        };
        {
            let mut planned = tx.prepare(
                "SELECT date, SUM(minutes), SUM(CASE WHEN completed<>0 THEN minutes ELSE 0 END),
                        SUM(CASE WHEN completed=0 AND date<?4 THEN 1 ELSE 0 END)
                 FROM study_steps WHERE date>=?1 AND date<?2 AND (?3 IS NULL OR workspaceId=?3)
                 GROUP BY date",
            )?;
            let mut days = planned.query(params![start, end, workspace, today.to_string()])?;
            while let Some(row) = days.next()? {
                let day = &mut stats.days[day_index(&row.get::<_, String>(0)?)?];
                day.planned = row.get(1)?;
                day.completed = row.get(2)?;
                stats.overdue += row.get::<_, i64>(3)?;
            }
        }
        {
            let mut focus = tx.prepare(
                "SELECT h.date, COALESCE(SUM(h.duration),0) FROM history h
                 WHERE h.action IN ('focus_session','note_session') AND h.date>=?1 AND h.date<?2
                   AND (?3 IS NULL OR EXISTS(SELECT 1 FROM workspace_sessions ws WHERE ws.historyId=h.id AND ws.workspaceId=?3))
                 GROUP BY h.date",
            )?;
            let mut days = focus.query(params![start, end, workspace])?;
            while let Some(row) = days.next()? {
                stats.days[day_index(&row.get::<_, String>(0)?)?].focus = row.get(1)?;
            }
        }
        {
            let mut reviews = tx.prepare(
                "SELECT lower(r.grade), COUNT(*) FROM card_reviews r JOIN flashcards f ON f.id=r.cardId
                 WHERE date(r.reviewedAt,'localtime')>=?1 AND date(r.reviewedAt,'localtime')<?2
                   AND (?3 IS NULL OR f.workspaceId=?3) GROUP BY lower(r.grade)",
            )?;
            let mut counts = reviews.query(params![start, end, workspace])?;
            while let Some(row) = counts.next()? {
                let grade: String = row.get(0)?;
                if let Some(index) = ["again", "hard", "good", "easy"]
                    .iter()
                    .position(|&name| name == grade)
                {
                    stats.grades[index] = row.get(1)?;
                }
            }
        }
        tx.commit()?;
        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use focusflow_domain::study::{MoveStudyBlock, Project, StudyAvailability};
    use std::collections::BTreeMap;

    fn study_store() -> Result<(tempfile::TempDir, Store)> {
        let dir = tempfile::tempdir()?;
        let mut store = Store::open(&dir.path().join("study.db"))?;
        for name in ["Physics", "Math"] {
            store.save_project(&Project {
                id: name.into(),
                name: name.into(),
                kind: "course".into(),
                ..Default::default()
            })?;
        }
        Ok((dir, store))
    }

    #[test]
    fn weekly_stats_keep_course_focus_and_recall_separate() -> Result<()> {
        let (_dir, store) = study_store()?;
        store.db.execute_batch(
            "INSERT INTO study_steps(id,workspaceId,title,date,minutes,completed,targetEnd) VALUES
               ('a','Physics','Lab','2026-12-07',40,0,'2026-12-14'),
               ('b','Physics','Reading','2026-12-10',30,1,'2026-12-14'),
               ('c','Math','Practice','2026-12-07',20,0,'2026-12-14'),
               ('d','Math','Later','2026-12-14',80,0,'2026-12-21');
             INSERT INTO history(id,action,date,duration) VALUES
               (1,'focus_session','2026-12-07',25), (2,'note_session','2026-12-08',10),
               (3,'focus_session','2026-12-14',80), (4,'task_done','2026-12-07',100);
             INSERT INTO workspace_sessions(workspaceId,historyId) VALUES ('Physics',1),('Math',1),('Physics',3);
             INSERT INTO flashcards(id,question,answer,dueAt,createdAt,workspaceId) VALUES
               ('p','P','A','2026-12-14T00:00:00Z','2026-12-07T12:00:00Z','Physics'),
               ('m','M','A','2026-12-14T00:00:00Z','2026-12-07T12:00:00Z','Math');
             INSERT INTO card_reviews(id,cardId,grade,reviewedAt) VALUES
               ('1','p','Again','2026-12-09T12:00:00Z'),('2','p','good','2026-12-10T12:00:00Z'),
               ('3','m','easy','2026-12-10T12:00:00Z'),('4','p','hard','2026-12-16T12:00:00Z');",
        )?;
        let monday = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let today = monday.succ_opt().unwrap();
        let physics = store.study_week_at(Some("Physics"), monday, today)?;
        let all = store.study_week_at(None, monday, today)?;
        assert_eq!(
            (
                physics.days[0].planned,
                physics.days[0].focus,
                physics.overdue
            ),
            (40, 25, 1)
        );
        assert_eq!(physics.days[3].completed, 30);
        assert_eq!(physics.days[1].focus, 0);
        assert_eq!(physics.grades, [1, 0, 1, 0]);
        assert_eq!(
            (
                all.days[0].planned,
                all.days[0].focus,
                all.days[1].focus,
                all.overdue
            ),
            (60, 25, 10, 2)
        );
        assert_eq!(all.grades, [1, 0, 1, 1]);
        assert_eq!(store.workspace()?.focus_minutes, 115);
        assert_eq!(store.focus_sessions(Some("2026-12-08"))?[0].minutes, 10);
        Ok(())
    }

    #[test]
    fn moving_a_block_checks_shared_capacity_current_deadline_and_stale_edits() -> Result<()> {
        let (_dir, mut store) = study_store()?;
        let today = chrono::Local::now().date_naive();
        let yesterday = today.pred_opt().unwrap().to_string();
        let tomorrow = today.succ_opt().unwrap().to_string();
        let linked_end = (today + chrono::Days::new(2)).to_string();
        let old_end = (today + chrono::Days::new(4)).to_string();
        store.db.execute(
            "INSERT INTO deadlines(id,title,context,source,end) VALUES ('lab','Lab','Course','canvas',?1)",
            [&linked_end],
        )?;
        store.db.execute(
            "INSERT INTO study_steps(id,workspaceId,title,date,minutes,targetEnd) VALUES
               ('lab-block','Physics','Prepare lab',?1,40,?4),
               ('practice','Math','Problems',?2,30,?4),
               ('done','Math','Completed reading',?3,60,?4)",
            params![yesterday, tomorrow, today.to_string(), old_end],
        )?;
        store.complete_step("done", true)?;
        store.db.execute(
            "INSERT INTO native_study_sources VALUES ('lab-block','lab')",
            [],
        )?;
        let mut request = MoveStudyBlock {
            id: "lab-block".into(),
            original_date: yesterday,
            date: tomorrow,
            budget: 60,
        };
        assert!(
            store
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("30 minutes available")
        );
        request.date.clone_from(&linked_end);
        assert!(
            store
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("before the deadline")
        );
        request.date = today.to_string();
        store.move_study_block(&request)?;
        let step = store
            .workspace()?
            .study_steps
            .into_iter()
            .find(|step| step.id == request.id)
            .unwrap();
        assert_eq!(
            (
                step.date,
                step.target_end,
                step.minutes,
                step.deadline_id.as_deref()
            ),
            (request.date.clone(), linked_end, 40, Some("lab"))
        );
        assert!(
            store
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("moved elsewhere")
        );
        request.original_date.clone_from(&request.date);
        store.complete_step("lab-block", true)?;
        assert!(
            store
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("already been completed")
        );
        Ok(())
    }

    #[test]
    fn persisted_availability_controls_both_planning_and_moves() -> Result<()> {
        let (_dir, mut store) = study_store()?;
        let today = chrono::Local::now().date_naive();
        let tomorrow = today.succ_opt().unwrap();
        let open_day = today + chrono::Days::new(2);
        let end = (today + chrono::Days::new(3)).to_string();
        store.plan_study(
            "Physics",
            None,
            "Existing commitments",
            &tomorrow.to_string(),
            25,
            60,
        )?;

        let unavailable = StudyAvailability::default();
        let mut schedule = StudyAvailability {
            enabled: true,
            weekdays: [0; 7],
            overrides: BTreeMap::from([(today, 45), (open_day, 30)]),
        };
        store.save_study_availability(&unavailable, &schedule)?;
        let mut other = Store::open(&store.path)?;
        assert_eq!(other.workspace()?.study_availability, schedule);
        assert!(
            other
                .save_study_availability(&unavailable, &unavailable)
                .is_err()
        );

        assert!(
            other
                .plan_study("Math", None, "Too large", &end, 51, 480)
                .is_err()
        );
        assert_eq!(other.workspace()?.study_steps.len(), 1);
        other.plan_study("Math", None, "Practice problems", &end, 30, 480)?;
        let steps = other.workspace()?.study_steps;
        let step = steps
            .iter()
            .find(|step| step.workspace_id == "Math")
            .unwrap();
        assert_eq!(step.date, open_day.to_string());
        let mut request = MoveStudyBlock {
            id: step.id.clone(),
            original_date: step.date.clone(),
            date: tomorrow.to_string(),
            budget: 480,
        };
        assert!(
            other
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("0 minutes available")
        );
        request.date = today.to_string();
        assert!(
            other
                .move_study_block(&request)
                .unwrap_err()
                .to_string()
                .contains("20 minutes available")
        );
        let expected = schedule.clone();
        schedule.overrides.insert(today, 55);
        store.save_study_availability(&expected, &schedule)?;
        other.move_study_block(&request)?;
        let steps = other.workspace()?.study_steps;
        assert_eq!(
            steps
                .iter()
                .filter(|step| step.date == request.date)
                .map(|step| step.minutes)
                .sum::<i64>(),
            55
        );
        Ok(())
    }
}
