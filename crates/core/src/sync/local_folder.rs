use super::{Provider, SyncSecrets, effective_sync_name};
use anyhow::{Context, Result, bail};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use uuid::Uuid;

pub fn expand_sync_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(trimmed)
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

pub(super) struct LocalFolder<'a> {
    pub(super) path: &'a str,
    pub(super) file_name: &'a str,
}

impl Provider for LocalFolder<'_> {
    async fn pull(&self, _http: &reqwest::Client, _secrets: &SyncSecrets) -> Result<Option<Vec<u8>>> {
        let dir = expand_tilde(self.path)?;
        let target = dir.join(effective_sync_name(self.file_name));
        match fs::read(&target) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err).with_context(|| format!("lecture impossible : {}", target.display())),
        }
    }

    async fn push(&self, _http: &reqwest::Client, _secrets: &SyncSecrets, data: &[u8]) -> Result<()> {
        let dir = expand_tilde(self.path)?;
        fs::create_dir_all(&dir)
            .with_context(|| format!("création du dossier impossible : {}", dir.display()))?;
        let tmp = dir.join(".brain-sync.tmp");
        let target = dir.join(effective_sync_name(self.file_name));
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

    async fn test(&self, _http: &reqwest::Client, _secrets: &SyncSecrets) -> Result<String> {
        let dir = expand_tilde(self.path)?;
        fs::create_dir_all(&dir)
            .with_context(|| format!("création du dossier impossible : {}", dir.display()))?;
        let probe = dir.join(format!(".brain-sync-probe-{}.tmp", Uuid::new_v4().simple()));
        fs::write(&probe, b"ok")
            .with_context(|| format!("dossier non accessible en écriture : {}", dir.display()))?;
        let _ = fs::remove_file(&probe);
        Ok(format!("Dossier local prêt ({})", dir.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{DEFAULT_SYNC_KEY, SyncClient};
    use super::super::SyncConfig;

    #[tokio::test]
    async fn local_folder_push_pull_and_test_connection_end_to_end() {
        let dir = std::env::temp_dir().join(format!("brain-sync-test-{}", Uuid::new_v4()));
        let config = SyncConfig::LocalFolder {
            path: dir.to_string_lossy().into_owned(),
            file_name: DEFAULT_SYNC_KEY.to_string(),
        };
        let secrets = SyncSecrets::default();
        let client = SyncClient::new();

        let status = client.test_connection(&config, &secrets).await.unwrap();
        assert!(status.contains("Dossier local prêt"));
        assert!(dir.exists());

        let initial = client.pull_raw(&config, &secrets).await.unwrap();
        assert_eq!(initial, None);

        let payload_v1 = br#"{"version":1,"items":[{"id":"n1"}]}"#;
        client.push_raw(&config, &secrets, payload_v1).await.unwrap();
        assert!(!dir.join(".brain-sync.tmp").exists());
        assert!(dir.join(DEFAULT_SYNC_KEY).exists());

        let pulled_v1 = client.pull_raw(&config, &secrets).await.unwrap();
        assert_eq!(pulled_v1.as_deref(), Some(payload_v1.as_slice()));

        let payload_v2 = br#"{"version":1,"items":[{"id":"n1"},{"id":"n2"}]}"#;
        client.push_raw(&config, &secrets, payload_v2).await.unwrap();
        let pulled_v2 = client.pull_raw(&config, &secrets).await.unwrap();
        assert_eq!(pulled_v2.as_deref(), Some(payload_v2.as_slice()));

        assert_eq!(client.pull_attachment(&config, &secrets, "ab12").await.unwrap(), None);
        client.push_attachment(&config, &secrets, "ab12", b"\x89PNG").await.unwrap();
        assert_eq!(client.pull_attachment(&config, &secrets, "ab12").await.unwrap().as_deref(), Some(&b"\x89PNG"[..]));
        assert_eq!(client.pull_raw(&config, &secrets).await.unwrap().as_deref(), Some(payload_v2.as_slice()));

        let _ = fs::remove_dir_all(&dir);
    }
}
