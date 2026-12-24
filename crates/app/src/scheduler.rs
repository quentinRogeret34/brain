use crate::state::lock;
use brain_core::{Store, french_daily_title, is_ritual_due};
use chrono::{Duration as ChronoDuration, Local};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
#[cfg(not(target_os = "ios"))]
use tauri_plugin_notification::NotificationExt;

#[derive(Serialize, Clone)]
struct DailyRitualDuePayload {
    open_tasks_count: usize,
    today: String,
    tomorrow: String,
    tomorrow_title: String,
}

pub(crate) fn spawn_reminder_loop(app: AppHandle, store: Arc<Mutex<Store>>) {
    std::thread::spawn(move || {
        // Short initial delay so the frontend listener is mounted and missed reminders fire cleanly.
        std::thread::sleep(Duration::from_secs(3));
        loop {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);

            let due = {
                let guard = lock(&store);
                guard.due_reminders_to_fire(now_ms).unwrap_or_default()
            };

            for rem in due {
                let marked = {
                    let guard = lock(&store);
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
                let guard = lock(&store);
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
