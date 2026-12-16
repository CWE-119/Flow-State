use super::*;
use rusqlite::Row;

fn folder(row: &Row<'_>) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: row.get(0)?,
        name: row.get(1)?,
        parent_id: row.get(2)?,
        color: row.get(3)?,
        position: row.get(4)?,
    })
}

impl Store {
    pub fn folders(&self) -> Result<Vec<Folder>> {
        Ok(self.db.prepare(
            "SELECT id,name,parentId,color,position FROM folders ORDER BY position IS NULL,position,name COLLATE NOCASE,id",
        )?.query_map([], folder)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_folder(&mut self, name: &str, parent: Option<i64>) -> Result<()> {
        self.update_folder(&Folder {
            name: name.into(),
            parent_id: parent,
            ..Folder::default()
        })
    }

    pub fn update_folder(&mut self, folder: &Folder) -> Result<()> {
        let name = folder.name.trim();
        ensure!(
            (1..=60).contains(&name.chars().count()),
            "Folder names need 1–60 characters"
        );
        if let Some(color) = &folder.color {
            ensure!(
                color.len() == 7
                    && color.starts_with('#')
                    && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),
                "Use a six-digit folder color"
            );
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(parent) = folder.parent_id {
            ensure!(
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM folders WHERE id=?1)",
                    [parent],
                    |r| r.get::<_, bool>(0)
                )?,
                "Parent folder no longer exists",
            );
            ensure!(!tx.query_row(
                "WITH RECURSIVE ancestors(id) AS (
                   SELECT ?1 UNION SELECT f.parentId FROM folders f JOIN ancestors a ON f.id=a.id WHERE f.parentId IS NOT NULL
                 ) SELECT EXISTS(SELECT 1 FROM ancestors WHERE id=?2)",
                params![parent, folder.id],
                |r| r.get::<_, bool>(0),
            )?, "A folder cannot be moved into itself or one of its descendants");
        }
        ensure!(!tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE parentId IS ?1 AND name=?2 COLLATE NOCASE AND id<>?3)",
            params![folder.parent_id, name, folder.id],
            |r| r.get::<_, bool>(0),
        )?, "A folder with that name already exists here");
        if folder.id == 0 {
            let id = insert_folder(&tx, name, folder.parent_id, folder.color.as_deref())?;
            record(&tx, "folder", id, "create")?;
        } else {
            ensure!(
                tx.execute(
                    "UPDATE folders SET name=?1,color=?2,position=CASE WHEN parentId IS ?3 THEN position ELSE NULL END,parentId=?3 WHERE id=?4",
                    params![name, folder.color, folder.parent_id, folder.id],
                )? == 1,
                "Folder no longer exists",
            );
            record(&tx, "folder", folder.id, "edit")?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn shift_folder(&mut self, id: i64, later: bool) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let parent: Option<i64> = tx
            .query_row("SELECT parentId FROM folders WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .context("Folder no longer exists")?;
        let mut siblings = tx.prepare(
            "SELECT id FROM folders WHERE parentId IS ?1 ORDER BY position IS NULL,position,name COLLATE NOCASE,id",
        )?.query_map([parent], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let index = siblings
            .iter()
            .position(|&sibling| sibling == id)
            .context("Folder no longer exists")?;
        let neighbor = if later {
            (index + 1).min(siblings.len() - 1)
        } else {
            index.saturating_sub(1)
        };
        if neighbor != index {
            siblings.swap(index, neighbor);
            let mut update = tx.prepare("UPDATE folders SET position=?1 WHERE id=?2")?;
            for (position, sibling) in siblings.into_iter().enumerate() {
                update.execute(params![position as i64, sibling])?;
            }
            record(&tx, "folder", id, "reorder")?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Remove a folder tree, retaining its notes and their related records in Trash.
    pub fn remove_folder(&mut self, id: i64) -> Result<Vec<i64>> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let descendants = "WITH RECURSIVE descendants(id) AS (
            SELECT id FROM folders WHERE id=?1
            UNION SELECT f.id FROM folders f JOIN descendants d ON f.parentId=d.id
        ) ";
        let notes = tx.prepare(&format!("{descendants}
            SELECT id FROM notes WHERE folderId IN descendants AND id NOT IN (SELECT note_id FROM native_trash)"
        ))?.query_map([id], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let now = Utc::now().to_rfc3339();
        for note in &notes {
            tx.execute("INSERT INTO native_trash VALUES(?1,?2)", params![note, now])?;
            record(&tx, "note", note, "trash")?;
        }
        tx.execute(&format!("{descendants}
            UPDATE notes SET folderId=NULL,revision=COALESCE(revision,1)+1 WHERE folderId IN descendants"
        ), [id])?;
        tx.execute(
            &format!(
                "{descendants} UPDATE native_drafts SET data=json_set(data,'$.folder_id',NULL)
                WHERE json_extract(data,'$.folder_id') IN descendants"
            ),
            [id],
        )?;
        ensure!(
            tx.execute(
                &format!("{descendants} DELETE FROM folders WHERE id IN descendants"),
                [id]
            )? > 0,
            "Folder no longer exists"
        );
        record(&tx, "folder", id, "remove")?;
        tx.commit()?;
        Ok(notes)
    }

    pub fn move_note(&mut self, id: i64, revision: i64, parent: Option<i64>) -> Result<Note> {
        let mut note = self.note(id)?;
        ensure!(
            note.revision == revision,
            "Note changed while it was being moved"
        );
        if note.folder_id != parent {
            note.folder_id = parent;
            note = self.save_note(&note)?;
        }
        Ok(note)
    }

    pub fn set_note_flags(
        &mut self,
        id: i64,
        revision: i64,
        pinned: bool,
        important: bool,
    ) -> Result<Note> {
        let mut note = self.note(id)?;
        ensure!(
            note.revision == revision,
            "Note changed while it was being updated"
        );
        if note.pinned != pinned || note.important != important {
            note.pinned = pinned;
            note.important = important;
            note = self.save_note(&note)?;
        }
        Ok(note)
    }

    pub fn mark_note_viewed(&self, id: i64) -> Result<String> {
        let now = Utc::now().to_rfc3339();
        self.db.execute("UPDATE notes SET lastViewedAt=?1 WHERE id=?2 AND id NOT IN (SELECT note_id FROM native_trash)", params![now, id])?;
        Ok(now)
    }
}

pub(super) fn insert_folder(
    tx: &Transaction<'_>,
    name: &str,
    parent: Option<i64>,
    color: Option<&str>,
) -> Result<i64> {
    tx.execute(
        "INSERT INTO folders(name,parentId,color) VALUES(?1,?2,?3)",
        params![name, parent, color],
    )?;
    Ok(tx.last_insert_rowid())
}
