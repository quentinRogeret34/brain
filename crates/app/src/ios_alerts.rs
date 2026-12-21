//! Reminders as native iOS notifications.
//!
//! iOS suspends the app soon after it leaves the screen, so alerts are handed to the system ahead
//! of time. `tauri-plugin-notification` is not used here: it crashes when the user taps a
//! notification scheduled by a previous run of the app.

use brain_core::{AlertKind, ScheduledAlert, Store};
use block2::{DynBlock, RcBlock};
use chrono::{DateTime, Datelike, Local, Timelike};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSArray, NSDateComponents, NSError, NSSet, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAction,
    UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSound, UNCalendarNotificationTrigger, UNNotificationTrigger,
    UNTimeIntervalNotificationTrigger, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use serde::Serialize;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// iOS keeps at most 64 pending notifications per app.
const MAX_ALERTS: usize = 60;
const SNOOZE_MS: i64 = 60 * 60 * 1000;
const ONCE: &str = "reminder";
const RECURRING: &str = "reminder-recurring";
const ACTION_DONE: &str = "done";
const ACTION_SNOOZE: &str = "snooze";
const RITUAL_ID: &str = "ritual";

struct Context {
    app: AppHandle,
    store: Arc<Mutex<Store>>,
}

static CONTEXT: OnceLock<Context> = OnceLock::new();
static PLAN: Mutex<Vec<ScheduledAlert>> = Mutex::new(Vec::new());
/// Responses received before the app finished starting, as (action, notification id).
static EARLY_RESPONSES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static OPENED: Mutex<Option<OpenedAlert>> = Mutex::new(None);

/// What the user asked to see by tapping a notification.
#[derive(Serialize, Clone)]
pub struct OpenedAlert {
    /// `None` for the evening ritual.
    item_id: Option<String>,
    line_index: Option<i64>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirement, and the class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "BrainAlertDelegate"]
    struct AlertDelegate;

    unsafe impl NSObjectProtocol for AlertDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for AlertDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            let action = response.actionIdentifier().to_string();
            let id = response.notification().request().identifier().to_string();
            match CONTEXT.get() {
                Some(context) => context.respond(&action, &id),
                None => EARLY_RESPONSES.lock().unwrap().push((action, id)),
            }
            completion.call(());
        }
    }
);

/// Must run before the app finishes launching, or the tap that launched it is lost.
pub fn install_delegate() {
    let delegate: Retained<AlertDelegate> = unsafe { msg_send![AlertDelegate::alloc(), init] };
    let center = UNUserNotificationCenter::currentNotificationCenter();
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center only holds a weak reference.
    std::mem::forget(delegate);

    let action = |id: &str, title: &str| {
        UNNotificationAction::actionWithIdentifier_title_options(
            &NSString::from_str(id),
            &NSString::from_str(title),
            UNNotificationActionOptions::empty(),
        )
    };
    let done = action(ACTION_DONE, "Fait");
    let snooze = action(ACTION_SNOOZE, "Reporter d'1 h");
    let category = |id: &str, actions: &[&UNNotificationAction]| {
        UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &NSString::from_str(id),
            &NSArray::from_slice(actions),
            &NSArray::new(),
            UNNotificationCategoryOptions::empty(),
        )
    };
    // Snoozing a recurring reminder would shift the whole series, so it is not offered.
    center.setNotificationCategories(&NSSet::from_retained_slice(&[
        category(ONCE, &[&done, &snooze]),
        category(RECURRING, &[&done]),
    ]));
}

/// Keeps the system's pending notifications in line with the store.
pub fn start(app: AppHandle, store: Arc<Mutex<Store>>) {
    let context = CONTEXT.get_or_init(|| Context { app, store });
    for (action, id) in std::mem::take(&mut *EARLY_RESPONSES.lock().unwrap()) {
        context.respond(&action, &id);
    }
    std::thread::spawn(move || {
        let mut seen = None;
        loop {
            let changes = context.store.lock().unwrap().total_changes();
            if seen != Some(changes) {
                context.refresh(seen.is_none());
                seen = Some(changes);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

pub fn take_opened() -> Option<OpenedAlert> {
    OPENED.lock().unwrap().take()
}

/// Asks for the permission when it was never decided, then sends a notification. Blocks until the
/// user answers, so it must not run on the main thread.
pub fn send_test() -> Result<(), String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    request_permission(move |granted| {
        let _ = sender.send(granted);
    });
    if !receiver.recv().unwrap_or(false) {
        return Err("notifications désactivées, active-les dans Réglages iOS > Brain".into());
    }
    schedule_plan();
    let trigger = UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(1.0, false);
    add("test", "Brain · Rappel de test", "Les notifications de rappel sont prêtes.", None, &trigger);
    Ok(())
}

impl Context {
    fn refresh(&self, force: bool) {
        let Ok(plan) = self.store.lock().unwrap().upcoming_alerts(Local::now(), MAX_ALERTS) else {
            return;
        };
        let has_reminder = plan.iter().any(|a| matches!(a.kind, AlertKind::Reminder(_)));
        {
            let mut current = PLAN.lock().unwrap();
            if !force && *current == plan {
                return;
            }
            *current = plan;
        }
        // The ritual is on by default: only a reminder justifies asking for the permission.
        if has_reminder {
            request_permission(|_| schedule_plan());
        } else {
            schedule_plan();
        }
    }

    fn respond(&self, action: &str, id: &str) {
        let mut parts = id.split('|');
        let (kind, reminder_id) = (parts.next(), parts.next().unwrap_or_default());
        if kind != Some(ONCE) {
            if kind == Some(RITUAL_ID) {
                self.open(OpenedAlert { item_id: None, line_index: None });
            }
            return;
        }
        let item_id = parts.next().unwrap_or_default().to_string();
        let result = {
            let store = self.store.lock().unwrap();
            match action {
                ACTION_DONE => store.complete_reminder(reminder_id).map(|_| ()),
                ACTION_SNOOZE => {
                    store.snooze_reminder(reminder_id, Local::now().timestamp_millis() + SNOOZE_MS).map(|_| ())
                }
                _ => {
                    let line_index = store.get_reminder(reminder_id).ok().flatten().and_then(|r| r.line_index);
                    drop(store);
                    return self.open(OpenedAlert { item_id: Some(item_id), line_index });
                }
            }
        };
        if let Err(e) = result {
            eprintln!("notification action failed: {e}");
        }
        // iOS may suspend the app again right after this response.
        self.refresh(false);
        let _ = self.app.emit("reminders-changed", item_id);
    }

    fn open(&self, alert: OpenedAlert) {
        *OPENED.lock().unwrap() = Some(alert);
        let _ = self.app.emit("alert-opened", ());
    }
}

fn request_permission(done: impl Fn(bool) + 'static) {
    let block = RcBlock::new(move |granted: Bool, _error: *mut NSError| done(granted.as_bool()));
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &block,
        );
}

fn schedule_plan() {
    let plan = PLAN.lock().unwrap();
    UNUserNotificationCenter::currentNotificationCenter().removeAllPendingNotificationRequests();
    for alert in plan.iter() {
        let Some(at) = DateTime::from_timestamp_millis(alert.at) else {
            continue;
        };
        let trigger = calendar_trigger(at.with_timezone(&Local));
        match &alert.kind {
            AlertKind::Reminder(reminder) => {
                let (title, body) = reminder.notification_text();
                let id = format!("{ONCE}|{}|{}|{}", reminder.id, reminder.item_id, alert.at);
                let category = if reminder.recurrence.is_some() { RECURRING } else { ONCE };
                add(&id, &title, &body, Some(category), &trigger);
            }
            AlertKind::Ritual => add(
                &format!("{RITUAL_ID}|{}", alert.at),
                "Préparer ta journée de demain",
                "Prends 2 minutes pour préparer ta note et ton todo de demain.",
                None,
                &trigger,
            ),
        }
    }
}

fn calendar_trigger(at: DateTime<Local>) -> Retained<UNCalendarNotificationTrigger> {
    let date = NSDateComponents::new();
    date.setYear(at.year() as isize);
    date.setMonth(at.month() as isize);
    date.setDay(at.day() as isize);
    date.setHour(at.hour() as isize);
    date.setMinute(at.minute() as isize);
    date.setSecond(at.second() as isize);
    UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&date, false)
}

fn add(id: &str, title: &str, body: &str, category: Option<&str>, trigger: &UNNotificationTrigger) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    if let Some(category) = category {
        content.setCategoryIdentifier(&NSString::from_str(category));
    }
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(id),
        &content,
        Some(trigger),
    );
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, None);
}
