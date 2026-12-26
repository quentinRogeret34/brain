use crate::state::{AppState, CmdResult, err};
use brain_core::Drawing;
use tauri::State;

#[tauri::command(async)]
pub(crate) fn create_drawing(state: State<AppState>, title: String) -> CmdResult<Drawing> {
    state.store().create_drawing(&title).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn get_drawing(state: State<AppState>, id: String) -> CmdResult<Option<Drawing>> {
    state.store().get_drawing(&id).map_err(err)
}

#[tauri::command]
pub(crate) fn save_drawing(state: State<AppState>, id: String, title: String, scene: String, svg: String) -> CmdResult<()> {
    state.store()
        .save_drawing(&id, &title, &scene, &svg)
        .map_err(err)
}
