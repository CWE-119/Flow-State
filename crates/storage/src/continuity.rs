//! Encrypted workspace snapshots, compatible with the React backup envelope.
use super::*;
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, rand_core::RngCore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use rusqlite::types::{Value as SqlValue, ValueRef};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
};
use zeroize::Zeroizing;

pub const MAX_ENCRYPTED_BYTES: usize = 32 * 1024 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 128 * 1024 * 1024;
const REACT: &[&str] = &[
    "categories",
    "folders",
    "notes",
    "todos",
    "history",
    "sessions",
    "reminders",
    "drawings",
    "annotations",
    "deadlines",
    "glossary_terms",
    "note_versions",
    "note_links",
    "note_mentions",
    "workspaces",
    "workspace_notes",
    "workspace_deadlines",
    "workspace_sessions",
    "readings",
    "study_steps",
    "flashcards",
    "card_reviews",
];
const NATIVE: &[&str] = &[
    "native_drafts",
    "native_trash",
    "native_study_sources",
    "native_provider_items",
    "native_settings",
];
const CITATIONS: &str = "native_reading_citations";

type Row = BTreeMap<String, Value>;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    format: String,
    pub created_at: String,
    tables: BTreeMap<String, Vec<Row>>,
}

#[derive(Deserialize, Serialize)]
struct Envelope {
    format: String,
    salt: String,
    nonce: String,
    tag: String,
    data: String,
}

impl Snapshot {
    pub fn counts(&self) -> BTreeMap<String, usize> {
        self.tables
            .iter()
            .filter(|(name, _)| !name.starts_with("native_"))
            .map(|(name, rows)| (name.clone(), rows.len()))
            .collect()
    }

    pub fn fingerprint(&self) -> Result<String> {
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&self.tables)?)
        ))
    }

    fn compatible_tables(&self) -> Result<()> {
        let expected = match self.format.as_str() {
            "focusflow-snapshot-v1" => REACT.to_vec(),
            "focusflow-snapshot-v2" => REACT.iter().chain(NATIVE).copied().collect(),
            "focusflow-snapshot-v3" => REACT
                .iter()
                .chain(NATIVE)
                .copied()
                .chain([CITATIONS])
                .collect(),
            _ => bail!("Unsupported FlowState snapshot"),
        };
        ensure!(
            self.tables.len() == expected.len()
                && expected
                    .iter()
                    .all(|table| self.tables.contains_key(*table)),
            "Backup contains incomplete or unknown tables"
        );
        ensure!(
            self.tables.values().all(|rows| rows.len() <= 500_000),
            "Backup has too many rows"
        );
        Ok(())
    }

    pub fn seal(&self, passphrase: &str) -> Result<Vec<u8>> {
        ensure!(
            (12..=1024).contains(&passphrase.chars().count()),
            "Use a passphrase of 12–1024 characters"
        );
        let mut salt = [0; 16];
        let mut nonce = [0; 12];
        OsRng.fill_bytes(&mut salt);
        OsRng.fill_bytes(&mut nonce);
        let cipher = cipher(passphrase, &salt)?;
        let json = Zeroizing::new(serde_json::to_vec(self)?);
        ensure!(
            json.len() <= MAX_SNAPSHOT_BYTES,
            "Workspace exceeds the backup limit"
        );
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        gzip.write_all(&json)?;
        let packed = Zeroizing::new(gzip.finish()?);
        let mut data = cipher
            .encrypt(Nonce::from_slice(&nonce), packed.as_slice())
            .map_err(|_| anyhow::anyhow!("Could not encrypt the backup"))?;
        let tag = data.split_off(data.len() - 16);
        let sealed = serde_json::to_vec(&Envelope {
            format: "focusflow-encrypted-v1".into(),
            salt: STANDARD.encode(salt),
            nonce: STANDARD.encode(nonce),
            tag: STANDARD.encode(tag),
            data: STANDARD.encode(data),
        })?;
        ensure!(
            sealed.len() <= MAX_ENCRYPTED_BYTES,
            "Encrypted workspace exceeds 32 MiB"
        );
        Ok(sealed)
    }

    pub fn open(raw: &[u8], passphrase: &str) -> Result<Self> {
        ensure!(
            raw.len() <= MAX_ENCRYPTED_BYTES,
            "Encrypted backup exceeds 32 MiB"
        );
        ensure!(
            (1..=1024).contains(&passphrase.chars().count()),
            "Enter the backup passphrase"
        );
        let envelope: Envelope = serde_json::from_slice(raw).context("Invalid encrypted backup")?;
        ensure!(
            envelope.format == "focusflow-encrypted-v1",
            "Unsupported encrypted backup"
        );
        let salt = STANDARD.decode(&envelope.salt)?;
        let nonce = STANDARD.decode(&envelope.nonce)?;
        let tag = STANDARD.decode(&envelope.tag)?;
        ensure!(
            salt.len() == 16 && nonce.len() == 12 && tag.len() == 16,
            "Invalid encrypted backup"
        );
        let cipher = cipher(passphrase, &salt)?;
        let mut data = STANDARD.decode(&envelope.data)?;
        data.extend_from_slice(&tag);
        let packed = Zeroizing::new(
            cipher
                .decrypt(Nonce::from_slice(&nonce), data.as_slice())
                .map_err(|_| {
                    anyhow::anyhow!(
                        "Could not decrypt the backup. Check the passphrase and file integrity."
                    )
                })?,
        );
        let mut json = Zeroizing::new(Vec::new());
        GzDecoder::new(packed.as_slice())
            .take(MAX_SNAPSHOT_BYTES as u64 + 1)
            .read_to_end(&mut json)?;
        ensure!(
            json.len() <= MAX_SNAPSHOT_BYTES,
            "Backup expands beyond 128 MiB"
        );
        let snapshot: Self = serde_json::from_slice(&json).context("Invalid workspace snapshot")?;
        snapshot.compatible_tables()?;
        Ok(snapshot)
    }

    pub fn read(path: &Path, passphrase: &str) -> Result<Self> {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_ENCRYPTED_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::open(&bytes, passphrase)
    }
}

fn cipher(passphrase: &str, salt: &[u8]) -> Result<Aes256Gcm> {
    let mut key = Zeroizing::new([0; 32]);
    let params = scrypt::Params::new(14, 8, 1, 32).context("Invalid backup key parameters")?;
    scrypt::scrypt(passphrase.as_bytes(), salt, &params, key.as_mut())
        .context("Could not derive the backup key")?;
    Aes256Gcm::new_from_slice(key.as_ref()).context("Invalid backup key")
}

impl Store {
    pub fn snapshot(&self) -> Result<Snapshot> {
        let tx = self.db.unchecked_transaction()?;
        let snapshot = read_tables(&tx)?;
        tx.commit()?;
        Ok(snapshot)
    }

    pub fn encrypted_backup(&self, path: &Path, passphrase: &str) -> Result<()> {
        write_new_file(path, &self.snapshot()?.seal(passphrase)?)
    }

    /// Try the import against an isolated database before asking the user to restore it.
    pub fn validate_snapshot(&self, snapshot: &Snapshot) -> Result<()> {
        let scratch = tempfile::tempdir()?;
        let mut test = Store::open(&scratch.path().join("validation.db"))?;
        let tx = test.db.transaction()?;
        replace_tables(&tx, snapshot)?;
        tx.commit()?;
        test.check()
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &Snapshot,
        expected: &str,
        backup: &Path,
        passphrase: &str,
    ) -> Result<String> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current = read_tables(&tx)?;
        ensure!(
            current.fingerprint()? == expected,
            "The workspace changed since preview. Open the preview again."
        );
        write_new_file(backup, &current.seal(passphrase)?)?;
        replace_tables(&tx, snapshot)?;
        let fingerprint = read_tables(&tx)?.fingerprint()?;
        tx.commit()?;
        Ok(fingerprint)
    }
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn columns(db: &Connection, table: &str) -> Result<Vec<(String, i64)>> {
    Ok(db
        .prepare(&format!("PRAGMA table_info({})", quoted(table)))?
        .query_map([], |row| Ok((row.get(1)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn read_tables(db: &Connection) -> Result<Snapshot> {
    let mut tables = BTreeMap::new();
    let mut total = 0;
    for table in REACT.iter().chain(NATIVE).copied().chain([CITATIONS]) {
        let columns = columns(db, table)?;
        let mut primary: Vec<_> = columns.iter().filter(|(_, primary)| *primary > 0).collect();
        primary.sort_by_key(|(_, order)| order);
        let order = if primary.is_empty() {
            "rowid".to_owned()
        } else {
            primary
                .iter()
                .map(|(key, _)| quoted(key))
                .collect::<Vec<_>>()
                .join(",")
        };
        let filter = if table == "native_settings" {
            " WHERE key GLOB 'task.occurrence.*'"
        } else {
            ""
        };
        let mut stmt = db.prepare(&format!(
            "SELECT * FROM {}{filter} ORDER BY {order}",
            quoted(table)
        ))?;
        let mut rows = stmt.query([])?;
        let mut content = Vec::new();
        while let Some(row) = rows.next()? {
            ensure!(
                content.len() < 500_000,
                "Table {table} has too many rows for a portable backup"
            );
            let mut object = BTreeMap::new();
            for (index, (column, _)) in columns.iter().enumerate() {
                let value = match row.get_ref(index)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(value) => Value::from(value),
                    ValueRef::Real(value) => Value::from(value),
                    ValueRef::Text(bytes) => Value::from(std::str::from_utf8(bytes)?),
                    ValueRef::Blob(_) => {
                        bail!("Backup has an unsupported binary column in {table}")
                    }
                };
                object.insert(column.clone(), value);
            }
            total += serde_json::to_vec(&object)?.len() + 1;
            ensure!(
                total <= MAX_SNAPSHOT_BYTES,
                "Workspace exceeds the snapshot limit"
            );
            content.push(object);
        }
        tables.insert(table.to_owned(), content);
    }
    let format = if tables[CITATIONS].is_empty() {
        tables.remove(CITATIONS);
        "focusflow-snapshot-v2"
    } else {
        "focusflow-snapshot-v3"
    };
    Ok(Snapshot {
        format: format.into(),
        created_at: Utc::now().to_rfc3339(),
        tables,
    })
}

fn replace_tables(tx: &Transaction<'_>, snapshot: &Snapshot) -> Result<()> {
    snapshot.compatible_tables()?;
    tx.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    for table in [CITATIONS]
        .into_iter()
        .chain(NATIVE.iter().rev().chain(REACT.iter().rev()).copied())
    {
        let filter = if table == "native_settings" {
            " WHERE key GLOB 'task.occurrence.*'"
        } else {
            ""
        };
        tx.execute(&format!("DELETE FROM {}{filter}", quoted(table)), [])?;
    }
    // The notes get other ids and texts now. Following the notes folder with what was known
    // about the old ones could overwrite its files, so it has to be chosen again.
    super::mirror::disconnect(tx)?;
    for table in REACT.iter().chain(NATIVE).copied().chain([CITATIONS]) {
        let Some(rows) = snapshot.tables.get(table) else {
            continue;
        };
        let allowed = columns(tx, table)?;
        for row in rows {
            ensure!(
                !row.is_empty()
                    && row
                        .keys()
                        .all(|key| allowed.iter().any(|(column, _)| key == column)),
                "Unknown column in {table}"
            );
            if table == "native_settings" {
                ensure!(
                    row.get("key")
                        .and_then(Value::as_str)
                        .is_some_and(|key| key.starts_with("task.occurrence.")),
                    "Unsupported snapshot setting"
                );
            }
            if table == CITATIONS {
                let raw = row
                    .get("data")
                    .and_then(Value::as_str)
                    .context("Missing citation metadata")?;
                let citation: flowstate_domain::citations::Citation =
                    serde_json::from_str(raw).context("Invalid citation metadata in backup")?;
                citation.validate()?;
            }
            let names = row
                .keys()
                .map(|key| quoted(key))
                .collect::<Vec<_>>()
                .join(",");
            let placeholders = vec!["?"; row.len()].join(",");
            let params = row
                .values()
                .map(|value| match value {
                    Value::Null => Ok(SqlValue::Null),
                    Value::String(text) => Ok(SqlValue::Text(text.clone())),
                    Value::Number(number) => {
                        if let Some(integer) = number.as_i64() {
                            Ok(SqlValue::Integer(integer))
                        } else {
                            Ok(SqlValue::Real(
                                number.as_f64().context("Invalid snapshot number")?,
                            ))
                        }
                    }
                    _ => bail!("Invalid value in {table}"),
                })
                .collect::<Result<Vec<_>>>()?;
            tx.prepare_cached(&format!(
                "INSERT INTO {} ({names}) VALUES ({placeholders})",
                quoted(table)
            ))?
            .execute(rusqlite::params_from_iter(params))?;
        }
    }
    ensure!(
        !tx.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "Backup contains broken relationships"
    );
    Ok(())
}
