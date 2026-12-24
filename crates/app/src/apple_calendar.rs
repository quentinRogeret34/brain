//! The calendars of the device, read through EventKit: iCloud and every account added to the Calendar app.

use crate::state::CmdResult;
use block2::RcBlock;
use brain_core::CalendarEvent;
use brain_core::calendar::{APPLE_CALENDAR, Window, meeting_link};
use chrono::{DateTime, Days, Local, NaiveTime};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::{msg_send, sel};
use objc2_event_kit::{
    EKAuthorizationStatus, EKEntityType, EKEvent, EKEventStatus, EKEventStore, EKParticipantStatus, EKParticipantType,
};
use objc2_foundation::{NSDate, NSError, NSString};
use std::sync::mpsc;

/// Blocks until the user answered the permission prompt, so it must not run on the main thread.
pub(crate) fn request_access() -> CmdResult<()> {
    let status = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
    if status == EKAuthorizationStatus::FullAccess {
        return Ok(());
    }
    if status == EKAuthorizationStatus::NotDetermined {
        let (answer, answered) = mpsc::channel();
        let completion = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            let _ = answer.send(granted.as_bool());
        });
        let store = unsafe { EKEventStore::new() };
        unsafe {
            // Before macOS 14 and iOS 17, there is only one kind of access.
            if store.respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:)) {
                store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&completion));
            } else {
                #[allow(deprecated)]
                store.requestAccessToEntityType_completion(EKEntityType::Event, RcBlock::as_ptr(&completion));
            }
        }
        if answered.recv().unwrap_or(false) {
            return Ok(());
        }
    }
    Err(if cfg!(target_os = "ios") {
        "Autorise l'accès complet aux calendriers dans Réglages iOS > Brain > Calendriers.".into()
    } else {
        "Autorise Brain dans Réglages Système > Confidentialité et sécurité > Calendriers.".into()
    })
}

pub(crate) fn events(window: Window) -> CmdResult<Vec<CalendarEvent>> {
    request_access()?;
    Ok(autoreleasepool(|_| unsafe {
        let store = EKEventStore::new();
        let date = |at: DateTime<chrono::Utc>| NSDate::dateWithTimeIntervalSince1970(at.timestamp() as f64);
        let predicate = store.predicateForEventsWithStartDate_endDate_calendars(&date(window.from), &date(window.to), None);
        store.eventsMatchingPredicate(&predicate).iter().filter_map(|event| read_event(&event)).collect()
    }))
}

unsafe fn read_event(event: &EKEvent) -> Option<CalendarEvent> {
    let guests = unsafe { event.attendees() }.map(|guests| guests.to_vec()).unwrap_or_default();
    let declined = |guest: &&Retained<_>| unsafe {
        let guest: &objc2_event_kit::EKParticipant = guest;
        guest.isCurrentUser() && guest.participantStatus() == EKParticipantStatus::Declined
    };
    if unsafe { event.status() } == EKEventStatus::Canceled || guests.iter().any(|guest| declined(&guest)) {
        return None;
    }
    unsafe {
        let text = |value: Option<Retained<NSString>>| value.map(|value| value.to_string()).unwrap_or_default();
        // Declared as always present, but an event without a title has none.
        let title: Option<Retained<NSString>> = msg_send![event, title];
        let title = text(title);
        let location = text(event.location());
        let url = event.URL().and_then(|url| url.absoluteString());
        let starts_at = millis(&event.startDate());
        let all_day = event.isAllDay();
        let ends_at = millis(&event.endDate());
        Some(CalendarEvent {
            id: format!("{}/{starts_at}", text(event.eventIdentifier())),
            connector: APPLE_CALENDAR.into(),
            calendar: event.calendar().map(|calendar| calendar.title().to_string()).unwrap_or_default(),
            title: if title.trim().is_empty() { "Sans titre".into() } else { title },
            starts_at,
            ends_at: if all_day { next_midnight(ends_at)? } else { ends_at },
            all_day,
            join_url: meeting_link([text(url).as_str(), &location, &text(event.notes())]),
            location,
            attendees: guests
                .iter()
                .filter(|guest| {
                    let kind = guest.participantType();
                    !guest.isCurrentUser() && kind != EKParticipantType::Room && kind != EKParticipantType::Resource
                })
                .filter_map(|guest| guest.name())
                .map(|name| name.to_string())
                .collect(),
        })
    }
}

fn millis(date: &NSDate) -> i64 {
    (date.timeIntervalSince1970() * 1000.0).round() as i64
}

/// EventKit ends a whole day one second before midnight.
fn next_midnight(ends_at: i64) -> Option<i64> {
    let last_day = DateTime::from_timestamp_millis(ends_at - 1)?.with_timezone(&Local).date_naive();
    let midnight = last_day.checked_add_days(Days::new(1))?.and_time(NaiveTime::MIN);
    Some(midnight.and_local_timezone(Local).earliest()?.timestamp_millis())
}
