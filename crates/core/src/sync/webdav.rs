use super::{DEFAULT_SYNC_KEY, Provider, SyncSecrets};
use crate::text::truncate_body;
use anyhow::{Context, Result, bail};
use base64::Engine as _;
use reqwest::StatusCode;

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

pub(super) struct WebDav<'a> {
    pub(super) url: &'a str,
    pub(super) username: &'a str,
}

impl Provider for WebDav<'_> {
    async fn pull(
        &self,
        http: &reqwest::Client,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let target_url = resolve_webdav_url(self.url)?;
        let auth = basic_auth_header(self.username, secrets.webdav_password.as_deref().unwrap_or(""));

        let response = http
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

    async fn push(
        &self,
        http: &reqwest::Client,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let target_url = resolve_webdav_url(self.url)?;
        let auth = basic_auth_header(self.username, secrets.webdav_password.as_deref().unwrap_or(""));

        let response = http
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

    async fn test(
        &self,
        http: &reqwest::Client,
        secrets: &SyncSecrets,
    ) -> Result<String> {
        let target_url = resolve_webdav_url(self.url)?;
        let auth = basic_auth_header(self.username, secrets.webdav_password.as_deref().unwrap_or(""));

        let mut response = http
            .head(&target_url)
            .header(reqwest::header::AUTHORIZATION, &auth)
            .send()
            .await
            .context("connexion WebDAV impossible")?;

        if response.status() == StatusCode::METHOD_NOT_ALLOWED {
            response = http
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webdav_urls_point_to_a_file() {
        assert_eq!(
            resolve_webdav_url("https://cloud.example.com/dav/Brain/").unwrap(),
            "https://cloud.example.com/dav/Brain/brain-sync.json"
        );
        assert_eq!(
            resolve_webdav_url("https://cloud.example.com/dav/Brain/custom.json").unwrap(),
            "https://cloud.example.com/dav/Brain/custom.json"
        );
        assert!(resolve_webdav_url("ftp://invalid").is_err());
    }
}
