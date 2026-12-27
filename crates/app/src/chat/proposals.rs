use crate::state::{CmdResult, err};
use brain_core::{Proposal, Store};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct ApplyProposalResult {
    /// The note, or the board for `create_board`.
    item_id: String,
    revision_id: Option<String>,
    message: String,
}

impl ApplyProposalResult {
    pub(crate) fn item_id(&self) -> &str {
        &self.item_id
    }
}

fn proposal_board_path(proposal: &Proposal) -> CmdResult<Vec<String>> {
    serde_json::from_value::<Option<Vec<String>>>(proposal.payload["board_path"].clone())
        .map(Option::unwrap_or_default)
        .map_err(|_| "board_path invalide dans la proposition".into())
}

pub(crate) fn apply_proposal(store: &Store, proposal: &Proposal) -> CmdResult<ApplyProposalResult> {
    match proposal.kind.as_str() {
        "edit_note" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let rev = store.save_revision(item_id, "Avant édition IA").map_err(err)?;
            let new_title = proposal.payload["new_title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&current.title);
            let new_body = proposal.payload["new_body"]
                .as_str()
                .unwrap_or(&current.body);
            store.update_item(item_id, new_title, new_body).map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id: Some(rev.id),
                message: "Modifications appliquées à la note".into(),
            })
        }
        "insert_snippet" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let snippet = proposal.payload["snippet"]
                .as_str()
                .ok_or("snippet manquant dans la proposition")?
                .trim_matches('\n');
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let rev = store.save_revision(item_id, "Avant insertion IA").map_err(err)?;
            let sep = if current.body.trim().is_empty() { "" } else { "\n\n" };
            let next_body = format!("{}{sep}{snippet}", current.body.trim_end());
            store
                .update_item(item_id, &current.title, &next_body)
                .map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id: Some(rev.id),
                message: "Bloc inséré dans la note".into(),
            })
        }
        "create_note" => {
            let title = proposal.payload["title"].as_str().unwrap_or("Sans titre");
            let body = proposal.payload["body"].as_str().unwrap_or("");
            let board_id = store
                .ensure_board_path(&proposal_board_path(proposal)?)
                .map_err(err)?
                .or_else(|| proposal.payload["board_id"].as_str().map(str::to_string));
            let item = store.create_note(title, body, board_id.as_deref()).map_err(err)?;
            Ok(ApplyProposalResult {
                item_id: item.id,
                revision_id: None,
                message: format!("Note « {} » créée", item.title),
            })
        }
        "create_board" => {
            let path = proposal_board_path(proposal)?;
            let board_id = store
                .ensure_board_path(&path)
                .map_err(err)?
                .ok_or("board_path manquant dans la proposition")?;
            Ok(ApplyProposalResult {
                item_id: board_id,
                revision_id: None,
                message: format!("Board « {} » créé", path.join(" / ")),
            })
        }
        "classify_note" => {
            let item_id = proposal.payload["item_id"]
                .as_str()
                .ok_or("item_id manquant dans la proposition")?;
            let current = store
                .get_item(item_id)
                .map_err(err)?
                .ok_or("Note introuvable")?;
            let mut revision_id = None;
            if let Some(bid) = proposal.payload["board_id"].as_str().filter(|s| !s.is_empty()) {
                store.move_item(item_id, Some(bid)).map_err(err)?;
            } else if let Some(bname) = proposal.payload["board_name"].as_str().filter(|s| !s.is_empty()) {
                let boards = store.list_boards().map_err(err)?;
                if let Some(found) = boards.iter().find(|b| b.name.eq_ignore_ascii_case(bname)) {
                    store.move_item(item_id, Some(&found.id)).map_err(err)?;
                }
            }
            if let Some(status) = proposal.payload["status"].as_str() {
                let s = if status.is_empty() { None } else { Some(status) };
                store.set_status(item_id, s).map_err(err)?;
            }
            if let Some(pin) = proposal.payload["pin"].as_bool() {
                store.set_pinned(item_id, pin).map_err(err)?;
            }
            if let Some(links) = proposal.payload["links"].as_array() {
                let missing: Vec<String> = links
                    .iter()
                    .filter_map(|v| v.as_str().map(str::trim))
                    .filter(|t| !t.is_empty() && !current.body.contains(&format!("[[{t}]]")))
                    .map(|t| format!("[[{t}]]"))
                    .collect();
                if !missing.is_empty() {
                    let rev = store.save_revision(item_id, "Avant liens IA").map_err(err)?;
                    revision_id = Some(rev.id);
                    let sep = if current.body.trim().is_empty() { "" } else { "\n\n" };
                    let next_body = format!("{}{sep}Voir aussi : {}", current.body.trim_end(), missing.join(" · "));
                    store
                        .update_item(item_id, &current.title, &next_body)
                        .map_err(err)?;
                }
            }
            Ok(ApplyProposalResult {
                item_id: item_id.to_string(),
                revision_id,
                message: "Classification appliquée".into(),
            })
        }
        other => Err(format!("Type de proposition inconnu : {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposed_note_is_filed_in_a_board_created_with_it() {
        let store = Store::open_in_memory().unwrap();
        let research = store.create_board("Recherche").unwrap().id;
        let apply = |kind: &str, payload: serde_json::Value| {
            let proposal = Proposal {
                id: "p".into(),
                kind: kind.into(),
                title: String::new(),
                summary: String::new(),
                payload,
                status: "pending".into(),
            };
            apply_proposal(&store, &proposal)
        };

        let path = serde_json::json!(["Recherche", "IA"]);
        let note = apply("create_note", serde_json::json!({ "title": "Inférence", "body": "", "board_path": path })).unwrap();
        let board_id = store.get_item(&note.item_id).unwrap().unwrap().board_id.unwrap();
        let board = store.list_boards().unwrap().into_iter().find(|b| b.id == board_id).unwrap();
        assert_eq!((board.name.as_str(), board.parent_id), ("IA", Some(research.clone())));
        assert_eq!(apply("create_board", serde_json::json!({ "board_path": path })).unwrap().item_id, board_id);

        let loose = apply("create_note", serde_json::json!({ "title": "Libre", "board_path": null })).unwrap();
        assert_eq!(store.get_item(&loose.item_id).unwrap().unwrap().board_id, None);
        let known = apply("create_note", serde_json::json!({ "title": "Connue", "board_id": research })).unwrap();
        assert_eq!(store.get_item(&known.item_id).unwrap().unwrap().board_id, Some(research));
        assert!(apply("create_note", serde_json::json!({ "title": "Mal formée", "board_path": "Recherche" })).is_err());
        assert!(apply("create_board", serde_json::json!({})).is_err());
    }
}
