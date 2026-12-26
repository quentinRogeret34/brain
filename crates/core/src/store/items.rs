use super::{LOCAL_AUTHOR, LOCAL_WORKSPACE, Store, now_ms};
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(super) const ITEM_COLUMNS: &str = "items.id, items.kind, items.title, items.body, items.created_at, \
     items.updated_at, items.board_id, items.deleted_at, items.daily_date, items.pinned_at, \
     items.status, items.private, items.review_count, items.next_review_at";

/// A live note without content, and that nothing else refers to.
pub(super) const BLANK: &str = "items.deleted_at IS NULL
     AND trim(items.body, char(9, 10, 13, 32)) = ''
     AND (items.kind = 'daily' OR trim(items.title) = '')
     AND items.pinned_at IS NULL AND items.status IS NULL
     AND NOT EXISTS (SELECT 1 FROM reminders WHERE item_id = items.id)
     AND NOT EXISTS (SELECT 1 FROM edges WHERE items.id IN (source, target))
     AND NOT EXISTS (SELECT 1 FROM board_nodes WHERE ref_id = items.id)";

pub const STATUSES: &[&str] = &["active", "on_hold", "done", "dropped"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub board_id: Option<String>,
    pub deleted_at: Option<i64>,
    pub daily_date: Option<String>,
    pub pinned_at: Option<i64>,
    pub status: Option<String>,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub review_count: i64,
    #[serde(default)]
    pub next_review_at: Option<i64>,
}

pub struct NoteHead {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
}

impl Item {
    pub fn embedding_text(&self) -> String {
        format!("{}\n\n{}", self.title, self.body).trim().to_string()
    }
}

pub(super) fn row_to_item(row: &Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get(0)?,
        kind: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        board_id: row.get(6)?,
        deleted_at: row.get(7)?,
        daily_date: row.get(8)?,
        pinned_at: row.get(9)?,
        status: row.get(10)?,
        private: row.get::<_, i64>(11)? != 0,
        review_count: row.get(12)?,
        next_review_at: row.get(13)?,
    })
}

impl Store {
    pub(super) fn all_items(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {ITEM_COLUMNS} FROM items"))?;
        let items = stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn create_note(&self, title: &str, body: &str, board_id: Option<&str>) -> Result<Item> {
        let now = now_ms();
        let item = Item {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "note".into(),
            title: title.into(),
            body: body.into(),
            created_at: now,
            updated_at: now,
            board_id: board_id.map(String::from),
            deleted_at: None,
            daily_date: None,
            pinned_at: None,
            status: None,
            private: false,
            review_count: 0,
            next_review_at: None,
        };
        self.atomically(|| {
            self.conn.execute(
                "INSERT INTO items (id, workspace_id, author_id, kind, title, body, created_at, updated_at, board_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item.id,
                    LOCAL_WORKSPACE,
                    LOCAL_AUTHOR,
                    item.kind,
                    item.title,
                    item.body,
                    item.created_at,
                    item.updated_at,
                    item.board_id
                ],
            )?;
            self.index_wiki_links(&item.id, &item.body)?;
            self.sync_inline_reminders(&item.id, &item.body)
        })?;
        Ok(item)
    }

    pub fn get_item(&self, id: &str) -> Result<Option<Item>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {ITEM_COLUMNS} FROM items WHERE id = ?1"),
                [id],
                row_to_item,
            )
            .optional()?)
    }

    pub fn update_item(&self, id: &str, title: &str, body: &str) -> Result<Item> {
        self.atomically(|| {
            let Some(mut item) = self.get_item(id)? else {
                bail!("note introuvable : {id}");
            };
            if item.title == title && item.body == body {
                return Ok(item);
            }
            item.title = title.into();
            item.body = body.into();
            item.updated_at = now_ms().max(item.updated_at + 1);
            self.conn.execute(
                "UPDATE items SET title = ?2, body = ?3, updated_at = ?4 WHERE id = ?1",
                params![id, item.title, item.body, item.updated_at],
            )?;
            self.index_wiki_links(id, body)?;
            self.sync_inline_reminders(id, body)?;
            Ok(item)
        })
    }

    pub fn move_item(&self, id: &str, board_id: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET board_id = ?2 WHERE id = ?1",
            params![id, board_id],
        )?;
        self.touch_item(id)
    }

    /// Marks a metadata change so that sync propagates it. The text is unchanged, so an
    /// up-to-date embedding stays valid and is not requested again.
    pub(super) fn touch_item(&self, id: &str) -> Result<()> {
        let Some(item) = self.get_item(id)? else {
            return Ok(());
        };
        let updated_at = now_ms().max(item.updated_at + 1);
        self.conn.execute(
            "UPDATE items SET updated_at = ?2 WHERE id = ?1",
            params![id, updated_at],
        )?;
        self.conn.execute(
            "UPDATE embeddings SET source_updated_at = ?2 WHERE item_id = ?1 AND source_updated_at = ?3",
            params![id, updated_at, item.updated_at],
        )?;
        Ok(())
    }

    /// Drops a note left empty. One that was never edited is deleted, since sync never
    /// exported it; one emptied after an edit goes to the trash. Returns whether it was dropped.
    pub fn discard_blank_note(&self, id: &str) -> Result<bool> {
        let deleted = self.conn.execute(
            &format!("DELETE FROM items WHERE id = ?1 AND {BLANK} AND items.updated_at = items.created_at"),
            [id],
        )?;
        if deleted > 0 {
            return Ok(true);
        }
        let blank: bool = self.conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM items WHERE id = ?1 AND kind = 'note' AND {BLANK})"),
            [id],
            |row| row.get(0),
        )?;
        if blank {
            self.trash_item(id)?;
        }
        Ok(blank)
    }

    pub fn trash_item(&self, id: &str) -> Result<()> {
        let now = now_ms();
        self.conn.execute(
            "UPDATE items SET deleted_at = ?2, updated_at = MAX(updated_at + 1, ?2) WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    pub fn restore_item(&self, id: &str) -> Result<()> {
        let now = now_ms();
        self.conn.execute(
            "UPDATE items SET deleted_at = NULL, updated_at = MAX(updated_at + 1, ?2) WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    pub fn delete_item(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn empty_trash(&self) -> Result<usize> {
        Ok(self
            .conn
            .execute("DELETE FROM items WHERE deleted_at IS NOT NULL", [])?)
    }

    /// Live items, optionally restricted to one board.
    pub fn list_items(&self, board_id: Option<&str>) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items
             WHERE deleted_at IS NULL AND (?1 IS NULL OR board_id = ?1)
             ORDER BY updated_at DESC"
        ))?;
        let items = stmt.query_map([board_id], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    /// `list_items` without the texts, which are most of its weight.
    pub fn list_items_without_text(&self) -> Result<Vec<Item>> {
        let columns = ITEM_COLUMNS.replace("items.body", "''");
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {columns} FROM items WHERE deleted_at IS NULL ORDER BY updated_at DESC"))?;
        let items = stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn item_texts(&self, ids: &[String]) -> Result<HashMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT id, body FROM items WHERE id IN (SELECT value FROM json_each(?1))")?;
        let texts = stmt
            .query_map([serde_json::to_string(ids)?], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(texts)
    }

    /// The live notes that agents may see, without their text, the last edited first.
    pub fn shared_notes(&self) -> Result<Vec<NoteHead>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, updated_at FROM items WHERE deleted_at IS NULL AND private = 0 ORDER BY updated_at DESC",
        )?;
        let notes = stmt
            .query_map([], |row| Ok(NoteHead { id: row.get(0)?, title: row.get(1)?, updated_at: row.get(2)? }))?
            .collect::<Result<_, _>>()?;
        Ok(notes)
    }

    pub fn count_notes(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM items WHERE deleted_at IS NULL", [], |row| row.get(0))?)
    }

    pub fn list_trash(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC"
        ))?;
        let items = stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn set_pinned(&self, id: &str, pinned: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET pinned_at = ?2 WHERE id = ?1",
            params![id, pinned.then(now_ms)],
        )?;
        self.touch_item(id)
    }

    pub fn set_status(&self, id: &str, status: Option<&str>) -> Result<()> {
        if let Some(value) = status
            && !STATUSES.contains(&value)
        {
            bail!("statut inconnu : {value}");
        }
        self.conn
            .execute("UPDATE items SET status = ?2 WHERE id = ?1", params![id, status])?;
        self.touch_item(id)
    }

    pub fn set_private(&self, id: &str, private: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET private = ?2, updated_at = MAX(updated_at + 1, ?3) WHERE id = ?1",
            params![id, i64::from(private), now_ms()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_update_and_list() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("Idée A", "corps", None).unwrap();
        let b = store.create_note("Idée B", "", None).unwrap();
        store.set_embedding(&a.id, a.updated_at, "m", &[1.0, 0.0]).unwrap();

        let updated = store.update_item(&a.id, "Idée A bis", "corps").unwrap();
        assert!(updated.updated_at > a.updated_at);

        let ids: Vec<String> = store.list_items(None).unwrap().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![a.id.clone(), b.id]);
    }

    #[test]
    fn a_list_without_text_can_be_completed() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("A", "texte A", None).unwrap();
        let b = store.create_note("B", "texte B", None).unwrap();
        store.set_status(&a.id, Some("active")).unwrap();

        let mut items = store.list_items_without_text().unwrap();
        assert!(items.iter().all(|item| item.body.is_empty()));
        let mut texts = store.item_texts(&[a.id, b.id, "absent".into()]).unwrap();
        assert_eq!(texts.len(), 2);
        for item in &mut items {
            item.body = texts.remove(&item.id).unwrap();
        }
        assert_eq!(items, store.list_items(None).unwrap());
    }

    #[test]
    fn a_failed_update_leaves_the_note_as_it_was() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Titre", "Voir [[Avant]]", None).unwrap();
        store.conn.execute_batch("DROP TABLE reminders").unwrap();

        assert!(store.update_item(&note.id, "Autre", "Voir [[Après]]").is_err());
        assert_eq!(store.get_item(&note.id).unwrap().unwrap(), note);
        assert_eq!(store.backlinks_for_title("Avant", None).unwrap().len(), 1);
    }

    #[test]
    fn a_metadata_change_keeps_the_note_searchable() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Recette", "des poireaux", None).unwrap();
        store.set_pinned(&note.id, true).unwrap();
        assert_eq!(store.search_text("poireaux", 5).unwrap()[0].id, note.id);

        store.update_item(&note.id, "Recette", "des carottes").unwrap();
        assert!(store.search_text("poireaux", 5).unwrap().is_empty());
        assert_eq!(store.search_text("carottes", 5).unwrap()[0].id, note.id);
    }

    #[test]
    fn shared_notes_leave_out_private_and_trashed_ones() {
        let store = Store::open_in_memory().unwrap();
        let [open, secret, trashed] = ["Ouverte", "Secrète", "Jetée"].map(|title| store.create_note(title, "", None).unwrap());
        store.set_private(&secret.id, true).unwrap();
        store.trash_item(&trashed.id).unwrap();
        let shared: Vec<String> = store.shared_notes().unwrap().into_iter().map(|note| note.id).collect();
        assert_eq!(shared, [open.id]);
        assert_eq!(store.count_notes().unwrap(), 2);
    }

    #[test]
    fn trashed_items_leave_lists_search_and_links() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("alpha", "", None).unwrap();
        let b = store.create_note("beta", "", None).unwrap();
        store.link(&a.id, &b.id, "manual").unwrap();
        store.set_embedding(&b.id, b.updated_at, "m", &[1.0]).unwrap();

        store.trash_item(&b.id).unwrap();
        assert_eq!(store.list_items(None).unwrap().len(), 1);
        assert_eq!(store.list_trash().unwrap()[0].id, b.id);
        assert!(store.search_text("beta", 10).unwrap().is_empty());
        assert!(store.linked(&a.id).unwrap().is_empty());
        assert!(store.nearest("m", &[1.0], 10, &[]).unwrap().is_empty());

        store.restore_item(&b.id).unwrap();
        assert_eq!(store.linked(&a.id).unwrap()[0].id, b.id);

        store.trash_item(&b.id).unwrap();
        assert_eq!(store.empty_trash().unwrap(), 1);
        assert!(store.get_item(&b.id).unwrap().is_none());
    }

    #[test]
    fn pins_and_statuses() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("a", "", None).unwrap();
        store.set_pinned(&a.id, true).unwrap();
        store.set_status(&a.id, Some("on_hold")).unwrap();
        let item = store.get_item(&a.id).unwrap().unwrap();
        assert!(item.pinned_at.is_some());
        assert_eq!(item.status.as_deref(), Some("on_hold"));
        assert!(store.set_status(&a.id, Some("nope")).is_err());
        store.set_pinned(&a.id, false).unwrap();
        store.set_status(&a.id, None).unwrap();
        let item = store.get_item(&a.id).unwrap().unwrap();
        assert!(item.pinned_at.is_none() && item.status.is_none());
    }

    #[test]
    fn metadata_changes_sync_and_keep_the_embedding() {
        let a = Store::open_in_memory().unwrap();
        let b = Store::open_in_memory().unwrap();
        let board = a.create_board("Perso").unwrap();
        let note = a.create_note("n", "texte", None).unwrap();
        let reviewed = a.create_note("r", "texte", None).unwrap();
        a.set_embedding(&note.id, note.updated_at, "m", &[1.0]).unwrap();
        a.set_embedding(&reviewed.id, reviewed.updated_at, "m", &[1.0]).unwrap();
        b.merge_snapshot(&a.export_snapshot("a").unwrap(), 0).unwrap();

        a.move_item(&note.id, Some(&board.id)).unwrap();
        a.set_pinned(&note.id, true).unwrap();
        a.set_status(&note.id, Some(STATUSES[0])).unwrap();
        a.mark_reviewed(&reviewed.id, "good").unwrap();
        assert!(a.items_missing_embedding("m").unwrap().is_empty());

        b.merge_snapshot(&a.export_snapshot("a").unwrap(), 0).unwrap();
        let received = b.get_item(&note.id).unwrap().unwrap();
        assert_eq!(received.board_id.as_deref(), Some(board.id.as_str()));
        assert!(received.pinned_at.is_some());
        assert_eq!(received.status.as_deref(), Some(STATUSES[0]));
        assert_eq!(b.get_item(&reviewed.id).unwrap().unwrap().review_count, 1);
    }

    #[test]
    fn metadata_change_does_not_refresh_a_stale_embedding() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("n", "avant", None).unwrap();
        store.set_embedding(&note.id, note.updated_at, "m", &[1.0]).unwrap();
        store.update_item(&note.id, "n", "après").unwrap();
        store.set_pinned(&note.id, true).unwrap();
        assert_eq!(store.items_missing_embedding("m").unwrap().len(), 1);
    }

    #[test]
    fn blank_notes_are_discarded_and_never_exported() {
        let store = Store::open_in_memory().unwrap();
        let untouched = store.create_note("", "", None).unwrap();
        let daily = store.open_daily("2026-12-21", "lundi 21 décembre").unwrap();
        assert!(store.export_snapshot("a").unwrap().items.is_empty());
        assert!(store.discard_blank_note(&untouched.id).unwrap());
        assert!(store.discard_blank_note(&daily.id).unwrap());
        assert!(store.list_items(None).unwrap().is_empty());
        assert!(store.list_trash().unwrap().is_empty());

        let emptied = store.create_note("", "", None).unwrap();
        store.update_item(&emptied.id, "", "brouillon").unwrap();
        store.update_item(&emptied.id, "", " \n").unwrap();
        assert!(store.discard_blank_note(&emptied.id).unwrap());
        assert_eq!(store.list_trash().unwrap()[0].id, emptied.id);
        assert!(!store.discard_blank_note(&emptied.id).unwrap());
    }

    #[test]
    fn notes_with_content_or_references_are_not_discarded() {
        let store = Store::open_in_memory().unwrap();
        let titled = store.create_note("Titre", "", None).unwrap();
        let written = store.create_note("", "texte", None).unwrap();
        let pinned = store.create_note("", "", None).unwrap();
        store.set_pinned(&pinned.id, true).unwrap();
        let linked = store.create_note("", "", None).unwrap();
        store.link(&linked.id, &titled.id, "manual").unwrap();
        for item in [&titled, &written, &pinned, &linked] {
            assert!(!store.discard_blank_note(&item.id).unwrap());
        }
        assert_eq!(store.export_snapshot("a").unwrap().items.len(), 4);
    }

    #[test]
    fn private_flag_toggles_and_bumps_updated_at() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Journal intime", "secret", None).unwrap();
        assert!(!note.private);

        store.set_private(&note.id, true).unwrap();
        let locked = store.get_item(&note.id).unwrap().unwrap();
        assert!(locked.private);
        assert!(locked.updated_at > note.updated_at);

        store.set_private(&note.id, false).unwrap();
        let unlocked = store.get_item(&note.id).unwrap().unwrap();
        assert!(!unlocked.private);
        assert!(unlocked.updated_at > locked.updated_at);
    }
}
