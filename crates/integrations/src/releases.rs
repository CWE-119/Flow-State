use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use std::{io::Read, time::Duration};

const REPOSITORY: &str = match option_env!("FLOWSTATE_RELEASE_REPOSITORY") {
    Some(repository) => repository,
    None => "CWE-119/focus-flow-dashboard",
};
const RESPONSE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Published {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

pub struct Release {
    pub version: String,
    pub page: String,
    pub package: Option<String>,
    pub checksums: Option<String>,
}

pub fn check(current: &str, platform: Option<&str>) -> Result<Option<Release>> {
    let api = format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=100");
    let response = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .user_agent("FlowState-Native")
        .build()?
        .get(api)
        .header("Accept", "application/vnd.github+json")
        .send()
        .context("Could not reach the native release feed")?
        .error_for_status()?;
    let mut bytes = Vec::new();
    response.take(RESPONSE_LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= RESPONSE_LIMIT,
        "Release feed exceeds 4 MiB"
    );
    let releases = serde_json::from_slice(&bytes).context("Could not read the release feed")?;
    Ok(select(releases, &Version::parse(current)?, platform))
}

fn select(releases: Vec<Published>, current: &Version, platform: Option<&str>) -> Option<Release> {
    let (version, release) = releases
        .into_iter()
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix("native-v")?).ok()?;
            (!release.draft
                && !release.prerelease
                && version.pre.is_empty()
                && version.build.is_empty()
                && version > *current)
                .then_some((version, release))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))?;
    let root = format!("https://github.com/{REPOSITORY}/releases");
    let tag = release.tag_name;
    let download = |name: &str| {
        release
            .assets
            .iter()
            .any(|asset| asset.name == name)
            .then(|| format!("{root}/download/{tag}/{name}"))
    };
    // Releases published before the rename use the FocusFlow package name.
    let package = platform.and_then(|suffix| {
        download(&format!("FlowState-{version}-{suffix}"))
            .or_else(|| download(&format!("FocusFlow-{version}-{suffix}")))
    });
    Some(Release {
        version: version.to_string(),
        page: format!("{root}/tag/{tag}"),
        package,
        checksums: download("SHA256SUMS.txt"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_electron_and_preview_versions_and_builds_trusted_asset_links() {
        let list = || {
            serde_json::from_str(r#"[
          {"tag_name":"v99.0.0","draft":false,"prerelease":false,"assets":[]},
          {"tag_name":"native-v8.0.0","draft":true,"prerelease":false,"assets":[]},
          {"tag_name":"native-v4.0.0-beta.1","draft":false,"prerelease":true,"assets":[]},
          {"tag_name":"native-v2.1.0","draft":false,"prerelease":false,"assets":[{"name":"FlowState-2.1.0-linux-x64.tar.gz","browser_download_url":"https://example.org/wrong"},{"name":"SHA256SUMS.txt"}]},
          {"tag_name":"native-v2.0.0","draft":false,"prerelease":false,"assets":[]}
        ]"#).unwrap()
        };
        let release = select(list(), &Version::new(2, 0, 0), Some("linux-x64.tar.gz")).unwrap();
        assert_eq!(release.version, "2.1.0");
        assert!(release.package.unwrap().starts_with(&format!(
            "https://github.com/{REPOSITORY}/releases/download/native-v2.1.0/"
        )));
        assert!(release.checksums.unwrap().ends_with("SHA256SUMS.txt"));
        assert!(select(list(), &Version::new(2, 1, 0), None).is_none());
    }
}
