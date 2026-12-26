use crate::state::{AppState, CmdResult, err};
use brain_core::{Item, Scored, Suggestion};
use tauri::State;

const RELATED_LIMIT: usize = 5;
const BOARD_SUGGESTION_MIN_SCORE: f32 = 0.55;

#[tauri::command(async)]
pub(crate) fn related(state: State<AppState>, id: String) -> CmdResult<Vec<Scored>> {
    let model = state.model();
    let store = state.store();
    let Some(vector) = store.embedding(&id, &model).map_err(err)? else {
        return Ok(Vec::new());
    };
    let Some(note) = store.get_item(&id).map_err(err)? else {
        return Ok(Vec::new());
    };
    let hidden: Vec<String> = store
        .linked(&id)
        .map_err(err)?
        .into_iter()
        .map(|i| i.id)
        .chain(store.dismissed_for(&id).map_err(err)?)
        .collect();
    let mut exclude: Vec<&str> = hidden.iter().map(String::as_str).collect();
    exclude.push(&id);
    let mut scored = store
        .nearest(&model, &vector, RELATED_LIMIT, &exclude)
        .map_err(err)?;
    for suggestion in &mut scored {
        suggestion.terms = store.shared_terms(&note, &suggestion.item, 3).map_err(err)?;
    }
    Ok(scored)
}

#[tauri::command(async)]
pub(crate) fn dismiss_suggestion(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store().dismiss_suggestion(&a, &b).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn board_suggestions(state: State<AppState>, board_id: String) -> CmdResult<Vec<Suggestion>> {
    let model = state.model();
    state.store()
        .board_suggestions(&board_id, &model, BOARD_SUGGESTION_MIN_SCORE)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn linked(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store().linked(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn link(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store().link(&a, &b, "manual").map_err(err)
}

#[tauri::command(async)]
pub(crate) fn unlink(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store().unlink(&a, &b).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn backlinks(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store().backlinks(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn backlinks_for_title(state: State<AppState>, title: String) -> CmdResult<Vec<Item>> {
    state.store()
        .backlinks_for_title(&title, None)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn unlinked_mentions(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store().unlinked_mentions(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn resolve_or_create(state: State<AppState>, title: String, board_id: Option<String>) -> CmdResult<Item> {
    let store = state.store();
    if let Some(item) = store.resolve_title(&title).map_err(err)? {
        return Ok(item);
    }
    store
        .create_note(title.trim(), "", board_id.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn link_mention(state: State<AppState>, source_id: String, target_id: String) -> CmdResult<Item> {
    state.store()
        .link_mention(&source_id, &target_id)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn retarget_links(state: State<AppState>, old_title: String, new_title: String) -> CmdResult<usize> {
    state.store()
        .retarget_links(&old_title, &new_title)
        .map_err(err)
}
