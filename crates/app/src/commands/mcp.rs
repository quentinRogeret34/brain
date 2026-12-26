use crate::mcp_client;
use crate::mcp_client::{Secrets, ServerConfig};
use crate::state::{AppState, CmdResult, err};
use brain_core::Store;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct McpServerInfo {
    path: String,
    exists: bool,
}

#[tauri::command]
pub(crate) fn mcp_server_info() -> CmdResult<McpServerInfo> {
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
    store.json_setting(MCP_SERVERS_SETTING).unwrap_or_default()
}

fn mcp_server(state: &AppState, id: &str) -> CmdResult<ServerConfig> {
    load_mcp_servers(&state.store())
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("serveur MCP introuvable : {id}"))
}

#[derive(Serialize)]
pub(crate) struct McpServerView {
    #[serde(flatten)]
    config: ServerConfig,
    env_keys: Vec<String>,
    has_token: bool,
}

#[tauri::command(async)]
pub(crate) fn mcp_servers(state: State<AppState>) -> Vec<McpServerView> {
    load_mcp_servers(&state.store())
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

#[tauri::command(async)]
pub(crate) fn mcp_save_server(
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
    let store = state.store();
    let mut servers = load_mcp_servers(&store);
    servers.retain(|s| s.id != config.id);
    servers.push(config.clone());
    store.set_json_setting(MCP_SERVERS_SETTING, &servers).map_err(err)?;
    state.mcp.forget(&config.id);
    Ok(config)
}

#[tauri::command(async)]
pub(crate) fn mcp_delete_server(state: State<AppState>, id: String) -> CmdResult<()> {
    let store = state.store();
    let mut servers = load_mcp_servers(&store);
    servers.retain(|s| s.id != id);
    store.set_json_setting(MCP_SERVERS_SETTING, &servers).map_err(err)?;
    Secrets::delete(&id);
    state.mcp.forget(&id);
    Ok(())
}

#[tauri::command]
pub(crate) async fn mcp_list_tools(state: State<'_, AppState>, id: String) -> CmdResult<Vec<serde_json::Value>> {
    let config = mcp_server(&state, &id)?;
    let clients = state.mcp.clone();
    tauri::async_runtime::spawn_blocking(move || clients.with(&config, |c| c.list_tools()))
        .await
        .map_err(err)?
        .map_err(err)
}

#[derive(Serialize)]
pub(crate) struct McpCallResult {
    markdown: String,
    is_error: bool,
}

#[tauri::command]
pub(crate) async fn mcp_call_tool(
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
