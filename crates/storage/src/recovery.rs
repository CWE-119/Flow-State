use super::*;
impl Store {
    /// Hide the note without deleting annotations, revisions, cards, or workspace links.
    pub fn delete_note(&mut self, id: i64, revision: i64) -> Result<()> {
        let tx = self.db.transaction()?;
        ensure!(tx.execute("UPDATE notes SET revision=revision+1 WHERE id=?1 AND revision=?2 AND id NOT IN (SELECT note_id FROM native_trash)", params![id, revision])? == 1,
            "Note changed or was already moved to Trash; reload before retrying");
        tx.execute(
            "INSERT INTO native_trash VALUES(?1,?2)",
            params![id, Utc::now().to_rfc3339()],
        )?;
        record(&tx, "note", id, "trash")?;
        tx.commit()?;
        Ok(())
    }
    pub fn trashed_notes(&self) -> Result<Vec<Note>> {
        Ok(self.db.prepare(&format!("SELECT {NOTE_COLUMNS} FROM notes WHERE id IN (SELECT note_id FROM native_trash) ORDER BY title"))?
            .query_map([], note)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn restore_note(&mut self, id: i64, revision: i64) -> Result<Note> {
        let tx = self.db.transaction()?;
        ensure!(tx.execute("UPDATE notes SET revision=revision+1 WHERE id=?1 AND revision=?2 AND id IN (SELECT note_id FROM native_trash)", params![id, revision])? == 1,
            "Trashed note changed or was already restored; reload before retrying");
        tx.execute("DELETE FROM native_trash WHERE note_id=?1", [id])?;
        record(&tx, "note", id, "restore")?;
        tx.commit()?;
        self.note(id)
    }
}
