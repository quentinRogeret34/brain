//! The SQLite database of the notes. Each file holds the types and the queries of one domain.

mod attachments;
mod boards;
mod calendar;
mod chat;
mod daily;
mod drawings;
mod embeddings;
mod items;
mod links;
mod merge;
mod reminders;
mod review;
mod revisions;
mod saved_links;
mod schema;
mod search;
mod snapshot;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use schema::{MIGRATIONS, REMINDERS_MIGRATION, SCHEMA, WIKI_LINKS_MIGRATION};

pub use attachments::{Attachment, MAX_ATTACHMENT_BYTES, attachment_ids, attachment_markdown};
pub use boards::{Board, BoardNode};
pub use chat::{ChatMessage, ChatThread};
pub use drawings::Drawing;
pub use embeddings::{Scored, Suggestion};
pub use items::{Item, NoteHead, STATUSES};
pub use revisions::NoteRevision;
pub use saved_links::{NewLink, page_text};
pub use search::rrf;
pub use merge::MergeReport;
pub use snapshot::{SyncEdge, SyncSnapshot};

// Single-user for now; the columns exist so a shared workspace can be added without a migration.
const LOCAL_WORKSPACE: &str = "local";
const LOCAL_AUTHOR: &str = "me";

pub struct Store {
    conn: Connection,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn ordered_pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b { (a, b) } else { (b, a) }
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        // The app and the brain-mcp server share the file, so wait on locks instead of failing.
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;")?;
        conn.execute_batch(SCHEMA)?;
        let applied: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
            conn.execute_batch(&format!(
                "BEGIN; {migration} PRAGMA user_version = {}; COMMIT;",
                index + 1
            ))?;
        }
        let store = Self { conn };
        if applied < WIKI_LINKS_MIGRATION {
            for item in store.all_items()? {
                store.index_wiki_links(&item.id, &item.body)?;
            }
        }
        if applied < REMINDERS_MIGRATION {
            for item in store.all_items()? {
                store.sync_inline_reminders(&item.id, &item.body)?;
            }
        }
        Ok(store)
    }

    /// Runs `work` in one transaction, or in the one already open. It takes the write lock from the
    /// start: a transaction that reads first fails at once if brain-mcp writes in between.
    fn atomically<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        if !self.conn.is_autocommit() {
            return work();
        }
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let done = work()?;
        tx.commit()?;
        Ok(done)
    }

    /// Changes when another connection (e.g. brain-mcp) commits to the database.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    /// A setting kept as JSON. One that no longer reads counts as absent.
    pub fn json_setting<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_str(&self.setting(key).ok()??).ok()
    }

    pub fn set_json_setting(&self, key: &str, value: &impl Serialize) -> Result<()> {
        self.set_setting(key, &serde_json::to_string(value)?)
    }

    /// Rows changed through this connection since it was opened.
    pub fn total_changes(&self) -> u64 {
        self.conn.total_changes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_a_database_keeps_data_and_skips_applied_migrations() {
        let dir = std::env::temp_dir().join(format!("brain-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("brain.db");
        let id = {
            let store = Store::open(&path).unwrap();
            let board = store.create_board("b").unwrap();
            store.create_note("n", "", Some(&board.id)).unwrap().id
        };
        let store = Store::open(&path).unwrap();
        assert!(store.get_item(&id).unwrap().unwrap().board_id.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("k").unwrap(), None);
        store.set_setting("k", "v").unwrap();
        store.set_setting("k", "w").unwrap();
        assert_eq!(store.setting("k").unwrap().as_deref(), Some("w"));
    }
}
