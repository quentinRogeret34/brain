use super::{Store, now_ms};
use super::items::Item;
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

const MAX_REVISIONS_PER_ITEM: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NoteRevision {
    pub id: String,
    pub item_id: String,
    pub title: String,
    pub body: String,
    pub reason: String,
    pub created_at: i64,
}

impl Store {
    /// Snapshots the current title/body of an item, keeping the latest 30 revisions per item.
    pub fn save_revision(&self, item_id: &str, reason: &str) -> Result<NoteRevision> {
        let Some(item) = self.get_item(item_id)? else {
            bail!("note introuvable : {item_id}");
        };
        self.add_revision(item_id, &item.title, &item.body, reason)
    }

    pub(super) fn add_revision(&self, item_id: &str, title: &str, body: &str, reason: &str) -> Result<NoteRevision> {
        let latest: Option<i64> = self.conn.query_row(
            "SELECT MAX(created_at) FROM note_revisions WHERE item_id = ?1",
            [item_id],
            |row| row.get(0),
        )?;
        let created_at = latest.map_or_else(now_ms, |ts| now_ms().max(ts + 1));
        let rev = NoteRevision {
            id: uuid::Uuid::new_v4().to_string(),
            item_id: item_id.into(),
            title: title.into(),
            body: body.into(),
            reason: reason.into(),
            created_at,
        };
        self.conn.execute(
            "INSERT INTO note_revisions (id, item_id, title, body, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![rev.id, rev.item_id, rev.title, rev.body, rev.reason, rev.created_at],
        )?;
        self.conn.execute(
            "DELETE FROM note_revisions
             WHERE item_id = ?1
               AND id NOT IN (
                   SELECT id FROM note_revisions
                   WHERE item_id = ?1
                   ORDER BY created_at DESC, rowid DESC
                   LIMIT ?2
               )",
            params![item_id, MAX_REVISIONS_PER_ITEM],
        )?;
        Ok(rev)
    }

    /// Revisions for an item, newest first.
    pub fn list_revisions(&self, item_id: &str) -> Result<Vec<NoteRevision>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, title, body, reason, created_at
             FROM note_revisions
             WHERE item_id = ?1
             ORDER BY created_at DESC, rowid DESC",
        )?;
        let revisions = stmt
            .query_map([item_id], |row| {
                Ok(NoteRevision {
                    id: row.get(0)?,
                    item_id: row.get(1)?,
                    title: row.get(2)?,
                    body: row.get(3)?,
                    reason: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(revisions)
    }

    /// Snapshots current state as `"Avant restauration"`, then restores the revision's title/body.
    pub fn restore_revision(&self, revision_id: &str) -> Result<Item> {
        let rev: Option<NoteRevision> = self
            .conn
            .query_row(
                "SELECT id, item_id, title, body, reason, created_at
                 FROM note_revisions WHERE id = ?1",
                [revision_id],
                |row| {
                    Ok(NoteRevision {
                        id: row.get(0)?,
                        item_id: row.get(1)?,
                        title: row.get(2)?,
                        body: row.get(3)?,
                        reason: row.get(4)?,
                        created_at: row.get(5)?,
                    })
                },
            )
            .optional()?;
        let Some(rev) = rev else {
            bail!("révision introuvable : {revision_id}");
        };
        self.save_revision(&rev.item_id, "Avant restauration")?;
        self.update_item(&rev.item_id, &rev.title, &rev.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_revisions_snapshot_prune_and_restore() {
        let store = Store::open_in_memory().unwrap();
        let target = store.create_note("Cible", "", None).unwrap();
        let note = store.create_note("Titre V1", "Voir [[Cible]]", None).unwrap();

        let rev1 = store.save_revision(&note.id, "Avant IA").unwrap();
        store.update_item(&note.id, "Titre V2", "Contenu modifié par IA").unwrap();
        assert!(store.backlinks(&target.id).unwrap().is_empty());

        let rev2 = store.save_revision(&note.id, "Après IA").unwrap();
        let revs = store.list_revisions(&note.id).unwrap();
        assert_eq!(revs.len(), 2);
        assert_eq!(revs[0].id, rev2.id);
        assert_eq!(revs[1].id, rev1.id);

        // Restore rev1 -> saves current state as "Avant restauration" and restores V1
        let restored = store.restore_revision(&rev1.id).unwrap();
        assert_eq!(restored.title, "Titre V1");
        assert_eq!(restored.body, "Voir [[Cible]]");
        assert_eq!(store.backlinks(&target.id).unwrap().len(), 1);

        let revs = store.list_revisions(&note.id).unwrap();
        assert_eq!(revs.len(), 3);
        assert_eq!(revs[0].reason, "Avant restauration");
        assert_eq!(revs[0].title, "Titre V2");
        assert_eq!(revs[0].body, "Contenu modifié par IA");

        // Keeps latest 30 per item
        for i in 0..35 {
            store.save_revision(&note.id, &format!("rev-{i}")).unwrap();
        }
        let capped = store.list_revisions(&note.id).unwrap();
        assert_eq!(capped.len(), 30);
        assert_eq!(capped[0].reason, "rev-34");
        assert_eq!(capped[29].reason, "rev-5");

        assert!(store.save_revision("missing", "x").is_err());
        assert!(store.restore_revision("missing").is_err());

        // Deleting item cascades revisions
        store.delete_item(&note.id).unwrap();
        assert!(store.list_revisions(&note.id).unwrap().is_empty());
    }
}
