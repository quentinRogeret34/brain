use crate::state::{AppState, CmdResult, err};
use brain_core::{Board, BoardNode};
use tauri::State;

#[tauri::command(async)]
pub(crate) fn list_boards(state: State<AppState>) -> CmdResult<Vec<Board>> {
    state.store().list_boards().map_err(err)
}

#[tauri::command(async)]
pub(crate) fn create_board(state: State<AppState>, name: String, parent_id: Option<String>) -> CmdResult<Board> {
    let store = state.store();
    let mut board = store.create_board(&name).map_err(err)?;
    if parent_id.is_some() {
        store.move_board(&board.id, parent_id.as_deref()).map_err(err)?;
        board.parent_id = parent_id;
    }
    Ok(board)
}

#[tauri::command(async)]
pub(crate) fn move_board(state: State<AppState>, id: String, parent_id: Option<String>) -> CmdResult<()> {
    state.store().move_board(&id, parent_id.as_deref()).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn rename_board(state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    state.store().rename_board(&id, &name).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn delete_board(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().delete_board(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn board_edges(state: State<AppState>, board_id: String) -> CmdResult<Vec<(String, String)>> {
    state.store().board_edges(&board_id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn list_board_nodes(state: State<AppState>, board_id: String) -> CmdResult<Vec<BoardNode>> {
    state.store().list_board_nodes(&board_id).map_err(err)
}

#[tauri::command]
pub(crate) fn save_board_node(state: State<AppState>, node: BoardNode) -> CmdResult<()> {
    state.store().save_board_node(&node).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn delete_board_node(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().delete_board_node(&id).map_err(err)
}
