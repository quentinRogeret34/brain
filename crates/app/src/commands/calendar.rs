use super::connectors::load_connector_configs;
use crate::secrets::load_connector_secrets;
use crate::state::{AppState, CmdResult, err};
use brain_core::calendar::{APPLE_CALENDAR, Window, fetch_events, is_calendar};
use brain_core::{CalendarEvent, ConnectorConfig, Store};
use chrono::Utc;
use futures_util::future::join_all;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct CalendarProblem {
    connector: String,
    message: String,
}

#[derive(Serialize)]
pub(crate) struct CalendarRefresh {
    changed: bool,
    problems: Vec<CalendarProblem>,
}

pub(crate) fn installed_calendars(store: &Store) -> Vec<ConnectorConfig> {
    let mut configs = load_connector_configs(store);
    configs.retain(|config| config.enabled && is_calendar(&config.id));
    configs
}

#[tauri::command(async)]
pub(crate) fn list_events(state: State<AppState>) -> CmdResult<Vec<CalendarEvent>> {
    state.store().calendar_events(i64::MIN, i64::MAX).map_err(err)
}

/// Asks every calendar what it holds. One that does not answer keeps its last known events.
#[tauri::command]
pub(crate) async fn refresh_calendars(state: State<'_, AppState>) -> CmdResult<CalendarRefresh> {
    let calendars = installed_calendars(&state.store());
    let answers = join_all(calendars.iter().map(|config| read_calendar(&state.http, config))).await;
    let mut refresh = CalendarRefresh { changed: false, problems: Vec::new() };
    let store = state.store();
    let installed = installed_calendars(&store);
    for (config, answer) in calendars.into_iter().zip(answers) {
        // Removed or changed while its answer was on its way.
        if !installed.contains(&config) {
            continue;
        }
        match answer.and_then(|events| store.replace_calendar_events(&config.id, &events).map_err(err)) {
            Ok(changed) => refresh.changed |= changed,
            Err(message) => refresh.problems.push(CalendarProblem { connector: config.id, message }),
        }
    }
    Ok(refresh)
}

async fn read_calendar(http: &reqwest::Client, config: &ConnectorConfig) -> CmdResult<Vec<CalendarEvent>> {
    let window = Window::around(Utc::now());
    if config.id == APPLE_CALENDAR {
        return read_device_calendar(window).await;
    }
    fetch_events(http, config, &load_connector_secrets(&config.id), window).await.map_err(|error| format!("{error:#}"))
}

#[cfg(target_vendor = "apple")]
pub(crate) async fn read_device_calendar(window: Window) -> CmdResult<Vec<CalendarEvent>> {
    tauri::async_runtime::spawn_blocking(move || crate::apple_calendar::events(window)).await.map_err(err)?
}

#[cfg(not(target_vendor = "apple"))]
pub(crate) async fn read_device_calendar(_window: Window) -> CmdResult<Vec<CalendarEvent>> {
    Err("Ce calendrier n'existe que sur les appareils Apple.".into())
}

#[tauri::command]
pub(crate) async fn google_calendar_connect(state: State<'_, AppState>) -> CmdResult<()> {
    #[cfg(mobile)]
    {
        let _ = state;
        Err("Sur iPhone, colle l'adresse secrète de ton agenda.".into())
    }
    #[cfg(desktop)]
    crate::google::connect_calendar(&state).await
}
