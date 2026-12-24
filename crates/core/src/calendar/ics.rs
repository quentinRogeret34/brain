//! Reads calendars in the iCalendar format (RFC 5545), the one of .ics files and of CalDAV.

use super::windows_zones::WINDOWS_ZONES;
use super::{CalendarEvent, Window, meeting_link};
use anyhow::{Result, bail};
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use std::collections::{HashMap, HashSet};

const MAX_OCCURRENCES: u16 = 1_000;

struct Property {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Property {
    fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// A date of a calendar. A floating one has the same hour everywhere, like a whole day: it is kept
/// in UTC and takes the time zone of the reader at the end.
#[derive(Clone, Copy)]
struct Moment {
    at: DateTime<Tz>,
    floating: bool,
}

impl Moment {
    fn with(self, at: DateTime<Tz>) -> Self {
        Self { at, ..self }
    }

    fn millis(self) -> i64 {
        if !self.floating {
            return self.at.timestamp_millis();
        }
        resolve(&Local, self.at.naive_utc()).map_or(self.at.timestamp_millis(), |at| at.timestamp_millis())
    }
}

/// The hour that does not exist when the clocks go forward counts as the one after it.
fn resolve<Z: TimeZone>(zone: &Z, at: NaiveDateTime) -> Option<DateTime<Z>> {
    let found = zone.from_local_datetime(&at).earliest();
    found.or_else(|| zone.from_local_datetime(&(at + Duration::hours(1))).earliest())
}

type Component = Vec<Property>;

/// The events of the calendar that touch the window, one per occurrence. `name` replaces the name
/// that the calendar gives itself.
pub(super) fn events(text: &str, name: Option<&str>, window: Window) -> Result<Vec<CalendarEvent>> {
    if !text.contains("BEGIN:VCALENDAR") {
        bail!("Cette adresse ne donne pas un calendrier au format iCal.");
    }
    let (header, components) = read_components(text);
    let own_name = find(&header, "X-WR-CALNAME").map(|p| unescape(&p.value));
    let calendar = name.map(str::to_string).or(own_name).unwrap_or_default();

    let mut moved: HashMap<&str, HashSet<i64>> = HashMap::new();
    for component in &components {
        if let Some(original) = find(component, "RECURRENCE-ID").and_then(|p| read_moment(p, &p.value)) {
            moved.entry(uid(component)).or_default().insert(original.millis());
        }
    }

    let mut events = Vec::new();
    for component in &components {
        if find(component, "STATUS").is_some_and(|p| p.value.eq_ignore_ascii_case("CANCELLED")) {
            continue;
        }
        let Some(start) = find(component, "DTSTART").and_then(|p| read_moment(p, &p.value)) else { continue };
        let all_day = find(component, "DTSTART").is_some_and(|p| p.value.trim().len() == 8);
        let length = length(component, start, all_day);
        let alone = find(component, "RECURRENCE-ID").is_some();
        let replaced = moved.get(uid(component)).filter(|_| !alone);
        for at in occurrences(component, start, length, window) {
            let starts_at = start.with(at).millis();
            let ends_at = start.with(at + length).millis();
            if !window.contains(starts_at, ends_at) || replaced.is_some_and(|dates| dates.contains(&starts_at)) {
                continue;
            }
            events.push(describe(component, &calendar, starts_at, ends_at, all_day));
        }
    }
    Ok(events)
}

fn describe(component: &Component, calendar: &str, starts_at: i64, ends_at: i64, all_day: bool) -> CalendarEvent {
    let text = |name: &str| find(component, name).map(|p| unescape(&p.value)).unwrap_or_default();
    let title = text("SUMMARY");
    let location = text("LOCATION");
    let links =
        [text("X-GOOGLE-CONFERENCE"), text("X-MICROSOFT-SKYPETEAMSMEETINGURL"), text("URL"), location.clone(), text("DESCRIPTION")];
    let attendees = component
        .iter()
        .filter(|p| p.name == "ATTENDEE" && !matches!(p.param("CUTYPE"), Some("ROOM" | "RESOURCE")))
        .map(|p| p.param("CN").unwrap_or_else(|| p.value.trim_start_matches("mailto:").trim_start_matches("MAILTO:")).to_string())
        .collect();
    CalendarEvent {
        id: format!("{}/{starts_at}", uid(component)),
        connector: String::new(),
        calendar: calendar.to_string(),
        title: if title.is_empty() { "Sans titre".into() } else { title },
        starts_at,
        ends_at,
        all_day,
        join_url: meeting_link(links.iter().map(String::as_str)),
        location,
        attendees,
    }
}

fn length(component: &Component, start: Moment, all_day: bool) -> Duration {
    let end = find(component, "DTEND").and_then(|p| read_moment(p, &p.value)).map(|end| end.at - start.at);
    let duration = || find(component, "DURATION").and_then(|p| read_duration(&p.value));
    let default = if all_day { Duration::days(1) } else { Duration::zero() };
    end.or_else(duration).filter(|length| *length > Duration::zero()).unwrap_or(default)
}

fn occurrences(component: &Component, start: Moment, length: Duration, window: Window) -> Vec<DateTime<Tz>> {
    let mut dates = vec![start.at];
    let rule = find(component, "RRULE").and_then(|p| read_rule(&p.value, start));
    if let Some(rule) = rule {
        // A day of margin on each side: the window is in real time and a floating date is not.
        let from = window.from - length - Duration::days(1);
        let to = window.to + Duration::days(1);
        let zone = start.at.timezone();
        let set = RRuleSet::new(start.at).rrule(rule).after(from.with_timezone(&zone)).before(to.with_timezone(&zone));
        dates.extend(set.all(MAX_OCCURRENCES).dates);
    }
    dates.extend(listed(component, "RDATE").into_iter().map(|moment| moment.at));
    let excluded: HashSet<i64> = listed(component, "EXDATE").into_iter().map(Moment::millis).collect();
    dates.retain(|at| !excluded.contains(&start.with(*at).millis()));
    dates.sort();
    dates.dedup();
    dates
}

fn listed(component: &Component, name: &str) -> Vec<Moment> {
    let values = component.iter().filter(|p| p.name == name).flat_map(|p| p.value.split(',').map(move |value| (p, value)));
    values.filter_map(|(p, value)| read_moment(p, value.split('/').next()?)).collect()
}

/// The library wants the end of the rule in UTC, but calendars also write a day or a local hour.
fn read_rule(rule: &str, start: Moment) -> Option<RRule> {
    let parts: Vec<String> = rule
        .trim()
        .split(';')
        .map(|part| match part.split_once('=') {
            Some(("UNTIL", until)) if !until.ends_with('Z') => {
                let at = match NaiveDate::parse_from_str(until, "%Y%m%d") {
                    Ok(day) => day.and_time(NaiveTime::from_hms_opt(23, 59, 59)?),
                    Err(_) => NaiveDateTime::parse_from_str(until, "%Y%m%dT%H%M%S").ok()?,
                };
                let at = resolve(&start.at.timezone(), at)?.with_timezone(&Utc);
                Some(format!("UNTIL={}", at.format("%Y%m%dT%H%M%SZ")))
            }
            _ => Some(part.to_string()),
        })
        .collect::<Option<_>>()?;
    parts.join(";").parse::<RRule<Unvalidated>>().ok()?.validate(start.at).ok()
}

fn read_moment(property: &Property, value: &str) -> Option<Moment> {
    let value = value.trim();
    if let Ok(day) = NaiveDate::parse_from_str(value, "%Y%m%d") {
        return Some(Moment { at: Tz::UTC.from_utc_datetime(&day.and_time(NaiveTime::MIN)), floating: true });
    }
    let utc = value.strip_suffix('Z');
    let at = NaiveDateTime::parse_from_str(utc.unwrap_or(value), "%Y%m%dT%H%M%S").ok()?;
    let zone = if utc.is_some() { Some(Tz::UTC) } else { property.param("TZID").and_then(read_zone) };
    Some(match zone {
        Some(zone) => Moment { at: resolve(&zone, at)?, floating: false },
        None => Moment { at: Tz::UTC.from_utc_datetime(&at), floating: true },
    })
}

/// "Europe/Paris", "/mozilla.org/20050126_1/Europe/Paris" or "Romance Standard Time".
fn read_zone(name: &str) -> Option<Tz> {
    let name = name.trim();
    let known = WINDOWS_ZONES.iter().find(|(windows, _)| windows.eq_ignore_ascii_case(name)).map_or(name, |(_, zone)| zone);
    let suffixes = std::iter::successors(Some(known), |rest| rest.split_once('/').map(|(_, rest)| rest));
    suffixes.filter_map(|name| name.parse::<chrono_tz::Tz>().ok()).map(Tz::Tz).next()
}

/// "P1D", "PT1H30M" or "P2W".
fn read_duration(value: &str) -> Option<Duration> {
    let mut total = Duration::zero();
    let mut digits = String::new();
    for c in value.trim().trim_start_matches('+').strip_prefix('P')?.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if c == 'T' {
            continue;
        }
        let count: i64 = std::mem::take(&mut digits).parse().ok()?;
        total += match c {
            'W' => Duration::try_weeks(count)?,
            'D' => Duration::try_days(count)?,
            'H' => Duration::try_hours(count)?,
            'M' => Duration::try_minutes(count)?,
            'S' => Duration::try_seconds(count)?,
            _ => return None,
        };
    }
    Some(total)
}

fn find<'a>(component: &'a Component, name: &str) -> Option<&'a Property> {
    component.iter().find(|p| p.name == name)
}

fn uid(component: &Component) -> &str {
    find(component, "UID").map_or("", |p| p.value.trim())
}

/// The properties of the calendar itself, then those of each event.
fn read_components(text: &str) -> (Component, Vec<Component>) {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.to_string()),
        }
    }
    let mut header = Component::new();
    let mut events = Vec::new();
    let mut path: Vec<String> = Vec::new();
    for property in lines.iter().filter_map(|line| read_property(line)) {
        match property.name.as_str() {
            "BEGIN" => {
                path.push(property.value.trim().to_ascii_uppercase());
                if path.last().is_some_and(|name| name == "VEVENT") {
                    events.push(Component::new());
                }
            }
            "END" => {
                path.pop();
            }
            _ => match (path.last().map(String::as_str), events.last_mut()) {
                (Some("VEVENT"), Some(event)) => event.push(property),
                (Some("VCALENDAR"), _) => header.push(property),
                _ => {}
            },
        }
    }
    (header, events)
}

/// `NAME;PARAM=value;PARAM="quoted: value":value`
fn read_property(line: &str) -> Option<Property> {
    let mut quoted = false;
    let mut cuts = Vec::new();
    let mut colon = None;
    for (index, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => cuts.push(index),
            ':' if !quoted => {
                colon = Some(index);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    cuts.push(colon);
    let name = line[..cuts[0]].to_ascii_uppercase();
    let params = cuts
        .windows(2)
        .filter_map(|cut| line[cut[0] + 1..cut[1]].split_once('='))
        .map(|(key, value)| (key.to_ascii_uppercase(), value.trim_matches('"').to_string()))
        .collect();
    Some(Property { name, params, value: line[colon + 1..].to_string() })
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text).unwrap().timestamp_millis()
    }

    fn local(text: &str) -> i64 {
        resolve(&Local, NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()).unwrap().timestamp_millis()
    }

    fn read(body: &str) -> Vec<CalendarEvent> {
        let window = Window::around(DateTime::parse_from_rfc3339("2026-12-24T09:00:00Z").unwrap().to_utc());
        let text = format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Travail\r\n{}\r\nEND:VCALENDAR\r\n", body.trim().replace('\n', "\r\n"));
        events(&text, None, window).unwrap()
    }

    fn starts(body: &str) -> Vec<i64> {
        read(body).iter().map(|event| event.starts_at).collect()
    }

    #[test]
    fn reads_a_meeting_of_google() {
        let events = read(
            "BEGIN:VEVENT
DTSTART:20261228T090000Z
DTEND:20261228T093000Z
UID:abc@google.com
ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=ACCEPTED;CN=\"Durand; Léa\";X-NUM
 -GUESTS=0:mailto:lea@exemple.fr
ATTENDEE;CUTYPE=RESOURCE;CN=Salle 2:mailto:salle@exemple.fr
SUMMARY:Point produit\\, budget
DESCRIPTION:Ordre du jour\\nhttps://exemple.fr
X-GOOGLE-CONFERENCE:https://meet.google.com/abc-defg-hij
BEGIN:VALARM
DESCRIPTION:Rappel
TRIGGER:-P0DT0H10M0S
END:VALARM
END:VEVENT",
        );
        assert_eq!(
            events,
            [CalendarEvent {
                id: format!("abc@google.com/{}", at("2026-12-28T09:00:00Z")),
                connector: String::new(),
                calendar: "Travail".into(),
                title: "Point produit, budget".into(),
                starts_at: at("2026-12-28T09:00:00Z"),
                ends_at: at("2026-12-28T09:30:00Z"),
                all_day: false,
                location: String::new(),
                join_url: Some("https://meet.google.com/abc-defg-hij".into()),
                attendees: vec!["Durand; Léa".into()],
            }]
        );
    }

    #[test]
    fn repeats_with_the_clock_of_outlook_across_the_change_of_hour() {
        let weekly = "BEGIN:VEVENT
UID:w
SUMMARY:Hebdo
DTSTART;TZID=Romance Standard Time:20260302T100000
DTEND;TZID=Romance Standard Time:20260302T110000
RRULE:FREQ=WEEKLY;UNTIL=20270111T090000Z;INTERVAL=1;BYDAY=MO;WKST=MO
EXDATE;TZID=Romance Standard Time:20261228T100000
END:VEVENT
BEGIN:VEVENT
UID:w
SUMMARY:Hebdo déplacé
RECURRENCE-ID;TZID=Romance Standard Time:20270104T100000
DTSTART;TZID=Romance Standard Time:20270105T140000
DTEND;TZID=Romance Standard Time:20270105T150000
END:VEVENT";
        let mut found = starts(weekly);
        found.sort();
        assert_eq!(
            found,
            ["2026-11-30T09:00:00Z", "2026-12-07T09:00:00Z", "2026-12-14T09:00:00Z", "2026-12-21T09:00:00Z", "2027-01-05T13:00:00Z", "2027-01-11T09:00:00Z"].map(at)
        );
        let spring = "BEGIN:VEVENT\nUID:s\nDTSTART;TZID=Europe/Paris:20260101T100000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1\nEND:VEVENT";
        let window = Window { from: DateTime::from_timestamp_millis(at("2026-03-15T00:00:00Z")).unwrap(), to: DateTime::from_timestamp_millis(at("2026-04-15T00:00:00Z")).unwrap() };
        let april = events(&format!("BEGIN:VCALENDAR\n{spring}\nEND:VCALENDAR"), None, window).unwrap();
        assert_eq!(april.iter().map(|e| e.starts_at).collect::<Vec<_>>(), [at("2026-04-01T08:00:00Z")]);
    }

    #[test]
    fn whole_days_start_at_midnight_here() {
        let trip = read("BEGIN:VEVENT\nUID:t\nDTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102\nEND:VEVENT");
        assert_eq!((trip[0].starts_at, trip[0].ends_at, trip[0].all_day), (local("2026-12-30 00:00"), local("2027-01-02 00:00"), true));
        assert_eq!(trip[0].title, "Sans titre");
        let daily = "BEGIN:VEVENT\nUID:d\nDTSTART;VALUE=DATE:20261229\nRRULE:FREQ=DAILY;UNTIL=20261231\nEND:VEVENT";
        assert_eq!(starts(daily), ["2026-12-29 00:00", "2026-12-30 00:00", "2026-12-31 00:00"].map(local));
    }

    #[test]
    fn reads_the_other_ways_to_write_a_date() {
        let one = |date: &str| starts(&format!("BEGIN:VEVENT\nUID:x\nDTSTART{date}\nEND:VEVENT"));
        assert_eq!(one(";TZID=/freeassociation.sourceforge.net/Europe/Paris:20261228T100000"), [at("2026-12-28T09:00:00Z")]);
        assert_eq!(one(";TZID=\"Eastern Standard Time\":20261228T100000"), [at("2026-12-28T15:00:00Z")]);
        assert_eq!(one(":20261228T100000"), [local("2026-12-28 10:00")]);
        assert_eq!(one(";TZID=Customized Time Zone:20261228T100000"), [local("2026-12-28 10:00")]);
        assert!(one(":demain").is_empty());
        let lasting = read("BEGIN:VEVENT\nUID:x\nDTSTART:20261228T100000Z\nDURATION:PT1H30M\nEND:VEVENT");
        assert_eq!(lasting[0].ends_at, at("2026-12-28T11:30:00Z"));
    }

    #[test]
    fn leaves_out_what_is_cancelled_or_far_away() {
        assert!(starts("BEGIN:VEVENT\nUID:c\nSTATUS:CANCELLED\nDTSTART:20261228T100000Z\nEND:VEVENT").is_empty());
        assert!(starts("BEGIN:VEVENT\nUID:p\nDTSTART:20200101T100000Z\nEND:VEVENT").is_empty());
        let skipped = "BEGIN:VEVENT\nUID:r\nDTSTART:20261228T100000Z\nRRULE:FREQ=DAILY;COUNT=3\nEND:VEVENT
BEGIN:VEVENT\nUID:r\nRECURRENCE-ID:20261229T100000Z\nSTATUS:CANCELLED\nDTSTART:20261229T100000Z\nEND:VEVENT";
        assert_eq!(starts(skipped), ["2026-12-28T10:00:00Z", "2026-12-30T10:00:00Z"].map(at));
        assert!(events("<html>Connexion</html>", None, Window::around(Utc::now())).is_err());
    }

    #[test]
    fn every_windows_time_zone_is_known() {
        for (windows, zone) in WINDOWS_ZONES {
            assert!(zone.parse::<chrono_tz::Tz>().is_ok() && read_zone(windows).is_some(), "{windows}");
        }
    }
}
