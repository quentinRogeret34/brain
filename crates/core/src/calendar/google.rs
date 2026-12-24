//! Google Calendar, for a user who signed in with their browser.

use super::{CalendarEvent, TIMEOUT, Window, meeting_link, unreachable};
use crate::connectors::{ConnectorSecrets, gdrive::refresh_access_token};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Local, NaiveDate, NaiveTime, SecondsFormat};
use futures_util::future::try_join_all;
use reqwest::{StatusCode, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;

const API: &str = "https://www.googleapis.com/calendar/v3";

#[derive(Deserialize)]
struct List<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleCalendar {
    id: String,
    #[serde(default)]
    summary: String,
    summary_override: Option<String>,
    /// Whether the user shows it in Google Calendar.
    #[serde(default)]
    selected: bool,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleEvent {
    id: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    event_type: String,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    hangout_link: Option<String>,
    start: Option<GoogleDate>,
    end: Option<GoogleDate>,
    #[serde(default)]
    attendees: Vec<Attendee>,
    conference_data: Option<Conference>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleDate {
    date: Option<NaiveDate>,
    date_time: Option<DateTime<chrono::FixedOffset>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attendee {
    email: Option<String>,
    display_name: Option<String>,
    response_status: Option<String>,
    #[serde(rename = "self", default)]
    is_self: bool,
    #[serde(default)]
    resource: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conference {
    #[serde(default)]
    entry_points: Vec<EntryPoint>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryPoint {
    #[serde(default)]
    entry_point_type: String,
    uri: Option<String>,
}

pub(super) async fn fetch(client: &reqwest::Client, secrets: &ConnectorSecrets, window: Window) -> Result<Vec<CalendarEvent>> {
    let token = refresh_access_token(client, secrets).await?;
    let calendars: List<GoogleCalendar> = get(client, &token, &["users", "me", "calendarList"], &[("maxResults", "250")]).await?;
    let from = window.from.to_rfc3339_opts(SecondsFormat::Secs, true);
    let to = window.to.to_rfc3339_opts(SecondsFormat::Secs, true);
    let query = [("timeMin", from.as_str()), ("timeMax", to.as_str()), ("singleEvents", "true"), ("maxResults", "2500")];
    let shown = calendars.items.iter().filter(|calendar| calendar.selected || calendar.primary);
    let lists = try_join_all(shown.map(async |calendar| {
        let found: List<GoogleEvent> = get(client, &token, &["calendars", &calendar.id, "events"], &query).await?;
        let name = calendar.summary_override.as_deref().unwrap_or(&calendar.summary);
        anyhow::Ok(found.items.into_iter().filter_map(|event| read_event(event, name)).collect::<Vec<_>>())
    }))
    .await?;
    Ok(lists.into_iter().flatten().collect())
}

async fn get<T: DeserializeOwned>(client: &reqwest::Client, token: &str, path: &[&str], query: &[(&str, &str)]) -> Result<T> {
    let mut url = Url::parse(API)?;
    url.path_segments_mut().ok().context("adresse de Google Agenda invalide")?.extend(path);
    let response = client.get(url).bearer_auth(token).query(query).timeout(TIMEOUT).send().await.map_err(unreachable)?;
    let status = response.status();
    let text = response.text().await.map_err(unreachable)?;
    match status {
        _ if status.is_success() => serde_json::from_str(&text).context("réponse de Google Agenda inattendue"),
        StatusCode::FORBIDDEN if text.contains("accessNotConfigured") => {
            bail!("L'API Google Calendar n'est pas activée dans le projet Google Cloud de Brain.")
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => bail!("Google refuse l'accès à l'agenda : reconnecte ton compte."),
        _ => bail!("Google Agenda a répondu {status}."),
    }
}

fn read_event(event: GoogleEvent, calendar: &str) -> Option<CalendarEvent> {
    let declined = event.attendees.iter().any(|a| a.is_self && a.response_status.as_deref() == Some("declined"));
    if declined || event.status == "cancelled" || event.event_type == "workingLocation" {
        return None;
    }
    let (start, end) = (event.start?, event.end?);
    let video = event.conference_data.into_iter().flat_map(|c| c.entry_points).find(|p| p.entry_point_type == "video");
    let written = [event.location.as_deref(), event.description.as_deref()];
    let join_url = event
        .hangout_link
        .or_else(|| video.and_then(|point| point.uri))
        .filter(|link| link.starts_with("https://"))
        .or_else(|| meeting_link(written.into_iter().flatten()));
    Some(CalendarEvent {
        id: format!("{calendar}/{}", event.id),
        connector: String::new(),
        calendar: calendar.to_string(),
        title: event.summary.filter(|title| !title.trim().is_empty()).unwrap_or_else(|| "Sans titre".into()),
        starts_at: millis(&start)?,
        ends_at: millis(&end)?,
        all_day: start.date.is_some(),
        location: event.location.unwrap_or_default(),
        join_url,
        attendees: event
            .attendees
            .into_iter()
            .filter(|a| !a.is_self && !a.resource)
            .filter_map(|a| a.display_name.or(a.email))
            .collect(),
    })
}

fn millis(date: &GoogleDate) -> Option<i64> {
    let day = |day: NaiveDate| day.and_time(NaiveTime::MIN).and_local_timezone(Local).earliest();
    date.date_time.map(|at| at.timestamp_millis()).or_else(|| Some(day(date.date?)?.timestamp_millis()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Vec<CalendarEvent> {
        let list: List<GoogleEvent> = serde_json::from_str(json).unwrap();
        list.items.into_iter().filter_map(|event| read_event(event, "Travail")).collect()
    }

    #[test]
    fn keeps_the_meetings_the_user_goes_to() {
        let events = read(
            r#"{"items":[
            {"id":"a","status":"confirmed","summary":"Point produit","location":"Salle 2",
             "start":{"dateTime":"2026-12-28T10:00:00+01:00","timeZone":"Europe/Paris"},"end":{"dateTime":"2026-12-28T10:30:00+01:00"},
             "attendees":[{"email":"moi@exemple.fr","self":true,"responseStatus":"accepted"},{"email":"lea@exemple.fr","displayName":"Léa"},{"email":"salle@exemple.fr","resource":true}],
             "conferenceData":{"entryPoints":[{"entryPointType":"phone","uri":"tel:+33"},{"entryPointType":"video","uri":"https://meet.google.com/abc"}]}},
            {"id":"b","status":"confirmed","start":{"date":"2026-12-30"},"end":{"date":"2026-12-31"}},
            {"id":"c","status":"cancelled"},
            {"id":"d","status":"confirmed","start":{"date":"2026-12-30"},"end":{"date":"2026-12-31"},"attendees":[{"self":true,"responseStatus":"declined"}]},
            {"id":"e","eventType":"workingLocation","start":{"date":"2026-12-30"},"end":{"date":"2026-12-31"}}]}"#,
        );
        assert_eq!(events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Point produit", "Sans titre"]);
        assert_eq!((events[0].starts_at, events[0].ends_at - events[0].starts_at), (1_798_448_400_000, 30 * 60_000));
        assert_eq!(events[0].join_url.as_deref(), Some("https://meet.google.com/abc"));
        assert_eq!(events[0].attendees, ["Léa"]);
        assert!(events[1].all_day && !events[0].all_day);
    }
}
