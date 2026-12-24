use super::{Store, now_ms};
use anyhow::{Result, bail};
use chrono::{DateTime, Local};
use crate::reminders::{AlertKind, Reminder, ScheduledAlert, check_task_line_in_body, format_canonical_tag, next_occurrence, normalize_recurrence, parse_inline_reminders, replace_tag_in_body, upcoming_rituals};
use rusqlite::{OptionalExtension, Row, params};

/// How many occurrences of a recurring alert are scheduled ahead.
const ALERT_OCCURRENCES: usize = 7;

impl Store {
    fn row_to_reminder(row: &Row) -> rusqlite::Result<Reminder> {
        Ok(Reminder {
            id: row.get(0)?,
            item_id: row.get(1)?,
            item_title: row.get(2)?,
            source: row.get(3)?,
            line_index: row.get(4)?,
            line_text: row.get(5)?,
            raw_tag: row.get(6)?,
            remind_at: row.get(7)?,
            recurrence: row.get(8)?,
            status: row.get(9)?,
            snoozed_until: row.get(10)?,
            fired_at: row.get(11)?,
            completed_at: row.get(12)?,
            created_at: row.get(13)?,
            updated_at: row.get(14)?,
        })
    }

    /// Re-indexes `@rappel(...)` / `@remind(...)` inline tags for `item_id` while preserving
    /// `fired_at`, `snoozed_until`, and `status` for untouched tags.
    pub fn sync_inline_reminders(&self, item_id: &str, body: &str) -> Result<()> {
        let parsed = parse_inline_reminders(body);
        let now = now_ms();

        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                    r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                    r.completed_at, r.created_at, r.updated_at
             FROM reminders r
             JOIN items i ON i.id = r.item_id
             WHERE r.item_id = ?1 AND r.source = 'inline'",
        )?;
        let mut existing: Vec<Reminder> = stmt
            .query_map([item_id], Self::row_to_reminder)?
            .collect::<Result<_, _>>()?;
        drop(stmt);

        let mut kept_ids: Vec<String> = Vec::new();

        for tag in parsed {
            let line_text = if tag.line_text.is_empty() {
                "Rappel".to_string()
            } else {
                tag.line_text.clone()
            };

            // Match existing row by raw_tag + line_text first, then raw_tag + line_index, then raw_tag alone.
            let matched_idx = existing
                .iter()
                .position(|e| {
                    e.raw_tag.as_deref() == Some(tag.raw_tag.as_str())
                        && e.line_text == line_text
                })
                .or_else(|| {
                    existing.iter().position(|e| {
                        e.raw_tag.as_deref() == Some(tag.raw_tag.as_str())
                            && e.line_index == Some(tag.line_index as i64)
                    })
                })
                .or_else(|| {
                    existing
                        .iter()
                        .position(|e| e.raw_tag.as_deref() == Some(tag.raw_tag.as_str()))
                });

            if let Some(idx) = matched_idx {
                let old = existing.remove(idx);
                kept_ids.push(old.id.clone());

                let (next_status, next_completed, next_fired) = if tag.is_task && tag.is_done {
                    (
                        "done".to_string(),
                        old.completed_at.or(Some(now)),
                        old.fired_at,
                    )
                } else if (tag.is_task && !tag.is_done && old.status == "done")
                    || old.remind_at != tag.remind_at
                    || old.recurrence != tag.recurrence
                {
                    ("pending".to_string(), None, None)
                } else {
                    (old.status.clone(), old.completed_at, old.fired_at)
                };

                self.conn.execute(
                    "UPDATE reminders
                     SET line_index = ?2, line_text = ?3, raw_tag = ?4, remind_at = ?5,
                         recurrence = ?6, status = ?7, fired_at = ?8, completed_at = ?9, updated_at = ?10
                     WHERE id = ?1",
                    params![
                        old.id,
                        tag.line_index as i64,
                        line_text,
                        tag.raw_tag,
                        tag.remind_at,
                        tag.recurrence,
                        next_status,
                        next_fired,
                        next_completed,
                        now,
                    ],
                )?;
            } else {
                let id = uuid::Uuid::new_v4().to_string();
                let (status, completed_at) = if tag.is_task && tag.is_done {
                    ("done", Some(now))
                } else {
                    ("pending", None)
                };
                self.conn.execute(
                    "INSERT INTO reminders (
                        id, item_id, source, line_index, line_text, raw_tag, remind_at,
                        recurrence, status, snoozed_until, fired_at, completed_at, created_at, updated_at
                     ) VALUES (?1, ?2, 'inline', ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9, ?10, ?10)",
                    params![
                        id,
                        item_id,
                        tag.line_index as i64,
                        line_text,
                        tag.raw_tag,
                        tag.remind_at,
                        tag.recurrence,
                        status,
                        completed_at,
                        now,
                    ],
                )?;
                kept_ids.push(id);
            }
        }

        // Remove stale inline reminders that were deleted from the note body.
        for orphan in existing {
            if !kept_ids.contains(&orphan.id) {
                self.conn
                    .execute("DELETE FROM reminders WHERE id = ?1", [&orphan.id])?;
            }
        }
        Ok(())
    }

    pub fn get_reminder(&self, id: &str) -> Result<Option<Reminder>> {
        Ok(self
            .conn
            .query_row(
                "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                        r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                        r.completed_at, r.created_at, r.updated_at
                 FROM reminders r
                 JOIN items i ON i.id = r.item_id
                 WHERE r.id = ?1",
                [id],
                Self::row_to_reminder,
            )
            .optional()?)
    }

    pub fn list_reminders(&self, include_done: bool) -> Result<Vec<Reminder>> {
        let sql = if include_done {
            "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                    r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                    r.completed_at, r.created_at, r.updated_at
             FROM reminders r
             JOIN items i ON i.id = r.item_id
             WHERE i.deleted_at IS NULL
             ORDER BY r.remind_at ASC"
        } else {
            "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                    r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                    r.completed_at, r.created_at, r.updated_at
             FROM reminders r
             JOIN items i ON i.id = r.item_id
             WHERE i.deleted_at IS NULL AND r.status IN ('pending', 'fired')
             ORDER BY r.remind_at ASC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt
            .query_map([], Self::row_to_reminder)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn reminders_for_item(&self, item_id: &str) -> Result<Vec<Reminder>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                    r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                    r.completed_at, r.created_at, r.updated_at
             FROM reminders r
             JOIN items i ON i.id = r.item_id
             WHERE r.item_id = ?1 AND r.status IN ('pending', 'fired')
             ORDER BY r.remind_at ASC",
        )?;
        let rows = stmt
            .query_map([item_id], Self::row_to_reminder)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn due_reminders_to_fire(&self, now: i64) -> Result<Vec<Reminder>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.item_id, COALESCE(i.title, ''), r.source, r.line_index, r.line_text,
                    r.raw_tag, r.remind_at, r.recurrence, r.status, r.snoozed_until, r.fired_at,
                    r.completed_at, r.created_at, r.updated_at
             FROM reminders r
             JOIN items i ON i.id = r.item_id
             WHERE i.deleted_at IS NULL
               AND r.status = 'pending'
               AND r.fired_at IS NULL
               AND r.remind_at <= ?1
             ORDER BY r.remind_at ASC",
        )?;
        let rows = stmt
            .query_map([now], Self::row_to_reminder)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Alerts to schedule with the system, soonest first. A recurring reminder rings again at each
    /// occurrence until it is completed, since nothing can advance it while the app is suspended.
    pub fn upcoming_alerts(&self, now: DateTime<Local>, limit: usize) -> Result<Vec<ScheduledAlert>> {
        let now_ms = now.timestamp_millis();
        let mut alerts: Vec<ScheduledAlert> = upcoming_rituals(&self.daily_ritual_config()?, now, ALERT_OCCURRENCES)
            .into_iter()
            .map(|at| ScheduledAlert { at, kind: AlertKind::Ritual })
            .collect();
        for reminder in self.list_reminders(false)? {
            let recurrence = reminder.recurrence.as_deref();
            let first = if reminder.remind_at > now_ms {
                Some(reminder.remind_at)
            } else {
                recurrence.and_then(|r| next_occurrence(reminder.remind_at, r, now_ms))
            };
            let times = std::iter::successors(first, |at| recurrence.and_then(|r| next_occurrence(*at, r, *at)));
            alerts.extend(times.take(ALERT_OCCURRENCES).map(|at| ScheduledAlert {
                at,
                kind: AlertKind::Reminder(Box::new(reminder.clone())),
            }));
        }
        alerts.sort_by_key(|alert| alert.at);
        alerts.truncate(limit);
        Ok(alerts)
    }

    pub fn mark_reminder_fired(&self, id: &str) -> Result<()> {
        let now = now_ms();
        self.conn.execute(
            "UPDATE reminders SET status = 'fired', fired_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// Sets or updates a note-level reminder (`source = 'note'`) on `item_id`.
    pub fn set_note_reminder(
        &self,
        item_id: &str,
        remind_at: i64,
        recurrence: Option<&str>,
    ) -> Result<Reminder> {
        let Some(item) = self.get_item(item_id)? else {
            bail!("note introuvable : {item_id}");
        };
        let rec = recurrence.and_then(normalize_recurrence);
        let now = now_ms();
        let line_text = if item.title.trim().is_empty() {
            "Sans titre".to_string()
        } else {
            item.title.clone()
        };

        let existing_id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM reminders WHERE item_id = ?1 AND source = 'note' LIMIT 1",
                [item_id],
                |row| row.get(0),
            )
            .optional()?;

        let id = if let Some(id) = existing_id {
            self.conn.execute(
                "UPDATE reminders
                 SET line_text = ?2, remind_at = ?3, recurrence = ?4, status = 'pending',
                     snoozed_until = NULL, fired_at = NULL, completed_at = NULL, updated_at = ?5
                 WHERE id = ?1",
                params![id, line_text, remind_at, rec, now],
            )?;
            id
        } else {
            let id = uuid::Uuid::new_v4().to_string();
            self.conn.execute(
                "INSERT INTO reminders (
                    id, item_id, source, line_index, line_text, raw_tag, remind_at,
                    recurrence, status, snoozed_until, fired_at, completed_at, created_at, updated_at
                 ) VALUES (?1, ?2, 'note', NULL, ?3, NULL, ?4, ?5, 'pending', NULL, NULL, NULL, ?6, ?6)",
                params![id, item_id, line_text, remind_at, rec, now],
            )?;
            id
        };

        self.get_reminder(&id)?
            .ok_or_else(|| anyhow::anyhow!("rappel introuvable"))
    }

    pub fn clear_note_reminder(&self, item_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM reminders WHERE item_id = ?1 AND source = 'note'",
            [item_id],
        )?;
        Ok(())
    }

    /// Completes a reminder.
    /// - If recurring: advances `remind_at` to the next occurrence (and updates the inline tag in the note).
    /// - If one-shot: marks `done` and checks `- [ ]` to `- [x]` if it's an inline task.
    pub fn complete_reminder(&self, id: &str) -> Result<Option<Reminder>> {
        let Some(rem) = self.get_reminder(id)? else {
            return Ok(None);
        };
        let now = now_ms();

        if let Some(rec) = rem.recurrence.as_deref()
            && let Some(next_at) = next_occurrence(rem.remind_at, rec, now)
        {
            if rem.source == "inline"
                && let Some(old_tag) = rem.raw_tag.as_deref()
                && let Some(item) = self.get_item(&rem.item_id)?
            {
                let new_tag = format_canonical_tag(next_at, Some(rec));
                let idx = rem.line_index.unwrap_or(0).max(0) as usize;
                if let Some(new_body) = replace_tag_in_body(&item.body, idx, old_tag, &new_tag) {
                    self.update_item(&item.id, &item.title, &new_body)?;
                    return Ok(self
                        .reminders_for_item(&item.id)?
                        .into_iter()
                        .find(|r| r.raw_tag.as_deref() == Some(new_tag.as_str())));
                }
            }
            self.conn.execute(
                "UPDATE reminders
                 SET remind_at = ?2, status = 'pending', snoozed_until = NULL,
                     fired_at = NULL, completed_at = NULL, updated_at = ?3
                 WHERE id = ?1",
                params![id, next_at, now],
            )?;
            return self.get_reminder(id);
        }

        // One-shot: mark done & check inline checkbox if present.
        self.conn.execute(
            "UPDATE reminders SET status = 'done', completed_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        if rem.source == "inline"
            && let Some(idx) = rem.line_index
            && let Some(item) = self.get_item(&rem.item_id)?
            && let Some(new_body) = check_task_line_in_body(&item.body, idx.max(0) as usize)
        {
            self.update_item(&item.id, &item.title, &new_body)?;
        }
        self.get_reminder(id)
    }

    /// Snoozes a reminder to `new_remind_at` (epoch ms), updating the inline tag when applicable.
    pub fn snooze_reminder(&self, id: &str, new_remind_at: i64) -> Result<Reminder> {
        let Some(rem) = self.get_reminder(id)? else {
            bail!("rappel introuvable : {id}");
        };
        let now = now_ms();

        if rem.source == "inline"
            && let Some(old_tag) = rem.raw_tag.as_deref()
            && let Some(item) = self.get_item(&rem.item_id)?
        {
            let new_tag = format_canonical_tag(new_remind_at, rem.recurrence.as_deref());
            let idx = rem.line_index.unwrap_or(0).max(0) as usize;
            if let Some(new_body) = replace_tag_in_body(&item.body, idx, old_tag, &new_tag) {
                self.update_item(&item.id, &item.title, &new_body)?;
                if let Some(updated) = self
                    .reminders_for_item(&item.id)?
                    .into_iter()
                    .find(|r| r.raw_tag.as_deref() == Some(new_tag.as_str()))
                {
                    self.conn.execute(
                        "UPDATE reminders SET snoozed_until = ?2, updated_at = ?3 WHERE id = ?1",
                        params![updated.id, new_remind_at, now],
                    )?;
                    return Ok(self.get_reminder(&updated.id)?.unwrap_or(updated));
                }
            }
        }

        self.conn.execute(
            "UPDATE reminders
             SET remind_at = ?2, snoozed_until = ?2, status = 'pending',
                 fired_at = NULL, updated_at = ?3
             WHERE id = ?1",
            params![id, new_remind_at, now],
        )?;
        self.get_reminder(id)?
            .ok_or_else(|| anyhow::anyhow!("rappel introuvable"))
    }

    pub fn dismiss_reminder(&self, id: &str) -> Result<Option<Reminder>> {
        let Some(rem) = self.get_reminder(id)? else {
            return Ok(None);
        };
        if rem.recurrence.is_some() {
            return self.complete_reminder(id);
        }
        let now = now_ms();
        self.conn.execute(
            "UPDATE reminders SET status = 'dismissed', updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        self.get_reminder(id)
    }

    pub fn delete_reminder(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM reminders WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reminders::DailyRitualConfig;

    #[test]
    fn inline_reminders_sync_complete_snooze_and_recur() {
        let store = Store::open_in_memory().unwrap();
        let note = store
            .create_note(
                "Planification",
                "- [ ] Déployer v2 @rappel(2020-01-02 09:00)\n- [ ] Préparer demain @rappel(2020-01-02 18:30 | daily)",
                None,
            )
            .unwrap();

        let rems = store.list_reminders(false).unwrap();
        assert_eq!(rems.len(), 2);
        assert_eq!(rems[0].line_text, "Déployer v2");
        assert_eq!(rems[0].source, "inline");
        assert_eq!(rems[1].recurrence.as_deref(), Some("daily"));

        // Due reminders to fire
        let due = store.due_reminders_to_fire(now_ms()).unwrap();
        assert_eq!(due.len(), 2);
        store.mark_reminder_fired(&due[0].id).unwrap();
        assert_eq!(store.due_reminders_to_fire(now_ms()).unwrap().len(), 1);

        // Editing unrelated text preserves fired_at on untouched reminder
        store
            .update_item(
                &note.id,
                "Planification",
                "Intro\n- [ ] Déployer v2 @rappel(2020-01-02 09:00)\n- [ ] Préparer demain @rappel(2020-01-02 18:30 | daily)",
            )
            .unwrap();
        let still_fired = store.get_reminder(&due[0].id).unwrap().unwrap();
        assert_eq!(still_fired.status, "fired");
        assert_eq!(still_fired.line_index, Some(1));

        // Completing one-shot checks the markdown task automatically
        store.complete_reminder(&due[0].id).unwrap();
        let updated = store.get_item(&note.id).unwrap().unwrap();
        assert!(updated.body.contains("- [x] Déployer v2"));

        // Completing recurring advances date in body and keeps it pending
        let rec_rem = store.list_reminders(false).unwrap().remove(0);
        let advanced = store.complete_reminder(&rec_rem.id).unwrap().unwrap();
        assert!(advanced.remind_at > now_ms());
        assert_eq!(advanced.status, "pending");

        // Snoozing updates both DB and body tag
        let target_ms = now_ms() + 3_600_000;
        let snoozed = store.snooze_reminder(&advanced.id, target_ms).unwrap();
        assert!(snoozed.snoozed_until.is_some());
        let body_after_snooze = store.get_item(&note.id).unwrap().unwrap().body;
        assert!(body_after_snooze.contains("| daily)"));
    }

    #[test]
    fn upcoming_alerts_cover_reminders_recurrences_and_ritual() {
        use chrono::TimeZone;
        let store = Store::open_in_memory().unwrap();
        // Monday 21 December 2026, 19:00: the ritual of the day (18:30) is already over.
        let now = Local.with_ymd_and_hms(2026, 12, 21, 19, 0, 0).unwrap();
        let day = 24 * 3600 * 1000;
        let at = |hours: i64| now.timestamp_millis() + hours * 3600 * 1000;
        let reminders = |store: &Store| -> Vec<(String, i64)> {
            store
                .upcoming_alerts(now, 60)
                .unwrap()
                .into_iter()
                .filter_map(|a| match a.kind {
                    AlertKind::Reminder(r) => Some((r.item_title, a.at)),
                    AlertKind::Ritual => None,
                })
                .collect()
        };

        let once = store.create_note("Une fois", "", None).unwrap();
        let past = store.create_note("Passé", "", None).unwrap();
        let daily = store.create_note("Quotidien", "", None).unwrap();
        store.set_note_reminder(&once.id, at(2), None).unwrap();
        store.set_note_reminder(&past.id, at(-2), None).unwrap();
        store.set_note_reminder(&daily.id, at(-1), Some("daily")).unwrap();

        let planned = reminders(&store);
        assert_eq!(planned[0], ("Une fois".to_string(), at(2)));
        assert!(!planned.iter().any(|(title, _)| title == "Passé"));
        let repeats: Vec<i64> = planned.iter().filter(|(t, _)| t == "Quotidien").map(|(_, at)| *at).collect();
        assert_eq!(repeats, (1..=7).map(|n| at(-1) + n * day).collect::<Vec<_>>());

        let ritual = store.upcoming_alerts(now, 60).unwrap().into_iter().filter(|a| a.kind == AlertKind::Ritual);
        assert_eq!(ritual.map(|a| a.at).next(), Some(now.timestamp_millis() + day - 30 * 60 * 1000));
        assert_eq!(store.upcoming_alerts(now, 3).unwrap().len(), 3);

        store.trash_item(&once.id).unwrap();
        store.clear_note_reminder(&daily.id).unwrap();
        assert!(reminders(&store).is_empty());
        store.set_daily_ritual_config(&DailyRitualConfig { enabled: false, ..Default::default() }).unwrap();
        assert!(store.upcoming_alerts(now, 60).unwrap().is_empty());
    }
}
