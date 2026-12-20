#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod mcp_client;

use brain_core::{Board, BoardNode, Drawing, Item, OpenRouter, Scored, Store, Suggestion, rrf};
use serde::Serialize;
use std::sync::Mutex;
use mcp_client::{Clients, Secrets, ServerConfig};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

const DEFAULT_MODEL: &str = "openai/text-embedding-3-small";
const MODEL_SETTING: &str = "embedding_model";
const KEYRING_SERVICE: &str = "brain";
const KEYRING_USER: &str = "openrouter";
const SEARCH_LIMIT: usize = 20;
const SEARCH_MIN_SCORE: f32 = 0.3;
const RELATED_LIMIT: usize = 5;
const EMBED_BATCH: usize = 32;
const BOARD_SUGGESTION_MIN_SCORE: f32 = 0.55;

struct AppState {
    store: Mutex<Store>,
    api_key: Mutex<Option<String>>,
    mcp: std::sync::Arc<Clients>,
}

#[derive(Serialize)]
struct Settings {
    has_key: bool,
    model: String,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn keyring_entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
}

impl AppState {
    fn model(&self) -> String {
        self.store
            .lock()
            .unwrap()
            .setting(MODEL_SETTING)
            .ok()
            .flatten()
            .unwrap_or_else(|| DEFAULT_MODEL.to_string())
    }

    fn embedder(&self) -> Option<OpenRouter> {
        let key = self.api_key.lock().unwrap().clone()?;
        Some(OpenRouter::new(key, self.model()))
    }

    async fn embed_items(&self, embedder: &OpenRouter, items: Vec<Item>) -> CmdResult<usize> {
        let items: Vec<Item> = items
            .into_iter()
            .filter(|i| !i.embedding_text().is_empty())
            .collect();
        for chunk in items.chunks(EMBED_BATCH) {
            let texts: Vec<String> = chunk.iter().map(Item::embedding_text).collect();
            let vectors = embedder.embed(&texts).await.map_err(err)?;
            let store = self.store.lock().unwrap();
            for (item, vector) in chunk.iter().zip(vectors) {
                store
                    .set_embedding(&item.id, item.updated_at, embedder.model(), &vector)
                    .map_err(err)?;
            }
        }
        Ok(items.len())
    }
}

#[tauri::command]
fn list_items(state: State<AppState>, board_id: Option<String>) -> CmdResult<Vec<Item>> {
    state
        .store
        .lock()
        .unwrap()
        .list_items(board_id.as_deref())
        .map_err(err)
}

#[tauri::command]
fn list_trash(state: State<AppState>) -> CmdResult<Vec<Item>> {
    state.store.lock().unwrap().list_trash().map_err(err)
}

#[tauri::command]
fn get_item(state: State<AppState>, id: String) -> CmdResult<Option<Item>> {
    state.store.lock().unwrap().get_item(&id).map_err(err)
}

#[tauri::command]
fn create_note(state: State<AppState>, board_id: Option<String>) -> CmdResult<Item> {
    state
        .store
        .lock()
        .unwrap()
        .create_note("", "", board_id.as_deref())
        .map_err(err)
}

#[tauri::command]
fn save_item(state: State<AppState>, id: String, title: String, body: String) -> CmdResult<Item> {
    state
        .store
        .lock()
        .unwrap()
        .update_item(&id, &title, &body)
        .map_err(err)
}

#[tauri::command]
fn move_item(state: State<AppState>, id: String, board_id: Option<String>) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .move_item(&id, board_id.as_deref())
        .map_err(err)
}

#[tauri::command]
fn trash_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().trash_item(&id).map_err(err)
}

#[tauri::command]
fn restore_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().restore_item(&id).map_err(err)
}

#[tauri::command]
fn delete_item(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().delete_item(&id).map_err(err)
}

#[tauri::command]
fn empty_trash(state: State<AppState>) -> CmdResult<usize> {
    state.store.lock().unwrap().empty_trash().map_err(err)
}

#[tauri::command]
fn list_boards(state: State<AppState>) -> CmdResult<Vec<Board>> {
    state.store.lock().unwrap().list_boards().map_err(err)
}

#[tauri::command]
fn create_board(state: State<AppState>, name: String) -> CmdResult<Board> {
    state.store.lock().unwrap().create_board(&name).map_err(err)
}

#[tauri::command]
fn delete_board(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().delete_board(&id).map_err(err)
}

#[tauri::command]
async fn index_item(state: State<'_, AppState>, id: String) -> CmdResult<bool> {
    let Some(embedder) = state.embedder() else {
        return Ok(false);
    };
    let item = state.store.lock().unwrap().get_item(&id).map_err(err)?;
    let Some(item) = item else {
        return Ok(false);
    };
    Ok(state.embed_items(&embedder, vec![item]).await? > 0)
}

#[tauri::command]
async fn index_pending(state: State<'_, AppState>) -> CmdResult<usize> {
    let Some(embedder) = state.embedder() else {
        return Ok(0);
    };
    let items = state
        .store
        .lock()
        .unwrap()
        .items_missing_embedding(embedder.model())
        .map_err(err)?;
    state.embed_items(&embedder, items).await
}

#[tauri::command]
async fn search(state: State<'_, AppState>, query: String) -> CmdResult<Vec<Item>> {
    let text = state
        .store
        .lock()
        .unwrap()
        .search_text(&query, SEARCH_LIMIT)
        .map_err(err)?;
    let Some(embedder) = state.embedder() else {
        return Ok(text);
    };
    // Full-text results stay usable when OpenRouter is unreachable.
    let Ok(mut vectors) = embedder.embed(&[query]).await else {
        return Ok(text);
    };
    let semantic: Vec<Item> = state
        .store
        .lock()
        .unwrap()
        .nearest(embedder.model(), &vectors.remove(0), SEARCH_LIMIT, &[])
        .map_err(err)?
        .into_iter()
        .filter(|s| s.score >= SEARCH_MIN_SCORE)
        .map(|s| s.item)
        .collect();
    Ok(rrf(vec![text, semantic]))
}

#[tauri::command]
fn related(state: State<AppState>, id: String) -> CmdResult<Vec<Scored>> {
    let model = state.model();
    let store = state.store.lock().unwrap();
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

#[tauri::command]
fn dismiss_suggestion(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store.lock().unwrap().dismiss_suggestion(&a, &b).map_err(err)
}

#[tauri::command]
fn set_pinned(state: State<AppState>, id: String, pinned: bool) -> CmdResult<()> {
    state.store.lock().unwrap().set_pinned(&id, pinned).map_err(err)
}

#[tauri::command]
fn set_status(state: State<AppState>, id: String, status: Option<String>) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .set_status(&id, status.as_deref())
        .map_err(err)
}

#[tauri::command]
fn board_suggestions(state: State<AppState>, board_id: String) -> CmdResult<Vec<Suggestion>> {
    let model = state.model();
    state
        .store
        .lock()
        .unwrap()
        .board_suggestions(&board_id, &model, BOARD_SUGGESTION_MIN_SCORE)
        .map_err(err)
}

#[tauri::command]
fn board_edges(state: State<AppState>, board_id: String) -> CmdResult<Vec<(String, String)>> {
    state.store.lock().unwrap().board_edges(&board_id).map_err(err)
}

#[tauri::command]
fn list_board_nodes(state: State<AppState>, board_id: String) -> CmdResult<Vec<BoardNode>> {
    state.store.lock().unwrap().list_board_nodes(&board_id).map_err(err)
}

#[tauri::command]
fn save_board_node(state: State<AppState>, node: BoardNode) -> CmdResult<()> {
    state.store.lock().unwrap().save_board_node(&node).map_err(err)
}

#[tauri::command]
fn delete_board_node(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store.lock().unwrap().delete_board_node(&id).map_err(err)
}

#[tauri::command]
fn create_drawing(state: State<AppState>, title: String) -> CmdResult<Drawing> {
    state.store.lock().unwrap().create_drawing(&title).map_err(err)
}

#[tauri::command]
fn get_drawing(state: State<AppState>, id: String) -> CmdResult<Option<Drawing>> {
    state.store.lock().unwrap().get_drawing(&id).map_err(err)
}

#[tauri::command]
fn save_drawing(state: State<AppState>, id: String, title: String, scene: String, svg: String) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .save_drawing(&id, &title, &scene, &svg)
        .map_err(err)
}

#[tauri::command]
fn data_version(state: State<AppState>) -> CmdResult<i64> {
    state.store.lock().unwrap().data_version().map_err(err)
}

#[derive(Serialize)]
struct McpServerInfo {
    path: String,
    exists: bool,
}

#[tauri::command]
fn mcp_server_info() -> CmdResult<McpServerInfo> {
    let exe = std::env::current_exe().map_err(err)?;
    let path = exe.with_file_name("brain-mcp");
    Ok(McpServerInfo {
        exists: path.exists(),
        path: path.display().to_string(),
    })
}

const MCP_SERVERS_SETTING: &str = "mcp_servers";

fn load_mcp_servers(store: &Store) -> Vec<ServerConfig> {
    store
        .setting(MCP_SERVERS_SETTING)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn mcp_server(state: &AppState, id: &str) -> CmdResult<ServerConfig> {
    load_mcp_servers(&state.store.lock().unwrap())
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("serveur MCP introuvable : {id}"))
}

#[derive(Serialize)]
struct McpServerView {
    #[serde(flatten)]
    config: ServerConfig,
    env_keys: Vec<String>,
    has_token: bool,
}

#[tauri::command]
fn mcp_servers(state: State<AppState>) -> Vec<McpServerView> {
    load_mcp_servers(&state.store.lock().unwrap())
        .into_iter()
        .map(|config| {
            let secrets = Secrets::load(&config.id);
            McpServerView {
                env_keys: secrets.env.iter().map(|(k, _)| k.clone()).collect(),
                has_token: secrets.token.is_some(),
                config,
            }
        })
        .collect()
}

#[tauri::command]
fn mcp_save_server(
    state: State<AppState>,
    mut config: ServerConfig,
    env: Option<String>,
    token: Option<String>,
) -> CmdResult<ServerConfig> {
    if config.name.trim().is_empty() {
        return Err("donne un nom au serveur".into());
    }
    if config.id.is_empty() {
        config.id = uuid::Uuid::new_v4().to_string();
    }
    if env.is_some() || token.is_some() {
        let mut secrets = Secrets::load(&config.id);
        if let Some(env) = env {
            secrets.env = env
                .lines()
                .filter_map(|line| line.split_once('='))
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .filter(|(k, _)| !k.is_empty())
                .collect();
        }
        if let Some(token) = token {
            secrets.token = Some(token.trim().to_string()).filter(|t| !t.is_empty());
        }
        secrets.store(&config.id).map_err(err)?;
    }
    let store = state.store.lock().unwrap();
    let mut servers = load_mcp_servers(&store);
    servers.retain(|s| s.id != config.id);
    servers.push(config.clone());
    store
        .set_setting(MCP_SERVERS_SETTING, &serde_json::to_string(&servers).map_err(err)?)
        .map_err(err)?;
    state.mcp.forget(&config.id);
    Ok(config)
}

#[tauri::command]
fn mcp_delete_server(state: State<AppState>, id: String) -> CmdResult<()> {
    let store = state.store.lock().unwrap();
    let mut servers = load_mcp_servers(&store);
    servers.retain(|s| s.id != id);
    store
        .set_setting(MCP_SERVERS_SETTING, &serde_json::to_string(&servers).map_err(err)?)
        .map_err(err)?;
    Secrets::delete(&id);
    state.mcp.forget(&id);
    Ok(())
}

#[tauri::command]
async fn mcp_list_tools(state: State<'_, AppState>, id: String) -> CmdResult<Vec<serde_json::Value>> {
    let config = mcp_server(&state, &id)?;
    let clients = state.mcp.clone();
    tauri::async_runtime::spawn_blocking(move || clients.with(&config, |c| c.list_tools()))
        .await
        .map_err(err)?
        .map_err(err)
}

#[derive(Serialize)]
struct McpCallResult {
    markdown: String,
    is_error: bool,
}

#[tauri::command]
async fn mcp_call_tool(
    state: State<'_, AppState>,
    id: String,
    name: String,
    arguments: serde_json::Value,
) -> CmdResult<McpCallResult> {
    let config = mcp_server(&state, &id)?;
    let clients = state.mcp.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        clients.with(&config, |c| c.request("tools/call", serde_json::json!({ "name": name, "arguments": arguments })))
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    Ok(McpCallResult {
        markdown: mcp_client::result_to_markdown(&result),
        is_error: result["isError"].as_bool().unwrap_or(false),
    })
}

#[tauri::command]
fn get_pref(state: State<AppState>, key: String) -> CmdResult<Option<String>> {
    state.store.lock().unwrap().setting(&format!("pref.{key}")).map_err(err)
}

#[tauri::command]
fn set_pref(state: State<AppState>, key: String, value: String) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .set_setting(&format!("pref.{key}"), &value)
        .map_err(err)
}

/// Writes an export into the Downloads folder and returns its path.
#[tauri::command]
fn save_export(app: AppHandle, name: String, bytes: Vec<u8>) -> CmdResult<String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '-' })
        .collect();
    let path = app.path().download_dir().map_err(err)?.join(safe.trim());
    std::fs::write(&path, bytes).map_err(err)?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn linked(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store.lock().unwrap().linked(&id).map_err(err)
}

#[tauri::command]
fn link(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store.lock().unwrap().link(&a, &b, "manual").map_err(err)
}

#[tauri::command]
fn unlink(state: State<AppState>, a: String, b: String) -> CmdResult<()> {
    state.store.lock().unwrap().unlink(&a, &b).map_err(err)
}

#[tauri::command]
fn backlinks(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store.lock().unwrap().backlinks(&id).map_err(err)
}

#[tauri::command]
fn backlinks_for_title(state: State<AppState>, title: String) -> CmdResult<Vec<Item>> {
    state
        .store
        .lock()
        .unwrap()
        .backlinks_for_title(&title, None)
        .map_err(err)
}

#[tauri::command]
fn unlinked_mentions(state: State<AppState>, id: String) -> CmdResult<Vec<Item>> {
    state.store.lock().unwrap().unlinked_mentions(&id).map_err(err)
}

#[tauri::command]
fn resolve_or_create(state: State<AppState>, title: String, board_id: Option<String>) -> CmdResult<Item> {
    let store = state.store.lock().unwrap();
    if let Some(item) = store.resolve_title(&title).map_err(err)? {
        return Ok(item);
    }
    store
        .create_note(title.trim(), "", board_id.as_deref())
        .map_err(err)
}

#[tauri::command]
fn link_mention(state: State<AppState>, source_id: String, target_id: String) -> CmdResult<Item> {
    state
        .store
        .lock()
        .unwrap()
        .link_mention(&source_id, &target_id)
        .map_err(err)
}

#[tauri::command]
fn retarget_links(state: State<AppState>, old_title: String, new_title: String) -> CmdResult<usize> {
    state
        .store
        .lock()
        .unwrap()
        .retarget_links(&old_title, &new_title)
        .map_err(err)
}

#[tauri::command]
fn open_daily(state: State<AppState>, date: String, title: String) -> CmdResult<Item> {
    state.store.lock().unwrap().open_daily(&date, &title).map_err(err)
}

#[tauri::command]
fn capture_to_daily(
    app: AppHandle,
    state: State<AppState>,
    date: String,
    title: String,
    line: String,
) -> CmdResult<Item> {
    let item = state
        .store
        .lock()
        .unwrap()
        .append_to_daily(&date, &title, &line)
        .map_err(err)?;
    hide_capture(app.clone());
    let _ = app.emit_to("main", "capture-saved", (&item, &line));
    Ok(item)
}

#[tauri::command]
fn hide_capture(app: AppHandle) {
    if let Some(window) = app.get_webview_window("capture") {
        let _ = window.hide();
    }
}

fn show_capture(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("capture") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "capture", WebviewUrl::App("capture.html".into()))
        .title("Capture")
        .inner_size(560.0, 200.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .focused(true)
        .build();
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    Settings {
        has_key: state.api_key.lock().unwrap().is_some(),
        model: state.model(),
    }
}

#[tauri::command]
fn save_settings(state: State<AppState>, api_key: Option<String>, model: String) -> CmdResult<()> {
    if let Some(key) = api_key.map(|k| k.trim().to_string()) {
        let entry = keyring_entry().map_err(err)?;
        if key.is_empty() {
            let _ = entry.delete_credential();
            *state.api_key.lock().unwrap() = None;
        } else {
            entry.set_password(&key).map_err(err)?;
            *state.api_key.lock().unwrap() = Some(key);
        }
    }
    let model = model.trim();
    let model = if model.is_empty() { DEFAULT_MODEL } else { model };
    state
        .store
        .lock()
        .unwrap()
        .set_setting(MODEL_SETTING, model)
        .map_err(err)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(dir.join("brain.db"))?;
            let api_key = keyring_entry().and_then(|e| e.get_password()).ok();
            app.manage(AppState {
                store: Mutex::new(store),
                api_key: Mutex::new(api_key),
                mcp: std::sync::Arc::new(Clients::default()),
            });

            // The default macOS menu binds Cmd+W to "Close Window"; the app uses it to close a note tab.
            use tauri::menu::{MenuBuilder, SubmenuBuilder};
            let app_menu = SubmenuBuilder::new(app, "Brain")
                .about(None)
                .separator()
                .hide()
                .hide_others()
                .show_all()
                .separator()
                .quit()
                .build()?;
            let edit_menu = SubmenuBuilder::new(app, "Édition")
                .undo()
                .redo()
                .separator()
                .cut()
                .copy()
                .paste()
                .select_all()
                .build()?;
            let window_menu = SubmenuBuilder::new(app, "Fenêtre")
                .minimize()
                .fullscreen()
                .build()?;
            let menu = MenuBuilder::new(app)
                .items(&[&app_menu, &edit_menu, &window_menu])
                .build()?;
            app.set_menu(menu)?;

            use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
            let capture = Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::Space);
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app, shortcut, event| {
                        if shortcut == &capture && event.state() == ShortcutState::Pressed {
                            show_capture(app);
                        }
                    })
                    .build(),
            )?;
            app.global_shortcut().register(capture)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_items,
            list_trash,
            get_item,
            create_note,
            save_item,
            move_item,
            trash_item,
            restore_item,
            delete_item,
            empty_trash,
            list_boards,
            create_board,
            delete_board,
            index_item,
            index_pending,
            search,
            related,
            linked,
            link,
            unlink,
            backlinks,
            backlinks_for_title,
            unlinked_mentions,
            resolve_or_create,
            link_mention,
            retarget_links,
            open_daily,
            capture_to_daily,
            hide_capture,
            dismiss_suggestion,
            set_pinned,
            set_status,
            board_suggestions,
            board_edges,
            list_board_nodes,
            save_board_node,
            delete_board_node,
            get_pref,
            set_pref,
            save_export,
            create_drawing,
            get_drawing,
            save_drawing,
            data_version,
            mcp_server_info,
            mcp_servers,
            mcp_save_server,
            mcp_delete_server,
            mcp_list_tools,
            mcp_call_tool,
            get_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("impossible de lancer Brain");
}
