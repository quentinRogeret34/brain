#[cfg(desktop)]
mod desktop_voice;
#[cfg(target_os = "ios")]
mod ios_alerts;
#[cfg(target_os = "ios")]
mod ios_voice;
mod mcp_client;

use brain_core::{
    AgentEvent, AgentSpec, AgentToolbox, Board, BoardNode, ChatClient, ChatMessage, ChatThread,
    ChatTurn, CliBackendInfo, ConnectorConfig, ConnectorSecrets, ConnectorSpec, ConnectorStatus,
    DEFAULT_BASE_URL, DailyRitualConfig, DetectedSyncTarget, Drawing, ExternalResource, Item,
    NoteRevision, OpenRouter, Proposal, Reminder, Scored, Store, Suggestion, SyncClient,
    SyncConfig, SyncSecrets, SyncSnapshot, SyncStatus, SpokenCommand, VoiceIntent, builtin_agents,
    connectors as native_connectors, detect_sync_targets, expand_sync_path, extract_citations,
    format_canonical_tag, french_daily_title, interpret_voice, is_ritual_due, parse_reminder_spec, route_speech, rrf,
};
#[cfg(desktop)]
use brain_core::{
    DEFAULT_SYNC_KEY, GOOGLE_DRIVE_APPDATA_SCOPE, GOOGLE_DRIVE_SCOPE, GoogleAuthRequest,
    detect_cli_backends, pick_auto_backend, run_cli_agent,
};
use chrono::{Duration as ChronoDuration, Local};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use mcp_client::{Clients, Secrets, ServerConfig};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(desktop)]
use tauri::{WebviewUrl, WebviewWindowBuilder};
#[cfg(not(target_os = "ios"))]
use tauri_plugin_notification::NotificationExt;

const DEFAULT_MODEL: &str = "openai/text-embedding-3-small";
const DEFAULT_CHAT_MODEL: &str = "anthropic/claude-sonnet-4";
const DEFAULT_CHAT_BACKEND: &str = "auto";
const MODEL_SETTING: &str = "embedding_model";
const CHAT_BACKEND_SETTING: &str = "chat_backend";
const CHAT_MODEL_SETTING: &str = "chat_model";
const CHAT_CLI_MODEL_SETTING: &str = "chat_cli_model";
const CHAT_BASE_URL_SETTING: &str = "chat_base_url";
const SYNC_CONFIG_SETTING: &str = "sync_config";
const SYNC_LAST_SETTING: &str = "sync_last";
const SYNC_AUTO_SETTING: &str = "sync_auto";
const CONNECTORS_SETTING: &str = "connectors_config";
const DEVICE_ID_SETTING: &str = "device_id";
const KEYRING_SERVICE: &str = "brain";
const KEYRING_USER: &str = "openrouter";
const KEYRING_SYNC_USER: &str = "sync-secrets";
const SEARCH_LIMIT: usize = 20;
const SEARCH_MIN_SCORE: f32 = 0.3;
const RELATED_LIMIT: usize = 5;
const EMBED_BATCH: usize = 32;
const SPOKEN_CONTEXT_NOTES: usize = 5;
const SPOKEN_REMINDERS: usize = 15;
const SPOKEN_FORMAT: &str = "### Format de la réponse
La question vient d'être posée à voix haute et ta réponse sera lue par une voix de synthèse. \
Réponds en français, en une à quatre phrases courtes, comme à l'oral : ni titre, ni liste, ni tableau, ni code, ni URL. \
Commence par la réponse. Cite les notes utilisées sous la forme [[Titre]] à l'intérieur des phrases. \
Si les notes ne contiennent pas la réponse, dis-le en une phrase. \
N'ajoute aucun bloc brain-proposal : ce mode ne permet pas de valider un changement.";
const ACTIVE_NOTE_CHARS: usize = 6_000;
/// Local CLIs have no tool to read the rest of a note. The prompt is a single argument, which Linux caps at 128 KiB.
const ACTIVE_NOTE_CHARS_CLI: usize = 40_000;
const ATTACHED_NOTE_CHARS: usize = 3_500;
const BOARD_SUGGESTION_MIN_SCORE: f32 = 0.55;

struct AppState {
    store: Arc<Mutex<Store>>,
    api_key: Mutex<Option<String>>,
    mcp: Arc<Clients>,
    sync: SyncClient,
    http: reqwest::Client,
    chat_tasks: Mutex<HashMap<String, tauri::async_runtime::JoinHandle<()>>>,
}

#[derive(Serialize)]
struct Settings {
    has_key: bool,
    model: String,
    chat_backend: String,
    chat_model: String,
    chat_cli_model: String,
    chat_base_url: String,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn keyring_entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
}

fn sync_keyring_entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_SYNC_USER)
}

fn load_sync_secrets() -> SyncSecrets {
    sync_keyring_entry()
        .ok()
        .and_then(|e| e.get_password().ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_sync_secrets(secrets: &SyncSecrets) -> CmdResult<()> {
    let entry = sync_keyring_entry().map_err(err)?;
    let raw = serde_json::to_string(secrets).map_err(err)?;
    entry.set_password(&raw).map_err(err)
}

fn merge_secrets(mut stored: SyncSecrets, incoming: SyncSecrets) -> SyncSecrets {
    let pick = |new: Option<String>, old: Option<String>| {
        new.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).or(old)
    };
    stored.s3_access_key = pick(incoming.s3_access_key, stored.s3_access_key);
    stored.s3_secret_key = pick(incoming.s3_secret_key, stored.s3_secret_key);
    stored.webdav_password = pick(incoming.webdav_password, stored.webdav_password);
    stored.gdrive_access_token = pick(incoming.gdrive_access_token, stored.gdrive_access_token);
    stored.gdrive_refresh_token = pick(incoming.gdrive_refresh_token, stored.gdrive_refresh_token);
    stored.gdrive_client_id = pick(incoming.gdrive_client_id, stored.gdrive_client_id);
    stored.gdrive_client_secret = pick(incoming.gdrive_client_secret, stored.gdrive_client_secret);
    stored.github_token = pick(incoming.github_token, stored.github_token);
    stored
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

    fn chat_backend(&self) -> String {
        self.store
            .lock()
            .unwrap()
            .setting(CHAT_BACKEND_SETTING)
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_CHAT_BACKEND.to_string())
    }

    fn chat_model(&self) -> String {
        self.store
            .lock()
            .unwrap()
            .setting(CHAT_MODEL_SETTING)
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_CHAT_MODEL.to_string())
    }

    fn chat_cli_model(&self) -> String {
        self.store
            .lock()
            .unwrap()
            .setting(CHAT_CLI_MODEL_SETTING)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    fn chat_base_url(&self) -> String {
        self.store
            .lock()
            .unwrap()
            .setting(CHAT_BASE_URL_SETTING)
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
    }

    fn device_id(&self) -> CmdResult<String> {
        let store = self.store.lock().unwrap();
        if let Some(id) = store.setting(DEVICE_ID_SETTING).map_err(err)?
            && !id.trim().is_empty()
        {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        store.set_setting(DEVICE_ID_SETTING, &id).map_err(err)?;
        Ok(id)
    }

    fn embedder(&self) -> Option<OpenRouter> {
        let key = self.api_key.lock().unwrap().clone()?;
        Some(OpenRouter::new(key, self.model()))
    }

    async fn embed_items(&self, embedder: &OpenRouter, items: Vec<Item>) -> CmdResult<usize> {
        let items: Vec<Item> = items
            .into_iter()
            .filter(|i| !i.private && !i.embedding_text().is_empty())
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
fn discard_blank_note(state: State<AppState>, id: String) -> CmdResult<bool> {
    state.store.lock().unwrap().discard_blank_note(&id).map_err(err)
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
fn create_board(state: State<AppState>, name: String, parent_id: Option<String>) -> CmdResult<Board> {
    let store = state.store.lock().unwrap();
    let mut board = store.create_board(&name).map_err(err)?;
    if parent_id.is_some() {
        store.move_board(&board.id, parent_id.as_deref()).map_err(err)?;
        board.parent_id = parent_id;
    }
    Ok(board)
}

#[tauri::command]
fn move_board(state: State<AppState>, id: String, parent_id: Option<String>) -> CmdResult<()> {
    state.store.lock().unwrap().move_board(&id, parent_id.as_deref()).map_err(err)
}

#[tauri::command]
fn rename_board(state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    state.store.lock().unwrap().rename_board(&id, &name).map_err(err)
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
    add_semantic_results(&state, query, text).await
}

async fn add_semantic_results(state: &AppState, query: String, text: Vec<Item>) -> CmdResult<Vec<Item>> {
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

#[derive(Serialize)]
struct PlatformInfo {
    mobile: bool,
    os: &'static str,
}

#[tauri::command]
fn platform_info() -> PlatformInfo {
    PlatformInfo {
        mobile: cfg!(mobile),
        os: std::env::consts::OS,
    }
}

#[tauri::command]
fn mcp_server_info() -> CmdResult<McpServerInfo> {
    #[cfg(mobile)]
    {
        Ok(McpServerInfo {
            exists: false,
            path: String::new(),
        })
    }
    #[cfg(desktop)]
    {
        let exe = std::env::current_exe().map_err(err)?;
        let path = exe.with_file_name("brain-mcp");
        Ok(McpServerInfo {
            exists: path.exists(),
            path: path.display().to_string(),
        })
    }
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

/// Writes an export into the Downloads folder (or app Documents on mobile) and returns its path.
#[tauri::command]
fn save_export(app: AppHandle, name: String, bytes: Vec<u8>) -> CmdResult<String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '-' })
        .collect();
    #[cfg(desktop)]
    let dir = app.path().download_dir().map_err(err)?;
    #[cfg(mobile)]
    let dir = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(err)?;
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(safe.trim());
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
    #[cfg(desktop)]
    if let Some(window) = app.get_webview_window("capture") {
        let _ = window.hide();
    }
    #[cfg(mobile)]
    let _ = app;
}

/// Prefix of the ids of the menu items handled by the web view.
#[cfg(desktop)]
const MENU_ACTION: &str = "menu-";

#[cfg(desktop)]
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
        chat_backend: state.chat_backend(),
        chat_model: state.chat_model(),
        chat_cli_model: state.chat_cli_model(),
        chat_base_url: state.chat_base_url(),
    }
}

#[tauri::command]
fn save_settings(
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
            *state.api_key.lock().unwrap() = None;
        } else {
            entry.set_password(&key).map_err(err)?;
            *state.api_key.lock().unwrap() = Some(key);
        }
    }
    let store = state.store.lock().unwrap();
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
struct ChatBackendsView {
    configured: String,
    effective: String,
    clis: Vec<CliBackendInfo>,
}

#[tauri::command]
fn detect_chat_backends(state: State<AppState>) -> ChatBackendsView {
    let configured = state.chat_backend();
    #[cfg(mobile)]
    {
        ChatBackendsView {
            configured,
            effective: "api".to_string(),
            clis: Vec::new(),
        }
    }
    #[cfg(desktop)]
    {
        let has_key = state.api_key.lock().unwrap().is_some();
        let base_url = state.chat_base_url();
        let is_local_api = base_url.contains("localhost") || base_url.contains("127.0.0.1");
        let effective = if configured == "auto" {
            pick_auto_backend(has_key, is_local_api)
        } else {
            configured.clone()
        };
        ChatBackendsView {
            configured,
            effective,
            clis: detect_cli_backends(),
        }
    }
}

/* Privacy, spaced repetition & revisions */

#[tauri::command]
fn set_private(state: State<AppState>, id: String, private: bool) -> CmdResult<()> {
    state.store.lock().unwrap().set_private(&id, private).map_err(err)
}

#[tauri::command]
fn due_for_review(state: State<AppState>, limit: Option<usize>) -> CmdResult<Vec<Item>> {
    state
        .store
        .lock()
        .unwrap()
        .due_for_review(limit.unwrap_or(4))
        .map_err(err)
}

#[tauri::command]
fn set_review(state: State<AppState>, id: String, enabled: bool) -> CmdResult<Item> {
    state.store.lock().unwrap().set_review(&id, enabled).map_err(err)
}

#[tauri::command]
fn mark_reviewed(state: State<AppState>, id: String, rating: String) -> CmdResult<Item> {
    state
        .store
        .lock()
        .unwrap()
        .mark_reviewed(&id, &rating)
        .map_err(err)
}

#[tauri::command]
fn list_revisions(state: State<AppState>, item_id: String) -> CmdResult<Vec<NoteRevision>> {
    state.store.lock().unwrap().list_revisions(&item_id).map_err(err)
}

#[tauri::command]
fn restore_revision(state: State<AppState>, revision_id: String) -> CmdResult<Item> {
    state
        .store
        .lock()
        .unwrap()
        .restore_revision(&revision_id)
        .map_err(err)
}

/* Chat & Orca-style Agents */

struct StoreToolbox {
    store: Arc<Mutex<Store>>,
}

impl AgentToolbox for StoreToolbox {
    fn search_notes(&self, query: &str, board_id: Option<&str>, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let mut items = store.search_text(query, limit.saturating_mul(2).max(10))?;
        items.retain(|i| !i.private);
        if let Some(bid) = board_id {
            items.retain(|i| i.board_id.as_deref() == Some(bid));
        }
        items.truncate(limit.min(12));
        let results: Vec<serde_json::Value> = items
            .into_iter()
            .map(|i| {
                let excerpt: String = i.body.chars().take(280).collect();
                serde_json::json!({
                    "id": i.id,
                    "title": i.title,
                    "board_id": i.board_id,
                    "status": i.status,
                    "excerpt": excerpt,
                })
            })
            .collect();
        Ok(serde_json::json!({ "notes": results }))
    }

    fn read_note(&self, id: &str) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let Some(item) = store.get_item(id)? else {
            anyhow::bail!("note introuvable : {id}");
        };
        if item.private {
            anyhow::bail!("note privée : accès interdit aux agents cloud");
        }
        Ok(serde_json::json!({
            "id": item.id,
            "title": item.title,
            "body": item.body,
            "board_id": item.board_id,
            "status": item.status,
            "pinned": item.pinned_at.is_some(),
        }))
    }

    fn list_boards(&self) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let boards = store.list_boards()?;
        Ok(serde_json::json!({ "boards": boards }))
    }

    fn get_backlinks(&self, id: &str) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let links: Vec<serde_json::Value> = store
            .backlinks(id)?
            .into_iter()
            .filter(|i| !i.private)
            .map(|i| serde_json::json!({ "id": i.id, "title": i.title }))
            .collect();
        Ok(serde_json::json!({ "backlinks": links }))
    }

    fn list_due_reviews(&self, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let due: Vec<serde_json::Value> = store
            .due_for_review(limit)?
            .into_iter()
            .filter(|i| !i.private)
            .map(|i| {
                let excerpt: String = i.body.chars().take(200).collect();
                serde_json::json!({ "id": i.id, "title": i.title, "excerpt": excerpt })
            })
            .collect();
        Ok(serde_json::json!({ "due": due }))
    }

    fn list_reminders(&self, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = self.store.lock().unwrap();
        let items: Vec<serde_json::Value> = store
            .list_reminders(false)?
            .into_iter()
            .filter(|r| {
                store
                    .get_item(&r.item_id)
                    .ok()
                    .flatten()
                    .map(|i| !i.private)
                    .unwrap_or(false)
            })
            .take(limit)
            .map(|r| {
                serde_json::json!({
                    "id": r.id,
                    "item_id": r.item_id,
                    "title": r.item_title,
                    "text": r.line_text,
                    "remind_at": r.remind_at,
                    "recurrence": r.recurrence,
                    "status": r.status,
                    "source": r.source,
                })
            })
            .collect();
        Ok(serde_json::json!({ "reminders": items }))
    }
}

#[tauri::command]
fn list_agents() -> Vec<AgentSpec> {
    builtin_agents()
}

#[tauri::command]
fn list_chat_threads(state: State<AppState>) -> CmdResult<Vec<ChatThread>> {
    state.store.lock().unwrap().list_chat_threads().map_err(err)
}

#[tauri::command]
fn create_chat_thread(
    state: State<AppState>,
    title: String,
    agent: String,
    scope_kind: String,
    scope_id: Option<String>,
) -> CmdResult<ChatThread> {
    state
        .store
        .lock()
        .unwrap()
        .create_chat_thread(&title, &agent, &scope_kind, scope_id.as_deref())
        .map_err(err)
}

#[tauri::command]
fn update_chat_thread(
    state: State<AppState>,
    id: String,
    title: Option<String>,
    agent: Option<String>,
    scope_kind: Option<String>,
    scope_id: Option<Option<String>>,
) -> CmdResult<()> {
    let scope_id_ref = scope_id.as_ref().map(|inner| inner.as_deref());
    state
        .store
        .lock()
        .unwrap()
        .update_chat_thread(
            &id,
            title.as_deref(),
            agent.as_deref(),
            scope_kind.as_deref(),
            scope_id_ref,
        )
        .map_err(err)
}

#[tauri::command]
fn delete_chat_thread(state: State<AppState>, id: String) -> CmdResult<()> {
    if let Some(handle) = state.chat_tasks.lock().unwrap().remove(&id) {
        handle.abort();
    }
    state.store.lock().unwrap().delete_chat_thread(&id).map_err(err)
}

#[tauri::command]
fn list_chat_messages(state: State<AppState>, thread_id: String) -> CmdResult<Vec<ChatMessage>> {
    state
        .store
        .lock()
        .unwrap()
        .list_chat_messages(&thread_id)
        .map_err(err)
}

#[tauri::command]
fn stop_chat_stream(state: State<AppState>, thread_id: String) -> CmdResult<()> {
    if let Some(handle) = state.chat_tasks.lock().unwrap().remove(&thread_id) {
        handle.abort();
    }
    Ok(())
}

fn note_excerpt(body: &str, limit: usize) -> String {
    let total = body.chars().count();
    if total <= limit {
        return body.to_string();
    }
    let start: String = body.chars().take(limit).collect();
    format!("{start}\n[Note coupée ici : il manque {} caractères]", total - limit)
}

fn build_chat_context(
    store: &Store,
    active_note_chars: usize,
    scope_kind: &str,
    scope_id: Option<&str>,
    attached_ids: &[String],
    prompt: &str,
) -> (String, Vec<(String, String)>) {
    let mut sections = Vec::new();
    let mut included_ids = std::collections::HashSet::new();

    if scope_kind == "note"
        && let Some(id) = scope_id
        && let Ok(Some(item)) = store.get_item(id)
    {
        if item.private {
            sections.push("Note active : [PRIVÉE - contenu exclu du cloud par sécurité]".to_string());
        } else {
            included_ids.insert(item.id.clone());
            let body = note_excerpt(&item.body, active_note_chars);
            sections.push(format!(
                "### Note active (id: {}, titre: « {} »)\n{}",
                item.id, item.title, body
            ));
        }
    } else if scope_kind == "board"
        && let Some(bid) = scope_id
        && let Ok(items) = store.list_items(Some(bid))
    {
        let list: Vec<String> = items
            .into_iter()
            .filter(|i| !i.private)
            .take(20)
            .map(|i| {
                let snippet: String = i.body.chars().take(160).collect();
                format!("- [[{}]] (id: {}) : {}", i.title, i.id, snippet.replace('\n', " "))
            })
            .collect();
        if !list.is_empty() {
            sections.push(format!("### Notes du board courant\n{}", list.join("\n")));
        }
    }

    for aid in attached_ids {
        if included_ids.contains(aid) {
            continue;
        }
        if let Ok(Some(item)) = store.get_item(aid)
            && !item.private
        {
            included_ids.insert(item.id.clone());
            let body = note_excerpt(&item.body, ATTACHED_NOTE_CHARS);
            sections.push(format!(
                "### Note jointe (id: {}, titre: « {} »)\n{}",
                item.id, item.title, body
            ));
        }
    }

    if let Ok(hits) = store.search_text(prompt, 6) {
        let extra: Vec<String> = hits
            .into_iter()
            .filter(|i| !i.private && !included_ids.contains(&i.id))
            .take(4)
            .map(|i| {
                let snippet: String = i.body.chars().take(240).collect();
                format!("- [[{}]] (id: {}) : {}", i.title, i.id, snippet.replace('\n', " "))
            })
            .collect();
        if !extra.is_empty() {
            sections.push(format!("### Extraits pertinents trouvés localement\n{}", extra.join("\n")));
        }
    }

    let known: Vec<(String, String)> = store
        .list_items(None)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.private && !i.title.trim().is_empty())
        .map(|i| (i.id, i.title))
        .collect();

    (sections.join("\n\n"), known)
}

/// What a spoken question needs up front, since local CLIs cannot search the notes themselves.
fn build_spoken_context(store: &Store, now: chrono::DateTime<Local>) -> String {
    let date = |ms: i64| {
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|at| at.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    };
    let visible: HashMap<String, Item> = store
        .list_items(None)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.private)
        .map(|i| (i.id.clone(), i))
        .collect();
    let mut sections = vec![SPOKEN_FORMAT.to_string(), format!("### Maintenant\n{}", now.format("%Y-%m-%d %H:%M"))];

    let reminders: Vec<String> = store
        .list_reminders(false)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| visible.contains_key(&r.item_id))
        .take(SPOKEN_REMINDERS)
        .map(|r| format!("- {} : {} (note [[{}]])", date(r.remind_at), r.line_text, r.item_title))
        .collect();
    if !reminders.is_empty() {
        sections.push(format!("### Rappels à venir\n{}", reminders.join("\n")));
    }

    let mut recent: Vec<&Item> = visible.values().filter(|i| !i.title.trim().is_empty()).collect();
    recent.sort_by_key(|i| std::cmp::Reverse(i.updated_at));
    let recent: Vec<String> =
        recent.iter().take(10).map(|i| format!("- {} : [[{}]]", date(i.updated_at), i.title)).collect();
    if !recent.is_empty() {
        sections.push(format!("### Notes modifiées récemment\n{}", recent.join("\n")));
    }
    sections.join("\n\n")
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn send_chat_message(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
    agent: String,
    prompt: String,
    scope_kind: String,
    scope_id: Option<String>,
    attached_ids: Option<Vec<String>>,
    spoken: Option<bool>,
) -> CmdResult<ChatMessage> {
    let base_url = state.chat_base_url();
    let api_key = state.api_key.lock().unwrap().clone().unwrap_or_default();
    let is_local_api = base_url.contains("localhost") || base_url.contains("127.0.0.1");
    let configured_backend = state.chat_backend();
    #[cfg(desktop)]
    let backend = if configured_backend == "auto" {
        pick_auto_backend(!api_key.is_empty(), is_local_api)
    } else {
        configured_backend
    };
    #[cfg(mobile)]
    let backend = {
        let _ = configured_backend;
        "api".to_string()
    };

    if backend == "api" && api_key.is_empty() && !is_local_api {
        #[cfg(mobile)]
        return Err("Ajoute une clé OpenRouter (ou une URL Ollama accessible sur ton réseau) dans Réglages.".into());
        #[cfg(desktop)]
        return Err("Ajoute une clé OpenRouter dans Réglages, ou choisis un CLI local (Claude Code, agy, Gemini).".into());
    }
    let model = state.chat_model();
    #[cfg(desktop)]
    let cli_model = state.chat_cli_model();

    let spoken = spoken.unwrap_or(false);
    let mut attached_ids = attached_ids.unwrap_or_default();
    if spoken {
        let text = state.store.lock().unwrap().search_question(&prompt, SEARCH_LIMIT).map_err(err)?;
        let found = add_semantic_results(&state, prompt.clone(), text).await?;
        attached_ids.extend(found.into_iter().filter(|i| !i.private).take(SPOKEN_CONTEXT_NOTES).map(|i| i.id));
    }

    let (history, mut context_block, known_notes) = {
        let store = state.store.lock().unwrap();
        let prior = store.list_chat_messages(&thread_id).map_err(err)?;
        let history: Vec<ChatTurn> = prior
            .into_iter()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| ChatTurn { role: m.role, content: m.content })
            .collect();
        store
            .append_chat_message(&thread_id, "user", &prompt, "[]", "[]", "[]")
            .map_err(err)?;
        let note_chars = if backend == "api" { ACTIVE_NOTE_CHARS } else { ACTIVE_NOTE_CHARS_CLI };
        let (mut ctx, known) =
            build_chat_context(&store, note_chars, &scope_kind, scope_id.as_deref(), &attached_ids, &prompt);
        if spoken {
            ctx = format!("{ctx}\n\n{}", build_spoken_context(&store, Local::now()));
        }
        (history, ctx, known)
    };

    // Local CLIs have no tool to list the boards, so the agents that file notes get them up front.
    if backend != "api"
        && !spoken
        && matches!(agent.as_str(), "chat" | "recherche" | "classifieur")
        && let Ok(boards) = state.store.lock().unwrap().board_paths()
    {
        let names: Vec<String> = boards
            .into_iter()
            .map(|(id, path)| {
                let name = path.last().cloned().unwrap_or_default();
                format!("- {name} (chemin: {}, id: {id})", serde_json::json!(path))
            })
            .collect();
        if !names.is_empty() {
            context_block.push_str("\n\n### Boards disponibles\n");
            context_block.push_str(&names.join("\n"));
        }
    }

    let (tx, mut rx) = tauri::async_runtime::channel::<CmdResult<brain_core::AgentResult>>(1);
    let app_clone = app.clone();
    let tid_clone = thread_id.clone();
    let agent_clone = agent.clone();
    let prompt_clone = prompt.clone();
    let store_clone = state.store.clone();

    let handle = tauri::async_runtime::spawn(async move {
        let emit_event = move |event: AgentEvent| match event {
            AgentEvent::Delta { text } => {
                let _ = app_clone.emit_to("main", "chat-delta", serde_json::json!({ "thread_id": tid_clone, "text": text }));
            }
            AgentEvent::Step { step } => {
                let _ = app_clone.emit_to("main", "chat-step", serde_json::json!({ "thread_id": tid_clone, "step": step }));
            }
            AgentEvent::Proposal { proposal } => {
                let _ = app_clone.emit_to("main", "chat-proposal", serde_json::json!({ "thread_id": tid_clone, "proposal": proposal }));
            }
            AgentEvent::Citation { citation } => {
                let _ = app_clone.emit_to("main", "chat-citation", serde_json::json!({ "thread_id": tid_clone, "citation": citation }));
            }
        };

        #[cfg(desktop)]
        let res = if backend == "api" {
            let client = ChatClient::new(api_key, model, Some(base_url));
            let toolbox = StoreToolbox { store: store_clone };
            client
                .run_agent(&agent_clone, &history, &context_block, &prompt_clone, &toolbox, emit_event)
                .await
                .map_err(err)
        } else {
            let cli_model_opt = if cli_model.trim().is_empty() { None } else { Some(cli_model.as_str()) };
            run_cli_agent(
                &backend,
                cli_model_opt,
                &agent_clone,
                &history,
                &context_block,
                &prompt_clone,
                emit_event,
            )
            .await
            .map_err(err)
        };
        #[cfg(mobile)]
        let res = {
            let _ = backend;
            let client = ChatClient::new(api_key, model, Some(base_url));
            let toolbox = StoreToolbox { store: store_clone };
            client
                .run_agent(&agent_clone, &history, &context_block, &prompt_clone, &toolbox, emit_event)
                .await
                .map_err(err)
        };
        let _ = tx.send(res).await;
    });

    if let Some(prev) = state.chat_tasks.lock().unwrap().insert(thread_id.clone(), handle) {
        prev.abort();
    }

    let result = match rx.recv().await {
        Some(Ok(res)) => res,
        Some(Err(e)) => {
            state.chat_tasks.lock().unwrap().remove(&thread_id);
            let _ = app.emit_to("main", "chat-error", serde_json::json!({ "thread_id": thread_id, "error": e }));
            return Err(e);
        }
        None => {
            state.chat_tasks.lock().unwrap().remove(&thread_id);
            return Err("Génération interrompue.".into());
        }
    };
    state.chat_tasks.lock().unwrap().remove(&thread_id);

    let mut citations = result.citations;
    for extra in extract_citations(&result.content, &known_notes) {
        if !citations.iter().any(|c| c.id == extra.id) {
            citations.push(extra);
        }
    }

    let steps_json = serde_json::to_string(&result.steps).map_err(err)?;
    let proposals_json = serde_json::to_string(&result.proposals).map_err(err)?;
    let citations_json = serde_json::to_string(&citations).map_err(err)?;

    let saved = state
        .store
        .lock()
        .unwrap()
        .append_chat_message(
            &thread_id,
            "assistant",
            &result.content,
            &steps_json,
            &proposals_json,
            &citations_json,
        )
        .map_err(err)?;

    let _ = app.emit_to("main", "chat-done", serde_json::json!({ "thread_id": thread_id, "message": saved }));
    Ok(saved)
}

#[derive(Serialize)]
struct ApplyProposalResult {
    /// The note, or the board for `create_board`.
    item_id: String,
    revision_id: Option<String>,
    message: String,
}

fn proposal_board_path(proposal: &Proposal) -> CmdResult<Vec<String>> {
    serde_json::from_value::<Option<Vec<String>>>(proposal.payload["board_path"].clone())
        .map(Option::unwrap_or_default)
        .map_err(|_| "board_path invalide dans la proposition".into())
}

#[tauri::command]
fn apply_agent_proposal(state: State<AppState>, proposal: Proposal) -> CmdResult<ApplyProposalResult> {
    apply_proposal(&state.store.lock().unwrap(), &proposal)
}

fn apply_proposal(store: &Store, proposal: &Proposal) -> CmdResult<ApplyProposalResult> {
    match proposal.kind.as_str() {
        "edit_note" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let rev = store.save_revision(item_id, "Avant édition IA").map_err(err)?;
            let new_title = proposal.payload["new_title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&current.title);
            let new_body = proposal.payload["new_body"]
                .as_str()
                .unwrap_or(&current.body);
            store.update_item(item_id, new_title, new_body).map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id: Some(rev.id),
                message: "Modifications appliquées à la note".into(),
            })
        }
        "insert_snippet" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let snippet = proposal.payload["snippet"]
                .as_str()
                .ok_or("snippet manquant dans la proposition")?
                .trim_matches('\n');
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let rev = store.save_revision(item_id, "Avant insertion IA").map_err(err)?;
            let sep = if current.body.trim().is_empty() { "" } else { "\n\n" };
            let next_body = format!("{}{sep}{snippet}", current.body.trim_end());
            store
                .update_item(item_id, &current.title, &next_body)
                .map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id: Some(rev.id),
                message: "Bloc inséré dans la note".into(),
            })
        }
        "create_note" => {
            let title = proposal.payload["title"].as_str().unwrap_or("Sans titre");
            let body = proposal.payload["body"].as_str().unwrap_or("");
            let board_id = store
                .ensure_board_path(&proposal_board_path(proposal)?)
                .map_err(err)?
                .or_else(|| proposal.payload["board_id"].as_str().map(str::to_string));
            let item = store.create_note(title, body, board_id.as_deref()).map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item.id,
                revision_id: None,
                message: format!("Note « {} » créée", item.title),
            })
        }
        "create_board" => {
            let path = proposal_board_path(proposal)?;
            let board_id = store
                .ensure_board_path(&path)
                .map_err(err)?
                .ok_or("board_path manquant dans la proposition")?;
            Ok(ApplyProposalResult {
                item_id: board_id,
                revision_id: None,
                message: format!("Board « {} » créé", path.join(" / ")),
            })
        }
        "classify_note" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let mut revision_id = None;
            if let Some(bid) = proposal.payload["board_id"].as_str().filter(|s| !s.is_empty()) {
                store.move_item(item_id, Some(bid)).map_err(err)?;
            } else if let Some(bname) = proposal.payload["board_name"].as_str().filter(|s| !s.is_empty()) {
                let boards = store.list_boards().map_err(err)?;
                if let Some(found) = boards.iter().find(|b| b.name.eq_ignore_ascii_case(bname)) {
                    store.move_item(item_id, Some(&found.id)).map_err(err)?;
                }
            }
            if let Some(status) = proposal.payload["status"].as_str() {
                let s = if status.is_empty() { None } else { Some(status) };
                store.set_status(item_id, s).map_err(err)?;
            }
            if let Some(pin) = proposal.payload["pin"].as_bool() {
                store.set_pinned(item_id, pin).map_err(err)?;
            }
            if let Some(links) = proposal.payload["links"].as_array() {
                let missing: Vec<String> = links
                    .iter()
                    .filter_map(|v| v.as_str().map(str::trim))
                    .filter(|t| !t.is_empty() && !current.body.contains(&format!("[[{t}]]")))
                    .map(|t| format!("[[{t}]]"))
                    .collect();
                if !missing.is_empty() {
                    let rev = store.save_revision(item_id, "Avant liens IA").map_err(err)?;
                    revision_id = Some(rev.id);
                    let sep = if current.body.trim().is_empty() { "" } else { "\n\n" };
                    let next_body = format!("{}{sep}Voir aussi : {}", current.body.trim_end(), missing.join(" · "));
                    store
                        .update_item(item_id, &current.title, &next_body)
                        .map_err(err)?;
                }
            }
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id,
                message: "Classification appliquée".into(),
            })
        }
        other => Err(format!("Type de proposition inconnu : {other}")),
    }
}

/* Multi-device serverless Sync */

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
struct SyncConfigView {
    config: SyncConfig,
    has_secrets: SyncSecretsPresence,
    last_sync: Option<SyncStatus>,
    auto_sync: bool,
}

#[derive(Serialize)]
struct SyncVaultStats {
    notes: usize,
    boards: usize,
    reminders: usize,
}

#[derive(Serialize)]
struct SyncEnvironment {
    targets: Vec<DetectedSyncTarget>,
    stats: SyncVaultStats,
    auto_sync: bool,
    google_builtin: bool,
}

#[derive(Serialize)]
struct BackupImportResult {
    items_merged: usize,
    boards_merged: usize,
    drawings_merged: usize,
}

fn load_sync_config(store: &Store) -> SyncConfig {
    store
        .setting(SYNC_CONFIG_SETTING)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or(SyncConfig::None)
}

#[tauri::command]
fn get_sync_config(state: State<AppState>) -> CmdResult<SyncConfigView> {
    let store = state.store.lock().unwrap();
    let config = load_sync_config(&store);
    let last_sync = store
        .setting(SYNC_LAST_SETTING)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok());
    let auto_sync = store
        .setting(SYNC_AUTO_SETTING)
        .ok()
        .flatten()
        .map(|v| v == "1")
        .unwrap_or(true);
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

#[tauri::command]
fn sync_environment(state: State<AppState>) -> CmdResult<SyncEnvironment> {
    let (notes, boards, reminders, auto_sync) = {
        let store = state.store.lock().unwrap();
        let notes = store.list_items(None).map(|v| v.len()).unwrap_or(0);
        let boards = store.list_boards().map(|v| v.len()).unwrap_or(0);
        let reminders = store.list_reminders(false).map(|v| v.len()).unwrap_or(0);
        let auto_sync = store
            .setting(SYNC_AUTO_SETTING)
            .ok()
            .flatten()
            .map(|v| v == "1")
            .unwrap_or(true);
        (notes, boards, reminders, auto_sync)
    };
    let targets = detect_sync_targets();
    Ok(SyncEnvironment {
        targets,
        stats: SyncVaultStats {
            notes,
            boards,
            reminders,
        },
        auto_sync,
        google_builtin: builtin_google_client().is_some(),
    })
}

#[tauri::command]
fn set_auto_sync(state: State<AppState>, enabled: bool) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .set_setting(SYNC_AUTO_SETTING, if enabled { "1" } else { "0" })
        .map_err(err)
}

#[tauri::command]
fn pick_sync_folder() -> CmdResult<Option<String>> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("osascript")
            .args([
                "-e",
                r#"POSIX path of (choose folder with prompt "Choisis un dossier de synchronisation pour Brain")"#,
            ])
            .output()
            .map_err(err)?;
        if !output.status.success() {
            return Ok(None);
        }
        let path = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_end_matches('/')
            .to_string();
        if path.is_empty() {
            return Ok(None);
        }
        if let Ok(home) = std::env::var("HOME")
            && let Some(rel) = path.strip_prefix(&home)
        {
            return Ok(Some(format!("~{rel}")));
        }
        Ok(Some(path))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Sélecteur de dossier natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command]
fn reveal_sync_folder(path: String) -> CmdResult<()> {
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

#[tauri::command]
fn export_sync_backup(state: State<AppState>) -> CmdResult<Option<String>> {
    let device_id = state.device_id()?;
    let snapshot = state
        .store
        .lock()
        .unwrap()
        .export_snapshot(&device_id)
        .map_err(err)?;
    let json = serde_json::to_vec_pretty(&snapshot).map_err(err)?;
    let default_name = format!("brain-backup-{}.json", Local::now().format("%Y-%m-%d"));

    #[cfg(target_os = "macos")]
    {
        let script = format!(
            r#"POSIX path of (choose file name with prompt "Exporter une sauvegarde Brain" default name "{default_name}")"#
        );
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(err)?;
        if !output.status.success() {
            return Ok(None);
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        std::fs::write(&path, &json).map_err(err)?;
        Ok(Some(path))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (json, default_name);
        Err("Export natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command]
fn import_sync_backup(state: State<AppState>) -> CmdResult<Option<BackupImportResult>> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("osascript")
            .args([
                "-e",
                r#"POSIX path of (choose file with prompt "Choisir une sauvegarde Brain (.json)" of type {"public.json"})"#,
            ])
            .output()
            .map_err(err)?;
        if !output.status.success() {
            return Ok(None);
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        let bytes = std::fs::read(&path).map_err(err)?;
        let snapshot: SyncSnapshot = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Fichier de sauvegarde invalide : {e}"))?;
        let report = state
            .store
            .lock()
            .unwrap()
            .import_backup(&snapshot)
            .map_err(err)?;
        Ok(Some(BackupImportResult {
            items_merged: report.items_merged,
            boards_merged: report.boards_merged,
            drawings_merged: report.drawings_merged,
        }))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = state;
        Err("Import natif disponible sur macOS uniquement.".into())
    }
}

#[tauri::command]
fn export_sync_snapshot_json(state: State<AppState>) -> CmdResult<String> {
    let device_id = state.device_id()?;
    let snapshot = state
        .store
        .lock()
        .unwrap()
        .export_snapshot(&device_id)
        .map_err(err)?;
    serde_json::to_string_pretty(&snapshot).map_err(err)
}

#[tauri::command]
fn import_sync_snapshot_json(
    state: State<AppState>,
    json: String,
) -> CmdResult<BackupImportResult> {
    let snapshot: SyncSnapshot = serde_json::from_str(&json)
        .map_err(|e| format!("Fichier de sauvegarde invalide : {e}"))?;
    let report = state
        .store
        .lock()
        .unwrap()
        .import_backup(&snapshot)
        .map_err(err)?;
    Ok(BackupImportResult {
        items_merged: report.items_merged,
        boards_merged: report.boards_merged,
        drawings_merged: report.drawings_merged,
    })
}

#[tauri::command]
fn save_sync_config(state: State<AppState>, config: SyncConfig, secrets: SyncSecrets) -> CmdResult<()> {
    let merged = merge_secrets(load_sync_secrets(), secrets);
    save_sync_secrets(&merged)?;
    let raw = serde_json::to_string(&config).map_err(err)?;
    state
        .store
        .lock()
        .unwrap()
        .set_setting(SYNC_CONFIG_SETTING, &raw)
        .map_err(err)
}

const SYNC_TRANSFER_PREFIX: &str = "brain-sync:";

#[derive(Serialize, Deserialize)]
struct SyncTransfer {
    config: SyncConfig,
    secrets: SyncSecrets,
}

#[tauri::command]
fn export_sync_transfer(state: State<AppState>) -> CmdResult<String> {
    let config = load_sync_config(&state.store.lock().unwrap());
    if matches!(config, SyncConfig::None | SyncConfig::LocalFolder { .. }) {
        return Err("Connecte d'abord un stockage en ligne (Google Drive, S3, WebDAV ou Gist).".into());
    }
    let raw = serde_json::to_vec(&SyncTransfer { config, secrets: load_sync_secrets() }).map_err(err)?;
    Ok(format!("{SYNC_TRANSFER_PREFIX}{}", URL_SAFE_NO_PAD.encode(raw)))
}

#[tauri::command]
fn import_sync_transfer(state: State<AppState>, code: String) -> CmdResult<()> {
    apply_sync_transfer(&state.store.lock().unwrap(), &code)
}

fn apply_sync_transfer(store: &Store, code: &str) -> CmdResult<()> {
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
    let raw = serde_json::to_string(&transfer.config).map_err(err)?;
    store.set_setting(SYNC_CONFIG_SETTING, &raw).map_err(err)
}

fn builtin_google_client() -> Option<(String, String)> {
    let id = option_env!("BRAIN_GOOGLE_CLIENT_ID")?.trim();
    let secret = option_env!("BRAIN_GOOGLE_CLIENT_SECRET")?.trim();
    (!id.is_empty() && !secret.is_empty()).then(|| (id.to_string(), secret.to_string()))
}

#[cfg(desktop)]
fn open_in_browser(url: &str) -> CmdResult<()> {
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(url).spawn().map(|_| ()).map_err(err)
}

#[tauri::command]
async fn google_drive_connect(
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
    {
        let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let mut secrets = load_sync_secrets();
        let (client_id, client_secret) = match (clean(client_id), clean(client_secret)) {
            (Some(id), Some(secret)) => (id, secret),
            _ => builtin_google_client()
                .or_else(|| {
                    Some((
                        clean(secrets.gdrive_client_id.clone())?,
                        clean(secrets.gdrive_client_secret.clone())?,
                    ))
                })
                .ok_or("Renseigne le Client ID et le Client Secret de ton projet Google Cloud.")?,
        };

        let (folder_id, file_name) = match load_sync_config(&state.store.lock().unwrap()) {
            SyncConfig::GoogleDrive { folder_id, file_name } => (folder_id, file_name),
            _ => (None, DEFAULT_SYNC_KEY.to_string()),
        };
        let scope = if folder_id.as_deref().is_some_and(|f| !f.trim().is_empty()) {
            GOOGLE_DRIVE_SCOPE
        } else {
            GOOGLE_DRIVE_APPDATA_SCOPE
        };

        let request = GoogleAuthRequest::new(&client_id, &[scope]).map_err(err)?;
        open_in_browser(&request.auth_url)?;
        let (request, code) = tauri::async_runtime::spawn_blocking(move || {
            let code = request.wait_for_code(Duration::from_secs(300));
            (request, code)
        })
        .await
        .map_err(err)?;
        let code = code.map_err(err)?;
        let tokens = request
            .exchange(&state.http, &client_id, &client_secret, &code)
            .await
            .map_err(err)?;
        let refresh_token = tokens
            .refresh_token
            .filter(|t| !t.trim().is_empty())
            .ok_or("Google n'a pas renvoyé de refresh token, relance la connexion.")?;

        secrets.gdrive_access_token = None;
        secrets.gdrive_refresh_token = Some(refresh_token);
        secrets.gdrive_client_id = Some(client_id);
        secrets.gdrive_client_secret = Some(client_secret);
        save_sync_secrets(&secrets)?;

        let raw = serde_json::to_string(&SyncConfig::GoogleDrive { folder_id, file_name }).map_err(err)?;
        state
            .store
            .lock()
            .unwrap()
            .set_setting(SYNC_CONFIG_SETTING, &raw)
            .map_err(err)
    }
}

#[tauri::command]
async fn sync_test(
    state: State<'_, AppState>,
    config: SyncConfig,
    secrets: SyncSecrets,
) -> CmdResult<String> {
    let effective = merge_secrets(load_sync_secrets(), secrets);
    state.sync.test_connection(&config, &effective).await.map_err(err)
}

#[tauri::command]
async fn sync_now(state: State<'_, AppState>) -> CmdResult<SyncStatus> {
    let config = load_sync_config(&state.store.lock().unwrap());
    if matches!(config, SyncConfig::None) {
        return Err("Configure d'abord un fournisseur de synchronisation dans Réglages.".into());
    }
    let secrets = load_sync_secrets();
    let device_id = state.device_id()?;
    let remote_bytes = state.sync.pull_raw(&config, &secrets).await.map_err(err)?;
    let mut pulled = false;
    let mut items_merged = 0;

    if let Some(bytes) = remote_bytes {
        let remote: SyncSnapshot = serde_json::from_slice(&bytes).map_err(err)?;
        let report = state.store.lock().unwrap().merge_snapshot(&remote).map_err(err)?;
        pulled = true;
        items_merged = report.items_merged + report.boards_merged + report.drawings_merged;
    }

    let snapshot = state.store.lock().unwrap().export_snapshot(&device_id).map_err(err)?;
    let payload = serde_json::to_vec(&snapshot).map_err(err)?;
    state.sync.push_raw(&config, &secrets, &payload).await.map_err(err)?;

    let synced_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let status = SyncStatus {
        ok: true,
        provider: config.provider_name().to_string(),
        message: if items_merged > 0 {
            format!("Synchronisé : {items_merged} élément{} fusionné{}", if items_merged > 1 { "s" } else { "" }, if items_merged > 1 { "s" } else { "" })
        } else {
            "Synchronisé et à jour".into()
        },
        pushed: true,
        pulled,
        items_merged,
        synced_at,
    };
    let _ = state.store.lock().unwrap().set_setting(
        SYNC_LAST_SETTING,
        &serde_json::to_string(&status).unwrap_or_default(),
    );
    Ok(status)
}

/* Native 1-Click Connectors & @Mentions */

fn connector_keyring(id: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("connector:{id}"))
}

fn load_connector_secrets(id: &str) -> ConnectorSecrets {
    let mut secrets: ConnectorSecrets = connector_keyring(id)
        .ok()
        .and_then(|e| e.get_password().ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    // Convenience: Google Drive connector reuses Drive sync OAuth tokens when not overridden.
    if id == "google_drive" && !secrets.values.contains_key("access_token") {
        let sync_sec = load_sync_secrets();
        if let Some(v) = sync_sec.gdrive_access_token {
            secrets.values.insert("access_token".into(), v);
        }
        if let Some(v) = sync_sec.gdrive_refresh_token {
            secrets.values.entry("refresh_token".into()).or_insert(v);
        }
        if let Some(v) = sync_sec.gdrive_client_id {
            secrets.values.entry("client_id".into()).or_insert(v);
        }
        if let Some(v) = sync_sec.gdrive_client_secret {
            secrets.values.entry("client_secret".into()).or_insert(v);
        }
    }
    secrets
}

fn save_connector_secrets(id: &str, secrets: &ConnectorSecrets) -> CmdResult<()> {
    let entry = connector_keyring(id).map_err(err)?;
    let raw = serde_json::to_string(secrets).map_err(err)?;
    entry.set_password(&raw).map_err(err)
}

fn merge_connector_secrets(id: &str, incoming: HashMap<String, String>) -> ConnectorSecrets {
    let mut merged = load_connector_secrets(id);
    for (k, v) in incoming {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            merged.values.insert(k, trimmed.to_string());
        }
    }
    merged
}

fn load_connector_configs(store: &Store) -> Vec<ConnectorConfig> {
    store
        .setting(CONNECTORS_SETTING)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_connector_configs(store: &Store, configs: &[ConnectorConfig]) -> CmdResult<()> {
    let raw = serde_json::to_string(configs).map_err(err)?;
    store.set_setting(CONNECTORS_SETTING, &raw).map_err(err)
}

fn status_for_connector(id: &str, configs: &[ConnectorConfig]) -> ConnectorStatus {
    let cfg = configs.iter().find(|c| c.id == id);
    let cli = native_connectors::detect_cli_for(id);
    let secrets = load_connector_secrets(id);
    let mut has_secrets: Vec<String> = secrets.values.keys().cloned().collect();
    has_secrets.sort();
    ConnectorStatus {
        id: id.to_string(),
        installed: cfg.map(|c| c.enabled).unwrap_or(false),
        cli_detected: cli.is_some(),
        cli_label: cli,
        has_secrets,
        settings: cfg.map(|c| c.settings.clone()).unwrap_or_default(),
    }
}

/// A phone has no command line tools and no folders to scan: only the online services remain, with a token.
#[cfg(any(mobile, test))]
fn mobile_connector_specs() -> Vec<ConnectorSpec> {
    let mut specs = native_connectors::all_specs();
    specs.retain(|spec| !["git_local", "local_files"].contains(&spec.id.as_str()));
    for spec in specs.iter_mut().filter(|spec| spec.supports_cli_auth) {
        spec.supports_cli_auth = false;
        spec.one_click_hint = format!("Un token {} suffit.", spec.name);
        for field in spec.fields.iter_mut().filter(|field| field.label.starts_with("Personal Access Token")) {
            field.label = "Personal Access Token".into();
            field.required = true;
            field.hint = None;
        }
    }
    specs
}

#[derive(Serialize)]
struct ConnectorsCatalogView {
    specs: Vec<ConnectorSpec>,
    statuses: Vec<ConnectorStatus>,
}

#[tauri::command]
fn connectors_catalog(state: State<AppState>) -> CmdResult<ConnectorsCatalogView> {
    let configs = load_connector_configs(&state.store.lock().unwrap());
    #[cfg(desktop)]
    let specs = native_connectors::all_specs();
    #[cfg(mobile)]
    let specs = mobile_connector_specs();
    let statuses = specs
        .iter()
        .map(|s| status_for_connector(&s.id, &configs))
        .collect();
    Ok(ConnectorsCatalogView { specs, statuses })
}

#[tauri::command]
fn connector_install(
    state: State<AppState>,
    id: String,
    settings: HashMap<String, String>,
    secrets: HashMap<String, String>,
) -> CmdResult<ConnectorStatus> {
    if !secrets.is_empty() {
        let merged = merge_connector_secrets(&id, secrets);
        save_connector_secrets(&id, &merged)?;
    }
    let store = state.store.lock().unwrap();
    let mut configs = load_connector_configs(&store);
    configs.retain(|c| c.id != id);
    configs.push(ConnectorConfig {
        id: id.clone(),
        enabled: true,
        settings,
    });
    save_connector_configs(&store, &configs)?;
    Ok(status_for_connector(&id, &configs))
}

#[tauri::command]
fn connector_uninstall(state: State<AppState>, id: String) -> CmdResult<()> {
    let store = state.store.lock().unwrap();
    let mut configs = load_connector_configs(&store);
    configs.retain(|c| c.id != id);
    save_connector_configs(&store, &configs)?;
    if let Ok(entry) = connector_keyring(&id) {
        let _ = entry.delete_credential();
    }
    Ok(())
}

#[tauri::command]
async fn connector_test(
    state: State<'_, AppState>,
    id: String,
    settings: HashMap<String, String>,
    secrets: HashMap<String, String>,
) -> CmdResult<String> {
    let config = ConnectorConfig {
        id: id.clone(),
        enabled: true,
        settings,
    };
    let effective = merge_connector_secrets(&id, secrets);
    native_connectors::test_connector(&state.http, &config, &effective)
        .await
        .map_err(err)
}

#[tauri::command]
async fn connector_search(
    state: State<'_, AppState>,
    query: String,
    kind: Option<String>,
    connector: Option<String>,
    limit: Option<usize>,
) -> CmdResult<Vec<ExternalResource>> {
    let configs = load_connector_configs(&state.store.lock().unwrap());
    let enabled: Vec<(ConnectorConfig, ConnectorSecrets)> = configs
        .into_iter()
        .filter(|c| c.enabled)
        .map(|c| {
            let sec = load_connector_secrets(&c.id);
            (c, sec)
        })
        .collect();
    if enabled.is_empty() {
        return Ok(Vec::new());
    }
    Ok(native_connectors::search_all(
        &state.http,
        &enabled,
        &query,
        kind.as_deref(),
        connector.as_deref(),
        limit.unwrap_or(16),
    )
    .await)
}

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    current: String,
    notes: Option<String>,
}

#[tauri::command]
async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    #[cfg(desktop)]
    {
        use tauri_plugin_updater::UpdaterExt;
        let update = app.updater().map_err(err)?.check().await.map_err(err)?;
        Ok(update.map(|u| UpdateInfo {
            version: u.version.clone(),
            current: u.current_version.clone(),
            notes: u.body.clone(),
        }))
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Ok(None)
    }
}

#[tauri::command]
async fn install_update(app: AppHandle) -> CmdResult<()> {
    #[cfg(desktop)]
    {
        use tauri_plugin_updater::UpdaterExt;
        let Some(update) = app.updater().map_err(err)?.check().await.map_err(err)? else {
            return Err("Brain est déjà à jour".into());
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(err)?;
        app.restart();
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err("Sur iOS, les mises à jour s'installent via Xcode ou TestFlight.".into())
    }
}

#[derive(Serialize)]
struct ParsedReminderDto {
    remind_at: i64,
    recurrence: Option<String>,
    canonical_tag: String,
}

#[derive(Serialize)]
struct PrepareTomorrowResult {
    item: Item,
    carried_count: usize,
}

#[derive(Serialize, Clone)]
struct DailyRitualDuePayload {
    open_tasks_count: usize,
    today: String,
    tomorrow: String,
    tomorrow_title: String,
}

#[tauri::command]
fn list_reminders(state: State<AppState>, include_done: Option<bool>) -> CmdResult<Vec<Reminder>> {
    state
        .store
        .lock()
        .unwrap()
        .list_reminders(include_done.unwrap_or(false))
        .map_err(err)
}

#[tauri::command]
fn reminders_for_item(state: State<AppState>, item_id: String) -> CmdResult<Vec<Reminder>> {
    state
        .store
        .lock()
        .unwrap()
        .reminders_for_item(&item_id)
        .map_err(err)
}

#[tauri::command]
fn set_note_reminder(
    state: State<AppState>,
    item_id: String,
    remind_at: i64,
    recurrence: Option<String>,
) -> CmdResult<Reminder> {
    state
        .store
        .lock()
        .unwrap()
        .set_note_reminder(&item_id, remind_at, recurrence.as_deref())
        .map_err(err)
}

#[tauri::command]
fn clear_note_reminder(state: State<AppState>, item_id: String) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .clear_note_reminder(&item_id)
        .map_err(err)
}

#[tauri::command]
fn complete_reminder(state: State<AppState>, id: String) -> CmdResult<Option<Reminder>> {
    state
        .store
        .lock()
        .unwrap()
        .complete_reminder(&id)
        .map_err(err)
}

#[tauri::command]
fn snooze_reminder(state: State<AppState>, id: String, remind_at: i64) -> CmdResult<Reminder> {
    state
        .store
        .lock()
        .unwrap()
        .snooze_reminder(&id, remind_at)
        .map_err(err)
}

#[tauri::command]
fn dismiss_reminder(state: State<AppState>, id: String) -> CmdResult<Option<Reminder>> {
    state
        .store
        .lock()
        .unwrap()
        .dismiss_reminder(&id)
        .map_err(err)
}

#[tauri::command]
fn parse_reminder_text(text: String) -> Option<ParsedReminderDto> {
    let (remind_at, recurrence) = parse_reminder_spec(&text, Local::now())?;
    let canonical_tag = format_canonical_tag(remind_at, recurrence.as_deref());
    Some(ParsedReminderDto {
        remind_at,
        recurrence,
        canonical_tag,
    })
}

#[tauri::command]
fn interpret_dictation(text: String) -> VoiceIntent {
    interpret_voice(&text, Local::now())
}

#[tauri::command]
fn route_dictation(text: String, dictating: bool) -> SpokenCommand {
    route_speech(&text, dictating, Local::now())
}

#[tauri::command]
fn get_daily_ritual(state: State<AppState>) -> CmdResult<DailyRitualConfig> {
    state
        .store
        .lock()
        .unwrap()
        .daily_ritual_config()
        .map_err(err)
}

#[tauri::command]
fn save_daily_ritual(state: State<AppState>, config: DailyRitualConfig) -> CmdResult<()> {
    state
        .store
        .lock()
        .unwrap()
        .set_daily_ritual_config(&config)
        .map_err(err)
}

#[tauri::command]
fn daily_carry_over_preview(state: State<AppState>, from_date: String) -> CmdResult<Vec<String>> {
    state
        .store
        .lock()
        .unwrap()
        .open_tasks_for_daily(&from_date)
        .map_err(err)
}

#[tauri::command]
fn prepare_tomorrow(
    state: State<AppState>,
    from_date: String,
    to_date: String,
    to_title: String,
    carry_over: bool,
) -> CmdResult<PrepareTomorrowResult> {
    let store = state.store.lock().unwrap();
    if carry_over {
        let (item, carried_count) = store
            .carry_over_tasks_to_daily(&from_date, &to_date, &to_title)
            .map_err(err)?;
        Ok(PrepareTomorrowResult {
            item,
            carried_count,
        })
    } else {
        let item = store.open_daily(&to_date, &to_title).map_err(err)?;
        Ok(PrepareTomorrowResult {
            item,
            carried_count: 0,
        })
    }
}

#[cfg(target_os = "ios")]
#[tauri::command(async)]
fn send_test_notification() -> CmdResult<()> {
    ios_alerts::send_test()
}

#[cfg(target_os = "ios")]
#[tauri::command]
fn take_opened_alert() -> Option<ios_alerts::OpenedAlert> {
    ios_alerts::take_opened()
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
fn send_test_notification(app: AppHandle) -> CmdResult<()> {
    app.notification()
        .builder()
        .title("Brain · Rappel de test")
        .body("Les notifications de rappel sont prêtes.")
        .show()
        .map_err(err)
}

#[cfg(desktop)]
fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn spawn_reminder_loop(app: AppHandle, store: Arc<Mutex<Store>>) {
    std::thread::spawn(move || {
        // Short initial delay so the frontend listener is mounted and missed reminders fire cleanly.
        std::thread::sleep(Duration::from_secs(3));
        loop {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);

            let due = {
                let guard = store.lock().unwrap();
                guard.due_reminders_to_fire(now_ms).unwrap_or_default()
            };

            for rem in due {
                let marked = {
                    let guard = store.lock().unwrap();
                    guard.mark_reminder_fired(&rem.id).is_ok()
                };
                if !marked {
                    continue;
                }
                #[cfg(not(target_os = "ios"))]
                {
                    let (title, body) = rem.notification_text();
                    let _ = app
                        .notification()
                        .builder()
                        .title(&title)
                        .body(&body)
                        .show();
                }
                let _ = app.emit("reminder-fired", &rem);
            }

            // Daily planning ritual check ("Préparer demain").
            let now_local = Local::now();
            let ritual_payload: Option<DailyRitualDuePayload> = {
                let guard = store.lock().unwrap();
                if let Ok(mut cfg) = guard.daily_ritual_config()
                    && is_ritual_due(&cfg, now_local)
                {
                    let today = now_local.format("%Y-%m-%d").to_string();
                    let tomorrow_date = now_local.date_naive() + ChronoDuration::days(1);
                    let tomorrow = tomorrow_date.format("%Y-%m-%d").to_string();
                    let tomorrow_title = french_daily_title(tomorrow_date);
                    let open_tasks_count = guard
                        .open_tasks_for_daily(&today)
                        .map(|t| t.len())
                        .unwrap_or(0);
                    cfg.last_fired_date = Some(today.clone());
                    let _ = guard.set_daily_ritual_config(&cfg);
                    Some(DailyRitualDuePayload {
                        open_tasks_count,
                        today,
                        tomorrow,
                        tomorrow_title,
                    })
                } else {
                    None
                }
            };

            if let Some(payload) = ritual_payload {
                #[cfg(not(target_os = "ios"))]
                let body = if payload.open_tasks_count > 0 {
                    format!(
                        "{} tâche{} restante{} aujourd'hui — clique pour préparer demain.",
                        payload.open_tasks_count,
                        if payload.open_tasks_count > 1 { "s" } else { "" },
                        if payload.open_tasks_count > 1 { "s" } else { "" }
                    )
                } else {
                    "Prends 2 minutes pour préparer ta note et ton todo de demain.".to_string()
                };
                #[cfg(not(target_os = "ios"))]
                let _ = app
                    .notification()
                    .builder()
                    .title("Préparer ta journée de demain")
                    .body(&body)
                    .show();
                let _ = app.emit("daily-ritual-due", &payload);
            }

            std::thread::sleep(Duration::from_secs(25));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "ios")]
    ios_alerts::install_delegate();
    #[cfg(not(target_os = "ios"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    let builder = builder.setup(|app| {
        let dir = app.path().app_data_dir()?;
        std::fs::create_dir_all(&dir)?;
        let store = Arc::new(Mutex::new(Store::open(dir.join("brain.db"))?));
        // Lets a Mac push its sync connection into the iOS container with `devicectl device copy to`.
        let transfer_file = dir.join("sync-transfer.txt");
        if let Ok(code) = std::fs::read_to_string(&transfer_file) {
            if let Err(e) = apply_sync_transfer(&store.lock().unwrap(), &code) {
                eprintln!("sync transfer import failed: {e}");
            }
            let _ = std::fs::remove_file(&transfer_file);
        }
        let api_key = keyring_entry().and_then(|e| e.get_password()).ok();
        app.manage(AppState {
            store: Arc::clone(&store),
            api_key: Mutex::new(api_key),
            mcp: Arc::new(Clients::default()),
            sync: SyncClient::new(),
            http: reqwest::Client::new(),
            chat_tasks: Mutex::new(HashMap::new()),
        });

        #[cfg(desktop)]
        app.manage(desktop_voice::Voice::default());

        spawn_reminder_loop(app.handle().clone(), Arc::clone(&store));
        #[cfg(target_os = "ios")]
        ios_alerts::start(app.handle().clone(), Arc::clone(&store));

        #[cfg(desktop)]
        {
            // Keep Brain running discreetly in the menu bar so reminders fire even when the window is closed.
            use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
            let tray_open = MenuItemBuilder::with_id("tray-open", "Ouvrir Brain").build(app)?;
            let tray_capture =
                MenuItemBuilder::with_id("tray-capture", "Capture rapide (⌘⇧Espace)").build(app)?;
            let tray_voice = MenuItemBuilder::with_id("tray-voice", "Mode vocal").build(app)?;
            let tray_today = MenuItemBuilder::with_id("tray-today", "Note du jour").build(app)?;
            let tray_tomorrow =
                MenuItemBuilder::with_id("tray-tomorrow", "Préparer demain").build(app)?;
            let tray_quit = MenuItemBuilder::with_id("tray-quit", "Quitter Brain").build(app)?;
            let tray_menu = MenuBuilder::new(app)
                .items(&[&tray_open, &tray_capture, &tray_voice, &tray_today, &tray_tomorrow])
                .separator()
                .item(&tray_quit)
                .build()?;
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Brain")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "tray-open" => show_main(app),
                    "tray-capture" => show_capture(app),
                    "tray-voice" => {
                        show_main(app);
                        let _ = app.emit("menu-action", "voice");
                    }
                    "tray-today" => {
                        show_main(app);
                        let _ = app.emit("tray-action", "today");
                    }
                    "tray-tomorrow" => {
                        show_main(app);
                        let _ = app.emit("tray-action", "prepare-tomorrow");
                    }
                    "tray-quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            // The default macOS menu binds Cmd+W to "Close Window"; the app uses it to close a note tab.
            let action = |id: &str, label: &str, keys: Option<&str>| {
                let item = MenuItemBuilder::with_id(format!("{MENU_ACTION}{id}"), label);
                match keys {
                    Some(keys) => item.accelerator(keys).build(app),
                    None => item.build(app),
                }
            };
            let app_menu = SubmenuBuilder::new(app, "Brain")
                .about_with_text("À propos de Brain", None)
                .separator()
                .item(&action("settings", "Réglages...", Some("CmdOrCtrl+,"))?)
                .separator()
                .hide_with_text("Masquer Brain")
                .hide_others_with_text("Masquer les autres")
                .show_all_with_text("Tout afficher")
                .separator()
                .quit_with_text("Quitter Brain")
                .build()?;
            let file_menu = SubmenuBuilder::new(app, "Fichier")
                .item(&action("new-note", "Nouvelle note", Some("CmdOrCtrl+N"))?)
                .item(&action("today", "Note du jour", Some("CmdOrCtrl+D"))?)
                .item(&action("capture", "Capture rapide", None)?)
                .separator()
                .item(&action("close-tab", "Fermer la note", Some("CmdOrCtrl+W"))?)
                .build()?;
            let edit_menu = SubmenuBuilder::new(app, "Édition")
                .undo_with_text("Annuler")
                .redo_with_text("Rétablir")
                .separator()
                .cut_with_text("Couper")
                .copy_with_text("Copier")
                .paste_with_text("Coller")
                .select_all_with_text("Tout sélectionner")
                .separator()
                .item(&action("search", "Rechercher...", Some("CmdOrCtrl+K"))?)
                .build()?;
            let view_menu = SubmenuBuilder::new(app, "Présentation")
                .item(&action("home", "Accueil", None)?)
                .item(&action("tasks", "Tâches", None)?)
                .item(&action("trash", "Corbeille", None)?)
                .separator()
                .item(&action("sidebar", "Barre latérale", Some("Ctrl+Cmd+S"))?)
                .item(&action("inspector", "Panneau de la note", Some("CmdOrCtrl+Shift+I"))?)
                .item(&action("chat", "Chat et agents", Some("CmdOrCtrl+J"))?)
                .item(&action("voice", "Mode vocal", Some("CmdOrCtrl+Shift+J"))?)
                .item(&action("focus", "Mode focus", Some("CmdOrCtrl+Shift+F"))?)
                .build()?;
            let window_menu = SubmenuBuilder::new(app, "Fenêtre")
                .minimize_with_text("Placer dans le Dock")
                .fullscreen_with_text("Plein écran")
                .build()?;
            let help_menu = SubmenuBuilder::new(app, "Aide")
                .item(&action("tour", "Visite guidée", None)?)
                .build()?;
            let menu = MenuBuilder::new(app)
                .items(&[&app_menu, &file_menu, &edit_menu, &view_menu, &window_menu, &help_menu])
                .build()?;
            app.on_menu_event(|app, event| match event.id().as_ref().strip_prefix(MENU_ACTION) {
                Some("capture") => show_capture(app),
                Some(action) => {
                    show_main(app);
                    let _ = app.emit("menu-action", action);
                }
                None => {}
            });
            app.set_menu(menu)?;

            use tauri_plugin_global_shortcut::{
                Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
            };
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
        }
        Ok(())
    });

    #[cfg(desktop)]
    let builder = builder.on_window_event(|window, event| {
        if window.label() == "main"
            && let tauri::WindowEvent::CloseRequested { api, .. } = event
        {
            api.prevent_close();
            let _ = window.hide();
            // The microphone must not stay open behind a hidden window.
            let _ = window.emit("voice-dismiss", ());
        }
    });

    builder
        .invoke_handler(tauri::generate_handler![
            platform_info,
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
            rename_board,
            move_board,
            delete_board,
            discard_blank_note,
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
            save_settings,
            detect_chat_backends,
            set_private,
            due_for_review,
            set_review,
            mark_reviewed,
            list_revisions,
            restore_revision,
            list_agents,
            list_chat_threads,
            create_chat_thread,
            update_chat_thread,
            delete_chat_thread,
            list_chat_messages,
            stop_chat_stream,
            send_chat_message,
            apply_agent_proposal,
            get_sync_config,
            save_sync_config,
            google_drive_connect,
            export_sync_transfer,
            import_sync_transfer,
            sync_test,
            sync_now,
            sync_environment,
            set_auto_sync,
            pick_sync_folder,
            reveal_sync_folder,
            export_sync_backup,
            import_sync_backup,
            export_sync_snapshot_json,
            import_sync_snapshot_json,
            connectors_catalog,
            connector_install,
            connector_uninstall,
            connector_test,
            connector_search,
            check_update,
            install_update,
            list_reminders,
            reminders_for_item,
            set_note_reminder,
            clear_note_reminder,
            complete_reminder,
            snooze_reminder,
            dismiss_reminder,
            parse_reminder_text,
            interpret_dictation,
            route_dictation,
            get_daily_ritual,
            save_daily_ritual,
            daily_carry_over_preview,
            prepare_tomorrow,
            send_test_notification,
            #[cfg(target_os = "ios")]
            take_opened_alert,
            #[cfg(target_os = "ios")]
            ios_voice::voice_start,
            #[cfg(target_os = "ios")]
            ios_voice::voice_stop,
            #[cfg(target_os = "ios")]
            ios_voice::voice_cancel,
            #[cfg(desktop)]
            desktop_voice::voice_engine_status,
            #[cfg(desktop)]
            desktop_voice::voice_engine_install,
            #[cfg(desktop)]
            desktop_voice::voice_session_start,
            #[cfg(desktop)]
            desktop_voice::voice_session_mute,
            #[cfg(desktop)]
            desktop_voice::voice_session_stop,
            #[cfg(desktop)]
            desktop_voice::voice_speak,
            #[cfg(desktop)]
            desktop_voice::voice_hush
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Brain")
        .run(|_app, _event| {
            #[cfg(desktop)]
            if let tauri::RunEvent::Exit = _event {
                _app.state::<desktop_voice::Voice>().close();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_only_get_online_connectors() {
        let specs = mobile_connector_specs();
        assert!(specs.iter().any(|spec| spec.id == "github"));
        assert!(!specs.iter().any(|spec| spec.id == "git_local" || spec.id == "local_files"));
        let text = serde_json::to_string(&specs).unwrap();
        assert!(!text.contains("CLI") && !text.contains("glab"), "{text}");
    }

    #[test]
    fn chat_context_says_when_the_active_note_is_cut() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Longue", &"é".repeat(50), None).unwrap();
        let context = |limit| build_chat_context(&store, limit, "note", Some(&note.id), &[], "question").0;
        assert!(context(50).contains(&"é".repeat(50)) && !context(50).contains("Note coupée"));
        assert!(context(40).contains("il manque 10 caractères"), "{}", context(40));
    }

    #[test]
    fn a_proposed_note_is_filed_in_a_board_created_with_it() {
        let store = Store::open_in_memory().unwrap();
        let research = store.create_board("Recherche").unwrap().id;
        let apply = |kind: &str, payload: serde_json::Value| {
            let proposal = Proposal {
                id: "p".into(),
                kind: kind.into(),
                title: String::new(),
                summary: String::new(),
                payload,
                status: "pending".into(),
            };
            apply_proposal(&store, &proposal)
        };

        let path = serde_json::json!(["Recherche", "IA"]);
        let note = apply("create_note", serde_json::json!({ "title": "Inférence", "body": "", "board_path": path })).unwrap();
        let board_id = store.get_item(&note.item_id).unwrap().unwrap().board_id.unwrap();
        let board = store.list_boards().unwrap().into_iter().find(|b| b.id == board_id).unwrap();
        assert_eq!((board.name.as_str(), board.parent_id), ("IA", Some(research.clone())));
        assert_eq!(apply("create_board", serde_json::json!({ "board_path": path })).unwrap().item_id, board_id);

        let loose = apply("create_note", serde_json::json!({ "title": "Libre", "board_path": null })).unwrap();
        assert_eq!(store.get_item(&loose.item_id).unwrap().unwrap().board_id, None);
        let known = apply("create_note", serde_json::json!({ "title": "Connue", "board_id": research })).unwrap();
        assert_eq!(store.get_item(&known.item_id).unwrap().unwrap().board_id, Some(research));
        assert!(apply("create_note", serde_json::json!({ "title": "Mal formée", "board_path": "Recherche" })).is_err());
        assert!(apply("create_board", serde_json::json!({})).is_err());
    }

    #[test]
    fn spoken_context_lists_reminders_and_leaves_private_notes_out() {
        let store = Store::open_in_memory().unwrap();
        let tag = "@rappel(2099-01-04 09:00)";
        store.create_note("Appels", &format!("- [ ] Appeler Paul {tag}"), None).unwrap();
        let secret = store.create_note("Santé", &format!("- [ ] Voir le docteur {tag}"), None).unwrap();
        store.set_private(&secret.id, true).unwrap();

        let context = build_spoken_context(&store, Local::now());
        assert!(context.contains("2099-01-04 09:00 : ") && context.contains("Appeler Paul"), "{context}");
        assert!(!context.contains("docteur") && !context.contains("Santé"), "{context}");
    }
}
