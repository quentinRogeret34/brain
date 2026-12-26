use crate::state::{AppState, CmdResult, err};
use brain_core::{Item, NoteRevision};
use std::collections::HashMap;
#[cfg(desktop)]
use tauri::Manager;
use tauri::{AppHandle, Emitter, State};

#[tauri::command(async)]
pub(crate) fn list_items(state: State<AppState>, board_id: Option<String>) -> CmdResult<Vec<Item>> {
    state.store()
        .list_items(board_id.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn list_items_without_text(state: State<AppState>) -> CmdResult<Vec<Item>> {
    state.store().list_items_without_text().map_err(err)
}

#[tauri::command(async)]
pub(crate) fn item_texts(state: State<AppState>, ids: Vec<String>) -> CmdResult<HashMap<String, String>> {
    state.store().item_texts(&ids).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn list_trash(state: State<AppState>) -> CmdResult<Vec<Item>> {
    state.store().list_trash().map_err(err)
}

#[tauri::command(async)]
pub(crate) fn get_item(state: State<AppState>, id: String) -> CmdResult<Option<Item>> {
    state.store().get_item(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn create_note(
    state: State<AppState>,
    board_id: Option<String>,
    title: Option<String>,
    body: Option<String>,
) -> CmdResult<Item> {
    state.store()
        .create_note(title.as_deref().unwrap_or(""), body.as_deref().unwrap_or(""), board_id.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn save_item(state: State<AppState>, id: String, title: String, body: String) -> CmdResult<Item> {
    state.store()
        .update_item(&id, &title, &body)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn move_item(state: State<AppState>, id: String, board_id: Option<String>) -> CmdResult<()> {
    state.store()
        .move_item(&id, board_id.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn trash_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().trash_item(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn restore_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().restore_item(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn delete_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().delete_item(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn discard_blank_note(state: State<AppState>, id: String) -> CmdResult<bool> {
    state.store().discard_blank_note(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn empty_trash(state: State<AppState>) -> CmdResult<usize> {
    state.store().empty_trash().map_err(err)
}

#[tauri::command(async)]
pub(crate) fn set_pinned(state: State<AppState>, id: String, pinned: bool) -> CmdResult<()> {
    state.store().set_pinned(&id, pinned).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn set_status(state: State<AppState>, id: String, status: Option<String>) -> CmdResult<()> {
    state.store()
        .set_status(&id, status.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn open_daily(state: State<AppState>, date: String, title: String) -> CmdResult<Item> {
    state.store().open_daily(&date, &title).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn capture_to_daily(
    app: AppHandle,
    state: State<AppState>,
    date: String,
    title: String,
    line: String,
) -> CmdResult<Item> {
    let item = state.store()
        .append_to_daily(&date, &title, &line)
        .map_err(err)?;
    hide_capture(app.clone());
    let _ = app.emit_to("main", "capture-saved", (&item, &line));
    Ok(item)
}

#[tauri::command]
pub(crate) fn hide_capture(app: AppHandle) {
    #[cfg(desktop)]
    if let Some(window) = app.get_webview_window("capture") {
        let _ = window.hide();
    }
    #[cfg(mobile)]
    let _ = app;
}

#[tauri::command(async)]
pub(crate) fn set_private(state: State<AppState>, id: String, private: bool) -> CmdResult<()> {
    state.store().set_private(&id, private).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn due_for_review(state: State<AppState>, limit: Option<usize>) -> CmdResult<Vec<Item>> {
    state.store()
        .due_for_review(limit.unwrap_or(4))
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn set_review(state: State<AppState>, id: String, enabled: bool) -> CmdResult<Item> {
    state.store().set_review(&id, enabled).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn mark_reviewed(state: State<AppState>, id: String, rating: String) -> CmdResult<Item> {
    state.store()
        .mark_reviewed(&id, &rating)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn list_revisions(state: State<AppState>, item_id: String) -> CmdResult<Vec<NoteRevision>> {
    state.store().list_revisions(&item_id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn restore_revision(state: State<AppState>, revision_id: String) -> CmdResult<Item> {
    state.store()
        .restore_revision(&revision_id)
        .map_err(err)
}
