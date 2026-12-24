use super::Citation;
use std::collections::{HashMap, HashSet};

/// Extracts `[[Title]]` wiki-links from `text`, matching case-insensitively against `known_notes`
/// `(id, title)` pairs and deduplicating by note id while preserving first-seen order.
pub fn extract_citations(text: &str, known_notes: &[(String, String)]) -> Vec<Citation> {
    if text.is_empty() || known_notes.is_empty() {
        return Vec::new();
    }

    let mut by_title: HashMap<String, (&str, &str)> = HashMap::with_capacity(known_notes.len());
    for (id, title) in known_notes {
        let clean_id = id.trim();
        let clean_title = title.trim();
        if clean_id.is_empty() || clean_title.is_empty() {
            continue;
        }
        by_title
            .entry(clean_title.to_lowercase())
            .or_insert((clean_id, clean_title));
    }

    let mut citations = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut rest = text;

    while let Some(open_pos) = rest.find("[[") {
        let after_open = &rest[open_pos + 2..];
        let Some(close_pos) = after_open.find("]]") else {
            break;
        };
        let raw_link = &after_open[..close_pos];
        rest = &after_open[close_pos + 2..];

        // Support nested accidental `[[` by ignoring anything containing a newline or `[[`.
        if raw_link.contains('\n') || raw_link.contains("[[") {
            continue;
        }

        let target = raw_link
            .split('|')
            .next()
            .unwrap_or(raw_link)
            .split('#')
            .next()
            .unwrap_or(raw_link)
            .trim();
        if target.is_empty() {
            continue;
        }

        if let Some(&(id, title)) = by_title.get(&target.to_lowercase())
            && seen_ids.insert(id)
        {
            citations.push(Citation {
                id: id.to_string(),
                title: title.to_string(),
            });
        }
    }

    citations
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_citations_matches_case_insensitively_and_deduplicates() {
        let known = vec![
            ("id-1".into(), "Répétition Espacée".into()),
            ("id-2".into(), "Architecture Brain".into()),
            ("id-3".into(), "Notes privées".into()),
        ];

        let text = concat!(
            "Voir [[répétition espacée]] pour l'effet test, ",
            "puis [[Architecture Brain#Sync|la partie sync]] et encore ",
            "[[RÉPÉTITION ESPACÉE]] ou [[Note inconnue]] et [[]]."
        );

        let citations = extract_citations(text, &known);
        assert_eq!(
            citations,
            vec![
                Citation {
                    id: "id-1".into(),
                    title: "Répétition Espacée".into(),
                },
                Citation {
                    id: "id-2".into(),
                    title: "Architecture Brain".into(),
                },
            ]
        );
    }
}
