use super::calendar::read_device_calendar;
use crate::secrets::{connector_keyring, load_connector_secrets, merge_connector_secrets, save_connector_secrets};
use crate::state::{AppState, CmdResult, err};
use brain_core::calendar::{APPLE_CALENDAR, Window, is_calendar, summarize};
use brain_core::{CalendarEvent, ConnectorConfig, ConnectorSecrets, ConnectorSpec, ConnectorStatus, ExternalResource, Store, connectors as native_connectors};
use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

const CONNECTORS_SETTING: &str = "connectors_config";

pub(crate) fn load_connector_configs(store: &Store) -> Vec<ConnectorConfig> {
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
    #[cfg(target_vendor = "apple")]
    if id == APPLE_CALENDAR {
        crate::apple_calendar::request_access()?;
    }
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
    if is_calendar(&id) {
        store.replace_calendar_events(&id, &[]).map_err(err)?;
    }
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
    if id == APPLE_CALENDAR {
        let now = Utc::now();
        return Ok(summarize(&read_device_calendar(Window::around(now)).await?, now));
    }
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
    let limit = limit.unwrap_or(16);
    let (calendars, online): (Vec<_>, Vec<_>) = load_connector_configs(&state.store())
        .into_iter()
        .filter(|c| c.enabled && connector.as_deref().is_none_or(|id| id == c.id))
        .partition(|c| is_calendar(&c.id));
    let mut found = Vec::new();
    if !calendars.is_empty() && kind.as_deref().is_none_or(|kind| kind == "event") {
        let mut events = state.store().calendar_events(i64::MIN, i64::MAX).map_err(err)?;
        events.retain(|event| calendars.iter().any(|c| c.id == event.connector));
        let share = if online.is_empty() { limit } else { limit / 2 };
        found.extend(search_events(events, &query, Utc::now().timestamp_millis()).into_iter().take(share));
    }
    let online: Vec<(ConnectorConfig, ConnectorSecrets)> =
        online.into_iter().map(|c| (load_connector_secrets(&c.id), c)).map(|(secrets, c)| (c, secrets)).collect();
    let left = limit - found.len();
    found.extend(native_connectors::search_all(&state.http, &online, &query, kind.as_deref(), None, left).await);
    Ok(found)
}

/// The events that match, the next one first and those of the past last.
fn search_events(mut events: Vec<CalendarEvent>, query: &str, now: i64) -> Vec<ExternalResource> {
    let query = query.trim().to_lowercase();
    events.retain(|event| event.title.to_lowercase().contains(&query) || event.location.to_lowercase().contains(&query));
    events.sort_by_key(|event| (event.ends_at <= now, (event.starts_at - now).abs()));
    events
        .into_iter()
        .map(|event| {
            let format = if event.all_day { "%d/%m/%Y" } else { "%d/%m/%Y %H:%M" };
            let starts_at = DateTime::from_timestamp_millis(event.starts_at).unwrap_or_default().with_timezone(&Local);
            let date = starts_at.format(format).to_string();
            let title = format!("{}, {date}", event.title);
            ExternalResource {
                markdown: native_connectors::format_mention_markdown(&event.connector, "event", &title, event.join_url.as_deref()),
                subtitle: [date.as_str(), &event.calendar].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · "),
                id: event.id,
                connector: event.connector,
                kind: "event".into(),
                title: event.title,
                url: event.join_url,
                preview: None,
            }
        })
        .collect()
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
    fn the_next_event_comes_first_in_a_search() {
        let hour = 3_600_000;
        let event = |title: &str, starts_at: i64| CalendarEvent {
            id: title.into(),
            connector: "ical".into(),
            calendar: "Travail".into(),
            title: title.into(),
            starts_at,
            ends_at: starts_at + hour,
            all_day: false,
            location: String::new(),
            join_url: None,
            attendees: Vec::new(),
        };
        let events = vec![event("Point hier", -20 * hour), event("Point demain", 24 * hour), event("Dentiste", hour), event("Point tout à l'heure", 2 * hour)];
        let found = search_events(events, "point", 0);
        assert_eq!(found.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Point tout à l'heure", "Point demain", "Point hier"]);
        assert!(found[0].markdown.starts_with("`@ical:event Point tout à l'heure, "), "{}", found[0].markdown);
        assert!(found[0].subtitle.ends_with(" · Travail"));
    }
}
