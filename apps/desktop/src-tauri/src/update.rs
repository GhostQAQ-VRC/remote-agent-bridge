//! GitHub Releases update feed.

use serde::{Deserialize, Serialize};

const REPO: &str = "GhostQAQ-VRC/remote-agent-bridge";
const API: &str = "https://api.github.com/repos/GhostQAQ-VRC/remote-agent-bridge/releases/latest";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAssetDto {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfoDto {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub url: String,
    pub notes: String,
    pub published_at: String,
    pub assets: Vec<UpdateAssetDto>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub async fn check() -> Result<UpdateInfoDto, String> {
    tauri::async_runtime::spawn_blocking(fetch)
        .await
        .map_err(|err| format!("update task: {err}"))?
}

fn fetch() -> Result<UpdateInfoDto, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("MeshDesk-Updater")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|err| err.to_string())?;
    let response = client
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|err| format!("request failed: {err}"))?;
    if !response.status().is_success() {
        return Err(format!("GitHub API returned {}", response.status()));
    }
    let release: Release = response.json().map_err(|err| err.to_string())?;
    let latest = normalize(&release.tag_name);
    let current = normalize(env!("CARGO_PKG_VERSION"));
    Ok(UpdateInfoDto {
        current: current.clone(),
        latest: latest.clone(),
        available: newer(&latest, &current),
        url: if release.html_url.is_empty() {
            format!("https://github.com/{REPO}/releases")
        } else {
            release.html_url
        },
        notes: if release.body.trim().is_empty() {
            release.name
        } else {
            release.body
        },
        published_at: release.published_at,
        assets: release
            .assets
            .into_iter()
            .map(|asset| UpdateAssetDto {
                name: asset.name,
                url: asset.browser_download_url,
                size: asset.size,
            })
            .collect(),
    })
}

fn normalize(version: &str) -> String {
    version.trim().trim_start_matches(['v', 'V']).to_string()
}

fn newer(latest: &str, current: &str) -> bool {
    let parse = |value: &str| {
        value
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let latest = parse(latest);
    let current = parse(current);
    for i in 0..latest.len().max(current.len()) {
        let a = latest.get(i).copied().unwrap_or(0);
        let b = current.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

#[tauri::command]
pub fn open_release(url: String) -> Result<(), String> {
    if !url.starts_with(&format!("https://github.com/{REPO}/releases")) {
        return Err("unexpected release URL".into());
    }
    open::that(url).map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn check_update() -> Result<UpdateInfoDto, String> {
    check().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"));
    }
}
