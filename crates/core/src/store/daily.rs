use super::Store;
use super::items::{ITEM_COLUMNS, Item, row_to_item};
use anyhow::Result;
use crate::reminders::{DailyRitualConfig, extract_open_tasks};
use rusqlite::{OptionalExtension, params};

const DAILY_RITUAL_SETTING: &str = "daily_ritual_config";

impl Store {
    /// The note of `date` (YYYY-MM-DD), created with `title` if missing and restored if trashed.
    pub fn open_daily(&self, date: &str, title: &str) -> Result<Item> {
        let existing = self
            .conn
            .query_row(
                &format!("SELECT {ITEM_COLUMNS} FROM items WHERE daily_date = ?1"),
                [date],
                row_to_item,
            )
            .optional()?;
        if let Some(item) = existing {
            if item.deleted_at.is_some() {
                self.restore_item(&item.id)?;
                return Ok(self.get_item(&item.id)?.unwrap_or(item));
            }
            return Ok(item);
        }
        let mut item = self.create_note(title, "", None)?;
        self.conn.execute(
            "UPDATE items SET kind = 'daily', daily_date = ?2 WHERE id = ?1",
            params![item.id, date],
        )?;
        item.kind = "daily".into();
        item.daily_date = Some(date.into());
        Ok(item)
    }

    /// Appends `line` at the end of the note of `date`.
    pub fn append_to_daily(&self, date: &str, title: &str, line: &str) -> Result<Item> {
        let daily = self.open_daily(date, title)?;
        let current = daily.body.trim_end();
        let body = if current.is_empty() {
            line.to_string()
        } else {
            format!("{current}\n{line}")
        };
        self.update_item(&daily.id, &daily.title, &body)
    }

    pub fn daily_ritual_config(&self) -> Result<DailyRitualConfig> {
        Ok(self.json_setting(DAILY_RITUAL_SETTING).unwrap_or_default())
    }

    pub fn set_daily_ritual_config(&self, cfg: &DailyRitualConfig) -> Result<()> {
        self.set_json_setting(DAILY_RITUAL_SETTING, cfg)
    }

    /// Returns unchecked `- [ ] ...` tasks from the daily note for `date` (YYYY-MM-DD).
    pub fn open_tasks_for_daily(&self, date: &str) -> Result<Vec<String>> {
        let existing: Option<Item> = self
            .conn
            .query_row(
                &format!(
                    "SELECT {ITEM_COLUMNS} FROM items WHERE daily_date = ?1 AND deleted_at IS NULL"
                ),
                [date],
                row_to_item,
            )
            .optional()?;
        Ok(existing
            .map(|item| extract_open_tasks(&item.body))
            .unwrap_or_default())
    }

    /// Opens/creates the daily note for `to_date` and appends unchecked tasks from `from_date`
    /// that aren't already present in `to_date`. Returns `(tomorrow_note, carried_count)`.
    pub fn carry_over_tasks_to_daily(
        &self,
        from_date: &str,
        to_date: &str,
        to_title: &str,
    ) -> Result<(Item, usize)> {
        let tasks = self.open_tasks_for_daily(from_date)?;
        let target = self.open_daily(to_date, to_title)?;
        let to_add: Vec<String> = tasks
            .into_iter()
            .filter(|t| !target.body.contains(t.as_str()))
            .collect();
        if to_add.is_empty() {
            return Ok((target, 0));
        }
        let count = to_add.len();
        let block = to_add.join("\n");
        let current = target.body.trim_end();
        let body = if current.is_empty() {
            format!("## À faire\n{block}")
        } else {
            format!("{current}\n\n{block}")
        };
        let updated = self.update_item(&target.id, &target.title, &body)?;
        Ok((updated, count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::now_ms;

    #[test]
    fn daily_notes_are_unique_per_date_and_collect_captures() {
        let store = Store::open_in_memory().unwrap();
        let first = store.open_daily("2026-12-20", "samedi 20 décembre 2026").unwrap();
        assert_eq!(first.kind, "daily");
        assert_eq!(store.open_daily("2026-12-20", "autre titre").unwrap().id, first.id);
        assert_ne!(store.open_daily("2026-12-21", "dimanche").unwrap().id, first.id);

        store.append_to_daily("2026-12-20", "x", "- 09:00 idée").unwrap();
        let after = store.append_to_daily("2026-12-20", "x", "- 10:30 autre").unwrap();
        assert_eq!(after.body, "- 09:00 idée\n- 10:30 autre");
        assert_eq!(after.title, "samedi 20 décembre 2026");

        store.trash_item(&first.id).unwrap();
        let restored = store.open_daily("2026-12-20", "x").unwrap();
        assert_eq!(restored.id, first.id);
        assert!(restored.deleted_at.is_none());
    }

    #[test]
    fn note_reminder_and_daily_carry_over() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Specs", "Contenu", None).unwrap();
        let future = now_ms() + 7_200_000;
        let rem = store.set_note_reminder(&note.id, future, Some("weekly")).unwrap();
        assert_eq!(rem.source, "note");
        assert_eq!(rem.recurrence.as_deref(), Some("weekly"));

        // Sync snapshot preserves note-level reminders
        let snap = store.export_snapshot("dev-a").unwrap();
        assert_eq!(snap.reminders.len(), 1);
        let store_b = Store::open_in_memory().unwrap();
        store_b.merge_snapshot(&snap, 0).unwrap();
        let b_rems = store_b.list_reminders(false).unwrap();
        assert_eq!(b_rems.len(), 1);
        assert_eq!(b_rems[0].source, "note");

        // Daily carry over copies only unchecked tasks once
        store
            .append_to_daily("2026-12-21", "lundi 21 décembre 2026", "- [ ] Tâche A\n- [x] Tâche faite\n- [ ] Tâche B")
            .unwrap();
        let (tomorrow, count) = store
            .carry_over_tasks_to_daily("2026-12-21", "2026-12-22", "mardi 22 décembre 2026")
            .unwrap();
        assert_eq!(count, 2);
        assert!(tomorrow.body.contains("- [ ] Tâche A"));
        assert!(tomorrow.body.contains("- [ ] Tâche B"));
        assert!(!tomorrow.body.contains("Tâche faite"));

        // Idempotent second call
        let (_, count2) = store
            .carry_over_tasks_to_daily("2026-12-21", "2026-12-22", "mardi 22 décembre 2026")
            .unwrap();
        assert_eq!(count2, 0);
    }
}
