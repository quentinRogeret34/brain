use super::{LOCAL_AUTHOR, LOCAL_WORKSPACE, Store, now_ms, ordered_pair};
use super::items::{ITEM_COLUMNS, Item, row_to_item};
use anyhow::{Result, bail};
use rusqlite::params;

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

impl Store {
    pub(super) fn index_wiki_links(&self, id: &str, body: &str) -> Result<()> {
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
        let mut stmt = self
            .conn
            .prepare("SELECT id, title FROM items WHERE deleted_at IS NULL ORDER BY updated_at DESC")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            if normalize_title(&row.get::<_, String>(1)?) == wanted {
                return self.get_item(&row.get::<_, String>(0)?);
            }
        }
        Ok(None)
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
        self.atomically(|| {
            let sources = self.backlinks_for_title(old_title, None)?;
            for source in &sources {
                let body = retarget_wiki_links(&source.body, old_title, new_title);
                self.update_item(&source.id, &source.title, &body)?;
            }
            Ok(sources.len())
        })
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
                    "DROP INDEX items_board; DROP INDEX edges_target; DROP TRIGGER items_deleted; DROP TRIGGER boards_deleted; DROP TABLE deletions;
                     DROP TABLE wiki_links; DROP INDEX items_daily_date;
                     ALTER TABLE items DROP COLUMN daily_date; ALTER TABLE items DROP COLUMN pinned_at;
                     ALTER TABLE items DROP COLUMN status;
                     ALTER TABLE items DROP COLUMN private; ALTER TABLE items DROP COLUMN review_count;
                     ALTER TABLE items DROP COLUMN next_review_at;
                     ALTER TABLE boards DROP COLUMN updated_at; ALTER TABLE boards DROP COLUMN parent_id;
                     ALTER TABLE embeddings DROP COLUMN source_updated_at;
                     DROP TABLE dismissed_suggestions; DROP TABLE board_nodes; DROP TABLE drawings;
                     DROP TABLE chat_messages; DROP TABLE chat_threads; DROP TABLE note_revisions;
                     DROP TABLE reminders; DROP TABLE calendar_events; DROP TABLE attachments;
                     PRAGMA user_version = 1;",
                )
                .unwrap();
            (t.id, s.id)
        };
        let store = Store::open(&path).unwrap();
        assert_eq!(store.backlinks(&target).unwrap()[0].id, source);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
