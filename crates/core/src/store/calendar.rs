use super::Store;
use crate::calendar::CalendarEvent;
use anyhow::Result;
use rusqlite::{Row, params};
use std::collections::HashSet;

fn row_to_event(row: &Row) -> rusqlite::Result<CalendarEvent> {
    let attendees: String = row.get(9)?;
    Ok(CalendarEvent {
        connector: row.get(0)?,
        id: row.get(1)?,
        calendar: row.get(2)?,
        title: row.get(3)?,
        starts_at: row.get(4)?,
        ends_at: row.get(5)?,
        all_day: row.get(6)?,
        location: row.get(7)?,
        join_url: row.get(8)?,
        attendees: serde_json::from_str(&attendees).unwrap_or_default(),
    })
}

impl Store {
    fn select_events(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<CalendarEvent>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT connector, id, calendar, title, starts_at, ends_at, all_day, location, join_url, attendees
             FROM calendar_events WHERE {filter} ORDER BY starts_at, all_day DESC, title, connector, id"
        ))?;
        Ok(stmt.query_map(values, row_to_event)?.collect::<Result<_, _>>()?)
    }

    /// Returns whether anything changed: most of the time nothing did, and nothing is written.
    pub fn replace_calendar_events(&self, connector: &str, events: &[CalendarEvent]) -> Result<bool> {
        let mut events: Vec<&CalendarEvent> = events.iter().collect();
        events.sort_by(|a, b| (a.starts_at, !a.all_day, &a.title, &a.id).cmp(&(b.starts_at, !b.all_day, &b.title, &b.id)));
        let mut ids = HashSet::new();
        events.retain(|event| ids.insert(&event.id));
        if self.select_events("connector = ?1", [connector])?.iter().eq(events.iter().copied()) {
            return Ok(false);
        }
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM calendar_events WHERE connector = ?1", [connector])?;
        let mut insert = tx.prepare(
            "INSERT INTO calendar_events (connector, id, calendar, title, starts_at, ends_at, all_day, location, join_url, attendees)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        for event in events {
            insert.execute(params![
                connector,
                event.id,
                event.calendar,
                event.title,
                event.starts_at,
                event.ends_at,
                event.all_day,
                event.location,
                event.join_url,
                serde_json::to_string(&event.attendees)?,
            ])?;
        }
        drop(insert);
        tx.commit()?;
        Ok(true)
    }

    /// The events that touch this span. One that two connectors both know is returned once.
    pub fn calendar_events(&self, from: i64, to: i64) -> Result<Vec<CalendarEvent>> {
        let mut events = self.select_events("starts_at < ?2 AND MAX(ends_at, starts_at + 1) > ?1", [from, to])?;
        let mut seen = HashSet::new();
        events.retain(|event| seen.insert((event.starts_at, event.ends_at, event.title.clone())));
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(connector: &str, id: &str, title: &str, starts_at: i64, ends_at: i64) -> CalendarEvent {
        CalendarEvent {
            id: id.into(),
            connector: connector.into(),
            calendar: "Travail".into(),
            title: title.into(),
            starts_at,
            ends_at,
            all_day: false,
            location: String::new(),
            join_url: None,
            attendees: vec!["Léa".into()],
        }
    }

    #[test]
    fn keeps_the_last_answer_of_each_calendar() {
        let store = Store::open_in_memory().unwrap();
        let first = [event("ical", "b", "Déjeuner", 200, 300), event("ical", "a", "Point", 100, 200), event("ical", "a", "Point", 100, 200)];
        assert!(store.replace_calendar_events("ical", &first).unwrap());
        assert!(!store.replace_calendar_events("ical", &first).unwrap());
        store.replace_calendar_events("google_calendar", &[event("google_calendar", "x", "Point", 100, 200)]).unwrap();

        let titles = |from, to| store.calendar_events(from, to).unwrap().into_iter().map(|e| e.title).collect::<Vec<_>>();
        assert_eq!(titles(0, 1_000), ["Point", "Déjeuner"]);
        assert_eq!(titles(200, 1_000), ["Déjeuner"]);
        assert_eq!(titles(0, 100), Vec::<String>::new());
        assert_eq!(store.calendar_events(0, 150).unwrap()[0].attendees, ["Léa"]);

        assert!(store.replace_calendar_events("ical", &[]).unwrap());
        assert_eq!(titles(0, 1_000), ["Point"]);
    }
}
