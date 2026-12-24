use crate::state::{AppState, CmdResult, err};
use brain_core::{MergeReport, SyncSnapshot};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct BackupImportResult {
    items_merged: usize,
    boards_merged: usize,
    drawings_merged: usize,
}

impl From<MergeReport> for BackupImportResult {
    fn from(report: MergeReport) -> Self {
        Self {
            items_merged: report.items_merged,
            boards_merged: report.boards_merged,
            drawings_merged: report.drawings_merged,
        }
    }
}

fn snapshot(state: &AppState) -> CmdResult<SyncSnapshot> {
    let device_id = state.device_id()?;
    state.store().export_snapshot(&device_id).map_err(err)
}

fn import(state: &AppState, json: &[u8]) -> CmdResult<BackupImportResult> {
    let snapshot: SyncSnapshot =
        serde_json::from_slice(json).map_err(|e| format!("Fichier de sauvegarde invalide : {e}"))?;
    let report = state.store().import_backup(&snapshot).map_err(err)?;
    Ok(report.into())
}

#[tauri::command(async)]
pub(crate) fn export_sync_backup(state: State<AppState>) -> CmdResult<Option<String>> {
    #[cfg(target_os = "macos")]
    {
        let json = serde_json::to_vec_pretty(&snapshot(&state)?).map_err(err)?;
        let name = format!("brain-backup-{}.json", chrono::Local::now().format("%Y-%m-%d"));
        let path = crate::desktop::ask_path(&format!(
            r#"choose file name with prompt "Exporter une sauvegarde Brain" default name "{name}""#
        ))?;
        if let Some(path) = &path {
            std::fs::write(path, &json).map_err(err)?;
        }
        Ok(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = state;
        Err("Export natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command(async)]
pub(crate) fn import_sync_backup(state: State<AppState>) -> CmdResult<Option<BackupImportResult>> {
    #[cfg(target_os = "macos")]
    {
        let path = crate::desktop::ask_path(
            r#"choose file with prompt "Choisir une sauvegarde Brain (.json)" of type {"public.json"}"#,
        )?;
        let Some(path) = path else {
            return Ok(None);
        };
        let json = std::fs::read(&path).map_err(err)?;
        import(&state, &json).map(Some)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = state;
        Err("Import natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command(async)]
pub(crate) fn export_sync_snapshot_json(state: State<AppState>) -> CmdResult<String> {
    serde_json::to_string_pretty(&snapshot(&state)?).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn import_sync_snapshot_json(state: State<AppState>, json: String) -> CmdResult<BackupImportResult> {
    import(&state, json.as_bytes())
}
