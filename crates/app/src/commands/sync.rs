use crate::secrets::{load_sync_secrets, merge_secrets, save_sync_secrets};
use crate::state::{AppState, CmdResult, err, lock};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use brain_core::{
    DetectedSyncTarget, Store, SyncClient, SyncConfig, SyncSecrets, SyncSnapshot, SyncStatus, detect_sync_targets,
    expand_sync_path,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

const SYNC_CONFIG_SETTING: &str = "sync_config";
const SYNC_LAST_SETTING: &str = "sync_last";
const SYNC_AUTO_SETTING: &str = "sync_auto";

#[derive(Serialize)]
struct SyncSecretsPresence {
    s3_access_key: bool,
    s3_secret_key: bool,
    webdav_password: bool,
    gdrive_access_token: bool,
    gdrive_refresh_token: bool,
    gdrive_client_id: bool,
    gdrive_client_secret: bool,
    github_token: bool,
}

#[derive(Serialize)]
pub(crate) struct SyncConfigView {
    config: SyncConfig,
    has_secrets: SyncSecretsPresence,
    last_sync: Option<SyncStatus>,
    auto_sync: bool,
}

#[derive(Serialize)]
struct SyncVaultStats {
    notes: i64,
    boards: usize,
    reminders: usize,
}

#[derive(Serialize)]
pub(crate) struct SyncEnvironment {
    targets: Vec<DetectedSyncTarget>,
    stats: SyncVaultStats,
    auto_sync: bool,
    google_builtin: bool,
}

pub(crate) fn load_sync_config(store: &Store) -> SyncConfig {
    store.json_setting(SYNC_CONFIG_SETTING).unwrap_or(SyncConfig::None)
}

pub(crate) fn store_sync_config(store: &Store, config: &SyncConfig) -> CmdResult<()> {
    store.set_json_setting(SYNC_CONFIG_SETTING, config).map_err(err)
}

fn auto_sync(store: &Store) -> bool {
    store.setting(SYNC_AUTO_SETTING).ok().flatten().is_none_or(|v| v == "1")
}

#[tauri::command(async)]
pub(crate) fn get_sync_config(state: State<AppState>) -> CmdResult<SyncConfigView> {
    let store = state.store();
    let config = load_sync_config(&store);
    let last_sync = store.json_setting(SYNC_LAST_SETTING);
    let auto_sync = auto_sync(&store);
    drop(store);
    let secrets = load_sync_secrets();
    Ok(SyncConfigView {
        config,
        has_secrets: SyncSecretsPresence {
            s3_access_key: secrets.s3_access_key.is_some(),
            s3_secret_key: secrets.s3_secret_key.is_some(),
            webdav_password: secrets.webdav_password.is_some(),
            gdrive_access_token: secrets.gdrive_access_token.is_some(),
            gdrive_refresh_token: secrets.gdrive_refresh_token.is_some(),
            gdrive_client_id: secrets.gdrive_client_id.is_some(),
            gdrive_client_secret: secrets.gdrive_client_secret.is_some(),
            github_token: secrets.github_token.is_some(),
        },
        last_sync,
        auto_sync,
    })
}

#[tauri::command(async)]
pub(crate) fn sync_environment(state: State<AppState>) -> CmdResult<SyncEnvironment> {
    let (stats, auto_sync) = {
        let store = state.store();
        let stats = SyncVaultStats {
            notes: store.count_notes().unwrap_or(0),
            boards: store.list_boards().map_or(0, |v| v.len()),
            reminders: store.list_reminders(false).map_or(0, |v| v.len()),
        };
        (stats, auto_sync(&store))
    };
    Ok(SyncEnvironment {
        targets: detect_sync_targets(),
        stats,
        auto_sync,
        google_builtin: builtin_google_client().is_some(),
    })
}

#[tauri::command]
pub(crate) fn set_auto_sync(state: State<AppState>, enabled: bool) -> CmdResult<()> {
    state.store()
        .set_setting(SYNC_AUTO_SETTING, if enabled { "1" } else { "0" })
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn pick_sync_folder() -> CmdResult<Option<String>> {
    #[cfg(target_os = "macos")]
    {
        let path = crate::desktop::ask_path(
            r#"choose folder with prompt "Choisis un dossier de synchronisation pour Brain""#,
        )?;
        let home = std::env::var("HOME").unwrap_or_default();
        Ok(path.as_deref().map(|path| path.trim_end_matches('/')).filter(|path| !path.is_empty()).map(|path| {
            match path.strip_prefix(&home) {
                Some(rel) if !home.is_empty() => format!("~{rel}"),
                _ => path.to_string(),
            }
        }))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Sélecteur de dossier natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command]
pub(crate) fn reveal_sync_folder(path: String) -> CmdResult<()> {
    let resolved = expand_sync_path(&path);
    if resolved.as_os_str().is_empty() {
        return Err("Chemin de dossier vide".into());
    }
    std::fs::create_dir_all(&resolved).map_err(err)?;
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&resolved)
            .spawn()
            .map_err(err)?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Ouverture Finder disponible sur macOS uniquement.".into())
    }
}

#[tauri::command(async)]
pub(crate) fn save_sync_config(state: State<AppState>, config: SyncConfig, secrets: SyncSecrets) -> CmdResult<()> {
    let merged = merge_secrets(load_sync_secrets(), secrets);
    save_sync_secrets(&merged)?;
    store_sync_config(&state.store(), &config)
}

const SYNC_TRANSFER_PREFIX: &str = "brain-sync:";

#[derive(Serialize, Deserialize)]
struct SyncTransfer {
    config: SyncConfig,
    secrets: SyncSecrets,
}

#[tauri::command(async)]
pub(crate) fn export_sync_transfer(state: State<AppState>) -> CmdResult<String> {
    let config = load_sync_config(&state.store());
    if matches!(config, SyncConfig::None | SyncConfig::LocalFolder { .. }) {
        return Err("Connecte d'abord un stockage en ligne (Google Drive, S3, WebDAV ou Gist).".into());
    }
    let raw = serde_json::to_vec(&SyncTransfer { config, secrets: load_sync_secrets() }).map_err(err)?;
    Ok(format!("{SYNC_TRANSFER_PREFIX}{}", URL_SAFE_NO_PAD.encode(raw)))
}

#[tauri::command(async)]
pub(crate) fn import_sync_transfer(state: State<AppState>, code: String) -> CmdResult<()> {
    apply_sync_transfer(&state.store(), &code)
}

pub(crate) fn apply_sync_transfer(store: &Store, code: &str) -> CmdResult<()> {
    let payload = code
        .trim()
        .strip_prefix(SYNC_TRANSFER_PREFIX)
        .ok_or("Code de connexion invalide : il doit commencer par brain-sync:")?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim()).map_err(|_| "Code de connexion incomplet ou corrompu.")?;
    let transfer: SyncTransfer = serde_json::from_slice(&bytes).map_err(err)?;
    if matches!(transfer.config, SyncConfig::None | SyncConfig::LocalFolder { .. }) {
        return Err("Ce code ne contient pas de stockage en ligne.".into());
    }
    save_sync_secrets(&merge_secrets(load_sync_secrets(), transfer.secrets))?;
    store_sync_config(store, &transfer.config)
}

pub(crate) fn builtin_google_client() -> Option<(String, String)> {
    let id = option_env!("BRAIN_GOOGLE_CLIENT_ID")?.trim();
    let secret = option_env!("BRAIN_GOOGLE_CLIENT_SECRET")?.trim();
    (!id.is_empty() && !secret.is_empty()).then(|| (id.to_string(), secret.to_string()))
}

#[tauri::command]
pub(crate) async fn google_drive_connect(
    state: State<'_, AppState>,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> CmdResult<()> {
    #[cfg(mobile)]
    {
        let _ = (state, client_id, client_secret);
        Err("Connexion Google directe pas encore disponible sur iPhone. Sur le Mac : Réglages, Synchronisation, Copier la connexion, puis Coller la connexion ici.".into())
    }
    #[cfg(desktop)]
    crate::google::connect_drive(&state, client_id, client_secret).await
}

#[tauri::command]
pub(crate) async fn sync_test(
    state: State<'_, AppState>,
    config: SyncConfig,
    secrets: SyncSecrets,
) -> CmdResult<String> {
    let effective = merge_secrets(load_sync_secrets(), secrets);
    state.sync.test_connection(&config, &effective).await.map_err(err)
}

/// Sends and fetches the images and other files of the notes. Returns how many came in and how many are still waiting:
/// one that fails must not hold the notes back, and the next sync tries it again.
async fn sync_attachments(
    store: &Mutex<Store>,
    client: &SyncClient,
    config: &SyncConfig,
    secrets: &SyncSecrets,
) -> CmdResult<(usize, usize)> {
    if !config.keeps_attachments() {
        return Ok((0, 0));
    }
    let target = serde_json::to_string(config).map_err(err)?;
    let (to_send, to_fetch) = {
        let store = lock(store);
        (store.unsent_attachments(&target).map_err(err)?, store.missing_attachments().map_err(err)?)
    };
    let (mut fetched, mut waiting) = (0, 0);
    for id in to_send {
        let Some(file) = lock(store).attachment(&id).map_err(err)? else { continue };
        match client.push_attachment(config, secrets, &id, &file.data).await {
            Ok(()) => lock(store).mark_attachment_sent(&id, &target).map_err(err)?,
            Err(e) => {
                eprintln!("attachment {id} not sent: {e:#}");
                waiting += 1;
            }
        }
    }
    for id in to_fetch {
        let kept = match client.pull_attachment(config, secrets, &id).await {
            Ok(Some(data)) => {
                let store = lock(store);
                store.restore_attachment(&id, data).and_then(|()| store.mark_attachment_sent(&id, &target))
            }
            Ok(None) => Err(anyhow::anyhow!("not in the storage yet")),
            Err(e) => Err(e),
        };
        match kept {
            Ok(()) => fetched += 1,
            Err(e) => {
                eprintln!("attachment {id} not fetched: {e:#}");
                waiting += 1;
            }
        }
    }
    Ok((fetched, waiting))
}

#[tauri::command]
pub(crate) async fn sync_now(state: State<'_, AppState>) -> CmdResult<SyncStatus> {
    let config = load_sync_config(&state.store());
    if matches!(config, SyncConfig::None) {
        return Err("Configure d'abord un fournisseur de synchronisation dans Réglages.".into());
    }
    let secrets = load_sync_secrets();
    let device_id = state.device_id()?;
    let remote_bytes = state.sync.pull_raw(&config, &secrets).await.map_err(err)?;
    let remote: Option<SyncSnapshot> =
        remote_bytes.map(|bytes| serde_json::from_slice(&bytes)).transpose().map_err(err)?;
    let mut items_merged = 0;

    let snapshot = {
        let store = state.store();
        if let Some(remote) = &remote {
            let last_sync = store.json_setting::<SyncStatus>(SYNC_LAST_SETTING).map_or(0, |last| last.synced_at);
            let report = store.merge_snapshot(remote, last_sync).map_err(err)?;
            items_merged = report.items_merged + report.boards_merged + report.drawings_merged;
        }
        store.export_snapshot(&device_id).map_err(err)?
    };
    // Before the snapshot, so that another device finds the files of the notes it receives.
    let (files_fetched, files_waiting) = sync_attachments(&state.store, &state.sync, &config, &secrets).await?;
    items_merged += files_fetched;
    // The next merge compares the dates of the notes with this one, so it is the date of the export.
    let synced_at = snapshot.exported_at;
    let pulled = remote.is_some();
    let up_to_date = remote.is_some_and(|mut remote| {
        remote.device_id.clone_from(&snapshot.device_id);
        remote.exported_at = snapshot.exported_at;
        remote == snapshot
    });
    if !up_to_date {
        let payload = serde_json::to_vec(&snapshot).map_err(err)?;
        state.sync.push_raw(&config, &secrets, &payload).await.map_err(err)?;
    }

    let plural = if items_merged > 1 { "s" } else { "" };
    let status = SyncStatus {
        ok: true,
        provider: config.provider_name().to_string(),
        message: if files_waiting > 0 {
            format!("Notes synchronisées, fichiers en attente : {files_waiting}")
        } else if items_merged > 0 {
            format!("Synchronisé : {items_merged} élément{plural} fusionné{plural}")
        } else {
            "Synchronisé et à jour".into()
        },
        pushed: !up_to_date,
        pulled,
        items_merged,
        synced_at,
    };
    let _ = state.store().set_json_setting(SYNC_LAST_SETTING, &status);
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_goes_from_one_device_to_another() {
        let dir = std::env::temp_dir().join(format!("brain-files-{}", uuid::Uuid::new_v4()));
        let config: SyncConfig =
            serde_json::from_value(serde_json::json!({ "provider": "local_folder", "path": dir })).unwrap();
        let (client, secrets) = (SyncClient::new(), SyncSecrets::default());
        let sync = |store: &Mutex<Store>| {
            tauri::async_runtime::block_on(sync_attachments(store, &client, &config, &secrets)).unwrap()
        };
        let (mac, phone) = (Mutex::new(Store::open_in_memory().unwrap()), Mutex::new(Store::open_in_memory().unwrap()));
        let image = lock(&mac).add_attachment(b"\x89PNG image".to_vec()).unwrap();
        lock(&mac).create_note("Photo", &brain_core::attachment_markdown("photo", &image), None).unwrap();
        let snapshot = lock(&mac).export_snapshot("mac").unwrap();
        lock(&phone).merge_snapshot(&snapshot, 0).unwrap();

        assert_eq!(sync(&phone), (0, 1), "the Mac has not sent it yet");
        assert_eq!(sync(&mac), (0, 0));
        assert_eq!(sync(&phone), (1, 0));
        assert_eq!(lock(&phone).attachment(&image.id).unwrap().unwrap(), image);

        let file = dir.join(format!("brain-file-{}", image.id));
        std::fs::remove_file(&file).unwrap();
        assert_eq!((sync(&mac), sync(&phone)), ((0, 0), (0, 0)));
        assert!(!file.exists(), "a file already sent is not sent again");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
