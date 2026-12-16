use super::*;
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, Payload, rand_core::RngCore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, fs};
use zeroize::Zeroizing;

const CONFIG: &str = "calendar.config.v1";
const LIMIT: usize = 256 * 1024;

#[derive(Clone, Default)]
pub struct CalendarSettings {
    pub preferences: String,
    pub credentials: BTreeMap<String, String>,
    pub credentials_unavailable: bool,
}

impl fmt::Debug for CalendarSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CalendarSettings")
            .field("credential_count", &self.credentials.len())
            .field("credentials_unavailable", &self.credentials_unavailable)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize, Deserialize)]
struct DeviceRecord {
    preferences: String,
    encrypted: String,
}

fn key_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".calendar.key");
    name.into()
}

fn device_key(path: &Path, create: bool) -> Result<Zeroizing<[u8; 32]>> {
    let path = key_path(path);
    if create && !path.exists() {
        let mut bytes = Zeroizing::new([0; 32]);
        OsRng.fill_bytes(bytes.as_mut());
        if let Err(error) = write_new_file(&path, bytes.as_slice())
            && !path.is_file()
        {
            return Err(error);
        }
    }
    let metadata = fs::symlink_metadata(&path)?;
    ensure!(
        metadata.is_file() && metadata.len() == 32,
        "Invalid calendar key file"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            metadata.permissions().mode() & 0o077 == 0,
            "Calendar key must be readable only by you"
        );
    }
    use std::io::Read;
    let mut bytes = Zeroizing::new([0; 32]);
    fs::File::open(path)?.read_exact(bytes.as_mut())?;
    Ok(bytes)
}

impl Store {
    pub fn calendar_settings(&self) -> Result<CalendarSettings> {
        let Some(record) = self.setting(CONFIG)? else {
            return Ok(CalendarSettings {
                preferences: self.setting("calendar.connections")?.unwrap_or_default(),
                ..Default::default()
            });
        };
        let record: DeviceRecord =
            serde_json::from_str(&record).context("Invalid calendar configuration")?;
        let mut settings = CalendarSettings {
            preferences: record.preferences,
            ..Default::default()
        };
        if !record.encrypted.is_empty() {
            match self.open_calendar_credentials(&record.encrypted) {
                Ok(credentials) => settings.credentials = credentials,
                Err(_) => settings.credentials_unavailable = true,
            }
        }
        Ok(settings)
    }

    fn open_calendar_credentials(&self, encoded: &str) -> Result<BTreeMap<String, String>> {
        ensure!(
            encoded.len() <= LIMIT * 2,
            "Calendar credentials exceed the storage limit"
        );
        let bytes = STANDARD.decode(encoded)?;
        ensure!(bytes.len() >= 28, "Invalid calendar credential envelope");
        let key = device_key(&self.path, false)?;
        let cipher = Aes256Gcm::new_from_slice(key.as_slice()).context("Invalid calendar key")?;
        let (nonce, ciphertext) = bytes.split_at(12);
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    Nonce::from_slice(nonce),
                    Payload {
                        msg: ciphertext,
                        aad: CONFIG.as_bytes(),
                    },
                )
                .map_err(|_| anyhow::anyhow!("Could not open saved calendar credentials"))?,
        );
        serde_json::from_slice(&plaintext).context("Invalid calendar credentials")
    }

    pub fn save_calendar_settings(&self, settings: &CalendarSettings) -> Result<()> {
        ensure!(
            settings.preferences.len() <= LIMIT,
            "Calendar preferences exceed the storage limit"
        );
        let mut encrypted = String::new();
        if !settings.credentials.is_empty() {
            let plaintext = Zeroizing::new(serde_json::to_vec(&settings.credentials)?);
            ensure!(
                plaintext.len() <= LIMIT,
                "Calendar credentials exceed the storage limit"
            );
            let key = device_key(&self.path, true)?;
            let cipher =
                Aes256Gcm::new_from_slice(key.as_slice()).context("Invalid calendar key")?;
            let mut nonce = [0; 12];
            OsRng.fill_bytes(&mut nonce);
            let ciphertext = cipher
                .encrypt(
                    Nonce::from_slice(&nonce),
                    Payload {
                        msg: &plaintext,
                        aad: CONFIG.as_bytes(),
                    },
                )
                .map_err(|_| anyhow::anyhow!("Could not encrypt calendar credentials"))?;
            let mut bytes = nonce.to_vec();
            bytes.extend(ciphertext);
            encrypted = STANDARD.encode(bytes);
        }
        self.set_setting(
            CONFIG,
            &serde_json::to_string(&DeviceRecord {
                preferences: settings.preferences.clone(),
                encrypted,
            })?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_credentials_reopen_locally_and_are_excluded_from_backups() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("source.db");
        let store = Store::open(&file)?;
        store.set_setting("calendar.connections", "[]")?;
        assert_eq!(store.calendar_settings()?.preferences, "[]");
        let settings = CalendarSettings {
            preferences: r#"{"desktop_alerts":true}"#.into(),
            credentials: BTreeMap::from([("course".into(), "fixture-sensitive-value".into())]),
            ..Default::default()
        };
        store.save_calendar_settings(&settings)?;
        let record = store.setting(CONFIG)?.unwrap();
        assert!(!record.contains("fixture-sensitive-value"));
        assert!(!serde_json::to_string(&store.snapshot()?)?.contains(CONFIG));
        assert_eq!(
            Store::open(&file)?.calendar_settings()?.credentials,
            settings.credentials
        );
        let copied = Store::open(&dir.path().join("copy.db"))?;
        copied.set_setting(CONFIG, &record)?;
        assert!(copied.calendar_settings()?.credentials_unavailable);
        assert_eq!(
            copied.calendar_settings()?.preferences,
            settings.preferences
        );
        store.save_calendar_settings(&CalendarSettings::default())?;
        assert!(store.calendar_settings()?.credentials.is_empty());
        Ok(())
    }
}
