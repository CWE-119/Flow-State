use super::*;
use sha2::{Digest, Sha256};

impl Store {
    pub fn annotations(&self, id: i64) -> Result<Option<(String, Value)>> {
        let raw: Option<String> = self.db.query_row(
            "SELECT data FROM annotations WHERE noteId=?1 AND CAST(noteId AS INTEGER) NOT IN (SELECT note_id FROM native_trash)",
            [id.to_string()], |row| row.get(0),
        ).optional()?;
        raw.map(|raw| {
            ensure!(raw.len() <= MAX_TEXT, "Annotation layer exceeds 2 MiB");
            Ok((digest(&raw), serde_json::from_str(&raw)?))
        })
        .transpose()
    }

    /// Update the React-compatible sidecar without replacing a newer layer.
    pub fn save_annotations(
        &mut self,
        id: i64,
        base: Option<&str>,
        mut layer: Value,
    ) -> Result<String> {
        ensure!(
            layer
                .get("annotations")
                .and_then(Value::as_array)
                .is_some_and(|marks| marks.len() <= 2000),
            "Annotation layer needs an array of up to 2000 marks"
        );
        layer["noteId"] = Value::String(id.to_string());
        let data = serde_json::to_string(&layer)?;
        ensure!(data.len() <= MAX_TEXT, "Annotation layer exceeds 2 MiB");
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM notes WHERE id=?1 AND id NOT IN(SELECT note_id FROM native_trash))",
            [id], |row| row.get::<_, bool>(0),
        )?, "The note is no longer available");
        let previous: Option<String> = tx
            .query_row(
                "SELECT data FROM annotations WHERE noteId=?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        ensure!(
            previous.as_deref().map(digest).as_deref() == base,
            "Annotations changed in another window. Copy your layer before reloading."
        );
        tx.execute(
            "INSERT INTO annotations(noteId,data,updatedAt) VALUES(?1,?2,CURRENT_TIMESTAMP)
             ON CONFLICT(noteId) DO UPDATE SET data=excluded.data, updatedAt=excluded.updatedAt",
            params![id.to_string(), data],
        )?;
        record(&tx, "annotation", id, "save")?;
        tx.commit()?;
        Ok(digest(&data))
    }
}

fn digest(data: &str) -> String {
    format!("{:x}", Sha256::digest(data.as_bytes()))
}
