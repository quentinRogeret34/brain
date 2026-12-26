use crate::secrets::keyring_entry;
use crate::state::{AppState, CHAT_BACKEND_SETTING, CHAT_BASE_URL_SETTING, CHAT_CLI_MODEL_SETTING, CHAT_MODEL_SETTING, CmdResult, DEFAULT_CHAT_BACKEND, DEFAULT_CHAT_MODEL, DEFAULT_MODEL, MODEL_SETTING, err, lock};
use brain_core::{CliBackendInfo, DEFAULT_BASE_URL, detect_cli_backends};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct Settings {
    has_key: bool,
    model: String,
    chat_backend: String,
    chat_model: String,
    chat_cli_model: String,
    chat_base_url: String,
    voice_engine: Option<String>,
}

#[tauri::command(async)]
pub(crate) fn get_pref(state: State<AppState>, key: String) -> CmdResult<Option<String>> {
    state.store().setting(&format!("pref.{key}")).map_err(err)
}

#[tauri::command]
pub(crate) fn set_pref(state: State<AppState>, key: String, value: String) -> CmdResult<()> {
    state.store()
        .set_setting(&format!("pref.{key}"), &value)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn get_settings(state: State<AppState>) -> Settings {
    Settings {
        has_key: state.has_key(),
        model: state.model(),
        chat_backend: state.chat_backend(),
        chat_model: state.chat_model(),
        chat_cli_model: state.chat_cli_model(),
        chat_base_url: state.chat_base_url(),
        voice_engine: state.voice_engine(),
    }
}

#[tauri::command(async)]
pub(crate) fn save_settings(
    state: State<AppState>,
    api_key: Option<String>,
    model: String,
    chat_backend: Option<String>,
    chat_model: Option<String>,
    chat_cli_model: Option<String>,
    chat_base_url: Option<String>,
) -> CmdResult<()> {
    if let Some(key) = api_key.map(|k| k.trim().to_string()) {
        let entry = keyring_entry().map_err(err)?;
        if key.is_empty() {
            let _ = entry.delete_credential();
            *lock(&state.api_key) = None;
        } else {
            entry.set_password(&key).map_err(err)?;
            *lock(&state.api_key) = Some(key);
        }
    }
    let store = state.store();
    let model = model.trim();
    let model = if model.is_empty() { DEFAULT_MODEL } else { model };
    store.set_setting(MODEL_SETTING, model).map_err(err)?;
    if let Some(cb) = chat_backend {
        let cb = cb.trim();
        let cb = if cb.is_empty() { DEFAULT_CHAT_BACKEND } else { cb };
        store.set_setting(CHAT_BACKEND_SETTING, cb).map_err(err)?;
    }
    if let Some(cm) = chat_model {
        let cm = cm.trim();
        let cm = if cm.is_empty() { DEFAULT_CHAT_MODEL } else { cm };
        store.set_setting(CHAT_MODEL_SETTING, cm).map_err(err)?;
    }
    if let Some(ccm) = chat_cli_model {
        store.set_setting(CHAT_CLI_MODEL_SETTING, ccm.trim()).map_err(err)?;
    }
    if let Some(url) = chat_base_url {
        let url = url.trim();
        let url = if url.is_empty() { DEFAULT_BASE_URL } else { url };
        store.set_setting(CHAT_BASE_URL_SETTING, url).map_err(err)?;
    }
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct ChatBackendsView {
    configured: String,
    effective: String,
    clis: Vec<CliBackendInfo>,
}

#[tauri::command(async)]
pub(crate) fn detect_chat_backends(state: State<AppState>) -> ChatBackendsView {
    ChatBackendsView {
        configured: state.chat_backend(),
        effective: state.effective_backend(),
        clis: if cfg!(mobile) { Vec::new() } else { detect_cli_backends() },
    }
}
