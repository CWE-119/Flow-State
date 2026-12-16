//! Read-only Canvas LMS / Google Calendar imports. A batch is applied only after every page succeeds.
pub mod catalog;
pub mod crossref;
pub mod github;
pub mod releases;
use anyhow::{Context, Result, bail, ensure};
use chrono::{Duration, NaiveDate, Utc};
use flowstate_domain::Deadline;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    io::Read,
    time::Duration as Timeout,
};
use url::Url;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Provider {
    #[default]
    Canvas,
    Google,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GoogleAuth {
    #[default]
    AccessToken,
    PublicApiKey,
    RefreshToken,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    #[serde(default)]
    pub profile_id: String,
    pub name: String,
    pub provider: Provider,
    pub base_url: String,
    pub calendar_id: String,
    pub credential_env: String,
    pub google_auth: GoogleAuth,
    pub client_id: String,
    pub client_secret_env: String,
}
impl Default for Connection {
    fn default() -> Self {
        Self {
            profile_id: uuid::Uuid::new_v4().to_string(),
            name: "Canvas LMS".into(),
            provider: Provider::Canvas,
            base_url: String::new(),
            calendar_id: "primary".into(),
            credential_env: String::new(),
            google_auth: GoogleAuth::AccessToken,
            client_id: String::new(),
            client_secret_env: String::new(),
        }
    }
}
impl Connection {
    pub fn scope(&self) -> String {
        let origin = match self.provider {
            Provider::Canvas => format!("canvas:{}", self.base_url.trim_end_matches('/')),
            Provider::Google => format!("google:{}", self.calendar_id),
        };
        if self.profile_id.is_empty() {
            origin
        } else {
            format!("{origin}:profile:{}", self.profile_id)
        }
    }
    fn event_account(&self) -> String {
        if self.profile_id.is_empty() {
            match self.provider {
                Provider::Canvas => self.base_url.trim_end_matches('/').to_owned(),
                Provider::Google => self.calendar_id.clone(),
            }
        } else {
            self.scope()
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.profile_id.is_empty() || uuid::Uuid::parse_str(&self.profile_id).is_ok(),
            "Invalid connection identifier"
        );
        ensure!(
            !self.name.trim().is_empty() && self.name.len() <= 120,
            "Name your connection"
        );
        if self.provider == Provider::Canvas {
            let url =
                Url::parse(&self.base_url).context("Enter your school's Canvas HTTPS address")?;
            ensure!(
                url.scheme() == "https"
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && url.path() == "/",
                "Use the Canvas HTTPS origin without a course path, credentials, or query string"
            );
        } else {
            ensure!(
                !self.calendar_id.trim().is_empty() && self.calendar_id.len() <= 1000,
                "Enter a calendar ID"
            );
        }
        for key in [&self.credential_env, &self.client_secret_env] {
            ensure!(
                key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "Credential variable names may contain only letters, digits and underscores"
            );
        }
        Ok(())
    }
}
pub struct Page {
    pub data: Value,
    pub link: Option<String>,
}
pub trait Transport {
    fn get(&mut self, url: &Url, headers: &[(String, String)]) -> Result<Page>;
}
struct Http {
    client: reqwest::blocking::Client,
}
impl Transport for Http {
    fn get(&mut self, url: &Url, headers: &[(String, String)]) -> Result<Page> {
        let mut request = self
            .client
            .get(url.clone())
            .header("Accept", "application/json");
        for (key, value) in headers {
            request = request.header(key, value);
        }
        let response = request
            .send()
            .map_err(|_| anyhow::anyhow!("Could not reach the calendar provider securely"))?;
        ensure!(
            response.status().is_success(),
            "Provider returned HTTP {}. Check credentials, calendar access, or rate limits.",
            response.status().as_u16()
        );
        let link = response
            .headers()
            .get("link")
            .and_then(|h| h.to_str().ok())
            .map(str::to_owned);
        let mut bytes = Vec::new();
        response.take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "Provider response exceeds 4 MiB"
        );
        Ok(Page {
            data: serde_json::from_slice(&bytes).context("Invalid provider response")?,
            link,
        })
    }
}
fn credential(name: &str) -> Result<String> {
    ensure!(
        !name.is_empty(),
        "Enter a session credential or its environment variable name"
    );
    std::env::var(name).context("Credential environment variable is not set")
}
pub fn sync(connection: &Connection, session_credential: &str) -> Result<Vec<Deadline>> {
    connection.validate()?;
    let mut key = if session_credential.is_empty() {
        credential(&connection.credential_env)?
    } else {
        session_credential.to_owned()
    };
    let client = reqwest::blocking::Client::builder()
        .timeout(Timeout::from_secs(25))
        .connect_timeout(Timeout::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    if connection.provider == Provider::Google && connection.google_auth == GoogleAuth::RefreshToken
    {
        ensure!(
            !connection.client_id.is_empty(),
            "Enter the Google OAuth client ID"
        );
        let mut fields = vec![
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", key),
            ("client_id", connection.client_id.clone()),
        ];
        if !connection.client_secret_env.is_empty() {
            fields.push(("client_secret", credential(&connection.client_secret_env)?));
        }
        let response = client
            .post("https://oauth2.googleapis.com/token")
            .form(&fields)
            .send()
            .map_err(|_| anyhow::anyhow!("Google token refresh could not connect"))?;
        ensure!(
            response.status().is_success(),
            "Google token refresh failed. Reauthorize your OAuth client."
        );
        let mut bytes = Vec::new();
        response.take(65537).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 65536, "Token response too large");
        key = serde_json::from_slice::<Value>(&bytes)?["access_token"]
            .as_str()
            .context("Google did not return an access token")?
            .to_owned();
    }
    fetch(connection, &key, &mut Http { client })
}
fn external_id(provider: &str, account: &str, id: &str) -> String {
    let digest = Sha256::digest(serde_json::to_vec(&[account, id]).expect("strings"));
    format!(
        "import-{provider}-{}",
        format!("{digest:x}").chars().take(40).collect::<String>()
    )
}
fn iso(value: Option<&Value>) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(value?.as_str()?)
        .ok()
        .map(|d| d.to_rfc3339())
}
fn safe_url(value: Option<&Value>, base: Option<&Url>) -> Option<String> {
    let text = value?.as_str()?;
    let url = Url::parse(text)
        .or_else(|_| {
            base.context("no base")
                .map_err(|_| url::ParseError::RelativeUrlWithoutBase)?
                .join(text)
        })
        .ok()?;
    if ["https", "http"].contains(&url.scheme())
        && url.username().is_empty()
        && url.password().is_none()
    {
        Some(url.to_string())
    } else {
        None
    }
}
fn limited(text: &str, len: usize) -> String {
    text.chars().take(len).collect()
}
/// Public for deterministic provider fixtures; only sync() resolves credentials or performs HTTP.
pub fn fetch(
    connection: &Connection,
    key: &str,
    transport: &mut impl Transport,
) -> Result<Vec<Deadline>> {
    connection.validate()?;
    ensure!(!key.trim().is_empty(), "A calendar credential is required");
    let from = (Utc::now() - Duration::days(30)).to_rfc3339();
    let until = (Utc::now() + Duration::days(365)).to_rfc3339();
    let mut headers = vec![];
    let mut url = match connection.provider {
        Provider::Canvas => {
            headers.push(("Authorization".into(), format!("Bearer {key}")));
            let mut url = Url::parse(&connection.base_url)?.join("/api/v1/planner/items")?;
            url.query_pairs_mut().extend_pairs([
                ("start_date", from.as_str()),
                ("end_date", until.as_str()),
                ("per_page", "100"),
                ("filter", "incomplete_items"),
            ]);
            url
        }
        Provider::Google => {
            headers.push(if connection.google_auth == GoogleAuth::PublicApiKey {
                ("X-Goog-Api-Key".into(), key.into())
            } else {
                ("Authorization".into(), format!("Bearer {key}"))
            });
            let mut url = Url::parse("https://www.googleapis.com/calendar/v3/calendars/")?;
            url.path_segments_mut()
                .map_err(|_| anyhow::anyhow!("Invalid calendar path"))?
                .pop_if_empty()
                .push(&connection.calendar_id)
                .push("events");
            url.query_pairs_mut().extend_pairs([
                ("timeMin", from.as_str()),
                ("timeMax", until.as_str()),
                ("singleEvents", "true"),
                ("maxResults", "2500"),
            ]);
            url
        }
    };
    let origin = url.origin();
    let path = url.path().to_owned();
    let mut visited = HashSet::new();
    let mut result = BTreeMap::new();
    loop {
        ensure!(
            visited.len() < 100 && visited.insert(url.to_string()),
            "Provider pagination did not finish. Existing deadlines are unchanged."
        );
        let page = transport.get(&url, &headers)?;
        let items = if connection.provider == Provider::Canvas {
            page.data.as_array()
        } else {
            page.data["items"].as_array()
        }
        .context("Provider returned an unexpected event list")?;
        for item in items {
            let deadline = match connection.provider {
                Provider::Canvas => {
                    let kind = item["plannable_type"].as_str().unwrap_or("");
                    if !["assignment", "quiz", "discussion_topic", "calendar_event"].contains(&kind)
                        || item["plannable_id"].is_null()
                        || item["plannable"]["workflow_state"] == "deleted"
                        || item["planner_override"]["marked_complete"] == true
                    {
                        continue;
                    }
                    let Some(end) = iso(item.get("plannable_date"))
                        .or_else(|| iso(item["plannable"].get("due_at")))
                        .or_else(|| iso(item["plannable"].get("end_at")))
                    else {
                        continue;
                    };
                    let id = format!("{}:{kind}:{}", item["course_id"], item["plannable_id"]);
                    Deadline {
                        id: external_id("canvas", &connection.event_account(), &id),
                        source: "canvas".into(),
                        title: limited(
                            item["plannable"]["title"]
                                .as_str()
                                .or_else(|| item["plannable"]["name"].as_str())
                                .unwrap_or("Untitled assignment"),
                            160,
                        ),
                        context: limited(
                            item["context_name"].as_str().unwrap_or("Canvas LMS"),
                            120,
                        ),
                        start: None,
                        end,
                        url: safe_url(item.get("html_url"), Some(&url)),
                    }
                }
                Provider::Google => {
                    let Some(id) = item["id"].as_str() else {
                        continue;
                    };
                    if item["status"] == "cancelled" {
                        continue;
                    }
                    let end = iso(item["end"].get("dateTime")).or_else(|| {
                        let date =
                            NaiveDate::parse_from_str(item["end"]["date"].as_str()?, "%Y-%m-%d")
                                .ok()?;
                        Some(date.checked_sub_signed(Duration::days(1))?.to_string())
                    });
                    let Some(end) = end else {
                        continue;
                    };
                    Deadline {
                        id: external_id("google", &connection.event_account(), id),
                        source: "google".into(),
                        title: limited(item["summary"].as_str().unwrap_or("Untitled event"), 160),
                        context: limited(
                            page.data["summary"]
                                .as_str()
                                .unwrap_or(&connection.calendar_id),
                            120,
                        ),
                        start: iso(item["start"].get("dateTime")),
                        end,
                        url: safe_url(item.get("htmlLink"), None),
                    }
                }
            };
            result.insert(deadline.id.clone(), deadline);
        }
        ensure!(result.len() <= 100_000, "Provider returned too many events");
        match connection.provider {
            Provider::Google => {
                if let Some(token) = page.data["nextPageToken"].as_str() {
                    let mut pairs = url
                        .query_pairs()
                        .filter(|(k, _)| k != "pageToken")
                        .map(|(k, v)| (k.into_owned(), v.into_owned()))
                        .collect::<Vec<_>>();
                    pairs.push(("pageToken".into(), token.into()));
                    url.set_query(None);
                    url.query_pairs_mut().extend_pairs(pairs);
                } else {
                    break;
                }
            }
            Provider::Canvas => {
                let next = page
                    .link
                    .as_deref()
                    .and_then(|l| l.split(',').find(|p| p.contains("rel=\"next\"")))
                    .and_then(|p| p.split('<').nth(1))
                    .and_then(|p| p.split('>').next());
                if let Some(next) = next {
                    let next = url.join(next)?;
                    if next.origin() != origin
                        || next.path() != path
                        || !next.username().is_empty()
                        || next.password().is_some()
                    {
                        bail!("Canvas returned an unsafe pagination URL; nothing was imported");
                    }
                    url = next;
                } else {
                    break;
                }
            }
        }
    }
    Ok(result.into_values().collect())
}
/// Fetch a user-selected note image without cookies or cross-host redirects.
pub fn fetch_note_image(source: &str) -> anyhow::Result<Vec<u8>> {
    use std::io::Read;
    const LIMIT: u64 = 8 * 1024 * 1024;
    let url = reqwest::Url::parse(source)?;
    anyhow::ensure!(
        url.scheme() == "https" && url.username().is_empty() && url.password().is_none(),
        "Image preview requires an HTTPS URL without credentials"
    );
    let response = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()?
        .get(url)
        .send()?
        .error_for_status()?;
    anyhow::ensure!(
        response.status().is_success(),
        "Image URL redirected; open the original in a browser"
    );
    let mut bytes = Vec::new();
    response.take(LIMIT + 1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= LIMIT, "Image exceeds 8 MiB");
    Ok(bytes)
}
