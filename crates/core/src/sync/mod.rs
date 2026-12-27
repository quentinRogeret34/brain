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

use gdrive::GoogleDrive;
use gist::Gist;
use local_folder::LocalFolder;
use s3::S3Target;
use webdav::WebDav;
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
        #[serde(default = "default_sync_key")]
        file_name: String,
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

    /// The same storage, pointed at an attachment kept next to the snapshot. A Gist only holds text.
    fn for_attachment(&self, id: &str) -> Option<Self> {
        let name = format!("brain-file-{id}");
        let beside = |path: &str| match path.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{name}"),
            None => name.clone(),
        };
        let mut config = self.clone();
        match &mut config {
            Self::None | Self::GithubGist { .. } => return None,
            Self::LocalFolder { file_name, .. } | Self::GoogleDrive { file_name, .. } => *file_name = name,
            Self::S3 { key, .. } => *key = beside(key.trim()),
            Self::WebDav { url, .. } => *url = beside(url.trim()),
        }
        Some(config)
    }

    pub fn keeps_attachments(&self) -> bool {
        self.for_attachment("").is_some()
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
    /// An attachment takes longer than the text of the notes.
    files: reqwest::Client,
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

/// One place where the snapshot can be kept.
trait Provider {
    async fn pull(&self, http: &reqwest::Client, secrets: &SyncSecrets) -> Result<Option<Vec<u8>>>;
    async fn push(&self, http: &reqwest::Client, secrets: &SyncSecrets, data: &[u8]) -> Result<()>;
    async fn test(&self, http: &reqwest::Client, secrets: &SyncSecrets) -> Result<String>;
}

/// Runs `$call` on the provider that a config describes. A new provider is one more arm here.
macro_rules! with_provider {
    ($config:expr, None => $none:expr, $provider:ident => $call:expr) => {
        match $config {
            SyncConfig::None => $none,
            SyncConfig::LocalFolder { path, file_name } => {
                let $provider = LocalFolder { path, file_name };
                $call
            }
            SyncConfig::S3 { endpoint, region, bucket, key, path_style } => {
                let $provider = S3Target { endpoint, region, bucket, key, path_style: *path_style };
                $call
            }
            SyncConfig::WebDav { url, username } => {
                let $provider = WebDav { url, username };
                $call
            }
            SyncConfig::GoogleDrive { folder_id, file_name } => {
                let $provider = GoogleDrive { folder_id: folder_id.as_deref(), file_name };
                $call
            }
            SyncConfig::GithubGist { gist_id, file_name } => {
                let $provider = Gist { gist_id: gist_id.as_deref(), file_name };
                $call
            }
        }
    };
}

impl SyncClient {
    pub fn new() -> Self {
        let client = |seconds| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(seconds))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new())
        };
        Self { client: client(30), files: client(300) }
    }

    pub async fn pull_raw(&self, config: &SyncConfig, secrets: &SyncSecrets) -> Result<Option<Vec<u8>>> {
        with_provider!(config, None => Ok(None), provider => provider.pull(&self.client, secrets).await)
    }

    pub async fn push_raw(&self, config: &SyncConfig, secrets: &SyncSecrets, data: &[u8]) -> Result<()> {
        with_provider!(config, None => Ok(()), provider => provider.push(&self.client, secrets, data).await)
    }

    pub async fn pull_attachment(&self, config: &SyncConfig, secrets: &SyncSecrets, id: &str) -> Result<Option<Vec<u8>>> {
        let Some(config) = config.for_attachment(id) else { return Ok(None) };
        with_provider!(&config, None => Ok(None), provider => provider.pull(&self.files, secrets).await)
    }

    pub async fn push_attachment(&self, config: &SyncConfig, secrets: &SyncSecrets, id: &str, data: &[u8]) -> Result<()> {
        let Some(config) = config.for_attachment(id) else { return Ok(()) };
        with_provider!(&config, None => Ok(()), provider => provider.push(&self.files, secrets, data).await)
    }

    pub async fn test_connection(&self, config: &SyncConfig, secrets: &SyncSecrets) -> Result<String> {
        with_provider!(
            config,
            None => Ok("Synchronisation désactivée".to_string()),
            provider => provider.test(&self.client, secrets).await
        )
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
                    file_name: DEFAULT_SYNC_KEY.to_string(),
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

    #[test]
    fn attachments_are_kept_next_to_the_snapshot() {
        let place = |json: serde_json::Value| serde_json::from_value::<SyncConfig>(json).unwrap().for_attachment("ab12");
        let s3 = |key: &str| serde_json::json!({ "provider": "s3", "endpoint": "e", "region": "r", "bucket": "b", "key": key });
        assert!(matches!(place(s3("notes/brain-sync.json")), Some(SyncConfig::S3 { key, .. }) if key == "notes/brain-file-ab12"));
        assert!(matches!(place(s3("brain-sync.json")), Some(SyncConfig::S3 { key, .. }) if key == "brain-file-ab12"));
        for url in ["https://c.fr/dav/Brain/", "https://c.fr/dav/Brain/custom.json"] {
            let config = place(serde_json::json!({ "provider": "webdav", "url": url, "username": "u" }));
            assert!(matches!(config, Some(SyncConfig::WebDav { url, .. }) if url == "https://c.fr/dav/Brain/brain-file-ab12"));
        }
        let drive = place(serde_json::json!({ "provider": "google_drive" }));
        assert!(matches!(drive, Some(SyncConfig::GoogleDrive { file_name, .. }) if file_name == "brain-file-ab12"));
        assert_eq!(place(serde_json::json!({ "provider": "github_gist" })), None);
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
