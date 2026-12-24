use super::{LOCAL_WORKSPACE, Store, now_ms};
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoardNode {
    pub id: String,
    pub board_id: String,
    pub kind: String,
    pub ref_id: Option<String>,
    pub title: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    /// Last rename, 0 when never renamed or exported by a version that did not record it.
    #[serde(default)]
    pub updated_at: i64,
    /// Board that holds this one. In a sync snapshot, an empty string means the top level and
    /// `None` that the exporting version did not know about nested boards.
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub item_count: i64,
}

impl Store {
    pub fn create_board(&self, name: &str) -> Result<Board> {
        let name = name.trim();
        if name.is_empty() {
            bail!("le nom du board est vide");
        }
        let board = Board {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            created_at: now_ms(),
            updated_at: 0,
            parent_id: None,
            item_count: 0,
        };
        self.conn.execute(
            "INSERT INTO boards (id, workspace_id, name, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![board.id, LOCAL_WORKSPACE, board.name, board.created_at],
        )?;
        Ok(board)
    }

    pub fn list_boards(&self) -> Result<Vec<Board>> {
        let mut stmt = self.conn.prepare(
            "SELECT boards.id, boards.name, boards.created_at, boards.updated_at, boards.parent_id,
                    (SELECT COUNT(*) FROM items WHERE items.board_id = boards.id AND items.deleted_at IS NULL)
             FROM boards ORDER BY boards.name COLLATE NOCASE",
        )?;
        let boards = stmt
            .query_map([], |row| {
                Ok(Board {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                    parent_id: row.get(4)?,
                    item_count: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(boards)
    }

    pub fn rename_board(&self, id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            bail!("le nom du board est vide");
        }
        let changed = self.conn.execute(
            "UPDATE boards SET name = ?2, updated_at = MAX(updated_at + 1, ?3) WHERE id = ?1",
            params![id, name, now_ms()],
        )?;
        if changed == 0 {
            bail!("board introuvable : {id}");
        }
        Ok(())
    }

    /// Files a board under another one, or back at the top level.
    pub fn move_board(&self, id: &str, parent_id: Option<&str>) -> Result<()> {
        if let Some(parent) = parent_id
            && self.board_path(parent)?.iter().any(|ancestor| ancestor == id)
        {
            bail!("un board ne peut pas être rangé dans lui-même");
        }
        let changed = self.conn.execute(
            "UPDATE boards SET parent_id = ?2, updated_at = MAX(updated_at + 1, ?3) WHERE id = ?1",
            params![id, parent_id, now_ms()],
        )?;
        if changed == 0 {
            bail!("board introuvable : {id}");
        }
        Ok(())
    }

    /// The board followed by the boards that hold it, innermost first.
    fn board_path(&self, id: &str) -> Result<Vec<String>> {
        let mut path = Vec::new();
        let mut next = Some(id.to_string());
        while let Some(current) = next.filter(|board| !path.contains(board)) {
            next = self
                .conn
                .query_row("SELECT parent_id FROM boards WHERE id = ?1", [&current], |row| row.get(0))
                .optional()?
                .flatten();
            path.push(current);
        }
        Ok(path)
    }

    /// Every board's id with its names, from the top level down.
    pub fn board_paths(&self) -> Result<Vec<(String, Vec<String>)>> {
        let names: HashMap<String, String> = self.list_boards()?.into_iter().map(|b| (b.id, b.name)).collect();
        let mut paths = names
            .keys()
            .map(|id| {
                let path = self.board_path(id)?.iter().rev().filter_map(|b| names.get(b).cloned()).collect();
                Ok((id.clone(), path))
            })
            .collect::<Result<Vec<(String, Vec<String>)>>>()?;
        paths.sort_by_cached_key(|(_, path)| path.join("\n").to_lowercase());
        Ok(paths)
    }

    /// The board at the end of a path of names, creating the missing ones. `None` when the path is empty.
    pub fn ensure_board_path(&self, path: &[String]) -> Result<Option<String>> {
        let boards = self.list_boards()?;
        let mut parent: Option<String> = None;
        for name in path.iter().map(|name| name.trim()).filter(|name| !name.is_empty()) {
            let known = boards
                .iter()
                .find(|b| b.parent_id == parent && b.name.trim().to_lowercase() == name.to_lowercase());
            let id = match known {
                Some(board) => board.id.clone(),
                None => {
                    let board = self.create_board(name)?;
                    if parent.is_some() {
                        self.move_board(&board.id, parent.as_deref())?;
                    }
                    board.id
                }
            };
            parent = Some(id);
        }
        Ok(parent)
    }

    /// Deletes the board only: its notes stay, without a board, and its sub-boards move up one level.
    pub fn delete_board(&self, id: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE boards SET parent_id = (SELECT parent_id FROM boards WHERE id = ?1),
                    updated_at = MAX(updated_at + 1, ?2)
             WHERE parent_id = ?1",
            params![id, now_ms()],
        )?;
        tx.execute("DELETE FROM boards WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// Manual links whose two ends belong to the board.
    pub fn board_edges(&self, board_id: &str) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT edges.source, edges.target FROM edges
             JOIN items a ON a.id = edges.source AND a.board_id = ?1 AND a.deleted_at IS NULL
             JOIN items b ON b.id = edges.target AND b.board_id = ?1 AND b.deleted_at IS NULL",
        )?;
        let pairs = stmt
            .query_map([board_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(pairs)
    }

    pub fn list_board_nodes(&self, board_id: &str) -> Result<Vec<BoardNode>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, board_id, kind, ref_id, title, x, y, w, h FROM board_nodes WHERE board_id = ?1",
        )?;
        let nodes = stmt
            .query_map([board_id], |row| {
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
        Ok(nodes)
    }

    pub fn save_board_node(&self, node: &BoardNode) -> Result<()> {
        if !["note", "section", "board", "drawing"].contains(&node.kind.as_str()) {
            bail!("type de carte inconnu : {}", node.kind);
        }
        self.conn.execute(
            "INSERT OR REPLACE INTO board_nodes (id, board_id, kind, ref_id, title, x, y, w, h)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![node.id, node.board_id, node.kind, node.ref_id, node.title, node.x, node.y, node.w, node.h],
        )?;
        Ok(())
    }

    pub fn delete_board_node(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM board_nodes WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::store) fn parent_of(store: &Store, id: &str) -> Option<String> {
        store.list_boards().unwrap().into_iter().find(|b| b.id == id).unwrap().parent_id
    }

    #[test]
    fn boards_filter_count_and_release_notes_on_delete() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.create_board("  ").is_err());
        let board = store.create_board("Idées").unwrap();
        let a = store.create_note("a", "", Some(&board.id)).unwrap();
        let b = store.create_note("b", "", None).unwrap();
        store.move_item(&b.id, Some(&board.id)).unwrap();
        store.create_note("c", "", None).unwrap();

        assert_eq!(store.list_items(Some(&board.id)).unwrap().len(), 2);
        assert_eq!(store.list_boards().unwrap()[0].item_count, 2);
        store.trash_item(&b.id).unwrap();
        assert_eq!(store.list_boards().unwrap()[0].item_count, 1);

        store.delete_board(&board.id).unwrap();
        assert!(store.list_boards().unwrap().is_empty());
        assert_eq!(store.get_item(&a.id).unwrap().unwrap().board_id, None);
    }

    #[test]
    fn board_nodes_roundtrip_and_cascade() {
        let store = Store::open_in_memory().unwrap();
        let board = store.create_board("b").unwrap();
        let mut node = BoardNode {
            id: "n1".into(),
            board_id: board.id.clone(),
            kind: "section".into(),
            ref_id: None,
            title: Some("Idées".into()),
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 300.0,
        };
        store.save_board_node(&node).unwrap();
        node.x = 40.0;
        store.save_board_node(&node).unwrap();
        assert_eq!(store.list_board_nodes(&board.id).unwrap(), vec![node.clone()]);
        node.kind = "bogus".into();
        assert!(store.save_board_node(&node).is_err());
        store.delete_board(&board.id).unwrap();
        assert!(store.list_board_nodes(&board.id).unwrap().is_empty());
    }

    #[test]
    fn a_board_path_reuses_boards_and_creates_the_missing_ones() {
        let store = Store::open_in_memory().unwrap();
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let research = store.create_board("Études").unwrap().id;
        let elsewhere = store.create_board("IA").unwrap().id;

        let nested = store.ensure_board_path(&path(&["études", " IA "])).unwrap().unwrap();
        assert_ne!(nested, elsewhere);
        assert_eq!(parent_of(&store, &nested), Some(research));
        assert_eq!(store.ensure_board_path(&path(&["Études", "ia"])).unwrap(), Some(nested.clone()));
        assert_eq!(store.ensure_board_path(&path(&["", " "])).unwrap(), None);
        assert_eq!(store.list_boards().unwrap().len(), 3);

        let paths = store.board_paths().unwrap();
        assert!(paths.contains(&(nested, path(&["Études", "IA"]))) && paths.contains(&(elsewhere, path(&["IA"]))));
    }

    #[test]
    fn boards_nest_without_loops_and_move_up_when_their_parent_goes() {
        let store = Store::open_in_memory().unwrap();
        let [top, middle, leaf] = ["Haut", "Milieu", "Bas"].map(|name| store.create_board(name).unwrap().id);
        store.move_board(&middle, Some(&top)).unwrap();
        store.move_board(&leaf, Some(&middle)).unwrap();
        assert!(store.move_board(&top, Some(&leaf)).is_err());
        assert!(store.move_board(&top, Some(&top)).is_err());
        assert!(store.move_board(&top, Some("absent")).is_err());

        store.delete_board(&middle).unwrap();
        assert_eq!(parent_of(&store, &leaf), Some(top.clone()));
        store.move_board(&leaf, None).unwrap();
        assert_eq!(parent_of(&store, &leaf), None);
    }
}
