//! The meetings of the user, read from their calendars.
//!
//! `fetch_events` asks one connector for everything around today. The app keeps the answer in the
//! database, so the home page, the search and the assistant never wait for the network.

mod google;
mod icloud;
mod ics;
mod windows_zones;

use crate::connectors::{ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Duration, Utc};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

pub const GOOGLE_CALENDAR_SCOPE: &str = "https://www.googleapis.com/auth/calendar.readonly";
/// Read by the app itself: only the system can open the calendars of the device.
pub const APPLE_CALENDAR: &str = "apple_calendar";
pub const GOOGLE_CALENDAR: &str = "google_calendar";
const ICAL: &str = "ical";
const ICLOUD: &str = "icloud_calendar";
const OUTLOOK: &str = "outlook_calendar";

const PAST_DAYS: i64 = 30;
const COMING_DAYS: i64 = 90;
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

const MEETING_HOSTS: &[&str] = &[
    "meet.google.com",
    "zoom.us",
    "teams.microsoft.com",
    "teams.live.com",
    "webex.com",
    "whereby.com",
    "meet.jit.si",
    "gotomeeting.com",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalendarEvent {
    /// Unique within its connector, and different for each occurrence of a recurring event.
    pub id: String,
    pub connector: String,
    pub calendar: String,
    pub title: String,
    pub starts_at: i64,
    pub ends_at: i64,
    pub all_day: bool,
    pub location: String,
    pub join_url: Option<String>,
    pub attendees: Vec<String>,
}

/// The days whose events are kept.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

impl Window {
    pub fn around(now: DateTime<Utc>) -> Self {
        Self { from: now - Duration::days(PAST_DAYS), to: now + Duration::days(COMING_DAYS) }
    }

    fn contains(&self, starts_at: i64, ends_at: i64) -> bool {
        starts_at < self.to.timestamp_millis() && ends_at.max(starts_at + 1) > self.from.timestamp_millis()
    }
}

pub fn is_calendar(connector: &str) -> bool {
    [APPLE_CALENDAR, GOOGLE_CALENDAR, ICAL, ICLOUD, OUTLOOK].contains(&connector)
}

fn field(key: &str, label: &str, placeholder: &str, secret: bool, hint: &str) -> ConnectorField {
    ConnectorField {
        key: key.into(),
        label: label.into(),
        placeholder: placeholder.into(),
        secret,
        required: true,
        default_value: None,
        hint: Some(hint.into()),
    }
}

fn spec(id: &str, name: &str, description: &str, fields: Vec<ConnectorField>) -> ConnectorSpec {
    ConnectorSpec {
        id: id.into(),
        name: name.into(),
        category: "calendar".into(),
        description: description.into(),
        icon: "calendar".into(),
        resource_kinds: vec!["event".into()],
        one_click_hint: String::new(),
        fields,
        supports_cli_auth: false,
    }
}

pub(crate) fn specs() -> Vec<ConnectorSpec> {
    let mut specs = vec![
        spec(
            GOOGLE_CALENDAR,
            "Google Agenda",
            "Tes réunions Gmail et Google Workspace, avec leur lien Meet.",
            vec![field(
                "ical_url",
                "Adresse secrète au format iCal",
                "https://calendar.google.com/calendar/ical/.../basic.ics",
                true,
                "Sur calendar.google.com : Paramètres, puis ton agenda, puis « Intégrer l'agenda ».",
            )],
        ),
        spec(
            ICLOUD,
            "Calendrier iCloud",
            "Tes calendriers iCloud, y compris ceux qui sont partagés avec toi.",
            vec![
                field("username", "Adresse e-mail du compte Apple", "prenom@icloud.com", false, "Celle avec laquelle tu te connectes à iCloud."),
                field(
                    "app_password",
                    "Mot de passe d'app",
                    "xxxx-xxxx-xxxx-xxxx",
                    true,
                    "À créer sur account.apple.com : Connexion et sécurité, puis « Mots de passe pour application ». Ton mot de passe habituel ne marche pas ici.",
                ),
            ],
        ),
        spec(
            OUTLOOK,
            "Outlook",
            "Tes réunions Outlook et Microsoft 365, avec leur lien Teams.",
            vec![field(
                "ical_url",
                "Lien ICS du calendrier publié",
                "https://outlook.office365.com/owa/calendar/.../calendar.ics",
                true,
                "Dans Outlook sur le web : Paramètres, Calendrier, Calendriers partagés, puis « Publier un calendrier » avec tous les détails.",
            )],
        ),
        spec(
            ICAL,
            "Lien iCal",
            "N'importe quel agenda qui donne une adresse .ics ou webcal : école, club, Proton, Nextcloud...",
            vec![field("ical_url", "Adresses .ics ou webcal", "https://exemple.fr/agenda.ics\nwebcal://club.fr/matchs.ics", true, "Une adresse par ligne.")],
        ),
    ];
    if cfg!(target_vendor = "apple") {
        specs.insert(
            0,
            spec(
                APPLE_CALENDAR,
                "Calendrier Apple",
                "Les agendas de l'app Calendrier (iCloud, Google, Outlook, Exchange). Rien à configurer.",
                Vec::new(),
            ),
        );
    }
    specs
}

/// Everything a connector knows around today. `APPLE_CALENDAR` is not one of them.
pub async fn fetch_events(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
    window: Window,
) -> Result<Vec<CalendarEvent>> {
    let secret = |key: &str| secrets.values.get(key).map(|v| v.trim()).filter(|v| !v.is_empty());
    let mut events = match config.id.as_str() {
        GOOGLE_CALENDAR if secret("refresh_token").is_some() => google::fetch(client, secrets, window).await?,
        ICLOUD => {
            let username = config.settings.get("username").map(|v| v.trim()).filter(|v| !v.is_empty());
            let (Some(username), Some(password)) = (username, secret("app_password")) else {
                bail!("Il manque l'adresse du compte Apple ou le mot de passe d'app.");
            };
            icloud::fetch(client, username, password, window).await?
        }
        GOOGLE_CALENDAR | OUTLOOK | ICAL => {
            let addresses = secret("ical_url").context("Il manque l'adresse du calendrier.")?;
            let mut events = Vec::new();
            for address in addresses.split_whitespace() {
                events.extend(ics::events(&download(client, address).await?, None, window)?);
            }
            events
        }
        other => bail!("Calendrier inconnu : {other}"),
    };
    for event in &mut events {
        event.connector = config.id.clone();
    }
    Ok(events)
}

pub(crate) async fn test_connection(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let now = Utc::now();
    let events = fetch_events(client, config, secrets, Window::around(now)).await?;
    Ok(summarize(&events, now))
}

pub fn summarize(events: &[CalendarEvent], now: DateTime<Utc>) -> String {
    match events.iter().filter(|event| event.ends_at > now.timestamp_millis()).count() {
        0 => format!("Connecté. Rien de prévu dans les {COMING_DAYS} jours."),
        1 => format!("Connecté. 1 événement dans les {COMING_DAYS} jours."),
        count => format!("Connecté. {count} événements dans les {COMING_DAYS} jours."),
    }
}

/// The address of a calendar gives access to it, so errors never repeat it.
async fn download(client: &reqwest::Client, address: &str) -> Result<String> {
    let address = match address.split_once("://") {
        Some(("webcal" | "webcals", rest)) => format!("https://{rest}"),
        _ => address.to_string(),
    };
    let url = Url::parse(&address).ok().filter(|url| ["http", "https"].contains(&url.scheme()));
    let url = url.context("Cette adresse de calendrier n'est pas valide.")?;
    let response = client.get(url).timeout(TIMEOUT).send().await.map_err(unreachable)?;
    match response.status() {
        status if status.is_success() => Ok(response.text().await.map_err(unreachable)?),
        StatusCode::NOT_FOUND | StatusCode::GONE => bail!("Ce calendrier n'existe plus à cette adresse."),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => bail!("Ce calendrier refuse l'accès : prends son adresse secrète ou publiée."),
        status => bail!("Le calendrier a répondu {status}."),
    }
}

fn unreachable(error: reqwest::Error) -> anyhow::Error {
    anyhow::Error::new(error.without_url()).context("Le calendrier est injoignable, vérifie ta connexion")
}

/// The first link of these texts that opens a video call.
pub fn meeting_link<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let is_meeting = |url: &Url| {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| {
                MEETING_HOSTS.iter().any(|known| host == *known || host.ends_with(&format!(".{known}")))
            })
    };
    texts.into_iter().find_map(|text| {
        text.match_indices("https://").find_map(|(start, _)| {
            let end = text[start..].find(|c: char| c.is_whitespace() || "<>\"'()[]".contains(c));
            let link = &text[start..end.map_or(text.len(), |end| start + end)];
            Url::parse(link.trim_end_matches(['.', ',', ';'])).ok().filter(is_meeting).map(String::from)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_link_of_the_call_and_nothing_else() {
        let teams = "Rejoindre : <https://teams.microsoft.com/l/meetup-join/19%3ameeting_x/0?context=%7b%7d>\nhttps://aide.fr";
        assert_eq!(meeting_link(["Salle 2", teams]).unwrap(), "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x/0?context=%7b%7d");
        assert_eq!(meeting_link(["Voir https://us02web.zoom.us/j/123?pwd=a."]).unwrap(), "https://us02web.zoom.us/j/123?pwd=a");
        assert_eq!(meeting_link(["https://evil.fr/zoom.us http://zoom.us/j/1 https://notzoom.us/j/1"]), None);
    }

    #[tokio::test]
    async fn an_address_that_fails_is_not_repeated_in_the_error() {
        let client = reqwest::Client::new();
        for address in ["http://127.0.0.1:1/private-abc/basic.ics", "file:///etc/private-abc", "private-abc"] {
            let error = format!("{:#}", download(&client, address).await.unwrap_err());
            assert!(!error.contains("private-abc"), "{error}");
        }
    }
}
