use super::{Store, now_ms};
use super::items::{ITEM_COLUMNS, Item, row_to_item};
use anyhow::{Result, bail};
use rusqlite::params;

const DAY_MS: i64 = 86_400_000;
const REVIEW_INTERVALS_DAYS: &[i64] = &[1, 3, 7, 21, 60];

impl Store {
    /// Adds the note to spaced repetition, first due the next day, or takes it out.
    pub fn set_review(&self, id: &str, enabled: bool) -> Result<Item> {
        let next = enabled.then(|| now_ms() + DAY_MS);
        self.conn.execute(
            "UPDATE items SET review_count = 0, next_review_at = ?2 WHERE id = ?1",
            params![id, next],
        )?;
        self.touch_item(id)?;
        match self.get_item(id)? {
            Some(item) => Ok(item),
            None => bail!("note introuvable : {id}"),
        }
    }

    /// Notes the user put in spaced repetition that are due, oldest due first.
    pub fn due_for_review(&self, limit: usize) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items
             WHERE deleted_at IS NULL AND next_review_at <= ?1
             ORDER BY next_review_at ASC
             LIMIT ?2"
        ))?;
        let items = stmt
            .query_map(params![now_ms(), limit as i64], row_to_item)?
            .collect::<Result<_, _>>()?;
        Ok(items)
    }

    /// Records a spaced-repetition review with rating `"again"`, `"good"`, or `"easy"`.
    pub fn mark_reviewed(&self, id: &str, rating: &str) -> Result<Item> {
        let Some(mut item) = self.get_item(id)? else {
            bail!("note introuvable : {id}");
        };
        let (new_count, days) = match rating {
            "again" => (0, 1),
            "good" => {
                let next = item.review_count.max(0) + 1;
                let idx = ((next - 1) as usize).min(REVIEW_INTERVALS_DAYS.len() - 1);
                (next, REVIEW_INTERVALS_DAYS[idx])
            }
            "easy" => {
                let next = item.review_count.max(0) + 2;
                let idx = ((next - 1) as usize).min(REVIEW_INTERVALS_DAYS.len() - 1);
                (next, REVIEW_INTERVALS_DAYS[idx])
            }
            _ => bail!("évaluation inconnue : {rating}"),
        };
        let next_review_at = now_ms() + days * DAY_MS;
        self.conn.execute(
            "UPDATE items SET review_count = ?2, next_review_at = ?3 WHERE id = ?1",
            params![id, new_count, next_review_at],
        )?;
        self.touch_item(id)?;
        item = self.get_item(id)?.unwrap_or(item);
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_is_opt_in() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("n", "texte", None).unwrap();
        let before = now_ms();
        let added = store.set_review(&note.id, true).unwrap();
        assert!(added.next_review_at.unwrap() >= before + DAY_MS);
        assert!(added.updated_at > note.updated_at);
        store.mark_reviewed(&note.id, "good").unwrap();
        let removed = store.set_review(&note.id, false).unwrap();
        assert_eq!((removed.next_review_at, removed.review_count), (None, 0));
        assert!(store.set_review("absent", true).is_err());
    }

    #[test]
    fn spaced_repetition_due_order_and_intervals() {
        let store = Store::open_in_memory().unwrap();
        let now = now_ms();

        // Note just added to review: due tomorrow
        let fresh = store.create_note("Fresh", "some content", None).unwrap();
        // Old note that nobody asked to review: not due
        let unasked = store.create_note("Unasked", "body text", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE items SET updated_at = ?2 WHERE id = ?1",
                params![unasked.id, now - 5 * DAY_MS],
            )
            .unwrap();
        // Old note put in review, never reviewed yet: due now - 2d
        let unreviewed = store.create_note("Unreviewed", "body text", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE items SET next_review_at = ?2 WHERE id = ?1",
                params![unreviewed.id, now - 2 * DAY_MS],
            )
            .unwrap();
        // Overdue scheduled note: due at now - 4d (oldest due)
        let overdue = store.create_note("Overdue", "remember me", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE items SET next_review_at = ?2 WHERE id = ?1",
                params![overdue.id, now - 4 * DAY_MS],
            )
            .unwrap();
        // Future scheduled note: not due
        let future = store.create_note("Future", "later", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE items SET next_review_at = ?2 WHERE id = ?1",
                params![future.id, now + 2 * DAY_MS],
            )
            .unwrap();
        // Trashed overdue note: excluded
        let trashed = store.create_note("Trashed", "gone", None).unwrap();
        store
            .conn
            .execute(
                "UPDATE items SET next_review_at = ?2 WHERE id = ?1",
                params![trashed.id, now - 10 * DAY_MS],
            )
            .unwrap();
        store.trash_item(&trashed.id).unwrap();

        let due = store.due_for_review(10).unwrap();
        let due_ids: Vec<&str> = due.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(due_ids, vec![overdue.id.as_str(), unreviewed.id.as_str()]);
        assert_eq!(store.due_for_review(1).unwrap().len(), 1);
        assert!(!due_ids.contains(&fresh.id.as_str()));

        // Progress through "good": [1, 3, 7, 21, 60, 60]
        let expected_days = [1i64, 3, 7, 21, 60, 60];
        for (i, &days) in expected_days.iter().enumerate() {
            let before = now_ms();
            let reviewed = store.mark_reviewed(&unreviewed.id, "good").unwrap();
            assert_eq!(reviewed.review_count, (i + 1) as i64);
            let next = reviewed.next_review_at.unwrap();
            assert!(next >= before + days * DAY_MS - 1_000);
            assert!(next <= now_ms() + days * DAY_MS + 1_000);
        }

        // "again" resets review_count to 0 and schedules +1 day
        let before = now_ms();
        let reset = store.mark_reviewed(&unreviewed.id, "again").unwrap();
        assert_eq!(reset.review_count, 0);
        assert!(reset.next_review_at.unwrap() >= before + DAY_MS - 1_000);
        assert!(reset.next_review_at.unwrap() <= now_ms() + DAY_MS + 1_000);

        // "easy" increments by 2 steps: 0 -> 2 (3 days), 2 -> 4 (21 days)
        let before = now_ms();
        let easy1 = store.mark_reviewed(&unreviewed.id, "easy").unwrap();
        assert_eq!(easy1.review_count, 2);
        assert!(easy1.next_review_at.unwrap() >= before + 3 * DAY_MS - 1_000);

        let before = now_ms();
        let easy2 = store.mark_reviewed(&unreviewed.id, "easy").unwrap();
        assert_eq!(easy2.review_count, 4);
        assert!(easy2.next_review_at.unwrap() >= before + 21 * DAY_MS - 1_000);

        assert!(store.mark_reviewed(&unreviewed.id, "invalid").is_err());
        assert!(store.mark_reviewed("missing-id", "good").is_err());
    }
}
