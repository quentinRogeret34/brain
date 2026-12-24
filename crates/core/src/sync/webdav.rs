use super::{DEFAULT_SYNC_KEY, SyncClient, SyncSecrets, truncate_body};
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

impl SyncClient {
    pub(super) async fn pull_webdav(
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

    pub(super) async fn push_webdav(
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

    pub(super) async fn test_webdav(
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
