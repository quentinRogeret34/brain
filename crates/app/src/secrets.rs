use crate::state::{CmdResult, err};
use brain_core::{ConnectorSecrets, SyncSecrets};
use std::collections::HashMap;

const KEYRING_SERVICE: &str = "brain";
const KEYRING_USER: &str = "openrouter";
const KEYRING_SYNC_USER: &str = "sync-secrets";

pub(crate) fn keyring_entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
}

fn sync_keyring_entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_SYNC_USER)
}

pub(crate) fn load_sync_secrets() -> SyncSecrets {
    sync_keyring_entry()
        .ok()
        .and_then(|e| e.get_password().ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub(crate) fn save_sync_secrets(secrets: &SyncSecrets) -> CmdResult<()> {
    let entry = sync_keyring_entry().map_err(err)?;
    let raw = serde_json::to_string(secrets).map_err(err)?;
    entry.set_password(&raw).map_err(err)
}

pub(crate) fn merge_secrets(mut stored: SyncSecrets, incoming: SyncSecrets) -> SyncSecrets {
    let pick = |new: Option<String>, old: Option<String>| {
        new.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).or(old)
    };
    stored.s3_access_key = pick(incoming.s3_access_key, stored.s3_access_key);
    stored.s3_secret_key = pick(incoming.s3_secret_key, stored.s3_secret_key);
    stored.webdav_password = pick(incoming.webdav_password, stored.webdav_password);
    stored.gdrive_access_token = pick(incoming.gdrive_access_token, stored.gdrive_access_token);
    stored.gdrive_refresh_token = pick(incoming.gdrive_refresh_token, stored.gdrive_refresh_token);
    stored.gdrive_client_id = pick(incoming.gdrive_client_id, stored.gdrive_client_id);
    stored.gdrive_client_secret = pick(incoming.gdrive_client_secret, stored.gdrive_client_secret);
    stored.github_token = pick(incoming.github_token, stored.github_token);
    stored
}

pub(crate) fn connector_keyring(id: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("connector:{id}"))
}

pub(crate) fn load_connector_secrets(id: &str) -> ConnectorSecrets {
    let mut secrets: ConnectorSecrets = connector_keyring(id)
        .ok()
        .and_then(|e| e.get_password().ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    // Convenience: Google Drive connector reuses Drive sync OAuth tokens when not overridden.
    if id == "google_drive" && !secrets.values.contains_key("access_token") {
        let sync_sec = load_sync_secrets();
        if let Some(v) = sync_sec.gdrive_access_token {
            secrets.values.insert("access_token".into(), v);
        }
        if let Some(v) = sync_sec.gdrive_refresh_token {
            secrets.values.entry("refresh_token".into()).or_insert(v);
        }
        if let Some(v) = sync_sec.gdrive_client_id {
            secrets.values.entry("client_id".into()).or_insert(v);
        }
        if let Some(v) = sync_sec.gdrive_client_secret {
            secrets.values.entry("client_secret".into()).or_insert(v);
        }
    }
    secrets
}

pub(crate) fn save_connector_secrets(id: &str, secrets: &ConnectorSecrets) -> CmdResult<()> {
    let entry = connector_keyring(id).map_err(err)?;
    let raw = serde_json::to_string(secrets).map_err(err)?;
    entry.set_password(&raw).map_err(err)
}

pub(crate) fn merge_connector_secrets(id: &str, incoming: HashMap<String, String>) -> ConnectorSecrets {
    let mut merged = load_connector_secrets(id);
    for (k, v) in incoming {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            merged.values.insert(k, trimmed.to_string());
        }
    }
    merged
}
