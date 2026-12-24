//! Sign in to Google from the browser, with the answer caught on a local port.

use crate::commands::sync::{builtin_google_client, load_sync_config, store_sync_config};
use crate::desktop::open_in_browser;
use crate::secrets::{load_sync_secrets, save_connector_secrets, save_sync_secrets};
use crate::state::{AppState, CmdResult, err};
use brain_core::calendar::GOOGLE_CALENDAR;
use brain_core::{
    ConnectorSecrets, DEFAULT_SYNC_KEY, GOOGLE_CALENDAR_SCOPE, GOOGLE_DRIVE_APPDATA_SCOPE, GOOGLE_DRIVE_SCOPE, GoogleAuthRequest,
    SyncConfig,
};
use std::time::Duration;

pub(crate) async fn connect_drive(
    state: &AppState,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> CmdResult<()> {
    let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let mut secrets = load_sync_secrets();
    let (client_id, client_secret) = match (clean(client_id), clean(client_secret)) {
        (Some(id), Some(secret)) => (id, secret),
        _ => builtin_google_client()
            .or_else(|| {
                Some((
                    clean(secrets.gdrive_client_id.clone())?,
                    clean(secrets.gdrive_client_secret.clone())?,
                ))
            })
            .ok_or("Renseigne le Client ID et le Client Secret de ton projet Google Cloud.")?,
    };

    let (folder_id, file_name) = match load_sync_config(&state.store()) {
        SyncConfig::GoogleDrive { folder_id, file_name } => (folder_id, file_name),
        _ => (None, DEFAULT_SYNC_KEY.to_string()),
    };
    let scope = if folder_id.as_deref().is_some_and(|f| !f.trim().is_empty()) {
        GOOGLE_DRIVE_SCOPE
    } else {
        GOOGLE_DRIVE_APPDATA_SCOPE
    };

    secrets.gdrive_access_token = None;
    secrets.gdrive_refresh_token = Some(sign_in(state, &client_id, &client_secret, scope).await?);
    secrets.gdrive_client_id = Some(client_id);
    secrets.gdrive_client_secret = Some(client_secret);
    save_sync_secrets(&secrets)?;

    store_sync_config(&state.store(), &SyncConfig::GoogleDrive { folder_id, file_name })
}

/// Keeps the access to the calendars apart from the one to Drive: each can be removed without the other.
pub(crate) async fn connect_calendar(state: &AppState) -> CmdResult<()> {
    let stored = load_sync_secrets();
    let (client_id, client_secret) = builtin_google_client()
        .or(stored.gdrive_client_id.zip(stored.gdrive_client_secret))
        .ok_or("Cette version de Brain ne sait pas ouvrir Google : colle plutôt l'adresse secrète de ton agenda.")?;
    let refresh_token = sign_in(state, &client_id, &client_secret, GOOGLE_CALENDAR_SCOPE).await?;
    let values = [("refresh_token", refresh_token), ("client_id", client_id), ("client_secret", client_secret)];
    let secrets = ConnectorSecrets { values: values.map(|(key, value)| (key.to_string(), value)).into() };
    save_connector_secrets(GOOGLE_CALENDAR, &secrets)
}

/// Returns the refresh token.
async fn sign_in(state: &AppState, client_id: &str, client_secret: &str, scope: &str) -> CmdResult<String> {
    let request = GoogleAuthRequest::new(client_id, &[scope]).map_err(err)?;
    open_in_browser(&request.auth_url)?;
    let (request, code) = tauri::async_runtime::spawn_blocking(move || {
        let code = request.wait_for_code(Duration::from_secs(300));
        (request, code)
    })
    .await
    .map_err(err)?;
    let code = code.map_err(err)?;
    let tokens = request
        .exchange(&state.http, client_id, client_secret, &code)
        .await
        .map_err(err)?;
    tokens
        .refresh_token
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| "Google n'a pas renvoyé de refresh token, relance la connexion.".into())
}
