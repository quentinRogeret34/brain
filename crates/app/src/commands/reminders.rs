#[cfg(target_os = "ios")]
use crate::ios_alerts;
use crate::state::{AppState, CmdResult, err};
use brain_core::{DailyRitualConfig, Item, Reminder, SpokenCommand, VoiceIntent, format_canonical_tag, interpret_voice, parse_reminder_spec, route_speech};
use chrono::Local;
use serde::Serialize;
#[cfg(not(target_os = "ios"))]
use tauri::AppHandle;
use tauri::State;
#[cfg(not(target_os = "ios"))]
use tauri_plugin_notification::NotificationExt;

#[derive(Serialize)]
pub(crate) struct ParsedReminderDto {
    remind_at: i64,
    recurrence: Option<String>,
    canonical_tag: String,
}

#[derive(Serialize)]
pub(crate) struct PrepareTomorrowResult {
    item: Item,
    carried_count: usize,
}

#[tauri::command(async)]
pub(crate) fn list_reminders(state: State<AppState>, include_done: Option<bool>) -> CmdResult<Vec<Reminder>> {
    state.store()
        .list_reminders(include_done.unwrap_or(false))
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn reminders_for_item(state: State<AppState>, item_id: String) -> CmdResult<Vec<Reminder>> {
    state.store()
        .reminders_for_item(&item_id)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn set_note_reminder(
    state: State<AppState>,
    item_id: String,
    remind_at: i64,
    recurrence: Option<String>,
) -> CmdResult<Reminder> {
    state.store()
        .set_note_reminder(&item_id, remind_at, recurrence.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn clear_note_reminder(state: State<AppState>, item_id: String) -> CmdResult<()> {
    state.store()
        .clear_note_reminder(&item_id)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn complete_reminder(state: State<AppState>, id: String) -> CmdResult<Option<Reminder>> {
    state.store()
        .complete_reminder(&id)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn snooze_reminder(state: State<AppState>, id: String, remind_at: i64) -> CmdResult<Reminder> {
    state.store()
        .snooze_reminder(&id, remind_at)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn dismiss_reminder(state: State<AppState>, id: String) -> CmdResult<Option<Reminder>> {
    state.store()
        .dismiss_reminder(&id)
        .map_err(err)
}

#[tauri::command]
pub(crate) fn parse_reminder_text(text: String) -> Option<ParsedReminderDto> {
    let (remind_at, recurrence) = parse_reminder_spec(&text, Local::now())?;
    let canonical_tag = format_canonical_tag(remind_at, recurrence.as_deref());
    Some(ParsedReminderDto {
        remind_at,
        recurrence,
        canonical_tag,
    })
}

#[tauri::command]
pub(crate) fn interpret_dictation(text: String) -> VoiceIntent {
    interpret_voice(&text, Local::now())
}

#[tauri::command]
pub(crate) fn route_dictation(text: String, dictating: bool, confirming: bool) -> SpokenCommand {
    route_speech(&text, dictating, confirming, Local::now())
}

#[tauri::command(async)]
pub(crate) fn get_daily_ritual(state: State<AppState>) -> CmdResult<DailyRitualConfig> {
    state.store()
        .daily_ritual_config()
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn save_daily_ritual(state: State<AppState>, config: DailyRitualConfig) -> CmdResult<()> {
    state.store()
        .set_daily_ritual_config(&config)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn daily_carry_over_preview(state: State<AppState>, from_date: String) -> CmdResult<Vec<String>> {
    state.store()
        .open_tasks_for_daily(&from_date)
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn prepare_tomorrow(
    state: State<AppState>,
    from_date: String,
    to_date: String,
    to_title: String,
    carry_over: bool,
) -> CmdResult<PrepareTomorrowResult> {
    let store = state.store();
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
pub(crate) fn send_test_notification() -> CmdResult<()> {
    ios_alerts::send_test()
}

#[cfg(target_os = "ios")]
#[tauri::command]
pub(crate) fn take_opened_alert() -> Option<ios_alerts::OpenedAlert> {
    ios_alerts::take_opened()
}

#[cfg(not(target_os = "ios"))]
#[tauri::command]
pub(crate) fn send_test_notification(app: AppHandle) -> CmdResult<()> {
    app.notification()
        .builder()
        .title("Brain · Rappel de test")
        .body("Les notifications de rappel sont prêtes.")
        .show()
        .map_err(err)
}
