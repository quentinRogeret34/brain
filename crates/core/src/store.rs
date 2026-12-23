use crate::reminders::{
    AlertKind, DailyRitualConfig, Reminder, ScheduledAlert, SyncReminder, check_task_line_in_body,
    extract_open_tasks, format_canonical_tag, next_occurrence, normalize_recurrence,
    parse_inline_reminders, replace_tag_in_body, upcoming_rituals,
};
use anyhow::{Result, bail};
use chrono::{DateTime, Local};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// Single-user for now; the columns exist so a shared workspace can be added without a migration.
const LOCAL_WORKSPACE: &str = "local";
const LOCAL_AUTHOR: &str = "me";

/// How many occurrences of a recurring alert are scheduled ahead.
const ALERT_OCCURRENCES: usize = 7;

const ITEM_COLUMNS: &str = "items.id, items.kind, items.title, items.body, items.created_at, \
     items.updated_at, items.board_id, items.deleted_at, items.daily_date, items.pinned_at, \
     items.status, items.private, items.review_count, items.next_review_at";
/// A live note without content, and that nothing else refers to.
const BLANK: &str = "items.deleted_at IS NULL
     AND trim(items.body, char(9, 10, 13, 32)) = ''
     AND (items.kind = 'daily' OR trim(items.title) = '')
     AND items.pinned_at IS NULL AND items.status IS NULL
     AND NOT EXISTS (SELECT 1 FROM reminders WHERE item_id = items.id)
     AND NOT EXISTS (SELECT 1 FROM edges WHERE items.id IN (source, target))
     AND NOT EXISTS (SELECT 1 FROM board_nodes WHERE ref_id = items.id)";

const DAY_MS: i64 = 86_400_000;
const REVIEW_INTERVALS_DAYS: &[i64] = &[1, 3, 7, 21, 60];
const MAX_REVISIONS_PER_ITEM: i64 = 30;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS items (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    author_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(
    title, body, content='items', content_rowid='rowid'
);
CREATE TRIGGER IF NOT EXISTS items_ai AFTER INSERT ON items BEGIN
    INSERT INTO items_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;
CREATE TRIGGER IF NOT EXISTS items_ad AFTER DELETE ON items BEGIN
    INSERT INTO items_fts(items_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
END;
CREATE TRIGGER IF NOT EXISTS items_au AFTER UPDATE ON items BEGIN
    INSERT INTO items_fts(items_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
    INSERT INTO items_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;
CREATE TABLE IF NOT EXISTS embeddings (
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    model TEXT NOT NULL,
    vector BLOB NOT NULL,
    PRIMARY KEY (item_id, model)
);
CREATE TABLE IF NOT EXISTS edges (
    source TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    target TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    author_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (source, target)
);
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

// Applied in order; PRAGMA user_version records how many already ran.
const MIGRATIONS: &[&str] = &["
CREATE TABLE boards (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
ALTER TABLE items ADD COLUMN board_id TEXT REFERENCES boards(id) ON DELETE SET NULL;
ALTER TABLE items ADD COLUMN deleted_at INTEGER;
", "
CREATE TABLE wiki_links (
    source_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    target_title TEXT NOT NULL,
    PRIMARY KEY (source_id, target_title)
);
CREATE INDEX wiki_links_target ON wiki_links(target_title);
", "
ALTER TABLE items ADD COLUMN daily_date TEXT;
CREATE UNIQUE INDEX items_daily_date ON items(daily_date) WHERE daily_date IS NOT NULL;
", "
ALTER TABLE items ADD COLUMN pinned_at INTEGER;
ALTER TABLE items ADD COLUMN status TEXT;
ALTER TABLE embeddings ADD COLUMN source_updated_at INTEGER NOT NULL DEFAULT 0;
CREATE TABLE dismissed_suggestions (
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    other_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    PRIMARY KEY (item_id, other_id)
);
CREATE TABLE board_nodes (
    id TEXT PRIMARY KEY,
    board_id TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    ref_id TEXT,
    title TEXT,
    x REAL NOT NULL,
    y REAL NOT NULL,
    w REAL NOT NULL,
    h REAL NOT NULL
);
", "
CREATE TABLE drawings (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    scene TEXT NOT NULL,
    svg TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
", "
ALTER TABLE items ADD COLUMN private INTEGER NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN review_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN next_review_at INTEGER;
CREATE TABLE chat_threads (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    agent TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    scope_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE chat_messages (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES chat_threads(id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    steps_json TEXT NOT NULL DEFAULT '[]',
    proposals_json TEXT NOT NULL DEFAULT '[]',
    citations_json TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL
);
CREATE INDEX chat_messages_thread ON chat_messages(thread_id, created_at);
CREATE TABLE note_revisions (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX note_revisions_item ON note_revisions(item_id, created_at);
", "
CREATE TABLE reminders (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    line_index INTEGER,
    line_text TEXT NOT NULL,
    raw_tag TEXT,
    remind_at INTEGER NOT NULL,
    recurrence TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    snoozed_until INTEGER,
    fired_at INTEGER,
    completed_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX reminders_due ON reminders(status, remind_at);
CREATE INDEX reminders_item ON reminders(item_id);
", "
ALTER TABLE boards ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;
", "
ALTER TABLE boards ADD COLUMN parent_id TEXT REFERENCES boards(id) ON DELETE SET NULL;
", "
CREATE TABLE deletions (
    id TEXT PRIMARY KEY,
    version INTEGER NOT NULL
);
CREATE TRIGGER items_deleted AFTER DELETE ON items BEGIN
    INSERT INTO deletions (id, version) VALUES (OLD.id, OLD.updated_at)
    ON CONFLICT(id) DO UPDATE SET version = MAX(version, excluded.version);
END;
CREATE TRIGGER boards_deleted AFTER DELETE ON boards BEGIN
    INSERT INTO deletions (id, version) VALUES (OLD.id, OLD.updated_at)
    ON CONFLICT(id) DO UPDATE SET version = MAX(version, excluded.version);
END;
"];

pub const STATUSES: &[&str] = &["active", "on_hold", "done", "dropped"];
const DAILY_RITUAL_SETTING: &str = "daily_ritual_config";

const STOPWORDS: &[&str] = &[
    "avec", "dans", "pour", "sans", "sont", "cette", "cela", "elle", "elles", "nous", "vous", "leur", "leurs",
    "mais", "donc", "comme", "plus", "moins", "tout", "tous", "toute", "toutes", "être", "avoir", "fait",
    "faire", "aussi", "encore", "très", "quand", "alors", "entre", "depuis", "chez", "même", "autre", "autres",
    "this", "that", "with", "from", "have", "will", "your", "about", "there", "their",
];

// The migration that creates wiki_links; existing bodies must be parsed in Rust once it runs.
const WIKI_LINKS_MIGRATION: u32 = 2;
const REMINDERS_MIGRATION: u32 = 7;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NoteRevision {
    pub id: String,
    pub item_id: String,
    pub title: String,
    pub body: String,
    pub reason: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub agent: String,
    pub scope_kind: String,
    pub scope_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub thread_id: String,
    pub role: String,
    pub content: String,
    pub steps_json: String,
    pub proposals_json: String,
    pub citations_json: String,
    pub created_at: i64,
}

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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MergeReport {
    pub boards_merged: usize,
    pub items_merged: usize,
    pub edges_merged: usize,
    pub nodes_merged: usize,
    pub drawings_merged: usize,
}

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
pub struct Drawing {
    pub id: String,
    pub title: String,
    pub scene: String,
    pub svg: String,
    pub updated_at: i64,
}

impl Drawing {
    /// Text typed into the drawing (Excalidraw text elements), for search and agents.
    pub fn text(&self) -> String {
        let scene: serde_json::Value = serde_json::from_str(&self.scene).unwrap_or_default();
        scene["elements"]
            .as_array()
            .map(|elements| {
                elements
                    .iter()
                    .filter(|e| e["type"] == "text" && e["isDeleted"] != true)
                    .filter_map(|e| e["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Suggestion {
    pub a: String,
    pub b: String,
    pub score: f32,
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

impl Item {
    pub fn embedding_text(&self) -> String {
        format!("{}\n\n{}", self.title, self.body).trim().to_string()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Scored {
    pub item: Item,
    pub score: f32,
    pub terms: Vec<String>,
}

pub struct Store {
    conn: Connection,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn row_to_item(row: &Row) -> rusqlite::Result<Item> {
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

fn to_blob(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn from_blob(blob: &[u8]) -> Vec<f32> {
    blob.as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

fn fts_query(query: &str) -> String {
    query
        .split_whitespace()
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

const QUESTION_STOPWORDS: &[&str] = &[
    "les", "des", "une", "mes", "mon", "tes", "ton", "ses", "son", "nos", "vos", "aux", "par", "pour", "sur", "sous",
    "dans", "avec", "sans", "que", "qui", "quoi", "quel", "quelle", "quels", "quelles", "quand", "comment", "combien",
    "pourquoi", "est", "sont", "ai", "ait", "ete", "été", "était", "suis", "fait", "faire", "dois", "doit", "peux", "peut",
    "moi", "toi", "lui", "elle", "ils", "nous", "vous", "ce", "cet", "cette", "ces", "ça", "tout", "tous", "toutes",
    "plus", "note", "notes", "noté", "notée", "notés", "écrit", "écrite", "dis", "dit", "donne", "parle", "cherche",
    "trouve", "retrouve", "résume", "explique", "liste", "rappelle", "sais", "veux", "été", "avais", "avait", "avons",
];

/// The words of a question worth searching, lowercase and without their plural.
fn question_terms(question: &str) -> Vec<String> {
    let question = question.to_lowercase();
    let words = question.split(|c: char| !c.is_alphanumeric());
    let mut terms: Vec<String> = words
        .filter(|w| w.chars().count() > 2 && !QUESTION_STOPWORDS.contains(w))
        // The prefix search then matches the singular as well.
        .map(|w| if w.chars().count() > 4 { w.trim_end_matches(['s', 'x']) } else { w })
        .map(String::from)
        .collect();
    terms.sort();
    terms.dedup();
    terms
}

fn question_query(question: &str) -> String {
    question_terms(question).iter().map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" OR ")
}

/// Lowercase, trimmed, single-spaced: the form under which `[[links]]` and titles are compared.
pub fn normalize_title(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Targets of `[[Title]]` and `[[Title|alias]]` links in a body, normalized and deduplicated.
pub fn parse_wiki_links(body: &str) -> Vec<String> {
    let mut titles: Vec<String> = Vec::new();
    for (target, _, _) in wiki_link_spans(body) {
        let title = normalize_title(target);
        if !title.is_empty() && !titles.contains(&title) {
            titles.push(title);
        }
    }
    titles
}

/// (target, start, end) of each `[[...]]` link, `end` being past the closing brackets.
fn wiki_link_spans(body: &str) -> Vec<(&str, usize, usize)> {
    let mut spans = Vec::new();
    let mut rest = 0;
    while let Some(open) = body[rest..].find("[[") {
        let start = rest + open;
        let inner_start = start + 2;
        let Some(close) = body[inner_start..].find("]]") else {
            break;
        };
        let inner = &body[inner_start..inner_start + close];
        let end = inner_start + close + 2;
        if !inner.contains('\n') && !inner.contains('[') {
            let target = inner.split('|').next().unwrap_or("");
            spans.push((target, start, end));
        }
        rest = if inner.contains('[') { inner_start } else { end };
    }
    spans
}

/// Rewrites every link to `old_title` so it points to `new_title`, keeping aliases.
pub fn retarget_wiki_links(body: &str, old_title: &str, new_title: &str) -> String {
    let old = normalize_title(old_title);
    let mut out = String::with_capacity(body.len());
    let mut last = 0;
    for (target, start, end) in wiki_link_spans(body) {
        if normalize_title(target) != old {
            continue;
        }
        let alias = &body[start + 2 + target.len()..end - 2];
        out.push_str(&body[last..start]);
        out.push_str("[[");
        out.push_str(new_title);
        out.push_str(alias);
        out.push_str("]]");
        last = end;
    }
    out.push_str(&body[last..]);
    out
}

/// Byte range of the first case-insensitive occurrence of `needle` outside `[[...]]`.
fn find_unlinked(hay: &str, needle: &str) -> Option<(usize, usize)> {
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return None;
    }
    let spans = wiki_link_spans(hay);
    let starts: Vec<usize> = hay.char_indices().map(|(i, _)| i).collect();
    for &start in &starts {
        if spans.iter().any(|&(_, s, e)| start >= s && start < e) {
            continue;
        }
        let mut matched = 0;
        for (offset, c) in hay[start..].char_indices() {
            let lower: Vec<char> = c.to_lowercase().collect();
            if needle.len() < matched + lower.len() || needle[matched..matched + lower.len()] != lower[..] {
                break;
            }
            matched += lower.len();
            if matched == needle.len() {
                return Some((start, start + offset + c.len_utf8()));
            }
        }
    }
    None
}

fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if word.chars().count() >= 4 && !STOPWORDS.contains(&word.as_str()) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

fn ordered_pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b { (a, b) } else { (b, a) }
}

/// Reciprocal rank fusion: merges ranked lists into one, favouring items ranked high in several lists.
pub fn rrf(lists: Vec<Vec<Item>>) -> Vec<Item> {
    let mut scores: HashMap<String, (f32, Item)> = HashMap::new();
    for list in lists {
        for (rank, item) in list.into_iter().enumerate() {
            let entry = scores.entry(item.id.clone()).or_insert((0.0, item));
            entry.0 += 1.0 / (60.0 + rank as f32 + 1.0);
        }
    }
    let mut merged: Vec<(f32, Item)> = scores.into_values().collect();
    merged.sort_by(|a, b| b.0.total_cmp(&a.0));
    merged.into_iter().map(|(_, item)| item).collect()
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

    fn all_items(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {ITEM_COLUMNS} FROM items"))?;
        let items = stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    fn index_wiki_links(&self, id: &str, body: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM wiki_links WHERE source_id = ?1", [id])?;
        for title in parse_wiki_links(body) {
            self.conn.execute(
                "INSERT OR IGNORE INTO wiki_links (source_id, target_title) VALUES (?1, ?2)",
                params![id, title],
            )?;
        }
        Ok(())
    }

    /// Live note whose normalized title equals `title`, the most recently edited first.
    pub fn resolve_title(&self, title: &str) -> Result<Option<Item>> {
        let wanted = normalize_title(title);
        if wanted.is_empty() {
            return Ok(None);
        }
        Ok(self
            .list_items(None)?
            .into_iter()
            .find(|item| normalize_title(&item.title) == wanted))
    }

    /// Live notes containing a `[[link]]` to `title`.
    pub fn backlinks_for_title(&self, title: &str, exclude_id: Option<&str>) -> Result<Vec<Item>> {
        let wanted = normalize_title(title);
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM wiki_links
             JOIN items ON items.id = wiki_links.source_id
             WHERE wiki_links.target_title = ?1 AND items.deleted_at IS NULL
               AND (?2 IS NULL OR items.id != ?2)
             ORDER BY items.updated_at DESC"
        ))?;
        let items = stmt
            .query_map(params![wanted, exclude_id], row_to_item)?
            .collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn backlinks(&self, id: &str) -> Result<Vec<Item>> {
        let Some(item) = self.get_item(id)? else {
            return Ok(Vec::new());
        };
        self.backlinks_for_title(&item.title, Some(id))
    }

    /// Notes that write this note's title in plain text, without linking it.
    pub fn unlinked_mentions(&self, id: &str) -> Result<Vec<Item>> {
        let Some(item) = self.get_item(id)? else {
            return Ok(Vec::new());
        };
        let title = item.title.trim();
        if title.chars().count() < 3 {
            return Ok(Vec::new());
        }
        let phrase = format!("\"{}\"", title.replace('"', ""));
        let linked: Vec<String> = self
            .backlinks(id)?
            .into_iter()
            .map(|i| i.id)
            .collect();
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items_fts
             JOIN items ON items.rowid = items_fts.rowid
             WHERE items_fts MATCH ?1 AND items.deleted_at IS NULL
             ORDER BY rank LIMIT 50"
        ))?;
        let candidates: Vec<Item> = stmt
            .query_map([format!("body:{phrase}")], row_to_item)?
            .collect::<Result<_, _>>()?;
        Ok(candidates
            .into_iter()
            .filter(|c| c.id != id && !linked.contains(&c.id))
            .filter(|c| find_unlinked(&c.body, title).is_some())
            .take(20)
            .collect())
    }

    /// Turns the first plain mention of the target's title in `source_id` into a `[[link]]`.
    pub fn link_mention(&self, source_id: &str, target_id: &str) -> Result<Item> {
        let (Some(source), Some(target)) = (self.get_item(source_id)?, self.get_item(target_id)?) else {
            bail!("note introuvable");
        };
        let Some((start, end)) = find_unlinked(&source.body, target.title.trim()) else {
            bail!("mention introuvable dans « {} »", source.title);
        };
        let body = format!(
            "{}[[{}]]{}",
            &source.body[..start],
            &source.body[start..end],
            &source.body[end..]
        );
        self.update_item(source_id, &source.title, &body)
    }

    /// Points every `[[old_title]]` link at `new_title`; returns how many notes changed.
    pub fn retarget_links(&self, old_title: &str, new_title: &str) -> Result<usize> {
        let sources = self.backlinks_for_title(old_title, None)?;
        for source in &sources {
            let body = retarget_wiki_links(&source.body, old_title, new_title);
            self.update_item(&source.id, &source.title, &body)?;
        }
        Ok(sources.len())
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
        self.sync_inline_reminders(&item.id, &item.body)?;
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
    }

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

    pub fn move_item(&self, id: &str, board_id: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET board_id = ?2 WHERE id = ?1",
            params![id, board_id],
        )?;
        self.touch_item(id)
    }

    /// Marks a metadata change so that sync propagates it. The text is unchanged, so an
    /// up-to-date embedding stays valid and is not requested again.
    fn touch_item(&self, id: &str) -> Result<()> {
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

    pub fn list_trash(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC"
        ))?;
        let items = stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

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

    /// Notes whose title holds every searched word come first, then the full-text rank.
    pub fn search_text(&self, query: &str, limit: usize) -> Result<Vec<Item>> {
        self.search_fts(&fts_query(query), limit)
    }

    /// For a question asked in plain French: notes sharing any of its meaningful words, best first.
    pub fn search_question(&self, question: &str, limit: usize) -> Result<Vec<Item>> {
        self.search_fts(&question_query(question), limit)
    }

    fn search_fts(&self, query: &str, limit: usize) -> Result<Vec<Item>> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items_fts
             JOIN items ON items.rowid = items_fts.rowid
             WHERE items_fts MATCH ?1 AND items.deleted_at IS NULL
             ORDER BY items_fts.rowid IN (SELECT rowid FROM items_fts WHERE items_fts MATCH ?3) DESC, rank
             LIMIT ?2"
        ))?;
        let items = stmt
            .query_map(params![query, limit as i64, format!("title : ({query})")], row_to_item)?
            .collect::<Result<_, _>>()?;
        Ok(items)
    }

    /// Stores the vector only if the item was not edited since `updated_at`, so a slow
    /// embedding request cannot overwrite the invalidation done by a newer edit.
    pub fn set_embedding(
        &self,
        item_id: &str,
        updated_at: i64,
        model: &str,
        vector: &[f32],
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO embeddings (item_id, model, vector, source_updated_at)
             SELECT id, ?3, ?4, updated_at FROM items WHERE id = ?1 AND updated_at = ?2",
            params![item_id, updated_at, model, to_blob(vector)],
        )?;
        Ok(())
    }

    pub fn embedding(&self, item_id: &str, model: &str) -> Result<Option<Vec<f32>>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT vector FROM embeddings WHERE item_id = ?1 AND model = ?2",
                params![item_id, model],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|b| from_blob(&b)))
    }

    /// Private notes are left out: embeddings are computed by a cloud provider.
    pub fn items_missing_embedding(&self, model: &str) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM items WHERE deleted_at IS NULL AND private = 0 AND NOT EXISTS (
                SELECT 1 FROM embeddings e
                WHERE e.item_id = items.id AND e.model = ?1 AND e.source_updated_at = items.updated_at
            )"
        ))?;
        let items = stmt.query_map([model], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn nearest(
        &self,
        model: &str,
        query: &[f32],
        limit: usize,
        exclude: &[&str],
    ) -> Result<Vec<Scored>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS}, embeddings.vector FROM embeddings
             JOIN items ON items.id = embeddings.item_id
             WHERE embeddings.model = ?1 AND items.deleted_at IS NULL"
        ))?;
        let mut scored: Vec<Scored> = stmt
            .query_map([model], |row| {
                let blob: Vec<u8> = row.get(14)?;
                Ok((row_to_item(row)?, blob))
            })?
            .filter_map(|r| r.ok())
            .filter(|(item, _)| !exclude.contains(&item.id.as_str()))
            .map(|(item, blob)| Scored {
                score: cosine(query, &from_blob(&blob)),
                item,
                terms: Vec::new(),
            })
            .collect();
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        scored.truncate(limit);
        Ok(scored)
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

    pub fn dismiss_suggestion(&self, a: &str, b: &str) -> Result<()> {
        let (first, second) = ordered_pair(a, b);
        self.conn.execute(
            "INSERT OR IGNORE INTO dismissed_suggestions (item_id, other_id) VALUES (?1, ?2)",
            params![first, second],
        )?;
        Ok(())
    }

    pub fn dismissed_for(&self, id: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT other_id FROM dismissed_suggestions WHERE item_id = ?1
             UNION SELECT item_id FROM dismissed_suggestions WHERE other_id = ?1",
        )?;
        let ids = stmt.query_map([id], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// Up to `n` words both notes use, rarest across all notes first: a short "why" for a suggestion.
    pub fn shared_terms(&self, a: &Item, b: &Item, n: usize) -> Result<Vec<String>> {
        let words_b = words(&b.embedding_text());
        let mut shared: Vec<String> = words(&a.embedding_text())
            .into_iter()
            .filter(|w| words_b.contains(w))
            .collect();
        if shared.is_empty() {
            return Ok(shared);
        }
        let corpus: Vec<Vec<String>> = self
            .list_items(None)?
            .iter()
            .map(|item| words(&item.embedding_text()))
            .collect();
        let frequency = |word: &String| corpus.iter().filter(|doc| doc.contains(word)).count();
        shared.sort_by_key(|w| (frequency(w), std::cmp::Reverse(w.len())));
        shared.truncate(n);
        Ok(shared)
    }

    /// Note pairs of a board whose embeddings are close, not linked and not dismissed.
    pub fn board_suggestions(&self, board_id: &str, model: &str, min_score: f32) -> Result<Vec<Suggestion>> {
        let mut stmt = self.conn.prepare(
            "SELECT items.id, embeddings.vector FROM items
             JOIN embeddings ON embeddings.item_id = items.id AND embeddings.model = ?2
             WHERE items.board_id = ?1 AND items.deleted_at IS NULL",
        )?;
        let vectors: Vec<(String, Vec<f32>)> = stmt
            .query_map(params![board_id, model], |row| {
                let blob: Vec<u8> = row.get(1)?;
                Ok((row.get(0)?, from_blob(&blob)))
            })?
            .collect::<Result<_, _>>()?;
        let mut suggestions = Vec::new();
        for (i, (a, va)) in vectors.iter().enumerate() {
            let skip: Vec<String> = self
                .linked(a)?
                .into_iter()
                .map(|item| item.id)
                .chain(self.dismissed_for(a)?)
                .collect();
            for (b, vb) in &vectors[i + 1..] {
                let score = cosine(va, vb);
                if score >= min_score && !skip.contains(b) {
                    suggestions.push(Suggestion { a: a.clone(), b: b.clone(), score });
                }
            }
        }
        suggestions.sort_by(|x, y| y.score.total_cmp(&x.score));
        Ok(suggestions)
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

    pub fn create_drawing(&self, title: &str) -> Result<Drawing> {
        let now = now_ms();
        let drawing = Drawing {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            scene: r#"{"elements":[],"files":{}}"#.into(),
            svg: String::new(),
            updated_at: now,
        };
        self.conn.execute(
            "INSERT INTO drawings (id, title, scene, svg, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![drawing.id, drawing.title, drawing.scene, drawing.svg, now],
        )?;
        Ok(drawing)
    }

    pub fn get_drawing(&self, id: &str) -> Result<Option<Drawing>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, title, scene, svg, updated_at FROM drawings WHERE id = ?1",
                [id],
                |row| {
                    Ok(Drawing {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        scene: row.get(2)?,
                        svg: row.get(3)?,
                        updated_at: row.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn save_drawing(&self, id: &str, title: &str, scene: &str, svg: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE drawings SET title = ?2, scene = ?3, svg = ?4, updated_at = MAX(updated_at + 1, ?5) WHERE id = ?1",
            params![id, title, scene, svg, now_ms()],
        )?;
        if changed == 0 {
            bail!("dessin introuvable : {id}");
        }
        Ok(())
    }

    pub fn delete_board_node(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM board_nodes WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn link(&self, a: &str, b: &str, kind: &str) -> Result<()> {
        if a == b {
            bail!("une note ne peut pas être liée à elle-même");
        }
        let (source, target) = ordered_pair(a, b);
        self.conn.execute(
            "INSERT OR IGNORE INTO edges (source, target, kind, workspace_id, author_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![source, target, kind, LOCAL_WORKSPACE, LOCAL_AUTHOR, now_ms()],
        )?;
        Ok(())
    }

    pub fn unlink(&self, a: &str, b: &str) -> Result<()> {
        let (source, target) = ordered_pair(a, b);
        self.conn.execute(
            "DELETE FROM edges WHERE source = ?1 AND target = ?2",
            params![source, target],
        )?;
        Ok(())
    }

    pub fn linked(&self, id: &str) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM edges
             JOIN items ON items.id = CASE WHEN edges.source = ?1 THEN edges.target ELSE edges.source END
             WHERE (edges.source = ?1 OR edges.target = ?1) AND items.deleted_at IS NULL
             ORDER BY items.title"
        ))?;
        let items = stmt.query_map([id], row_to_item)?.collect::<Result<_, _>>()?;
        Ok(items)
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

    pub fn set_private(&self, id: &str, private: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET private = ?2, updated_at = MAX(updated_at + 1, ?3) WHERE id = ?1",
            params![id, i64::from(private), now_ms()],
        )?;
        Ok(())
    }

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

    /// Snapshots the current title/body of an item, keeping the latest 30 revisions per item.
    pub fn save_revision(&self, item_id: &str, reason: &str) -> Result<NoteRevision> {
        let Some(item) = self.get_item(item_id)? else {
            bail!("note introuvable : {item_id}");
        };
        let latest: Option<i64> = self.conn.query_row(
            "SELECT MAX(created_at) FROM note_revisions WHERE item_id = ?1",
            [item_id],
            |row| row.get(0),
        )?;
        let created_at = latest.map_or_else(now_ms, |ts| now_ms().max(ts + 1));
        let rev = NoteRevision {
            id: uuid::Uuid::new_v4().to_string(),
            item_id: item.id,
            title: item.title,
            body: item.body,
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

    /// Chat threads ordered by newest `updated_at` first (limit 50).
    pub fn list_chat_threads(&self) -> Result<Vec<ChatThread>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, agent, scope_kind, scope_id, created_at, updated_at
             FROM chat_threads
             ORDER BY updated_at DESC, rowid DESC
             LIMIT 50",
        )?;
        let threads = stmt
            .query_map([], |row| {
                Ok(ChatThread {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    agent: row.get(2)?,
                    scope_kind: row.get(3)?,
                    scope_id: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(threads)
    }

    fn next_thread_ts(&self) -> Result<i64> {
        let latest: Option<i64> = self
            .conn
            .query_row("SELECT MAX(updated_at) FROM chat_threads", [], |row| row.get(0))?;
        Ok(latest.map_or_else(now_ms, |ts| now_ms().max(ts + 1)))
    }

    pub fn create_chat_thread(
        &self,
        title: &str,
        agent: &str,
        scope_kind: &str,
        scope_id: Option<&str>,
    ) -> Result<ChatThread> {
        let now = self.next_thread_ts()?;
        let thread = ChatThread {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            agent: agent.into(),
            scope_kind: scope_kind.into(),
            scope_id: scope_id.map(String::from),
            created_at: now,
            updated_at: now,
        };
        self.conn.execute(
            "INSERT INTO chat_threads (id, title, agent, scope_kind, scope_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                thread.id,
                thread.title,
                thread.agent,
                thread.scope_kind,
                thread.scope_id,
                thread.created_at,
                thread.updated_at
            ],
        )?;
        Ok(thread)
    }

    pub fn update_chat_thread(
        &self,
        id: &str,
        title: Option<&str>,
        agent: Option<&str>,
        scope_kind: Option<&str>,
        scope_id: Option<Option<&str>>,
    ) -> Result<()> {
        let existing: Option<ChatThread> = self
            .conn
            .query_row(
                "SELECT id, title, agent, scope_kind, scope_id, created_at, updated_at
                 FROM chat_threads WHERE id = ?1",
                [id],
                |row| {
                    Ok(ChatThread {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        agent: row.get(2)?,
                        scope_kind: row.get(3)?,
                        scope_id: row.get(4)?,
                        created_at: row.get(5)?,
                        updated_at: row.get(6)?,
                    })
                },
            )
            .optional()?;
        let Some(existing) = existing else {
            bail!("fil de discussion introuvable : {id}");
        };
        let new_title = title.unwrap_or(&existing.title);
        let new_agent = agent.unwrap_or(&existing.agent);
        let new_scope_kind = scope_kind.unwrap_or(&existing.scope_kind);
        let new_scope_id = match scope_id {
            Some(v) => v,
            None => existing.scope_id.as_deref(),
        };
        let updated_at = self.next_thread_ts()?;
        self.conn.execute(
            "UPDATE chat_threads
             SET title = ?2, agent = ?3, scope_kind = ?4, scope_id = ?5, updated_at = ?6
             WHERE id = ?1",
            params![id, new_title, new_agent, new_scope_kind, new_scope_id, updated_at],
        )?;
        Ok(())
    }

    pub fn delete_chat_thread(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM chat_threads WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Messages of a thread, oldest first.
    pub fn list_chat_messages(&self, thread_id: &str) -> Result<Vec<ChatMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, thread_id, role, content, steps_json, proposals_json, citations_json, created_at
             FROM chat_messages
             WHERE thread_id = ?1
             ORDER BY created_at ASC, rowid ASC",
        )?;
        let messages = stmt
            .query_map([thread_id], |row| {
                Ok(ChatMessage {
                    id: row.get(0)?,
                    thread_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    steps_json: row.get(4)?,
                    proposals_json: row.get(5)?,
                    citations_json: row.get(6)?,
                    created_at: row.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(messages)
    }

    pub fn append_chat_message(
        &self,
        thread_id: &str,
        role: &str,
        content: &str,
        steps_json: &str,
        proposals_json: &str,
        citations_json: &str,
    ) -> Result<ChatMessage> {
        let latest: Option<i64> = self.conn.query_row(
            "SELECT MAX(created_at) FROM chat_messages WHERE thread_id = ?1",
            [thread_id],
            |row| row.get(0),
        )?;
        let created_at = latest.map_or_else(now_ms, |ts| now_ms().max(ts + 1));
        let msg = ChatMessage {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: role.into(),
            content: content.into(),
            steps_json: steps_json.into(),
            proposals_json: proposals_json.into(),
            citations_json: citations_json.into(),
            created_at,
        };
        self.conn.execute(
            "INSERT INTO chat_messages (id, thread_id, role, content, steps_json, proposals_json, citations_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                msg.id,
                msg.thread_id,
                msg.role,
                msg.content,
                msg.steps_json,
                msg.proposals_json,
                msg.citations_json,
                msg.created_at
            ],
        )?;
        let bumped = self.next_thread_ts()?.max(msg.created_at);
        self.conn.execute(
            "UPDATE chat_threads SET updated_at = ?2 WHERE id = ?1",
            params![thread_id, bumped],
        )?;
        Ok(msg)
    }

    /// Exports a full snapshot of boards, items (including trashed), edges, board_nodes, and drawings.
    pub fn export_snapshot(&self, device_id: &str) -> Result<SyncSnapshot> {
        let mut boards = self.list_boards()?;
        for board in &mut boards {
            board.parent_id.get_or_insert_default();
        }
        let mut item_stmt = self
            .conn
            .prepare(&format!("SELECT {ITEM_COLUMNS} FROM items WHERE NOT ({BLANK} AND items.updated_at = items.created_at)"))?;
        let items = item_stmt.query_map([], row_to_item)?.collect::<Result<_, _>>()?;

        let mut edge_stmt = self
            .conn
            .prepare("SELECT source, target, kind, created_at FROM edges")?;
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
            .prepare("SELECT id, board_id, kind, ref_id, title, x, y, w, h FROM board_nodes")?;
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
            .prepare("SELECT id, title, scene, svg, updated_at FROM drawings")?;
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
             FROM reminders WHERE source = 'note'",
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

        let mut deletion_stmt = self.conn.prepare("SELECT id, version FROM deletions")?;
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
        })
    }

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
        self.merge_snapshot(&backup)
    }

    fn deleted_version(&self, id: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row("SELECT version FROM deletions WHERE id = ?1", [id], |row| row.get(0))
            .optional()?)
    }

    /// Merges a remote snapshot into this store using Last-Write-Wins (LWW) on `updated_at`.
    pub fn merge_snapshot(&self, remote: &SyncSnapshot) -> Result<MergeReport> {
        let tx = self.conn.unchecked_transaction()?;
        let mut report = MergeReport::default();

        // 0. Deletions first, so that nothing below brings a deleted note or board back.
        let mut boards_deleted = 0;
        for deletion in &remote.deletions {
            let known = params![deletion.id, deletion.version];
            report.items_merged += tx.execute("DELETE FROM items WHERE id = ?1 AND updated_at <= ?2", known)?;
            boards_deleted += tx.execute("DELETE FROM boards WHERE id = ?1 AND updated_at <= ?2", known)?;
            tx.execute(
                "INSERT INTO deletions (id, version) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET version = MAX(version, excluded.version)",
                known,
            )?;
        }

        // 1. Boards: insert if missing, or update if the remote change is newer.
        let mut merged_boards = std::collections::HashSet::new();
        for board in &remote.boards {
            if self.deleted_version(&board.id)?.is_some_and(|version| version >= board.updated_at) {
                continue;
            }
            let changed = tx.execute(
                "INSERT INTO boards (id, workspace_id, name, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, updated_at = excluded.updated_at
                 WHERE excluded.updated_at > boards.updated_at",
                params![board.id, LOCAL_WORKSPACE, board.name, board.created_at, board.updated_at],
            )?;
            if changed > 0 {
                merged_boards.insert(board.id.as_str());
            }
        }
        // Parents come second, since a board can be listed before the one that holds it. At equal
        // dates a missing parent is filled in: an older version may have dropped it on the way.
        for board in &remote.boards {
            let Some(parent) = board.parent_id.as_deref() else {
                continue;
            };
            let changed = tx.execute(
                "UPDATE boards SET parent_id = (SELECT id FROM boards WHERE id = ?2)
                 WHERE id = ?1 AND (?3 OR (updated_at = ?4 AND parent_id IS NULL))
                   AND parent_id IS NOT (SELECT id FROM boards WHERE id = ?2)",
                params![board.id, parent, merged_boards.contains(board.id.as_str()), board.updated_at],
            )?;
            if changed > 0 {
                merged_boards.insert(board.id.as_str());
            }
        }
        // Two devices can each move one board into the other. Cutting at the smallest id makes
        // both of them settle on the same tree.
        let mut nested: Vec<&str> = remote.boards.iter().map(|board| board.id.as_str()).collect();
        nested.sort_unstable();
        for id in nested {
            let looped: bool = tx.query_row(
                "WITH RECURSIVE up(id) AS (
                     SELECT parent_id FROM boards WHERE id = ?1
                     UNION SELECT boards.parent_id FROM boards JOIN up ON boards.id = up.id
                 ) SELECT EXISTS (SELECT 1 FROM up WHERE id = ?1)",
                [id],
                |row| row.get(0),
            )?;
            if looped {
                tx.execute("UPDATE boards SET parent_id = NULL WHERE id = ?1", [id])?;
            }
        }
        report.boards_merged = merged_boards.len() + boards_deleted;

        // 2. Items: insert if missing, or update all fields if remote.updated_at > local.updated_at.
        for item in &remote.items {
            if self.deleted_version(&item.id)?.is_some_and(|version| version >= item.updated_at) {
                continue;
            }
            let board_id = match item.board_id.as_deref() {
                Some(bid) => {
                    let exists: bool = tx
                        .query_row("SELECT 1 FROM boards WHERE id = ?1", [bid], |_| Ok(true))
                        .optional()?
                        .unwrap_or(false);
                    exists.then_some(bid)
                }
                None => None,
            };

            let daily_date = match item.daily_date.as_deref() {
                Some(date) => {
                    let conflict: bool = tx
                        .query_row(
                            "SELECT 1 FROM items WHERE daily_date = ?1 AND id != ?2",
                            params![date, item.id],
                            |_| Ok(true),
                        )
                        .optional()?
                        .unwrap_or(false);
                    if conflict { None } else { Some(date) }
                }
                None => None,
            };

            let local_updated: Option<i64> = tx
                .query_row(
                    "SELECT updated_at FROM items WHERE id = ?1",
                    [&item.id],
                    |row| row.get(0),
                )
                .optional()?;

            match local_updated {
                None => {
                    tx.execute(
                        "INSERT INTO items (
                             id, workspace_id, author_id, kind, title, body, created_at, updated_at,
                             board_id, deleted_at, daily_date, pinned_at, status,
                             private, review_count, next_review_at
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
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
                    tx.execute("DELETE FROM wiki_links WHERE source_id = ?1", [&item.id])?;
                    for title in parse_wiki_links(&item.body) {
                        tx.execute(
                            "INSERT OR IGNORE INTO wiki_links (source_id, target_title) VALUES (?1, ?2)",
                            params![item.id, title],
                        )?;
                    }
                    report.items_merged += 1;
                }
                Some(local_ts) if item.updated_at > local_ts => {
                    tx.execute(
                        "UPDATE items
                         SET kind = ?2, title = ?3, body = ?4, created_at = ?5, updated_at = ?6,
                             board_id = ?7, deleted_at = ?8, daily_date = ?9, pinned_at = ?10,
                             status = ?11, private = ?12, review_count = ?13, next_review_at = ?14
                         WHERE id = ?1",
                        params![
                            item.id,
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
                    tx.execute("DELETE FROM wiki_links WHERE source_id = ?1", [&item.id])?;
                    for title in parse_wiki_links(&item.body) {
                        tx.execute(
                            "INSERT OR IGNORE INTO wiki_links (source_id, target_title) VALUES (?1, ?2)",
                            params![item.id, title],
                        )?;
                    }
                    report.items_merged += 1;
                }
                Some(_) => {}
            }
        }

        // 3. Edges: insert OR IGNORE (only if both source and target exist).
        for edge in &remote.edges {
            if edge.source == edge.target {
                continue;
            }
            let (source, target) = ordered_pair(&edge.source, &edge.target);
            let source_exists: bool = tx
                .query_row("SELECT 1 FROM items WHERE id = ?1", [source], |_| Ok(true))
                .optional()?
                .unwrap_or(false);
            let target_exists: bool = tx
                .query_row("SELECT 1 FROM items WHERE id = ?1", [target], |_| Ok(true))
                .optional()?
                .unwrap_or(false);
            if !source_exists || !target_exists {
                continue;
            }
            let changed = tx.execute(
                "INSERT OR IGNORE INTO edges (source, target, kind, workspace_id, author_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![source, target, edge.kind, LOCAL_WORKSPACE, LOCAL_AUTHOR, edge.created_at],
            )?;
            if changed > 0 {
                report.edges_merged += 1;
            }
        }

        // 4. BoardNodes: insert if missing (when board_id exists).
        for node in &remote.board_nodes {
            if !["note", "section", "board", "drawing"].contains(&node.kind.as_str()) {
                continue;
            }
            let board_exists: bool = tx
                .query_row("SELECT 1 FROM boards WHERE id = ?1", [&node.board_id], |_| Ok(true))
                .optional()?
                .unwrap_or(false);
            if !board_exists {
                continue;
            }
            let changed = tx.execute(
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
            if changed > 0 {
                report.nodes_merged += 1;
            }
        }

        // 5. Drawings: upsert if missing or remote.updated_at > local.updated_at.
        for drawing in &remote.drawings {
            let local_updated: Option<i64> = tx
                .query_row(
                    "SELECT updated_at FROM drawings WHERE id = ?1",
                    [&drawing.id],
                    |row| row.get(0),
                )
                .optional()?;
            match local_updated {
                None => {
                    tx.execute(
                        "INSERT INTO drawings (id, title, scene, svg, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                        params![
                            drawing.id,
                            drawing.title,
                            drawing.scene,
                            drawing.svg,
                            drawing.updated_at
                        ],
                    )?;
                    report.drawings_merged += 1;
                }
                Some(local_ts) if drawing.updated_at > local_ts => {
                    tx.execute(
                        "UPDATE drawings SET title = ?2, scene = ?3, svg = ?4, updated_at = ?5 WHERE id = ?1",
                        params![
                            drawing.id,
                            drawing.title,
                            drawing.scene,
                            drawing.svg,
                            drawing.updated_at
                        ],
                    )?;
                    report.drawings_merged += 1;
                }
                Some(_) => {}
            }
        }

        // 6. Note-level reminders: upsert by LWW on updated_at (if item exists).
        for rem in &remote.reminders {
            let item_title: Option<String> = tx
                .query_row("SELECT title FROM items WHERE id = ?1", [&rem.item_id], |r| r.get(0))
                .optional()?;
            let Some(item_title) = item_title else {
                continue;
            };
            let local_updated: Option<i64> = tx
                .query_row(
                    "SELECT updated_at FROM reminders WHERE id = ?1",
                    [&rem.id],
                    |row| row.get(0),
                )
                .optional()?;
            match local_updated {
                None => {
                    tx.execute(
                        "INSERT INTO reminders (
                            id, item_id, source, line_index, line_text, raw_tag, remind_at,
                            recurrence, status, snoozed_until, fired_at, completed_at, created_at, updated_at
                         ) VALUES (?1, ?2, 'note', NULL, ?3, NULL, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            rem.id,
                            rem.item_id,
                            item_title,
                            rem.remind_at,
                            rem.recurrence,
                            rem.status,
                            rem.snoozed_until,
                            rem.fired_at,
                            rem.completed_at,
                            rem.created_at,
                            rem.updated_at,
                        ],
                    )?;
                }
                Some(local_ts) if rem.updated_at > local_ts => {
                    tx.execute(
                        "UPDATE reminders
                         SET line_text = ?2, remind_at = ?3, recurrence = ?4, status = ?5,
                             snoozed_until = ?6, fired_at = ?7, completed_at = ?8, updated_at = ?9
                         WHERE id = ?1",
                        params![
                            rem.id,
                            item_title,
                            rem.remind_at,
                            rem.recurrence,
                            rem.status,
                            rem.snoozed_until,
                            rem.fired_at,
                            rem.completed_at,
                            rem.updated_at,
                        ],
                    )?;
                }
                Some(_) => {}
            }
        }

        tx.commit()?;
        for item in &remote.items {
            if let Ok(Some(current)) = self.get_item(&item.id) {
                let _ = self.sync_inline_reminders(&current.id, &current.body);
            }
        }
        Ok(report)
    }

    /* Reminders & Daily Planning Ritual */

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

    /// Rows changed through this connection since it was opened.
    pub fn total_changes(&self) -> u64 {
        self.conn.total_changes()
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

    pub fn daily_ritual_config(&self) -> Result<DailyRitualConfig> {
        let raw = self.setting(DAILY_RITUAL_SETTING)?;
        Ok(raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub fn set_daily_ritual_config(&self, cfg: &DailyRitualConfig) -> Result<()> {
        let raw = serde_json::to_string(cfg)?;
        self.set_setting(DAILY_RITUAL_SETTING, &raw)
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
    fn unchanged_update_keeps_embedding() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("t", "b", None).unwrap();
        store.set_embedding(&a.id, a.updated_at, "m", &[1.0]).unwrap();
        store.update_item(&a.id, "t", "b").unwrap();
        assert!(store.embedding(&a.id, "m").unwrap().is_some());
    }

    #[test]
    fn stale_embedding_is_ignored() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("t", "b", None).unwrap();
        store.update_item(&a.id, "t2", "b").unwrap();
        store.set_embedding(&a.id, a.updated_at, "m", &[1.0]).unwrap();
        assert_eq!(store.embedding(&a.id, "m").unwrap(), None);
    }

    #[test]
    fn full_text_search_uses_prefix_and_ignores_accents() {
        let store = Store::open_in_memory().unwrap();
        store.create_note("Réunion produit", "roadmap du trimestre", None).unwrap();
        store.create_note("Courses", "pain, lait", None).unwrap();

        let found = store.search_text("reun", 10).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Réunion produit");

        let after_update = store.update_item(&found[0].id, "Point équipe", "x").unwrap();
        assert!(store.search_text("roadmap", 10).unwrap().is_empty());
        assert_eq!(store.search_text("equipe", 10).unwrap()[0].id, after_update.id);
        assert!(store.search_text("\"", 10).unwrap().is_empty());
    }

    #[test]
    fn nearest_ranks_by_cosine_and_excludes() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("a", "", None).unwrap();
        let b = store.create_note("b", "", None).unwrap();
        let c = store.create_note("c", "", None).unwrap();
        store.set_embedding(&a.id, a.updated_at, "m", &[1.0, 0.0]).unwrap();
        store.set_embedding(&b.id, b.updated_at, "m", &[0.9, 0.1]).unwrap();
        store.set_embedding(&c.id, c.updated_at, "m", &[0.0, 1.0]).unwrap();

        let result = store.nearest("m", &[1.0, 0.0], 10, &[&a.id]).unwrap();
        let ids: Vec<&str> = result.iter().map(|s| s.item.id.as_str()).collect();
        assert_eq!(ids, vec![b.id.as_str(), c.id.as_str()]);
        assert!(store.nearest("other", &[1.0, 0.0], 10, &[]).unwrap().is_empty());

        let missing: Vec<String> = store
            .items_missing_embedding("m")
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert!(missing.is_empty());
    }

    #[test]
    fn links_are_undirected_and_cascade() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("a", "", None).unwrap();
        let b = store.create_note("b", "", None).unwrap();
        store.link(&b.id, &a.id, "manual").unwrap();
        store.link(&a.id, &b.id, "manual").unwrap();
        assert_eq!(store.linked(&a.id).unwrap()[0].id, b.id);
        assert_eq!(store.linked(&b.id).unwrap()[0].id, a.id);
        assert!(store.link(&a.id, &a.id, "manual").is_err());

        store.unlink(&a.id, &b.id).unwrap();
        assert!(store.linked(&a.id).unwrap().is_empty());

        store.link(&a.id, &b.id, "manual").unwrap();
        store.delete_item(&b.id).unwrap();
        assert!(store.linked(&a.id).unwrap().is_empty());
    }

    #[test]
    fn rrf_favours_items_in_both_lists() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("a", "", None).unwrap();
        let b = store.create_note("b", "", None).unwrap();
        let c = store.create_note("c", "", None).unwrap();
        let merged = rrf(vec![vec![a.clone(), b.clone()], vec![c.clone(), b.clone()]]);
        assert_eq!(merged[0].id, b.id);
        assert_eq!(merged.len(), 3);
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
    fn wiki_links_are_parsed_with_aliases_and_normalized() {
        assert_eq!(
            parse_wiki_links("voir [[Idée  A]] et [[idée a|alias]], [[B]] puis [[cassé\n]] [[]]"),
            vec!["idée a".to_string(), "b".to_string()]
        );
        assert_eq!(parse_wiki_links("[[a [[b]]"), vec!["b".to_string()]);
        assert_eq!(
            retarget_wiki_links("[[Old]] et [[old|alias]] et [[Autre]]", "OLD", "Nouveau"),
            "[[Nouveau]] et [[Nouveau|alias]] et [[Autre]]"
        );
    }

    #[test]
    fn backlinks_follow_titles_and_edits() {
        let store = Store::open_in_memory().unwrap();
        let target = store.create_note("Projet Été", "", None).unwrap();
        let source = store.create_note("Journal", "parlé du [[projet été]]", None).unwrap();
        assert_eq!(store.backlinks(&target.id).unwrap()[0].id, source.id);
        assert_eq!(store.resolve_title(" PROJET  ÉTÉ ").unwrap().unwrap().id, target.id);

        store.update_item(&source.id, "Journal", "plus de lien").unwrap();
        assert!(store.backlinks(&target.id).unwrap().is_empty());

        store.update_item(&source.id, "Journal", "[[Projet Été|ce projet]]").unwrap();
        store.trash_item(&source.id).unwrap();
        assert!(store.backlinks(&target.id).unwrap().is_empty());
    }

    #[test]
    fn unlinked_mentions_can_be_turned_into_links() {
        let store = Store::open_in_memory().unwrap();
        let target = store.create_note("Sync S3", "", None).unwrap();
        let mention = store.create_note("Idées", "Penser à la sync s3 sans serveur.", None).unwrap();
        store.create_note("Déjà lié", "[[Sync S3]] et sync s3", None).unwrap();
        store.create_note("Rien", "aucun rapport", None).unwrap();

        let mentions = store.unlinked_mentions(&target.id).unwrap();
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].id, mention.id);

        let linked = store.link_mention(&mention.id, &target.id).unwrap();
        assert_eq!(linked.body, "Penser à la [[sync s3]] sans serveur.");
        assert!(store.unlinked_mentions(&target.id).unwrap().is_empty());
        assert_eq!(store.backlinks(&target.id).unwrap().len(), 2);
    }

    #[test]
    fn retarget_links_updates_every_source() {
        let store = Store::open_in_memory().unwrap();
        store.create_note("Ancien", "", None).unwrap();
        let a = store.create_note("a", "[[Ancien]]", None).unwrap();
        let b = store.create_note("b", "x [[ancien|alias]]", None).unwrap();
        assert_eq!(store.retarget_links("Ancien", "Nouveau").unwrap(), 2);
        assert_eq!(store.get_item(&a.id).unwrap().unwrap().body, "[[Nouveau]]");
        assert_eq!(store.get_item(&b.id).unwrap().unwrap().body, "x [[Nouveau|alias]]");
    }

    #[test]
    fn existing_bodies_are_indexed_when_the_links_migration_runs() {
        let dir = std::env::temp_dir().join(format!("brain-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("brain.db");
        let (target, source) = {
            let store = Store::open(&path).unwrap();
            let t = store.create_note("Cible", "", None).unwrap();
            let s = store.create_note("Source", "[[Cible]]", None).unwrap();
            store
                .conn
                .execute_batch(
                    "DROP TRIGGER items_deleted; DROP TRIGGER boards_deleted; DROP TABLE deletions;
                     DROP TABLE wiki_links; DROP INDEX items_daily_date;
                     ALTER TABLE items DROP COLUMN daily_date; ALTER TABLE items DROP COLUMN pinned_at;
                     ALTER TABLE items DROP COLUMN status;
                     ALTER TABLE items DROP COLUMN private; ALTER TABLE items DROP COLUMN review_count;
                     ALTER TABLE items DROP COLUMN next_review_at;
                     ALTER TABLE boards DROP COLUMN updated_at; ALTER TABLE boards DROP COLUMN parent_id;
                     ALTER TABLE embeddings DROP COLUMN source_updated_at;
                     DROP TABLE dismissed_suggestions; DROP TABLE board_nodes; DROP TABLE drawings;
                     DROP TABLE chat_messages; DROP TABLE chat_threads; DROP TABLE note_revisions;
                     DROP TABLE reminders;
                     PRAGMA user_version = 1;",
                )
                .unwrap();
            (t.id, s.id)
        };
        let store = Store::open(&path).unwrap();
        assert_eq!(store.backlinks(&target).unwrap()[0].id, source);
        std::fs::remove_dir_all(dir).unwrap();
    }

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
    fn edits_keep_a_stale_embedding_until_reindexed() {
        let store = Store::open_in_memory().unwrap();
        let a = store.create_note("a", "x", None).unwrap();
        store.set_embedding(&a.id, a.updated_at, "m", &[1.0]).unwrap();
        assert!(store.items_missing_embedding("m").unwrap().is_empty());
        let edited = store.update_item(&a.id, "a", "y").unwrap();
        assert!(store.embedding(&a.id, "m").unwrap().is_some());
        assert_eq!(store.items_missing_embedding("m").unwrap()[0].id, a.id);
        store.set_embedding(&a.id, edited.updated_at, "m", &[0.5]).unwrap();
        assert!(store.items_missing_embedding("m").unwrap().is_empty());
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
    fn suggestions_skip_dismissed_and_linked_pairs_and_explain_themselves() {
        let store = Store::open_in_memory().unwrap();
        let board = store.create_board("b").unwrap();
        let a = store.create_note("Kanban", "colonnes de statut glisser déposer", Some(&board.id)).unwrap();
        let b = store.create_note("Statuts", "colonnes kanban pour les statuts", Some(&board.id)).unwrap();
        let c = store.create_note("Kanban bis", "colonnes", Some(&board.id)).unwrap();
        store.create_note("Autre", "rien à voir avec les colonnes", None).unwrap();
        for (item, v) in [(&a, [1.0, 0.0]), (&b, [0.9, 0.1]), (&c, [0.95, 0.05])] {
            store.set_embedding(&item.id, item.updated_at, "m", &v).unwrap();
        }
        assert_eq!(store.board_suggestions(&board.id, "m", 0.8).unwrap().len(), 3);

        store.dismiss_suggestion(&b.id, &a.id).unwrap();
        store.link(&a.id, &c.id, "manual").unwrap();
        let left = store.board_suggestions(&board.id, "m", 0.8).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(store.dismissed_for(&a.id).unwrap(), vec![b.id.clone()]);
        assert_eq!(store.board_edges(&board.id).unwrap().len(), 1);

        let terms = store.shared_terms(&a, &b, 2).unwrap();
        assert_eq!(terms[0], "kanban");
        assert!(!terms.contains(&"pour".to_string()));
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
    fn drawings_roundtrip_and_expose_their_text() {
        let store = Store::open_in_memory().unwrap();
        let drawing = store.create_drawing("Schéma").unwrap();
        let scene = r#"{"elements":[{"type":"text","text":"Serveur"},{"type":"rectangle"},{"type":"text","text":"Base","isDeleted":true}],"files":{}}"#;
        store.save_drawing(&drawing.id, "Archi", scene, "<svg/>").unwrap();
        let saved = store.get_drawing(&drawing.id).unwrap().unwrap();
        assert_eq!(saved.title, "Archi");
        assert_eq!(saved.text(), "Serveur");
        assert!(store.save_drawing("nope", "", "{}", "").is_err());
    }

    #[test]
    fn settings_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("k").unwrap(), None);
        store.set_setting("k", "v").unwrap();
        store.set_setting("k", "w").unwrap();
        assert_eq!(store.setting("k").unwrap().as_deref(), Some("w"));
    }

    #[test]
    fn private_notes_are_not_queued_for_embedding() {
        let store = Store::open_in_memory().unwrap();
        let secret = store.create_note("Journal intime", "secret", None).unwrap();
        let public = store.create_note("Projet", "public", None).unwrap();
        store.set_private(&secret.id, true).unwrap();
        let queued = store.items_missing_embedding("m").unwrap();
        assert_eq!(queued.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), [public.id.as_str()]);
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
        b.merge_snapshot(&a.export_snapshot("a").unwrap()).unwrap();

        a.move_item(&note.id, Some(&board.id)).unwrap();
        a.set_pinned(&note.id, true).unwrap();
        a.set_status(&note.id, Some(STATUSES[0])).unwrap();
        a.mark_reviewed(&reviewed.id, "good").unwrap();
        assert!(a.items_missing_embedding("m").unwrap().is_empty());

        b.merge_snapshot(&a.export_snapshot("a").unwrap()).unwrap();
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
    fn a_question_finds_notes_by_any_meaningful_word() {
        let store = Store::open_in_memory().unwrap();
        let budget = store.create_note("Budget Atlas", "12 000 euros validés", None).unwrap();
        store.create_note("Courses", "Ce que j'ai noté pour les repas", None).unwrap();
        let ask = |q: &str| store.search_question(q, 5).unwrap().into_iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ask("Qu'est-ce que j'ai noté sur les budgets d'Atlas ?"), [budget.id]);
        assert!(ask("Qu'est-ce que j'ai noté ?").is_empty());
        assert_eq!(question_terms("Que dit Camille des fours ?"), ["camille", "four"]);
    }

    #[test]
    fn search_ranks_title_matches_first() {
        let store = Store::open_in_memory().unwrap();
        store.create_note("Entretien Yanis", "plan plan plan", None).unwrap();
        let wanted = store
            .create_note("Plan de lancement de la version 1.0", &"une phrase sans rapport. ".repeat(40), None)
            .unwrap();
        assert_eq!(store.search_text("plan", 10).unwrap()[0].id, wanted.id);
    }

    #[test]
    fn deletions_sync_instead_of_coming_back() {
        let mac = Store::open_in_memory().unwrap();
        let phone = Store::open_in_memory().unwrap();
        let sync = |from: &Store, to: &Store| to.merge_snapshot(&from.export_snapshot("x").unwrap()).unwrap();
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

    fn parent_of(store: &Store, id: &str) -> Option<String> {
        store.list_boards().unwrap().into_iter().find(|b| b.id == id).unwrap().parent_id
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

    #[test]
    fn nested_boards_sync() {
        let a = Store::open_in_memory().unwrap();
        let b = Store::open_in_memory().unwrap();
        // Listed by name: the child comes before its parent in the snapshot.
        let parent = a.create_board("Z parent").unwrap().id;
        let child = a.create_board("A enfant").unwrap().id;
        a.move_board(&child, Some(&parent)).unwrap();
        let sync = |from: &Store, to: &Store| to.merge_snapshot(&from.export_snapshot("x").unwrap()).unwrap().boards_merged;
        assert_eq!(sync(&a, &b), 2);
        assert_eq!(parent_of(&b, &child), Some(parent.clone()));
        assert_eq!(sync(&a, &b), 0);

        let mut old = b.export_snapshot("b").unwrap();
        for board in &mut old.boards {
            board.parent_id = None;
            board.name.push_str(" bis");
            board.updated_at = now_ms() + 1_000;
        }
        a.merge_snapshot(&old).unwrap();
        assert_eq!(parent_of(&a, &child), Some(parent.clone()));
        let fresh = Store::open_in_memory().unwrap();
        fresh.merge_snapshot(&old).unwrap();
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
        b.merge_snapshot(&a.export_snapshot("a").unwrap()).unwrap();
        let old = b.export_snapshot("b").unwrap();

        assert!(a.rename_board(&board.id, "  ").is_err());
        assert!(a.rename_board("absent", "x").is_err());
        a.rename_board(&board.id, " Produit ").unwrap();
        assert_eq!(a.merge_snapshot(&old).unwrap().boards_merged, 0);
        assert_eq!(b.merge_snapshot(&a.export_snapshot("a").unwrap()).unwrap().boards_merged, 1);
        assert_eq!(b.list_boards().unwrap()[0].name, "Produit");
        assert_eq!(a.list_boards().unwrap()[0].name, "Produit");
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

    #[test]
    fn chat_threads_and_messages_lifecycle() {
        let store = Store::open_in_memory().unwrap();
        let t1 = store
            .create_chat_thread("Thread 1", "researcher", "note", Some("note-1"))
            .unwrap();
        let t2 = store
            .create_chat_thread("Thread 2", "writer", "workspace", None)
            .unwrap();

        // Append messages to t1: oldest first, bumps t1.updated_at above t2
        let m1 = store
            .append_chat_message(&t1.id, "user", "Bonjour", "[]", "[]", "[]")
            .unwrap();
        let m2 = store
            .append_chat_message(
                &t1.id,
                "assistant",
                "Salut !",
                r#"[{"tool":"search"}]"#,
                r#"[{"kind":"edit"}]"#,
                r#"[{"id":"n1"}]"#,
            )
            .unwrap();

        let messages = store.list_chat_messages(&t1.id).unwrap();
        assert_eq!(messages, vec![m1, m2]);

        let threads = store.list_chat_threads().unwrap();
        assert_eq!(threads.len(), 2);
        assert_eq!(threads[0].id, t1.id);
        assert!(threads[0].updated_at > t1.updated_at);

        // Update thread fields, including keeping vs clearing scope_id
        store
            .update_chat_thread(&t2.id, Some("Thread 2 renamed"), None, Some("board"), Some(Some("b1")))
            .unwrap();
        let threads = store.list_chat_threads().unwrap();
        assert_eq!(threads[0].id, t2.id);
        assert_eq!(threads[0].title, "Thread 2 renamed");
        assert_eq!(threads[0].agent, "writer");
        assert_eq!(threads[0].scope_kind, "board");
        assert_eq!(threads[0].scope_id.as_deref(), Some("b1"));

        store
            .update_chat_thread(&t2.id, None, Some("editor"), None, Some(None))
            .unwrap();
        let threads = store.list_chat_threads().unwrap();
        assert_eq!(threads[0].agent, "editor");
        assert_eq!(threads[0].scope_id, None);
        assert!(store.update_chat_thread("missing", Some("x"), None, None, None).is_err());

        // Delete thread cascades its messages
        store.delete_chat_thread(&t1.id).unwrap();
        assert!(store.list_chat_messages(&t1.id).unwrap().is_empty());
        assert_eq!(store.list_chat_threads().unwrap().len(), 1);

        // Limit 50 on list_chat_threads
        for i in 0..55 {
            store
                .create_chat_thread(&format!("Bulk {i}"), "researcher", "workspace", None)
                .unwrap();
        }
        let capped = store.list_chat_threads().unwrap();
        assert_eq!(capped.len(), 50);
        assert_eq!(capped[0].title, "Bulk 54");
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
        let report1 = device_b.merge_snapshot(&decoded).unwrap();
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
        let report_noop = device_b.merge_snapshot(&decoded).unwrap();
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

        let report2 = device_b.merge_snapshot(&snap_a2).unwrap();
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
        store_b.merge_snapshot(&snap).unwrap();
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
