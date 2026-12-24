//! Where the snapshot of the notes is kept between devices. One file per provider.

mod detect;
mod gdrive;
mod gist;
mod local_folder;
mod s3;
mod webdav;

pub use detect::{DetectedSyncTarget, detect_sync_targets};
pub use local_folder::expand_sync_path;
pub use s3::{S3RequestParams, SignedS3Request};

use local_folder::{pull_local_folder, push_local_folder, test_local_folder};
use s3::S3Target;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DEFAULT_SYNC_KEY: &str = "brain-sync.json";

fn default_sync_key() -> String {
    DEFAULT_SYNC_KEY.to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum SyncConfig {
    #[default]
    None,
    LocalFolder {
        path: String,
    },
    S3 {
        endpoint: String,
        region: String,
        bucket: String,
        #[serde(default = "default_sync_key")]
        key: String,
        #[serde(default)]
        path_style: bool,
    },
    #[serde(rename = "webdav", alias = "web_dav")]
    WebDav {
        url: String,
        username: String,
    },
    GoogleDrive {
        #[serde(default)]
        folder_id: Option<String>,
        #[serde(default = "default_sync_key")]
        file_name: String,
    },
    GithubGist {
        #[serde(default)]
        gist_id: Option<String>,
        #[serde(default = "default_sync_key")]
        file_name: String,
    },
}

impl SyncConfig {
    pub fn provider_name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::LocalFolder { .. } => "local_folder",
            Self::S3 { .. } => "s3",
            Self::WebDav { .. } => "webdav",
            Self::GoogleDrive { .. } => "google_drive",
            Self::GithubGist { .. } => "github_gist",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SyncSecrets {
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub webdav_password: Option<String>,
    pub gdrive_access_token: Option<String>,
    pub gdrive_refresh_token: Option<String>,
    pub gdrive_client_id: Option<String>,
    pub gdrive_client_secret: Option<String>,
    pub github_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncStatus {
    pub ok: bool,
    pub provider: String,
    pub message: String,
    pub pushed: bool,
    pub pulled: bool,
    pub items_merged: usize,
    pub synced_at: i64,
}

pub struct SyncClient {
    client: reqwest::Client,
}

impl Default for SyncClient {
    fn default() -> Self {
        Self::new()
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn join_url_paths(parts: &[&str]) -> String {
    let mut joined = String::new();
    for part in parts {
        let clean = part.trim_matches('/');
        if clean.is_empty() {
            continue;
        }
        joined.push('/');
        joined.push_str(clean);
    }
    if joined.is_empty() {
        "/".to_string()
    } else {
        joined
    }
}

fn effective_sync_name(file_name: &str) -> &str {
    let trimmed = file_name.trim();
    if trimmed.is_empty() {
        DEFAULT_SYNC_KEY
    } else {
        trimmed
    }
}

fn truncate_body(body: &str) -> String {
    let clean = body.trim();
    if clean.chars().count() <= 240 {
        clean.to_string()
    } else {
        let prefix: String = clean.chars().take(240).collect();
        format!("{prefix}…")
    }
}

impl SyncClient {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    pub async fn pull_raw(
        &self,
        config: &SyncConfig,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        match config {
            SyncConfig::None => Ok(None),
            SyncConfig::LocalFolder { path } => pull_local_folder(path),
            SyncConfig::S3 { endpoint, region, bucket, key, path_style } => {
                let target = S3Target { endpoint, region, bucket, key, path_style: *path_style };
                self.pull_s3(target, secrets).await
            }
            SyncConfig::WebDav { url, username } => self.pull_webdav(url, username, secrets).await,
            SyncConfig::GoogleDrive {
                folder_id,
                file_name,
            } => {
                self.pull_gdrive(folder_id.as_deref(), file_name, secrets)
                    .await
            }
            SyncConfig::GithubGist { gist_id, file_name } => {
                self.pull_github_gist(gist_id.as_deref(), file_name, secrets)
                    .await
            }
        }
    }

    pub async fn push_raw(
        &self,
        config: &SyncConfig,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        match config {
            SyncConfig::None => Ok(()),
            SyncConfig::LocalFolder { path } => push_local_folder(path, data),
            SyncConfig::S3 { endpoint, region, bucket, key, path_style } => {
                let target = S3Target { endpoint, region, bucket, key, path_style: *path_style };
                self.push_s3(target, secrets, data).await
            }
            SyncConfig::WebDav { url, username } => {
                self.push_webdav(url, username, secrets, data).await
            }
            SyncConfig::GoogleDrive {
                folder_id,
                file_name,
            } => {
                self.push_gdrive(folder_id.as_deref(), file_name, secrets, data)
                    .await
            }
            SyncConfig::GithubGist { gist_id, file_name } => {
                self.push_github_gist(gist_id.as_deref(), file_name, secrets, data)
                    .await
            }
        }
    }

    pub async fn test_connection(
        &self,
        config: &SyncConfig,
        secrets: &SyncSecrets,
    ) -> Result<String> {
        match config {
            SyncConfig::None => Ok("Synchronisation désactivée".to_string()),
            SyncConfig::LocalFolder { path } => test_local_folder(path),
            SyncConfig::S3 { endpoint, region, bucket, key, path_style } => {
                let target = S3Target { endpoint, region, bucket, key, path_style: *path_style };
                self.test_s3(target, secrets).await
            }
            SyncConfig::WebDav { url, username } => self.test_webdav(url, username, secrets).await,
            SyncConfig::GoogleDrive { folder_id, .. } => {
                self.test_gdrive(folder_id.as_deref(), secrets).await
            }
            SyncConfig::GithubGist { gist_id, file_name } => {
                self.test_github_gist(gist_id.as_deref(), file_name, secrets)
                    .await
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_config_serde_roundtrip_all_variants() {
        let configs = [
            (SyncConfig::None, "none"),
            (
                SyncConfig::LocalFolder {
                    path: "~/Library/Mobile Documents/com~apple~CloudDocs/Brain".to_string(),
                },
                "local_folder",
            ),
            (
                SyncConfig::S3 {
                    endpoint: "https://acct.r2.cloudflarestorage.com".to_string(),
                    region: "auto".to_string(),
                    bucket: "brain".to_string(),
                    key: "brain-sync.json".to_string(),
                    path_style: true,
                },
                "s3",
            ),
            (
                SyncConfig::WebDav {
                    url: "https://cloud.example.com/remote.php/dav/files/quentin/Brain/".to_string(),
                    username: "quentin".to_string(),
                },
                "webdav",
            ),
            (
                SyncConfig::GoogleDrive {
                    folder_id: Some("1AbCdEfGh".to_string()),
                    file_name: "brain-sync.json".to_string(),
                },
                "google_drive",
            ),
            (
                SyncConfig::GithubGist {
                    gist_id: Some("abc123".to_string()),
                    file_name: "brain-sync.json".to_string(),
                },
                "github_gist",
            ),
        ];

        for (config, expected_provider) in configs {
            assert_eq!(config.provider_name(), expected_provider);
            let value = serde_json::to_value(&config).unwrap();
            assert_eq!(value["provider"], expected_provider);
            let json = serde_json::to_string(&config).unwrap();
            let decoded: SyncConfig = serde_json::from_str(&json).unwrap();
            assert_eq!(decoded, config);
        }

        // Verify defaults for optional S3 & GoogleDrive fields
        let s3_minimal: SyncConfig = serde_json::from_str(
            r#"{"provider":"s3","endpoint":"https://s3.fr-par.scw.cloud","region":"fr-par","bucket":"b"}"#,
        )
        .unwrap();
        assert_eq!(
            s3_minimal,
            SyncConfig::S3 {
                endpoint: "https://s3.fr-par.scw.cloud".to_string(),
                region: "fr-par".to_string(),
                bucket: "b".to_string(),
                key: DEFAULT_SYNC_KEY.to_string(),
                path_style: false,
            }
        );

        let gdrive_minimal: SyncConfig =
            serde_json::from_str(r#"{"provider":"google_drive"}"#).unwrap();
        assert_eq!(
            gdrive_minimal,
            SyncConfig::GoogleDrive {
                folder_id: None,
                file_name: DEFAULT_SYNC_KEY.to_string(),
            }
        );
    }

    #[tokio::test]
    async fn none_provider_is_noop() {
        let client = SyncClient::new();
        let secrets = SyncSecrets::default();
        assert_eq!(
            client.pull_raw(&SyncConfig::None, &secrets).await.unwrap(),
            None
        );
        client.push_raw(&SyncConfig::None, &secrets, b"{}").await.unwrap();
        let msg = client.test_connection(&SyncConfig::None, &secrets).await.unwrap();
        assert!(!msg.is_empty());
    }
}
