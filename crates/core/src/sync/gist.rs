use super::{DEFAULT_SYNC_KEY, SyncClient, SyncSecrets, truncate_body};
use anyhow::{Context, Result, bail};
use reqwest::StatusCode;

const GITHUB_API_BASE: &str = "https://api.github.com";
const GITHUB_GIST_DESCRIPTION: &str = "Brain sync snapshot (privé)";

impl SyncClient {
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

    pub(super) async fn pull_github_gist(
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

    pub(super) async fn push_github_gist(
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

    pub(super) async fn test_github_gist(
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
}
