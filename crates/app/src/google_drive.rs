//! Sign in to Google Drive from the browser, with the answer caught on a local port.

use crate::commands::sync::{builtin_google_client, load_sync_config, store_sync_config};
use crate::desktop::open_in_browser;
use crate::secrets::{load_sync_secrets, save_sync_secrets};
use crate::state::{AppState, CmdResult, err};
use brain_core::{DEFAULT_SYNC_KEY, GOOGLE_DRIVE_APPDATA_SCOPE, GOOGLE_DRIVE_SCOPE, GoogleAuthRequest, SyncConfig};
use std::time::Duration;

pub(crate) async fn connect(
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

    let request = GoogleAuthRequest::new(&client_id, &[scope]).map_err(err)?;
    open_in_browser(&request.auth_url)?;
    let (request, code) = tauri::async_runtime::spawn_blocking(move || {
        let code = request.wait_for_code(Duration::from_secs(300));
        (request, code)
    })
    .await
    .map_err(err)?;
    let code = code.map_err(err)?;
    let tokens = request
        .exchange(&state.http, &client_id, &client_secret, &code)
        .await
        .map_err(err)?;
    let refresh_token = tokens
        .refresh_token
        .filter(|t| !t.trim().is_empty())
        .ok_or("Google n'a pas renvoyé de refresh token, relance la connexion.")?;

    secrets.gdrive_access_token = None;
    secrets.gdrive_refresh_token = Some(refresh_token);
    secrets.gdrive_client_id = Some(client_id);
    secrets.gdrive_client_secret = Some(client_secret);
    save_sync_secrets(&secrets)?;

    store_sync_config(&state.store(), &SyncConfig::GoogleDrive { folder_id, file_name })
}
