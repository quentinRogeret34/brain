use crate::secrets::{connector_keyring, load_connector_secrets, merge_connector_secrets, save_connector_secrets};
use crate::state::{AppState, CmdResult, err};
use brain_core::{ConnectorConfig, ConnectorSecrets, ConnectorSpec, ConnectorStatus, ExternalResource, Store, connectors as native_connectors};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

const CONNECTORS_SETTING: &str = "connectors_config";

fn load_connector_configs(store: &Store) -> Vec<ConnectorConfig> {
    store.json_setting(CONNECTORS_SETTING).unwrap_or_default()
}

fn save_connector_configs(store: &Store, configs: &[ConnectorConfig]) -> CmdResult<()> {
    store.set_json_setting(CONNECTORS_SETTING, &configs).map_err(err)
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
pub(crate) fn mobile_connector_specs() -> Vec<ConnectorSpec> {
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
pub(crate) struct ConnectorsCatalogView {
    specs: Vec<ConnectorSpec>,
    statuses: Vec<ConnectorStatus>,
}

#[tauri::command(async)]
pub(crate) fn connectors_catalog(state: State<AppState>) -> CmdResult<ConnectorsCatalogView> {
    let configs = load_connector_configs(&state.store());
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

#[tauri::command(async)]
pub(crate) fn connector_install(
    state: State<AppState>,
    id: String,
    settings: HashMap<String, String>,
    secrets: HashMap<String, String>,
) -> CmdResult<ConnectorStatus> {
    if !secrets.is_empty() {
        let merged = merge_connector_secrets(&id, secrets);
        save_connector_secrets(&id, &merged)?;
    }
    let store = state.store();
    let mut configs = load_connector_configs(&store);
    configs.retain(|c| c.id != id);
    configs.push(ConnectorConfig {
        id: id.clone(),
        enabled: true,
        settings,
    });
    save_connector_configs(&store, &configs)?;
    drop(store);
    Ok(status_for_connector(&id, &configs))
}

#[tauri::command(async)]
pub(crate) fn connector_uninstall(state: State<AppState>, id: String) -> CmdResult<()> {
    let store = state.store();
    let mut configs = load_connector_configs(&store);
    configs.retain(|c| c.id != id);
    save_connector_configs(&store, &configs)?;
    if let Ok(entry) = connector_keyring(&id) {
        let _ = entry.delete_credential();
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn connector_test(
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
pub(crate) async fn connector_search(
    state: State<'_, AppState>,
    query: String,
    kind: Option<String>,
    connector: Option<String>,
    limit: Option<usize>,
) -> CmdResult<Vec<ExternalResource>> {
    let configs = load_connector_configs(&state.store());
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
}
