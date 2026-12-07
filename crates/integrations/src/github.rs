//! GitHub transports already-encrypted snapshots. Tokens stay in the caller's session.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::blocking::{Client, RequestBuilder};
use serde::Deserialize;
use std::{io::Read, time::Duration};

const CONTENT: &str = "focusflow/workspace.native.enc.json";
const REACT_CONTENT: &str = "focusflow/workspace.enc.json";
const LIMIT: usize = 32 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct Repository {
    owner: String,
    name: String,
}

pub struct RemoteBackup {
    pub sha: String,
    pub bytes: Vec<u8>,
}

#[derive(Deserialize)]
struct Metadata {
    sha: String,
    size: usize,
    #[serde(rename = "type")]
    kind: String,
    encoding: Option<String>,
    content: Option<String>,
}

impl Repository {
    pub fn display_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub fn new(owner: &str, name: &str) -> Result<Self> {
        let owner = owner.trim();
        let name = name.trim();
        ensure!(
            (1..=39).contains(&owner.len())
                && owner
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && (1..=100).contains(&name.len())
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
                && name != "."
                && name != "..",
            "Enter a valid GitHub owner and repository name",
        );
        Ok(Self {
            owner: owner.into(),
            name: name.into(),
        })
    }

    fn root(&self) -> String {
        format!("https://api.github.com/repos/{}/{}", self.owner, self.name)
    }

    fn connect(&self, token: &str) -> Result<Client> {
        ensure!(
            !token.is_empty() && token.len() <= 8192 && !token.chars().any(char::is_whitespace),
            "Enter a GitHub token"
        );
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()?;
        #[derive(Deserialize)]
        struct Visibility {
            private: bool,
        }
        let visibility: Visibility = serde_json::from_slice(
            &response(request(client.get(self.root()), token), 1024 * 1024, false)?
                .context("GitHub repository could not be read")?,
        )?;
        ensure!(visibility.private, "Choose a private GitHub repository");
        Ok(client)
    }

    pub fn download(&self, token: &str, from_react: bool) -> Result<Option<RemoteBackup>> {
        let client = self.connect(token)?;
        self.download_with(
            &client,
            token,
            if from_react { REACT_CONTENT } else { CONTENT },
        )
    }

    fn download_with(
        &self,
        client: &Client,
        token: &str,
        path: &str,
    ) -> Result<Option<RemoteBackup>> {
        let root = self.root();
        let builder = request(client.get(format!("{root}/contents/{path}")), token)
            .header("Accept", "application/vnd.github.object+json");
        let Some(metadata) = response(builder, LIMIT * 2, true)? else {
            return Ok(None);
        };
        let metadata: Metadata = serde_json::from_slice(&metadata)?;
        ensure!(
            metadata.kind == "file" && metadata.size <= LIMIT && valid_sha(&metadata.sha),
            "GitHub backup is not a supported workspace file"
        );
        let bytes = if metadata.encoding.as_deref() == Some("base64") {
            let content = metadata
                .content
                .context("GitHub returned an empty backup")?;
            STANDARD.decode(
                content
                    .bytes()
                    .filter(|byte| !byte.is_ascii_whitespace())
                    .collect::<Vec<_>>(),
            )?
        } else {
            let builder = request(
                client.get(format!("{root}/git/blobs/{}", metadata.sha)),
                token,
            )
            .header("Accept", "application/vnd.github.raw+json");
            response(builder, LIMIT, false)?.context("GitHub backup disappeared")?
        };
        ensure!(
            bytes.len() == metadata.size,
            "GitHub response size did not match the backup"
        );
        Ok(Some(RemoteBackup {
            sha: metadata.sha,
            bytes,
        }))
    }

    /// GitHub's expected blob SHA provides optimistic concurrency for overwrites.
    pub fn upload(&self, token: &str, expected: Option<&str>, sealed: &[u8]) -> Result<String> {
        ensure!(
            !sealed.is_empty() && sealed.len() <= LIMIT,
            "Encrypted backup exceeds the GitHub sync limit"
        );
        if let Some(sha) = expected {
            ensure!(valid_sha(sha), "Invalid GitHub backup version");
        }
        let client = self.connect(token)?;
        let mut body = serde_json::json!({"message":"Update encrypted FocusFlow native workspace", "content": STANDARD.encode(sealed)});
        if let Some(sha) = expected {
            body["sha"] = sha.into();
        }
        let builder = request(
            client.put(format!("{}/contents/{CONTENT}", self.root())),
            token,
        )
        .json(&body);
        #[derive(Deserialize)]
        struct CommitResult {
            content: Content,
        }
        #[derive(Deserialize)]
        struct Content {
            sha: String,
        }
        let reply = response(builder, 4 * 1024 * 1024, false)?
            .context("GitHub did not return the saved version")?;
        let result: CommitResult =
            serde_json::from_slice(&reply).context("Could not read the saved GitHub version")?;
        ensure!(
            valid_sha(&result.content.sha),
            "GitHub returned an invalid saved version"
        );
        Ok(result.content.sha)
    }
}

fn valid_sha(sha: &str) -> bool {
    matches!(sha.len(), 40 | 64) && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn request(builder: RequestBuilder, token: &str) -> RequestBuilder {
    builder
        .bearer_auth(token)
        .header("User-Agent", "FocusFlow Native")
        .header("X-GitHub-Api-Version", "2026-03-10")
}

fn response(builder: RequestBuilder, limit: usize, allow_missing: bool) -> Result<Option<Vec<u8>>> {
    let reply = builder.send().context("GitHub could not be reached")?;
    let status = reply.status().as_u16();
    if status == 404 && allow_missing {
        return Ok(None);
    }
    if matches!(status, 409 | 422) {
        bail!("GitHub refused the change. Fetch a fresh preview before retrying.");
    }
    ensure!(
        reply.status().is_success(),
        "GitHub returned HTTP {status}. Check repository access and permissions."
    );
    let mut bytes = Vec::new();
    reply.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= limit,
        "GitHub response exceeds the backup limit"
    );
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_the_private_repository_url_components() {
        assert!(Repository::new("student", "research-notes").is_ok());
        assert!(Repository::new("user/repo", "notes").is_err());
        assert!(Repository::new("student", "..").is_err());
        assert!(!valid_sha("abc/../etc"));
    }
}
