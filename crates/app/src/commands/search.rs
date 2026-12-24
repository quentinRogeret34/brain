use crate::state::{AppState, CmdResult, err};
use brain_core::{Item, rrf};
use tauri::State;

pub(crate) const SEARCH_LIMIT: usize = 20;
const SEARCH_MIN_SCORE: f32 = 0.3;

#[tauri::command]
pub(crate) async fn index_item(state: State<'_, AppState>, id: String) -> CmdResult<bool> {
    let Some(embedder) = state.embedder() else {
        return Ok(false);
    };
    let item = state.store().get_item(&id).map_err(err)?;
    let Some(item) = item else {
        return Ok(false);
    };
    Ok(state.embed_items(&embedder, vec![item]).await? > 0)
}

#[tauri::command]
pub(crate) async fn index_pending(state: State<'_, AppState>) -> CmdResult<usize> {
    let Some(embedder) = state.embedder() else {
        return Ok(0);
    };
    let items = state.store()
        .items_missing_embedding(embedder.model())
        .map_err(err)?;
    state.embed_items(&embedder, items).await
}

#[tauri::command]
pub(crate) async fn search(state: State<'_, AppState>, query: String) -> CmdResult<Vec<Item>> {
    let text = state.store()
        .search_text(&query, SEARCH_LIMIT)
        .map_err(err)?;
    add_semantic_results(&state, query, text).await
}

pub(crate) async fn add_semantic_results(state: &AppState, query: String, text: Vec<Item>) -> CmdResult<Vec<Item>> {
    let Some(embedder) = state.embedder() else {
        return Ok(text);
    };
    // Full-text results stay usable when OpenRouter is unreachable.
    let Ok(mut vectors) = embedder.embed(&[query]).await else {
        return Ok(text);
    };
    let semantic: Vec<Item> = state.store()
        .nearest(embedder.model(), &vectors.remove(0), SEARCH_LIMIT, &[])
        .map_err(err)?
        .into_iter()
        .filter(|s| s.score >= SEARCH_MIN_SCORE)
        .map(|s| s.item)
        .collect();
    Ok(rrf(vec![text, semantic]))
}
