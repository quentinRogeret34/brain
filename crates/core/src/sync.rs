use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use hmac::{Hmac, Mac};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub const DEFAULT_SYNC_KEY: &str = "brain-sync.json";

const GOOGLE_OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const GOOGLE_DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
const GITHUB_API_BASE: &str = "https://api.github.com";
const GITHUB_GIST_DESCRIPTION: &str = "Brain sync snapshot (privé)";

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
pub struct DetectedSyncTarget {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub detail: String,
    pub path: Option<String>,
    pub badge: String,
    pub recommended: bool,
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

#[derive(Debug, Clone, Copy)]
pub struct S3RequestParams<'a> {
    pub method: &'a str,
    pub endpoint: &'a str,
    pub region: &'a str,
    pub bucket: &'a str,
    pub key: &'a str,
    pub path_style: bool,
    pub access_key: &'a str,
    pub secret_key: &'a str,
    pub payload: &'a [u8],
    pub unix_secs: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedS3Request {
    pub url: String,
    pub host: String,
    pub canonical_uri: String,
    pub amz_date: String,
    pub payload_hash: String,
    pub authorization: String,
}

#[derive(Debug, Clone, Copy)]
struct S3Target<'a> {
    endpoint: &'a str,
    region: &'a str,
    bucket: &'a str,
    key: &'a str,
    path_style: bool,
}

#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFileRef>,
}

#[derive(Deserialize)]
struct DriveFileRef {
    id: String,
}

pub struct SyncClient {
    client: reqwest::Client,
}

impl Default for SyncClient {
    fn default() -> Self {
        Self::new()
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
            SyncConfig::S3 {
                endpoint,
                region,
                bucket,
                key,
                path_style,
            } => {
                self.pull_s3(
                    S3Target {
                        endpoint,
                        region,
                        bucket,
                        key,
                        path_style: *path_style,
                    },
                    secrets,
                )
                .await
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
            SyncConfig::S3 {
                endpoint,
                region,
                bucket,
                key,
                path_style,
            } => {
                self.push_s3(
                    S3Target {
                        endpoint,
                        region,
                        bucket,
                        key,
                        path_style: *path_style,
                    },
                    secrets,
                    data,
                )
                .await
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
            SyncConfig::S3 {
                endpoint,
                region,
                bucket,
                key,
                path_style,
            } => {
                self.test_s3(
                    S3Target {
                        endpoint,
                        region,
                        bucket,
                        key,
                        path_style: *path_style,
                    },
                    secrets,
                )
                .await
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

    fn resolve_github_token(secrets: &SyncSecrets) -> Result<String> {
        if let Some(tok) = secrets
            .github_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(tok.to_string());
        }
        crate::connectors::github::gh_cli_token().ok_or_else(|| {
            anyhow::anyhow!(
                "Aucun token GitHub : connecte `gh auth login` dans le terminal ou renseigne un Personal Access Token (scope gist)."
            )
        })
    }

    async fn find_github_gist_id(
        &self,
        token: &str,
        file_name: &str,
    ) -> Result<Option<String>> {
        let resp = self
            .client
            .get(format!("{GITHUB_API_BASE}/gists?per_page=50"))
            .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
            .header(reqwest::header::USER_AGENT, "brain-app")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .context("requête GitHub Gists impossible")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            bail!("Erreur GitHub ({status}) : {}", truncate_body(&body));
        }
        let gists: Vec<serde_json::Value> = resp.json().await.unwrap_or_default();
        for g in gists {
            let has_file = g
                .get("files")
                .and_then(|f| f.as_object())
                .map(|m| m.contains_key(file_name))
                .unwrap_or(false);
            if has_file && let Some(id) = g.get("id").and_then(|v| v.as_str()) {
                return Ok(Some(id.to_string()));
            }
        }
        Ok(None)
    }

    async fn pull_github_gist(
        &self,
        gist_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let token = Self::resolve_github_token(secrets)?;
        let file = if file_name.trim().is_empty() {
            DEFAULT_SYNC_KEY
        } else {
            file_name.trim()
        };
        let target_id = match gist_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => Some(id.to_string()),
            None => self.find_github_gist_id(&token, file).await?,
        };
        let Some(id) = target_id else {
            return Ok(None);
        };

        let resp = self
            .client
            .get(format!("{GITHUB_API_BASE}/gists/{id}"))
            .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
            .header(reqwest::header::USER_AGENT, "brain-app")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .context("lecture Gist GitHub impossible")?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Erreur GitHub Gist ({status}) : {}", truncate_body(&body));
        }
        let payload: serde_json::Value = resp.json().await.context("JSON Gist invalide")?;
        let Some(file_obj) = payload.get("files").and_then(|f| f.get(file)) else {
            return Ok(None);
        };
        if file_obj
            .get("truncated")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            && let Some(raw_url) = file_obj.get("raw_url").and_then(|v| v.as_str())
        {
            let raw_resp = self
                .client
                .get(raw_url)
                .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
                .header(reqwest::header::USER_AGENT, "brain-app")
                .send()
                .await
                .context("téléchargement raw_url Gist impossible")?;
            return Ok(Some(raw_resp.bytes().await?.to_vec()));
        }
        Ok(file_obj
            .get("content")
            .and_then(|v| v.as_str())
            .map(|s| s.as_bytes().to_vec()))
    }

    async fn push_github_gist(
        &self,
        gist_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let token = Self::resolve_github_token(secrets)?;
        let file = if file_name.trim().is_empty() {
            DEFAULT_SYNC_KEY
        } else {
            file_name.trim()
        };
        let content = std::str::from_utf8(data).context("snapshot UTF-8 invalide")?;
        let target_id = match gist_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => Some(id.to_string()),
            None => self.find_github_gist_id(&token, file).await?,
        };

        let body = serde_json::json!({
            "description": GITHUB_GIST_DESCRIPTION,
            "public": false,
            "files": {
                file: { "content": content }
            }
        });

        let resp = if let Some(id) = target_id {
            self.client
                .patch(format!("{GITHUB_API_BASE}/gists/{id}"))
                .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
                .header(reqwest::header::USER_AGENT, "brain-app")
                .header(reqwest::header::ACCEPT, "application/vnd.github+json")
                .json(&body)
                .send()
                .await
                .context("mise à jour Gist GitHub impossible")?
        } else {
            self.client
                .post(format!("{GITHUB_API_BASE}/gists"))
                .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
                .header(reqwest::header::USER_AGENT, "brain-app")
                .header(reqwest::header::ACCEPT, "application/vnd.github+json")
                .json(&body)
                .send()
                .await
                .context("création Gist GitHub impossible")?
        };
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            bail!("Erreur écriture GitHub Gist ({status}) : {}", truncate_body(&err_body));
        }
        Ok(())
    }

    async fn test_github_gist(
        &self,
        gist_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
    ) -> Result<String> {
        let token = Self::resolve_github_token(secrets)?;
        let resp = self
            .client
            .get(format!("{GITHUB_API_BASE}/user"))
            .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
            .header(reqwest::header::USER_AGENT, "brain-app")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .context("connexion GitHub impossible")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("Token GitHub refusé ({status}) : {}", truncate_body(&body));
        }
        let user: serde_json::Value = resp.json().await.unwrap_or_default();
        let login = user
            .get("login")
            .and_then(|v| v.as_str())
            .unwrap_or("compte GitHub");
        let file = if file_name.trim().is_empty() {
            DEFAULT_SYNC_KEY
        } else {
            file_name.trim()
        };
        let found = match gist_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => Some(id.to_string()),
            None => self.find_github_gist_id(&token, file).await?,
        };
        Ok(match found {
            Some(_) => format!("Connecté à GitHub (@{login}) · Gist privé détecté"),
            None => format!("Connecté à GitHub (@{login}) · Gist privé créé à la 1ʳᵉ synchro"),
        })
    }

    async fn pull_s3(
        &self,
        target: S3Target<'_>,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "GET",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: &[],
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .get(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .send()
            .await
            .context("requête S3 GET impossible")?;

        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!("Erreur S3 ({status}) : {}", truncate_body(&body));
        }

        let bytes = response
            .bytes()
            .await
            .context("lecture de la réponse S3 impossible")?;
        Ok(Some(bytes.to_vec()))
    }

    async fn push_s3(
        &self,
        target: S3Target<'_>,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "PUT",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: data,
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .put(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .body(data.to_vec())
            .send()
            .await
            .context("requête S3 PUT impossible")?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!("Échec de l'envoi S3 ({status}) : {}", truncate_body(&body));
        }
        Ok(())
    }

    async fn test_s3(&self, target: S3Target<'_>, secrets: &SyncSecrets) -> Result<String> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "HEAD",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: &[],
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .head(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .send()
            .await
            .context("connexion au serveur S3 impossible")?;

        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_FOUND {
            return Ok(format!("Connexion S3 réussie (bucket {})", target.bucket));
        }
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            bail!("Authentification S3 refusée ({status})");
        }
        let body = response.text().await.unwrap_or_default();
        bail!("Erreur S3 ({status}) : {}", truncate_body(&body));
    }

    async fn pull_webdav(
        &self,
        url: &str,
        username: &str,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let target_url = resolve_webdav_url(url)?;
        let auth = basic_auth_header(username, secrets.webdav_password.as_deref().unwrap_or(""));

        let response = self
            .client
            .get(&target_url)
            .header(reqwest::header::AUTHORIZATION, auth)
            .send()
            .await
            .context("requête WebDAV GET impossible")?;

        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!("Erreur WebDAV ({status}) : {}", truncate_body(&body));
        }

        let bytes = response
            .bytes()
            .await
            .context("lecture de la réponse WebDAV impossible")?;
        Ok(Some(bytes.to_vec()))
    }

    async fn push_webdav(
        &self,
        url: &str,
        username: &str,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let target_url = resolve_webdav_url(url)?;
        let auth = basic_auth_header(username, secrets.webdav_password.as_deref().unwrap_or(""));

        let response = self
            .client
            .put(&target_url)
            .header(reqwest::header::AUTHORIZATION, auth)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(data.to_vec())
            .send()
            .await
            .context("requête WebDAV PUT impossible")?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!(
                "Échec de l'envoi WebDAV ({status}) : {}",
                truncate_body(&body)
            );
        }
        Ok(())
    }

    async fn test_webdav(
        &self,
        url: &str,
        username: &str,
        secrets: &SyncSecrets,
    ) -> Result<String> {
        let target_url = resolve_webdav_url(url)?;
        let auth = basic_auth_header(username, secrets.webdav_password.as_deref().unwrap_or(""));

        let mut response = self
            .client
            .head(&target_url)
            .header(reqwest::header::AUTHORIZATION, &auth)
            .send()
            .await
            .context("connexion WebDAV impossible")?;

        if response.status() == StatusCode::METHOD_NOT_ALLOWED {
            response = self
                .client
                .get(&target_url)
                .header(reqwest::header::AUTHORIZATION, &auth)
                .send()
                .await
                .context("connexion WebDAV impossible")?;
        }

        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_FOUND {
            return Ok("Connexion WebDAV réussie".to_string());
        }
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            bail!("Authentification WebDAV refusée ({status})");
        }
        let body = response.text().await.unwrap_or_default();
        bail!("Erreur WebDAV ({status}) : {}", truncate_body(&body));
    }

    async fn resolve_gdrive_token(&self, secrets: &SyncSecrets) -> Result<(String, bool)> {
        if let Some(token) = secrets
            .gdrive_access_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok((token.to_string(), false));
        }

        if can_refresh_gdrive(secrets) {
            let token = self.refresh_gdrive_token(secrets).await?;
            return Ok((token, true));
        }

        bail!("Jeton Google Drive manquant (access token ou identifiants de rafraîchissement requis)");
    }

    async fn refresh_gdrive_token(&self, secrets: &SyncSecrets) -> Result<String> {
        let refresh_token = secrets
            .gdrive_refresh_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .context("gdrive_refresh_token manquant")?;
        let client_id = secrets
            .gdrive_client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .context("gdrive_client_id manquant")?;
        let client_secret = secrets
            .gdrive_client_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .context("gdrive_client_secret manquant")?;

        let response = self
            .client
            .post(GOOGLE_OAUTH_TOKEN_URL)
            .form(&[
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("refresh_token", refresh_token),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .context("rafraîchissement du jeton Google Drive impossible")?;

        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!(
                "Échec du rafraîchissement OAuth Google ({status}) : {}",
                truncate_body(&text)
            );
        }

        let parsed: OAuthTokenResponse = serde_json::from_str(&text)
            .with_context(|| format!("réponse OAuth Google inattendue : {}", truncate_body(&text)))?;
        if parsed.access_token.trim().is_empty() {
            bail!("réponse OAuth Google sans access_token");
        }
        Ok(parsed.access_token)
    }

    async fn gdrive_find_file_once(
        &self,
        token: &str,
        folder_id: Option<&str>,
        file_name: &str,
    ) -> Result<Result<Option<String>, StatusCode>> {
        let (spaces, parent) = gdrive_space_and_parent(folder_id);
        let query = format!(
            "name = '{}' and '{}' in parents and trashed = false",
            escape_gdrive_query(file_name),
            escape_gdrive_query(parent)
        );

        let response = self
            .client
            .get(GOOGLE_DRIVE_FILES_URL)
            .bearer_auth(token)
            .query(&[
                ("spaces", spaces),
                ("q", query.as_str()),
                ("fields", "files(id,name)"),
                ("pageSize", "1"),
            ])
            .send()
            .await
            .context("recherche du fichier sur Google Drive impossible")?;

        let status = response.status();
        if status == StatusCode::UNAUTHORIZED {
            return Ok(Err(status));
        }
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!("Erreur Google Drive ({status}) : {}", truncate_body(&text));
        }

        let list: DriveFileList = serde_json::from_str(&text).with_context(|| {
            format!(
                "réponse Google Drive inattendue : {}",
                truncate_body(&text)
            )
        })?;
        Ok(Ok(list.files.into_iter().next().map(|f| f.id)))
    }

    async fn gdrive_find_file(
        &self,
        token: &mut String,
        refreshed: &mut bool,
        folder_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
    ) -> Result<Option<String>> {
        match self.gdrive_find_file_once(token, folder_id, file_name).await? {
            Ok(found) => Ok(found),
            Err(StatusCode::UNAUTHORIZED) if !*refreshed && can_refresh_gdrive(secrets) => {
                *token = self.refresh_gdrive_token(secrets).await?;
                *refreshed = true;
                match self.gdrive_find_file_once(token, folder_id, file_name).await? {
                    Ok(found) => Ok(found),
                    Err(status) => bail!("Authentification Google Drive refusée ({status})"),
                }
            }
            Err(status) => bail!("Authentification Google Drive refusée ({status})"),
        }
    }

    async fn pull_gdrive(
        &self,
        folder_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let name = effective_sync_name(file_name);
        let (mut token, mut refreshed) = self.resolve_gdrive_token(secrets).await?;

        let Some(file_id) = self
            .gdrive_find_file(&mut token, &mut refreshed, folder_id, name, secrets)
            .await?
        else {
            return Ok(None);
        };

        let url = format!("{GOOGLE_DRIVE_FILES_URL}/{file_id}?alt=media");
        let mut response = self
            .client
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .context("téléchargement Google Drive impossible")?;

        if response.status() == StatusCode::UNAUTHORIZED && !refreshed && can_refresh_gdrive(secrets)
        {
            token = self.refresh_gdrive_token(secrets).await?;
            response = self
                .client
                .get(&url)
                .bearer_auth(&token)
                .send()
                .await
                .context("téléchargement Google Drive impossible")?;
        }

        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!(
                "Erreur de téléchargement Google Drive ({status}) : {}",
                truncate_body(&body)
            );
        }

        let bytes = response
            .bytes()
            .await
            .context("lecture du fichier Google Drive impossible")?;
        Ok(Some(bytes.to_vec()))
    }

    async fn push_gdrive(
        &self,
        folder_id: Option<&str>,
        file_name: &str,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let name = effective_sync_name(file_name);
        let (mut token, mut refreshed) = self.resolve_gdrive_token(secrets).await?;
        let existing_id = self
            .gdrive_find_file(&mut token, &mut refreshed, folder_id, name, secrets)
            .await?;

        let response = if let Some(file_id) = existing_id {
            let url = format!("{GOOGLE_DRIVE_UPLOAD_URL}/{file_id}?uploadType=media");
            let mut resp = self
                .client
                .patch(&url)
                .bearer_auth(&token)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(data.to_vec())
                .send()
                .await
                .context("mise à jour Google Drive impossible")?;

            if resp.status() == StatusCode::UNAUTHORIZED
                && !refreshed
                && can_refresh_gdrive(secrets)
            {
                token = self.refresh_gdrive_token(secrets).await?;
                resp = self
                    .client
                    .patch(&url)
                    .bearer_auth(&token)
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(data.to_vec())
                    .send()
                    .await
                    .context("mise à jour Google Drive impossible")?;
            }
            resp
        } else {
            let (_, parent) = gdrive_space_and_parent(folder_id);
            let boundary = format!("brain_sync_{}", Uuid::new_v4().simple());
            let body = build_gdrive_multipart(name, parent, data, &boundary);
            let content_type = format!("multipart/related; boundary={boundary}");
            let url = format!("{GOOGLE_DRIVE_UPLOAD_URL}?uploadType=multipart");

            let mut resp = self
                .client
                .post(&url)
                .bearer_auth(&token)
                .header(reqwest::header::CONTENT_TYPE, &content_type)
                .body(body.clone())
                .send()
                .await
                .context("création du fichier sur Google Drive impossible")?;

            if resp.status() == StatusCode::UNAUTHORIZED
                && !refreshed
                && can_refresh_gdrive(secrets)
            {
                token = self.refresh_gdrive_token(secrets).await?;
                resp = self
                    .client
                    .post(&url)
                    .bearer_auth(&token)
                    .header(reqwest::header::CONTENT_TYPE, &content_type)
                    .body(body)
                    .send()
                    .await
                    .context("création du fichier sur Google Drive impossible")?;
            }
            resp
        };

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!(
                "Échec de l'envoi Google Drive ({status}) : {}",
                truncate_body(&body)
            );
        }
        Ok(())
    }

    async fn test_gdrive(
        &self,
        folder_id: Option<&str>,
        secrets: &SyncSecrets,
    ) -> Result<String> {
        let (mut token, refreshed) = self.resolve_gdrive_token(secrets).await?;
        let (spaces, parent) = gdrive_space_and_parent(folder_id);
        let query = format!("'{}' in parents and trashed = false", escape_gdrive_query(parent));

        let mut response = self
            .client
            .get(GOOGLE_DRIVE_FILES_URL)
            .bearer_auth(&token)
            .query(&[
                ("spaces", spaces),
                ("q", query.as_str()),
                ("fields", "files(id)"),
                ("pageSize", "1"),
            ])
            .send()
            .await
            .context("connexion Google Drive impossible")?;

        if response.status() == StatusCode::UNAUTHORIZED && !refreshed && can_refresh_gdrive(secrets)
        {
            token = self.refresh_gdrive_token(secrets).await?;
            response = self
                .client
                .get(GOOGLE_DRIVE_FILES_URL)
                .bearer_auth(&token)
                .query(&[
                    ("spaces", spaces),
                    ("q", query.as_str()),
                    ("fields", "files(id)"),
                    ("pageSize", "1"),
                ])
                .send()
                .await
                .context("connexion Google Drive impossible")?;
        }

        let status = response.status();
        if status.is_success() {
            return Ok("Connexion Google Drive réussie".to_string());
        }
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            bail!("Authentification Google Drive refusée ({status})");
        }
        let body = response.text().await.unwrap_or_default();
        bail!("Erreur Google Drive ({status}) : {}", truncate_body(&body));
    }
}

/// Detects ready-to-use 1-click sync targets on the current machine (iCloud Drive, Dropbox,
/// Google Drive Desktop, OneDrive, and authenticated `gh` CLI for GitHub private Gist).
pub fn detect_sync_targets() -> Vec<DetectedSyncTarget> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    if let Some(ref h) = home {
        // 1. iCloud Drive (macOS)
        let icloud = h.join("Library/Mobile Documents/com~apple~CloudDocs");
        if icloud.is_dir() {
            out.push(DetectedSyncTarget {
                id: "icloud".into(),
                label: "iCloud Drive".into(),
                provider: "local_folder".into(),
                detail: "~/Library/Mobile Documents/com~apple~CloudDocs/Brain".into(),
                path: Some("~/Library/Mobile Documents/com~apple~CloudDocs/Brain".into()),
                badge: "1 clic · macOS".into(),
                recommended: true,
            });
        }

        // 2. GitHub private Gist via `gh` CLI
        if crate::connectors::github::gh_cli_token().is_some() {
            out.push(DetectedSyncTarget {
                id: "github_gist".into(),
                label: "GitHub Gist privé".into(),
                provider: "github_gist".into(),
                detail: "Via gh CLI authentifié · zéro clé à copier".into(),
                path: None,
                badge: "1 clic · gh CLI".into(),
                recommended: out.is_empty(),
            });
        }

        // 3. Dropbox
        let cloud_storage = h.join("Library/CloudStorage");
        let dropbox_candidates = [cloud_storage.join("Dropbox"), h.join("Dropbox")];
        if let Some(dbx) = dropbox_candidates.into_iter().find(|p| p.is_dir()) {
            let target = dbx.join("Brain");
            let display = compact_home_path(&target, h);
            out.push(DetectedSyncTarget {
                id: "dropbox".into(),
                label: "Dropbox".into(),
                provider: "local_folder".into(),
                detail: display.clone(),
                path: Some(display),
                badge: "1 clic".into(),
                recommended: false,
            });
        }

        // 4. Google Drive Desktop & OneDrive inside ~/Library/CloudStorage
        if let Ok(entries) = fs::read_dir(&cloud_storage) {
            let mut gdrive_added = false;
            let mut onedrive_added = false;
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if !gdrive_added && name.starts_with("GoogleDrive-") {
                    let sub = ["My Drive", "Mon Drive"]
                        .into_iter()
                        .map(|s| path.join(s))
                        .find(|p| p.is_dir())
                        .unwrap_or_else(|| path.clone());
                    let target = sub.join("Brain");
                    let display = compact_home_path(&target, h);
                    out.push(DetectedSyncTarget {
                        id: "gdrive_desktop".into(),
                        label: "Google Drive (Bureau)".into(),
                        provider: "local_folder".into(),
                        detail: display.clone(),
                        path: Some(display),
                        badge: "1 clic".into(),
                        recommended: false,
                    });
                    gdrive_added = true;
                } else if !onedrive_added && name.starts_with("OneDrive") {
                    let target = path.join("Brain");
                    let display = compact_home_path(&target, h);
                    out.push(DetectedSyncTarget {
                        id: "onedrive".into(),
                        label: "OneDrive".into(),
                        provider: "local_folder".into(),
                        detail: display.clone(),
                        path: Some(display),
                        badge: "1 clic".into(),
                        recommended: false,
                    });
                    onedrive_added = true;
                }
            }
        }
    }

    out
}

fn compact_home_path(path: &Path, home: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(home) {
        format!("~/{}", rel.display())
    } else {
        path.display().to_string()
    }
}

pub fn expand_sync_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(trimmed)
}

pub fn sign_s3_request(params: &S3RequestParams<'_>) -> Result<SignedS3Request> {
    let method = params.method.trim().to_ascii_uppercase();
    if method.is_empty() {
        bail!("Méthode HTTP S3 vide");
    }

    let bucket = params.bucket.trim().trim_matches('/');
    if bucket.is_empty() {
        bail!("Nom du bucket S3 requis");
    }

    let key_raw = params.key.trim().trim_start_matches('/');
    let key = if key_raw.is_empty() {
        DEFAULT_SYNC_KEY
    } else {
        key_raw
    };

    let access_key = params.access_key.trim();
    let secret_key = params.secret_key.trim();
    if access_key.is_empty() || secret_key.is_empty() {
        bail!("Clés d'accès S3 requises");
    }

    let region = {
        let r = params.region.trim();
        if r.is_empty() { "us-east-1" } else { r }
    };

    let (scheme, authority, base_path) = parse_s3_endpoint(params.endpoint)?;
    let (host, raw_path) = if params.path_style {
        let path = join_url_paths(&[base_path, bucket, key]);
        (normalize_host(&scheme, authority), path)
    } else {
        let host_with_bucket = format!("{bucket}.{}", normalize_host(&scheme, authority));
        let path = join_url_paths(&[base_path, key]);
        (host_with_bucket, path)
    };

    let canonical_uri = uri_encode_path(&raw_path);
    let url = format!("{scheme}://{host}{canonical_uri}");

    let (date_stamp, amz_date) = format_utc_timestamps(params.unix_secs);
    let payload_hash = sha256_hex(params.payload);

    let canonical_headers = format!(
        "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let canonical_request_hash = sha256_hex(canonical_request.as_bytes());

    let credential_scope = format!("{date_stamp}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}"
    );

    let k_secret = format!("AWS4{secret_key}");
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    Ok(SignedS3Request {
        url,
        host,
        canonical_uri,
        amz_date,
        payload_hash,
        authorization,
    })
}

/// Formats a Unix timestamp (seconds since 1970-01-01T00:00:00Z) as `(YYYYMMDD, YYYYMMDDTHHMMSSZ)`.
pub fn format_utc_timestamps(unix_secs: i64) -> (String, String) {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    let date_stamp = format!("{year:04}{month:02}{day:02}");
    let amz_date = format!("{date_stamp}T{hour:02}{minute:02}{second:02}Z");
    (date_stamp, amz_date)
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC-SHA256 accepts any key length");
    mac.update(data);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

fn parse_s3_endpoint(endpoint: &str) -> Result<(String, &str, &str)> {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        bail!("Endpoint S3 requis");
    }

    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https".to_string(), r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http".to_string(), r)
    } else {
        ("https".to_string(), trimmed)
    };

    let (authority, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].trim_matches('/')),
        None => (rest, ""),
    };

    if authority.is_empty() {
        bail!("Endpoint S3 invalide : hôte manquant");
    }

    Ok((scheme, authority, base_path))
}

fn normalize_host(scheme: &str, authority: &str) -> String {
    let lower = authority.to_ascii_lowercase();
    if scheme == "https" {
        lower.strip_suffix(":443").unwrap_or(&lower).to_string()
    } else if scheme == "http" {
        lower.strip_suffix(":80").unwrap_or(&lower).to_string()
    } else {
        lower
    }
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

fn uri_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 8);
    if !path.starts_with('/') {
        out.push('/');
    }
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0f) as usize] as char);
            }
        }
    }
    out
}

fn require_s3_credentials(secrets: &SyncSecrets) -> Result<(&str, &str)> {
    let access_key = secrets
        .s3_access_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Clé d'accès S3 (Access Key ID) manquante")?;
    let secret_key = secrets
        .s3_secret_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Clé secrète S3 (Secret Access Key) manquante")?;
    Ok((access_key, secret_key))
}

fn resolve_webdav_url(url: &str) -> Result<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        bail!("URL WebDAV requise");
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        bail!("L'URL WebDAV doit commencer par http:// ou https://");
    }
    if trimmed.ends_with('/') {
        Ok(format!("{trimmed}{DEFAULT_SYNC_KEY}"))
    } else {
        Ok(trimmed.to_string())
    }
}

fn basic_auth_header(username: &str, password: &str) -> String {
    let raw = format!("{username}:{password}");
    let encoded = base64::engine::general_purpose::STANDARD.encode(raw.as_bytes());
    format!("Basic {encoded}")
}

fn can_refresh_gdrive(secrets: &SyncSecrets) -> bool {
    let non_empty = |opt: &Option<String>| {
        opt.as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
    };
    non_empty(&secrets.gdrive_refresh_token)
        && non_empty(&secrets.gdrive_client_id)
        && non_empty(&secrets.gdrive_client_secret)
}

fn gdrive_space_and_parent(folder_id: Option<&str>) -> (&'static str, &str) {
    match folder_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => ("drive", id),
        None => ("appDataFolder", "appDataFolder"),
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

fn escape_gdrive_query(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn build_gdrive_multipart(file_name: &str, parent: &str, data: &[u8], boundary: &str) -> Vec<u8> {
    let metadata = serde_json::json!({
        "name": file_name,
        "parents": [parent],
    })
    .to_string();

    let mut body = Vec::with_capacity(metadata.len() + data.len() + 256);
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n");
    body.extend_from_slice(metadata.as_bytes());
    body.extend_from_slice(b"\r\n--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"\r\nContent-Type: application/json\r\n\r\n");
    body.extend_from_slice(data);
    body.extend_from_slice(b"\r\n--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");
    body
}

fn expand_tilde(raw: &str) -> Result<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("Chemin du dossier local requis");
    }
    if trimmed == "~" || trimmed.starts_with("~/") {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .context("impossible de résoudre le dossier personnel (~)")?;
        if trimmed == "~" {
            return Ok(home);
        }
        return Ok(home.join(&trimmed[2..]));
    }
    Ok(PathBuf::from(trimmed))
}

fn local_sync_file(dir: &Path) -> PathBuf {
    dir.join(DEFAULT_SYNC_KEY)
}

fn pull_local_folder(path: &str) -> Result<Option<Vec<u8>>> {
    let dir = expand_tilde(path)?;
    let target = local_sync_file(&dir);
    match fs::read(&target) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).with_context(|| format!("lecture impossible : {}", target.display())),
    }
}

fn push_local_folder(path: &str, data: &[u8]) -> Result<()> {
    let dir = expand_tilde(path)?;
    fs::create_dir_all(&dir)
        .with_context(|| format!("création du dossier impossible : {}", dir.display()))?;
    let tmp = dir.join(".brain-sync.tmp");
    let target = local_sync_file(&dir);
    fs::write(&tmp, data)
        .with_context(|| format!("écriture temporaire impossible : {}", tmp.display()))?;
    fs::rename(&tmp, &target).with_context(|| {
        format!(
            "remplacement atomique impossible : {} -> {}",
            tmp.display(),
            target.display()
        )
    })?;
    Ok(())
}

fn test_local_folder(path: &str) -> Result<String> {
    let dir = expand_tilde(path)?;
    fs::create_dir_all(&dir)
        .with_context(|| format!("création du dossier impossible : {}", dir.display()))?;
    let probe = dir.join(format!(".brain-sync-probe-{}.tmp", Uuid::new_v4().simple()));
    fs::write(&probe, b"ok")
        .with_context(|| format!("dossier non accessible en écriture : {}", dir.display()))?;
    let _ = fs::remove_file(&probe);
    Ok(format!("Dossier local prêt ({})", dir.display()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context as TaskContext, Poll, Waker};

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let mut pinned = pin!(future);
        let waker = Waker::noop();
        let mut cx = TaskContext::from_waker(waker);
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("future unexpectedly returned Pending in synchronous test"),
        }
    }

    #[test]
    fn utc_timestamps_known_dates() {
        assert_eq!(
            format_utc_timestamps(0),
            ("19700101".to_string(), "19700101T000000Z".to_string())
        );
        // 2013-05-24T00:00:00Z (AWS SigV4 reference date)
        assert_eq!(
            format_utc_timestamps(1_369_353_600),
            ("20130524".to_string(), "20130524T000000Z".to_string())
        );
        // 2026-12-20T00:00:00Z
        assert_eq!(
            format_utc_timestamps(1_797_724_800),
            ("20261220".to_string(), "20261220T000000Z".to_string())
        );
        // 2026-12-20T21:44:14Z
        assert_eq!(
            format_utc_timestamps(1_797_803_054),
            ("20261220".to_string(), "20261220T214414Z".to_string())
        );
        // Leap day: 2024-02-29T12:30:45Z
        assert_eq!(
            format_utc_timestamps(1_709_209_845),
            ("20240229".to_string(), "20240229T123045Z".to_string())
        );
        // Century leap day: 2000-02-29T23:59:59Z
        assert_eq!(
            format_utc_timestamps(951_868_799),
            ("20000229".to_string(), "20000229T235959Z".to_string())
        );
    }

    #[test]
    fn sigv4_signature_is_deterministic_and_matches_known_vector() {
        let params = S3RequestParams {
            method: "GET",
            endpoint: "https://s3.amazonaws.com",
            region: "us-east-1",
            bucket: "examplebucket",
            key: "test.txt",
            path_style: false,
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            payload: b"",
            unix_secs: 1_369_353_600, // 2013-05-24T00:00:00Z
        };

        let first = sign_s3_request(&params).unwrap();
        let second = sign_s3_request(&params).unwrap();
        assert_eq!(first, second);

        assert_eq!(first.url, "https://examplebucket.s3.amazonaws.com/test.txt");
        assert_eq!(first.host, "examplebucket.s3.amazonaws.com");
        assert_eq!(first.canonical_uri, "/test.txt");
        assert_eq!(first.amz_date, "20130524T000000Z");
        assert_eq!(
            first.payload_hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // Verified independently against AWS SigV4 (SHA256 + HMAC-SHA256 chain)
        // for GET /test.txt on examplebucket.s3.amazonaws.com without Range header.
        assert_eq!(
            first.authorization,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature=df548e2ce037944d03f3e68682813b093763996d597cf890ca3d9037fd231eb4"
        );
    }

    #[test]
    fn sigv4_path_style_and_uri_encoding() {
        let signed = sign_s3_request(&S3RequestParams {
            method: "PUT",
            endpoint: "http://localhost:9000/",
            region: "auto",
            bucket: "brain-notes",
            key: "folder/my sync.json",
            path_style: true,
            access_key: "minioadmin",
            secret_key: "minioadmin",
            payload: br#"{"version":1}"#,
            unix_secs: 1_797_724_800,
        })
        .unwrap();

        assert_eq!(
            signed.url,
            "http://localhost:9000/brain-notes/folder/my%20sync.json"
        );
        assert_eq!(signed.host, "localhost:9000");
        assert_eq!(signed.canonical_uri, "/brain-notes/folder/my%20sync.json");
        assert_eq!(signed.amz_date, "20261220T000000Z");
        assert!(signed.authorization.starts_with(
            "AWS4-HMAC-SHA256 Credential=minioadmin/20261220/auto/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature="
        ));
    }

    #[test]
    fn local_folder_push_pull_and_test_connection_end_to_end() {
        let dir = std::env::temp_dir().join(format!("brain-sync-test-{}", Uuid::new_v4()));
        let config = SyncConfig::LocalFolder {
            path: dir.to_string_lossy().into_owned(),
        };
        let secrets = SyncSecrets::default();
        let client = SyncClient::new();

        let status = block_on_ready(client.test_connection(&config, &secrets)).unwrap();
        assert!(status.contains("Dossier local prêt"));
        assert!(dir.exists());

        let initial = block_on_ready(client.pull_raw(&config, &secrets)).unwrap();
        assert_eq!(initial, None);

        let payload_v1 = br#"{"version":1,"items":[{"id":"n1"}]}"#;
        block_on_ready(client.push_raw(&config, &secrets, payload_v1)).unwrap();
        assert!(!dir.join(".brain-sync.tmp").exists());
        assert!(dir.join(DEFAULT_SYNC_KEY).exists());

        let pulled_v1 = block_on_ready(client.pull_raw(&config, &secrets)).unwrap();
        assert_eq!(pulled_v1.as_deref(), Some(payload_v1.as_slice()));

        let payload_v2 = br#"{"version":1,"items":[{"id":"n1"},{"id":"n2"}]}"#;
        block_on_ready(client.push_raw(&config, &secrets, payload_v2)).unwrap();
        let pulled_v2 = block_on_ready(client.pull_raw(&config, &secrets)).unwrap();
        assert_eq!(pulled_v2.as_deref(), Some(payload_v2.as_slice()));

        let _ = fs::remove_dir_all(&dir);
    }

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

    #[test]
    fn webdav_url_and_gdrive_multipart_helpers() {
        assert_eq!(
            resolve_webdav_url("https://cloud.example.com/dav/Brain/").unwrap(),
            "https://cloud.example.com/dav/Brain/brain-sync.json"
        );
        assert_eq!(
            resolve_webdav_url("https://cloud.example.com/dav/Brain/custom.json").unwrap(),
            "https://cloud.example.com/dav/Brain/custom.json"
        );
        assert!(resolve_webdav_url("ftp://invalid").is_err());

        let multipart = build_gdrive_multipart("brain-sync.json", "appDataFolder", b"{}", "bnd123");
        let text = String::from_utf8(multipart).unwrap();
        assert!(text.contains("--bnd123\r\n"));
        assert!(text.contains("\"name\":\"brain-sync.json\""));
        assert!(text.contains("\"parents\":[\"appDataFolder\"]"));
        assert!(text.contains("\r\n\r\n{}\r\n--bnd123--\r\n"));
    }

    #[test]
    fn none_provider_is_noop() {
        let client = SyncClient::new();
        let secrets = SyncSecrets::default();
        assert_eq!(
            block_on_ready(client.pull_raw(&SyncConfig::None, &secrets)).unwrap(),
            None
        );
        block_on_ready(client.push_raw(&SyncConfig::None, &secrets, b"{}")).unwrap();
        let msg = block_on_ready(client.test_connection(&SyncConfig::None, &secrets)).unwrap();
        assert!(!msg.is_empty());
    }
}
