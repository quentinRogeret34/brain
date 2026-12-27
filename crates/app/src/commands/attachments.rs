use crate::state::{AppState, CmdResult, err};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct AttachmentData {
    mime: String,
    data: String,
}

/// Keeps a file given in base64 and returns the Markdown that shows it.
#[tauri::command(async)]
pub(crate) fn add_attachment(state: State<AppState>, name: String, data: String) -> CmdResult<String> {
    let bytes = STANDARD.decode(data).map_err(err)?;
    let attachment = state.store().add_attachment(bytes).map_err(err)?;
    Ok(brain_core::attachment_markdown(&name, &attachment))
}

#[tauri::command(async)]
pub(crate) fn get_attachment(state: State<AppState>, id: String) -> CmdResult<Option<AttachmentData>> {
    let attachment = state.store().attachment(&id).map_err(err)?;
    Ok(attachment.map(|file| AttachmentData { mime: file.mime, data: STANDARD.encode(file.data) }))
}
