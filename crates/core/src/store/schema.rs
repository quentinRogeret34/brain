

pub(super) const SCHEMA: &str = "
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
pub(super) const MIGRATIONS: &[&str] = &["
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
", "
CREATE TABLE calendar_events (
    connector TEXT NOT NULL,
    id TEXT NOT NULL,
    calendar TEXT NOT NULL,
    title TEXT NOT NULL,
    starts_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    all_day INTEGER NOT NULL,
    location TEXT NOT NULL,
    join_url TEXT,
    attendees TEXT NOT NULL,
    PRIMARY KEY (connector, id)
);
CREATE INDEX calendar_events_start ON calendar_events(starts_at);
", "
DROP TRIGGER items_au;
CREATE TRIGGER items_au AFTER UPDATE OF title, body ON items BEGIN
    INSERT INTO items_fts(items_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
    INSERT INTO items_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;
CREATE INDEX items_board ON items(board_id);
CREATE INDEX edges_target ON edges(target);
CREATE INDEX dismissed_suggestions_other ON dismissed_suggestions(other_id);
", "
CREATE TABLE attachments (
    id TEXT PRIMARY KEY,
    mime TEXT NOT NULL,
    data BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    sent_to TEXT
);
"];

// The migration that creates wiki_links; existing bodies must be parsed in Rust once it runs.
pub(super) const WIKI_LINKS_MIGRATION: u32 = 2;
pub(super) const REMINDERS_MIGRATION: u32 = 7;
