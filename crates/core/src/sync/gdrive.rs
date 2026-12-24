use super::{SyncClient, SyncSecrets, effective_sync_name, truncate_body};
use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

const GOOGLE_OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const GOOGLE_DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";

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

impl SyncClient {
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

    pub(super) async fn pull_gdrive(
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

    pub(super) async fn push_gdrive(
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

    pub(super) async fn test_gdrive(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploads_carry_the_name_and_folder_of_the_file() {
        let multipart = build_gdrive_multipart("brain-sync.json", "appDataFolder", b"{}", "bnd123");
        let text = String::from_utf8(multipart).unwrap();
        assert!(text.contains("--bnd123\r\n"));
        assert!(text.contains("\"name\":\"brain-sync.json\""));
        assert!(text.contains("\"parents\":[\"appDataFolder\"]"));
        assert!(text.contains("\r\n\r\n{}\r\n--bnd123--\r\n"));
    }
}
