use super::{Store, ordered_pair};
use super::items::{ITEM_COLUMNS, Item, row_to_item};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

const STOPWORDS: &[&str] = &[
    "avec", "dans", "pour", "sans", "sont", "cette", "cela", "elle", "elles", "nous", "vous", "leur", "leurs",
    "mais", "donc", "comme", "plus", "moins", "tout", "tous", "toute", "toutes", "être", "avoir", "fait",
    "faire", "aussi", "encore", "très", "quand", "alors", "entre", "depuis", "chez", "même", "autre", "autres",
    "this", "that", "with", "from", "have", "will", "your", "about", "there", "their",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Suggestion {
    pub a: String,
    pub b: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scored {
    pub item: Item,
    pub score: f32,
    pub terms: Vec<String>,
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

pub(super) fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if word.chars().count() >= 4 && !STOPWORDS.contains(&word.as_str()) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

impl Store {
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
        let mut stmt = self.conn.prepare(
            "SELECT items.id, embeddings.vector FROM embeddings
             JOIN items ON items.id = embeddings.item_id
             WHERE embeddings.model = ?1 AND items.deleted_at IS NULL",
        )?;
        let mut scores: Vec<(String, f32)> = stmt
            .query_map([model], |row| {
                let blob: Vec<u8> = row.get(1)?;
                Ok((row.get::<_, String>(0)?, cosine(query, &from_blob(&blob))))
            })?
            .filter_map(|r| r.ok())
            .filter(|(id, _)| !exclude.contains(&id.as_str()))
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        scores.truncate(limit);
        let mut scored = Vec::with_capacity(scores.len());
        for (id, score) in scores {
            if let Some(item) = self.get_item(&id)? {
                scored.push(Scored { item, score, terms: Vec::new() });
            }
        }
        Ok(scored)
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
        let mut frequency = self.conn.prepare("SELECT COUNT(*) FROM items_fts WHERE items_fts MATCH ?1")?;
        let mut shared = Vec::new();
        for word in words(&a.embedding_text()).into_iter().filter(|w| words_b.contains(w)) {
            let notes: i64 = frequency.query_row([format!("\"{word}\"")], |row| row.get(0))?;
            shared.push((notes, std::cmp::Reverse(word.len()), word));
        }
        shared.sort_by_key(|(notes, length, _)| (*notes, *length));
        Ok(shared.into_iter().take(n).map(|(_, _, word)| word).collect())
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn private_notes_are_not_queued_for_embedding() {
        let store = Store::open_in_memory().unwrap();
        let secret = store.create_note("Journal intime", "secret", None).unwrap();
        let public = store.create_note("Projet", "public", None).unwrap();
        store.set_private(&secret.id, true).unwrap();
        let queued = store.items_missing_embedding("m").unwrap();
        assert_eq!(queued.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), [public.id.as_str()]);
    }
}
