use super::Store;
use super::items::{ITEM_COLUMNS, Item, row_to_item};
use anyhow::Result;
use rusqlite::params;
use std::collections::HashMap;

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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
