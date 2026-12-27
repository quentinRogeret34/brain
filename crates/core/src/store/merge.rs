use super::boards::{Board, BoardNode};
use super::drawings::Drawing;
use super::items::Item;
use super::snapshot::{SyncDeletion, SyncEdge, SyncSnapshot};
use super::{LOCAL_AUTHOR, LOCAL_WORKSPACE, Store, ordered_pair};
use crate::reminders::SyncReminder;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MergeReport {
    pub boards_merged: usize,
    pub items_merged: usize,
    pub edges_merged: usize,
    pub nodes_merged: usize,
    pub drawings_merged: usize,
}

impl Store {
    /// Merges a backup file. Unlike a sync, it brings back what was deleted since, on every device:
    /// a restored note counts as changed after its deletion.
    pub fn import_backup(&self, backup: &SyncSnapshot) -> Result<MergeReport> {
        let mut backup = backup.clone();
        backup.deletions.clear();
        for item in &mut backup.items {
            if let Some(version) = self.deleted_version(&item.id)? {
                item.updated_at = item.updated_at.max(version + 1);
            }
        }
        for board in &mut backup.boards {
            if let Some(version) = self.deleted_version(&board.id)? {
                board.updated_at = board.updated_at.max(version + 1);
            }
        }
        self.restore_backup_files(&backup.files)?;
        self.merge_snapshot(&backup, 0)
    }

    fn deleted_version(&self, id: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row("SELECT version FROM deletions WHERE id = ?1", [id], |row| row.get(0))
            .optional()?)
    }

    /// Merges a remote snapshot into this store using Last-Write-Wins (LWW) on `updated_at`.
    /// When a note changed on both sides after `last_sync`, the version that loses is kept as a revision.
    pub fn merge_snapshot(&self, remote: &SyncSnapshot, last_sync: i64) -> Result<MergeReport> {
        let tx = self.conn.unchecked_transaction()?;
        // Deletions first, so that nothing below brings a deleted note or board back. Boards come before the notes
        // they hold, and notes before what refers to them.
        let (items_deleted, boards_deleted) = self.merge_deletions(&remote.deletions)?;
        let boards_merged = self.merge_boards(&remote.boards)?;
        let merged_items = self.merge_items(&remote.items, last_sync)?;
        let report = MergeReport {
            boards_merged: boards_merged + boards_deleted,
            items_merged: merged_items.len() + items_deleted,
            edges_merged: self.merge_edges(&remote.edges)?,
            nodes_merged: self.merge_nodes(&remote.board_nodes)?,
            drawings_merged: self.merge_drawings(&remote.drawings)?,
        };
        self.merge_reminders(&remote.reminders)?;
        tx.commit()?;
        for item in merged_items {
            let _ = self.sync_inline_reminders(&item.id, &item.body);
        }
        Ok(report)
    }

    /// `exists("items", "id = ?1", [id])`
    fn exists(&self, table: &str, condition: &str, params: impl rusqlite::Params) -> Result<bool> {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE {condition})");
        Ok(self.conn.prepare_cached(&sql)?.query_row(params, |row| row.get(0))?)
    }

    fn deleted_after(&self, id: &str, updated_at: i64) -> Result<bool> {
        Ok(self.deleted_version(id)?.is_some_and(|version| version >= updated_at))
    }

    /// How many notes, then boards, are gone.
    fn merge_deletions(&self, deletions: &[SyncDeletion]) -> Result<(usize, usize)> {
        let (mut items, mut boards) = (0, 0);
        for deletion in deletions {
            let known = params![deletion.id, deletion.version];
            items += self.conn.execute("DELETE FROM items WHERE id = ?1 AND updated_at <= ?2", known)?;
            boards += self.conn.execute("DELETE FROM boards WHERE id = ?1 AND updated_at <= ?2", known)?;
            self.conn.execute(
                "INSERT INTO deletions (id, version) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET version = MAX(version, excluded.version)",
                known,
            )?;
        }
        Ok((items, boards))
    }

    fn merge_boards(&self, boards: &[Board]) -> Result<usize> {
        let mut merged = HashSet::new();
        for board in boards {
            if self.deleted_after(&board.id, board.updated_at)? {
                continue;
            }
            let changed = self.conn.execute(
                "INSERT INTO boards (id, workspace_id, name, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, updated_at = excluded.updated_at
                 WHERE excluded.updated_at > boards.updated_at",
                params![board.id, LOCAL_WORKSPACE, board.name, board.created_at, board.updated_at],
            )?;
            if changed > 0 {
                merged.insert(board.id.as_str());
            }
        }
        // Parents come second, since a board can be listed before the one that holds it. At equal
        // dates a missing parent is filled in: an older version may have dropped it on the way.
        for board in boards {
            let Some(parent) = board.parent_id.as_deref() else {
                continue;
            };
            let changed = self.conn.execute(
                "UPDATE boards SET parent_id = (SELECT id FROM boards WHERE id = ?2)
                 WHERE id = ?1 AND (?3 OR (updated_at = ?4 AND parent_id IS NULL))
                   AND parent_id IS NOT (SELECT id FROM boards WHERE id = ?2)",
                params![board.id, parent, merged.contains(board.id.as_str()), board.updated_at],
            )?;
            if changed > 0 {
                merged.insert(board.id.as_str());
            }
        }
        self.cut_board_loops(boards)?;
        Ok(merged.len())
    }

    /// Two devices can each move one board into the other. Cutting at the smallest id makes
    /// both of them settle on the same tree.
    fn cut_board_loops(&self, boards: &[Board]) -> Result<()> {
        let mut ids: Vec<&str> = boards.iter().map(|board| board.id.as_str()).collect();
        ids.sort_unstable();
        for id in ids {
            let looped: bool = self.conn.query_row(
                "WITH RECURSIVE up(id) AS (
                     SELECT parent_id FROM boards WHERE id = ?1
                     UNION SELECT boards.parent_id FROM boards JOIN up ON boards.id = up.id
                 ) SELECT EXISTS (SELECT 1 FROM up WHERE id = ?1)",
                [id],
                |row| row.get(0),
            )?;
            if looped {
                self.conn.execute("UPDATE boards SET parent_id = NULL WHERE id = ?1", [id])?;
            }
        }
        Ok(())
    }

    /// The remote notes that replaced the local ones, or were missing here.
    fn merge_items<'a>(&self, items: &'a [Item], last_sync: i64) -> Result<Vec<&'a Item>> {
        let mut merged = Vec::new();
        for item in items {
            if self.deleted_after(&item.id, item.updated_at)? {
                continue;
            }
            let local: Option<(i64, bool)> = self
                .conn
                .prepare_cached("SELECT updated_at, title = ?2 AND body = ?3 FROM items WHERE id = ?1")?
                .query_row([&item.id, &item.title, &item.body], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            match local {
                Some((local_ts, same_text)) if item.updated_at <= local_ts => {
                    if !same_text && item.updated_at > last_sync {
                        self.keep_losing_version(item)?;
                    }
                }
                _ => {
                    if local.is_some_and(|(local_ts, same_text)| !same_text && local_ts > last_sync) {
                        self.save_revision(&item.id, "Avant synchronisation")?;
                    }
                    self.write_merged_item(item)?;
                    merged.push(item);
                }
            }
        }
        Ok(merged)
    }

    fn keep_losing_version(&self, item: &Item) -> Result<()> {
        let kept = "item_id = ?1 AND title = ?2 AND body = ?3";
        if !self.exists("note_revisions", kept, [&item.id, &item.title, &item.body])? {
            self.add_revision(&item.id, &item.title, &item.body, "Version d'un autre appareil")?;
        }
        Ok(())
    }

    fn write_merged_item(&self, item: &Item) -> Result<()> {
        let board_id = match &item.board_id {
            Some(id) if self.exists("boards", "id = ?1", [id])? => Some(id),
            _ => None,
        };
        let daily_date = match &item.daily_date {
            Some(date) if !self.exists("items", "daily_date = ?1 AND id != ?2", [date, &item.id])? => Some(date),
            _ => None,
        };
        self.conn.execute(
            "INSERT INTO items (
                 id, workspace_id, author_id, kind, title, body, created_at, updated_at,
                 board_id, deleted_at, daily_date, pinned_at, status, private, review_count, next_review_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(id) DO UPDATE SET
                 kind = excluded.kind, title = excluded.title, body = excluded.body,
                 created_at = excluded.created_at, updated_at = excluded.updated_at,
                 board_id = excluded.board_id, deleted_at = excluded.deleted_at,
                 daily_date = excluded.daily_date, pinned_at = excluded.pinned_at,
                 status = excluded.status, private = excluded.private,
                 review_count = excluded.review_count, next_review_at = excluded.next_review_at",
            params![
                item.id,
                LOCAL_WORKSPACE,
                LOCAL_AUTHOR,
                item.kind,
                item.title,
                item.body,
                item.created_at,
                item.updated_at,
                board_id,
                item.deleted_at,
                daily_date,
                item.pinned_at,
                item.status,
                i64::from(item.private),
                item.review_count,
                item.next_review_at
            ],
        )?;
        self.index_wiki_links(&item.id, &item.body)
    }

    fn merge_edges(&self, edges: &[SyncEdge]) -> Result<usize> {
        let mut merged = 0;
        for edge in edges.iter().filter(|edge| edge.source != edge.target) {
            let (source, target) = ordered_pair(&edge.source, &edge.target);
            if !self.exists("items", "id = ?1", [source])? || !self.exists("items", "id = ?1", [target])? {
                continue;
            }
            merged += self.conn.execute(
                "INSERT OR IGNORE INTO edges (source, target, kind, workspace_id, author_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![source, target, edge.kind, LOCAL_WORKSPACE, LOCAL_AUTHOR, edge.created_at],
            )?;
        }
        Ok(merged)
    }

    fn merge_nodes(&self, nodes: &[BoardNode]) -> Result<usize> {
        let mut merged = 0;
        for node in nodes {
            let known = ["note", "section", "board", "drawing"].contains(&node.kind.as_str());
            if !known || !self.exists("boards", "id = ?1", [&node.board_id])? {
                continue;
            }
            merged += self.conn.execute(
                "INSERT OR IGNORE INTO board_nodes (id, board_id, kind, ref_id, title, x, y, w, h)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    node.id,
                    node.board_id,
                    node.kind,
                    node.ref_id,
                    node.title,
                    node.x,
                    node.y,
                    node.w,
                    node.h
                ],
            )?;
        }
        Ok(merged)
    }

    fn merge_drawings(&self, drawings: &[Drawing]) -> Result<usize> {
        let mut merged = 0;
        for drawing in drawings {
            merged += self.conn.execute(
                "INSERT INTO drawings (id, title, scene, svg, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                     title = excluded.title, scene = excluded.scene, svg = excluded.svg,
                     updated_at = excluded.updated_at
                 WHERE excluded.updated_at > drawings.updated_at",
                params![drawing.id, drawing.title, drawing.scene, drawing.svg, drawing.updated_at],
            )?;
        }
        Ok(merged)
    }

    /// The reminders set on a whole note. Those written in its text come with the text.
    fn merge_reminders(&self, reminders: &[SyncReminder]) -> Result<()> {
        for reminder in reminders {
            self.conn.execute(
                "INSERT INTO reminders (
                     id, item_id, source, line_index, line_text, raw_tag, remind_at,
                     recurrence, status, snoozed_until, fired_at, completed_at, created_at, updated_at
                 ) SELECT ?1, id, 'note', NULL, title, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
                   FROM items WHERE id = ?2
                 ON CONFLICT(id) DO UPDATE SET
                     line_text = excluded.line_text, remind_at = excluded.remind_at,
                     recurrence = excluded.recurrence, status = excluded.status,
                     snoozed_until = excluded.snoozed_until, fired_at = excluded.fired_at,
                     completed_at = excluded.completed_at, updated_at = excluded.updated_at
                 WHERE excluded.updated_at > reminders.updated_at",
                params![
                    reminder.id,
                    reminder.item_id,
                    reminder.remind_at,
                    reminder.recurrence,
                    reminder.status,
                    reminder.snoozed_until,
                    reminder.fired_at,
                    reminder.completed_at,
                    reminder.created_at,
                    reminder.updated_at,
                ],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::boards::tests::parent_of;
    use super::super::now_ms;
    use super::*;

    #[test]
    fn a_note_changed_on_two_devices_keeps_the_version_that_loses() {
        let mac = Store::open_in_memory().unwrap();
        let phone = Store::open_in_memory().unwrap();
        let note = mac.create_note("Plan", "commun", None).unwrap();
        phone.merge_snapshot(&mac.export_snapshot("mac").unwrap(), 0).unwrap();
        let last_sync = note.updated_at;

        mac.update_item(&note.id, "Plan", "écrit sur le Mac").unwrap();
        phone.update_item(&note.id, "Plan", "écrit").unwrap();
        let newest = phone.update_item(&note.id, "Plan", "écrit sur le téléphone").unwrap();
        let (from_mac, from_phone) = (mac.export_snapshot("mac").unwrap(), phone.export_snapshot("phone").unwrap());
        mac.merge_snapshot(&from_phone, last_sync).unwrap();
        phone.merge_snapshot(&from_mac, last_sync).unwrap();
        phone.merge_snapshot(&from_mac, last_sync).unwrap();
        for (store, reason) in [(&mac, "Avant synchronisation"), (&phone, "Version d'un autre appareil")] {
            assert_eq!(store.get_item(&note.id).unwrap().unwrap().body, "écrit sur le téléphone");
            let kept: Vec<(String, String)> =
                store.list_revisions(&note.id).unwrap().into_iter().map(|r| (r.reason, r.body)).collect();
            assert_eq!(kept, [(reason.to_string(), "écrit sur le Mac".to_string())]);
        }

        phone.update_item(&note.id, "Plan", "suite").unwrap();
        mac.merge_snapshot(&phone.export_snapshot("phone").unwrap(), newest.updated_at).unwrap();
        assert_eq!(mac.get_item(&note.id).unwrap().unwrap().body, "suite");
        assert_eq!(mac.list_revisions(&note.id).unwrap().len(), 1);
    }

    #[test]
    fn synced_devices_export_the_same_content() {
        let mac = Store::open_in_memory().unwrap();
        let phone = Store::open_in_memory().unwrap();
        for (store, name) in [(&mac, "mac"), (&phone, "phone")] {
            for n in 0..5 {
                let board = store.create_board(&format!("{name} {n}")).unwrap().id;
                store.create_note(&format!("{name} {n}"), "corps", Some(&board)).unwrap();
            }
        }
        phone.merge_snapshot(&mac.export_snapshot("x").unwrap(), 0).unwrap();
        mac.merge_snapshot(&phone.export_snapshot("x").unwrap(), 0).unwrap();
        let mut from_mac = mac.export_snapshot("x").unwrap();
        let from_phone = phone.export_snapshot("x").unwrap();
        from_mac.exported_at = from_phone.exported_at;
        assert_eq!(from_mac, from_phone);
    }

    #[test]
    fn deletions_sync_instead_of_coming_back() {
        let mac = Store::open_in_memory().unwrap();
        let phone = Store::open_in_memory().unwrap();
        let sync = |from: &Store, to: &Store| to.merge_snapshot(&from.export_snapshot("x").unwrap(), 0).unwrap();
        let count = |store: &Store| store.list_items(None).unwrap().len() + store.list_trash().unwrap().len();

        let board = mac.create_board("Projet").unwrap().id;
        let [gone, edited] = ["Partie", "Modifiée"].map(|title| mac.create_note(title, "", Some(&board)).unwrap().id);
        sync(&mac, &phone);
        let backup = mac.export_snapshot("backup").unwrap();
        mac.trash_item(&gone).unwrap();
        mac.trash_item(&edited).unwrap();
        sync(&mac, &phone);

        mac.empty_trash().unwrap();
        mac.delete_board(&board).unwrap();
        sync(&phone, &mac);
        assert_eq!(count(&mac), 0);
        assert!(mac.list_boards().unwrap().is_empty());

        phone.restore_item(&edited).unwrap();
        sync(&mac, &phone);
        assert!(phone.get_item(&gone).unwrap().is_none());
        assert!(phone.list_boards().unwrap().is_empty());
        sync(&phone, &mac);
        assert_eq!(mac.list_items(None).unwrap()[0].id, edited);
        assert_eq!(count(&mac), 1);

        mac.import_backup(&backup).unwrap();
        assert!(mac.get_item(&gone).unwrap().is_some());
        assert_eq!(mac.list_boards().unwrap().len(), 1);
        sync(&phone, &mac);
        sync(&mac, &phone);
        assert!(mac.get_item(&gone).unwrap().is_some());
        assert!(phone.get_item(&gone).unwrap().is_some());
    }

    #[test]
    fn nested_boards_sync() {
        let a = Store::open_in_memory().unwrap();
        let b = Store::open_in_memory().unwrap();
        // Listed by name: the child comes before its parent in the snapshot.
        let parent = a.create_board("Z parent").unwrap().id;
        let child = a.create_board("A enfant").unwrap().id;
        a.move_board(&child, Some(&parent)).unwrap();
        let sync = |from: &Store, to: &Store| to.merge_snapshot(&from.export_snapshot("x").unwrap(), 0).unwrap().boards_merged;
        assert_eq!(sync(&a, &b), 2);
        assert_eq!(parent_of(&b, &child), Some(parent.clone()));
        assert_eq!(sync(&a, &b), 0);

        let mut old = b.export_snapshot("b").unwrap();
        for board in &mut old.boards {
            board.parent_id = None;
            board.name.push_str(" bis");
            board.updated_at = now_ms() + 1_000;
        }
        a.merge_snapshot(&old, 0).unwrap();
        assert_eq!(parent_of(&a, &child), Some(parent.clone()));
        let fresh = Store::open_in_memory().unwrap();
        fresh.merge_snapshot(&old, 0).unwrap();
        assert_eq!(parent_of(&fresh, &child), None);
        sync(&a, &fresh);
        assert_eq!(parent_of(&fresh, &child), Some(parent.clone()));

        a.move_board(&child, None).unwrap();
        sync(&a, &b);
        assert_eq!(parent_of(&b, &child), None);

        a.move_board(&child, Some(&parent)).unwrap();
        b.move_board(&parent, Some(&child)).unwrap();
        for _ in 0..2 {
            sync(&a, &b);
            sync(&b, &a);
        }
        for id in [&parent, &child] {
            assert_eq!(parent_of(&a, id), parent_of(&b, id));
        }
        assert!(parent_of(&a, &parent).is_none() || parent_of(&a, &child).is_none());
    }

    #[test]
    fn board_renames_sync_and_the_latest_wins() {
        let a = Store::open_in_memory().unwrap();
        let b = Store::open_in_memory().unwrap();
        let board = a.create_board("Projet").unwrap();
        b.merge_snapshot(&a.export_snapshot("a").unwrap(), 0).unwrap();
        let old = b.export_snapshot("b").unwrap();

        assert!(a.rename_board(&board.id, "  ").is_err());
        assert!(a.rename_board("absent", "x").is_err());
        a.rename_board(&board.id, " Produit ").unwrap();
        assert_eq!(a.merge_snapshot(&old, 0).unwrap().boards_merged, 0);
        assert_eq!(b.merge_snapshot(&a.export_snapshot("a").unwrap(), 0).unwrap().boards_merged, 1);
        assert_eq!(b.list_boards().unwrap()[0].name, "Produit");
        assert_eq!(a.list_boards().unwrap()[0].name, "Produit");
    }

    #[test]
    fn sync_snapshot_export_and_lww_merge() {
        let device_a = Store::open_in_memory().unwrap();
        let device_b = Store::open_in_memory().unwrap();

        // Populate Device A
        let board = device_a.create_board("Projet").unwrap();
        let n1 = device_a
            .create_note("Architecture", "Voir [[Roadmap]]", Some(&board.id))
            .unwrap();
        let n2 = device_a
            .create_note("Roadmap", "Étape 1", Some(&board.id))
            .unwrap();
        let trashed = device_a.create_note("Brouillon", "à supprimer", None).unwrap();
        device_a.trash_item(&trashed.id).unwrap();
        device_a.set_private(&n1.id, true).unwrap();
        device_a.mark_reviewed(&n2.id, "good").unwrap();
        device_a.link(&n1.id, &n2.id, "manual").unwrap();

        let node = BoardNode {
            id: "node-1".into(),
            board_id: board.id.clone(),
            kind: "note".into(),
            ref_id: Some(n1.id.clone()),
            title: None,
            x: 10.0,
            y: 20.0,
            w: 240.0,
            h: 160.0,
        };
        device_a.save_board_node(&node).unwrap();

        let drawing = device_a.create_drawing("Diagramme").unwrap();
        device_a
            .save_drawing(&drawing.id, "Diagramme v1", r#"{"elements":[]}"#, "<svg>1</svg>")
            .unwrap();

        // Export and verify JSON roundtrip
        let snap_a = device_a.export_snapshot("dev-a").unwrap();
        assert_eq!(snap_a.version, 1);
        assert_eq!(snap_a.device_id, "dev-a");
        assert_eq!(snap_a.boards.len(), 1);
        assert_eq!(snap_a.items.len(), 3); // includes trashed
        assert_eq!(snap_a.edges.len(), 1);
        assert_eq!(snap_a.board_nodes.len(), 1);
        assert_eq!(snap_a.drawings.len(), 1);

        let json = serde_json::to_string(&snap_a).unwrap();
        let decoded: SyncSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snap_a);

        // Merge into empty Device B
        let report1 = device_b.merge_snapshot(&decoded, 0).unwrap();
        assert_eq!(
            report1,
            MergeReport {
                boards_merged: 1,
                items_merged: 3,
                edges_merged: 1,
                nodes_merged: 1,
                drawings_merged: 1,
            }
        );

        // Verify synced fields + wiki links + trashed item + drawing
        let b_n1 = device_b.get_item(&n1.id).unwrap().unwrap();
        assert!(b_n1.private);
        let b_n2 = device_b.get_item(&n2.id).unwrap().unwrap();
        assert_eq!(b_n2.review_count, 1);
        assert!(b_n2.next_review_at.is_some());
        assert_eq!(device_b.backlinks(&n2.id).unwrap()[0].id, n1.id);
        assert_eq!(device_b.linked(&n1.id).unwrap()[0].id, n2.id);
        assert_eq!(device_b.list_trash().unwrap()[0].id, trashed.id);
        assert_eq!(device_b.list_board_nodes(&board.id).unwrap(), vec![node]);
        assert_eq!(device_b.get_drawing(&drawing.id).unwrap().unwrap().title, "Diagramme v1");

        // Re-merging identical snapshot is a no-op
        let report_noop = device_b.merge_snapshot(&decoded, 0).unwrap();
        assert_eq!(report_noop, MergeReport::default());

        // LWW test: Device B edits n1 (making it newer than A), Device A edits n2 + drawing (making them newer than B)
        device_b
            .update_item(&n1.id, "Architecture B", "Modifié sur B")
            .unwrap();
        // Force n1 on B to have an even higher updated_at, and n2 + drawing on A to be newer than B
        device_b
            .conn
            .execute(
                "UPDATE items SET updated_at = updated_at + 10_000 WHERE id = ?1",
                [&n1.id],
            )
            .unwrap();

        device_a
            .update_item(&n2.id, "Roadmap A", "Étape 2 [[Architecture B]]")
            .unwrap();
        device_a
            .conn
            .execute(
                "UPDATE items SET updated_at = updated_at + 10_000 WHERE id = ?1",
                [&n2.id],
            )
            .unwrap();
        device_a
            .save_drawing(&drawing.id, "Diagramme v2", r#"{"elements":[]}"#, "<svg>2</svg>")
            .unwrap();
        device_a
            .conn
            .execute(
                "UPDATE drawings SET updated_at = updated_at + 10_000 WHERE id = ?1",
                [&drawing.id],
            )
            .unwrap();

        // Also include an edge with a missing endpoint and a node with a missing board in snapshot to verify safe skipping
        let mut snap_a2 = device_a.export_snapshot("dev-a").unwrap();
        snap_a2.edges.push(SyncEdge {
            source: n1.id.clone(),
            target: "nonexistent".into(),
            kind: "manual".into(),
            created_at: now_ms(),
        });
        snap_a2.board_nodes.push(BoardNode {
            id: "orphan-node".into(),
            board_id: "nonexistent-board".into(),
            kind: "section".into(),
            ref_id: None,
            title: Some("Orphan".into()),
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        });

        let report2 = device_b.merge_snapshot(&snap_a2, 0).unwrap();
        assert_eq!(
            report2,
            MergeReport {
                boards_merged: 0,
                items_merged: 1, // only n2 (newer on A); n1 kept B's newer edit
                edges_merged: 0,
                nodes_merged: 0,
                drawings_merged: 1, // drawing v2 (newer on A)
            }
        );

        assert_eq!(device_b.get_item(&n1.id).unwrap().unwrap().title, "Architecture B");
        assert_eq!(device_b.get_item(&n2.id).unwrap().unwrap().title, "Roadmap A");
        assert_eq!(device_b.backlinks(&n1.id).unwrap()[0].id, n2.id);
        assert_eq!(device_b.get_drawing(&drawing.id).unwrap().unwrap().title, "Diagramme v2");
    }
}
