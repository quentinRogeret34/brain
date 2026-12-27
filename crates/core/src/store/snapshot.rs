use super::attachments::BackupFile;
use super::boards::{Board, BoardNode};
use super::drawings::Drawing;
use super::items::{BLANK, ITEM_COLUMNS, Item, row_to_item};
use super::{Store, now_ms};
use crate::reminders::SyncReminder;
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub created_at: i64,
}

/// A note or board deleted for good, so that other devices delete it too instead of sending it back.
/// `version` is the `updated_at` it had: a change made elsewhere after that one is kept.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncDeletion {
    pub id: String,
    pub version: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncSnapshot {
    pub version: u32,
    pub device_id: String,
    pub exported_at: i64,
    pub boards: Vec<Board>,
    pub items: Vec<Item>,
    pub edges: Vec<SyncEdge>,
    pub board_nodes: Vec<BoardNode>,
    pub drawings: Vec<Drawing>,
    #[serde(default)]
    pub reminders: Vec<SyncReminder>,
    #[serde(default)]
    pub deletions: Vec<SyncDeletion>,
    /// Only in a backup: a sync sends the files apart, one by one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<BackupFile>,
}

impl Store {
    /// Everything in one file, attachments included.
    pub fn export_backup(&self, device_id: &str) -> Result<SyncSnapshot> {
        Ok(SyncSnapshot { files: self.backup_files()?, ..self.export_snapshot(device_id)? })
    }

    /// Exports a full snapshot of boards, items (including trashed), edges, board_nodes, and drawings.
    /// Two devices with the same content export the same lists, in the same order.
    pub fn export_snapshot(&self, device_id: &str) -> Result<SyncSnapshot> {
        let mut boards = self.list_boards()?;
        boards.sort_by(|a, b| a.id.cmp(&b.id));
        for board in &mut boards {
            board.parent_id.get_or_insert_default();
            board.item_count = 0;
        }
        let mut item_stmt = self
            .conn
            .prepare(&format!("SELECT {ITEM_COLUMNS} FROM items WHERE NOT ({BLANK} AND items.updated_at = items.created_at) ORDER BY id"))?;
        let items = item_stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;

        let mut edge_stmt = self
            .conn
            .prepare("SELECT source, target, kind, created_at FROM edges ORDER BY source, target, kind")?;
        let edges = edge_stmt
            .query_map([], |row| {
                Ok(SyncEdge {
                    source: row.get(0)?,
                    target: row.get(1)?,
                    kind: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut node_stmt = self
            .conn
            .prepare("SELECT id, board_id, kind, ref_id, title, x, y, w, h FROM board_nodes ORDER BY id")?;
        let board_nodes = node_stmt
            .query_map([], |row| {
                Ok(BoardNode {
                    id: row.get(0)?,
                    board_id: row.get(1)?,
                    kind: row.get(2)?,
                    ref_id: row.get(3)?,
                    title: row.get(4)?,
                    x: row.get(5)?,
                    y: row.get(6)?,
                    w: row.get(7)?,
                    h: row.get(8)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut drawing_stmt = self
            .conn
            .prepare("SELECT id, title, scene, svg, updated_at FROM drawings ORDER BY id")?;
        let drawings = drawing_stmt
            .query_map([], |row| {
                Ok(Drawing {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    scene: row.get(2)?,
                    svg: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut reminder_stmt = self.conn.prepare(
            "SELECT id, item_id, remind_at, recurrence, status, snoozed_until, fired_at, completed_at, created_at, updated_at
             FROM reminders WHERE source = 'note' ORDER BY id",
        )?;
        let reminders = reminder_stmt
            .query_map([], |row| {
                Ok(SyncReminder {
                    id: row.get(0)?,
                    item_id: row.get(1)?,
                    remind_at: row.get(2)?,
                    recurrence: row.get(3)?,
                    status: row.get(4)?,
                    snoozed_until: row.get(5)?,
                    fired_at: row.get(6)?,
                    completed_at: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut deletion_stmt = self.conn.prepare("SELECT id, version FROM deletions ORDER BY id")?;
        let deletions = deletion_stmt
            .query_map([], |row| Ok(SyncDeletion { id: row.get(0)?, version: row.get(1)? }))?
            .collect::<Result<_, _>>()?;

        Ok(SyncSnapshot {
            version: 1,
            device_id: device_id.into(),
            exported_at: now_ms(),
            boards,
            items,
            edges,
            board_nodes,
            drawings,
            reminders,
            deletions,
            files: Vec::new(),
        })
    }
}
