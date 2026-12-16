use super::*;

impl Store {
    pub fn glossary(&self) -> Result<Vec<GlossaryTerm>> {
        Ok(self.db.prepare(
            "SELECT id,term,COALESCE(description,'') FROM glossary_terms ORDER BY term COLLATE NOCASE,id",
        )?.query_map([], |row| Ok(GlossaryTerm { id: row.get(0)?, term: row.get(1)?, description: row.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_glossary_term(&mut self, value: &GlossaryTerm) -> Result<()> {
        let term = value.term.trim();
        ensure!(
            (1..=120).contains(&term.chars().count()),
            "Use a term between 1 and 120 characters"
        );
        ensure!(
            value.description.len() <= 12_000,
            "Definition exceeds 12 KB"
        );
        let tx = self.db.transaction()?;
        let id = if value.id.is_empty() {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO glossary_terms(id,term,description) VALUES(?1,?2,?3)",
                params![id, term, value.description],
            )
            .context("Could not create the term. Check for a duplicate.")?;
            id
        } else {
            ensure!(tx.execute(
                "UPDATE glossary_terms SET term=?1,description=?2,updatedAt=CURRENT_TIMESTAMP WHERE id=?3",
                params![term, value.description, value.id],
            ).context("Could not update the term. Check for a duplicate.")? == 1, "Glossary term no longer exists");
            value.id.clone()
        };
        record(&tx, "glossary", id, "save")?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove_glossary_term(&mut self, id: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        ensure!(
            tx.execute("DELETE FROM glossary_terms WHERE id=?1", [id])? == 1,
            "Glossary term no longer exists"
        );
        record(&tx, "glossary", id, "delete")?;
        tx.commit()?;
        Ok(())
    }

    pub fn create_glossary_card(&mut self, id: &str) -> Result<()> {
        let (term, definition): (String, String) = self
            .db
            .query_row(
                "SELECT term,COALESCE(description,'') FROM glossary_terms WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .context("Glossary term no longer exists")?;
        ensure!(
            !definition.trim().is_empty(),
            "Add a definition before creating a recall card"
        );
        self.db.execute(
            "INSERT INTO flashcards(id,question,answer,glossaryId,dueAt,createdAt) VALUES(?1,?2,?3,?4,?5,?5)",
            params![Uuid::new_v4().to_string(), format!("Define {term}"), definition, id, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }
}
