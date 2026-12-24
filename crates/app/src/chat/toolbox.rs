use super::context::describe_events;
use crate::commands::calendar::installed_calendars;
use crate::state::lock;
use brain_core::{AgentToolbox, Store};
use chrono::NaiveDate;
use std::sync::{Arc, Mutex};

pub(crate) struct StoreToolbox {
    pub(crate) store: Arc<Mutex<Store>>,
}

impl AgentToolbox for StoreToolbox {
    fn search_notes(&self, query: &str, board_id: Option<&str>, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let mut items = store.search_text(query, limit.saturating_mul(2).max(10))?;
        items.retain(|i| !i.private);
        if let Some(bid) = board_id {
            items.retain(|i| i.board_id.as_deref() == Some(bid));
        }
        items.truncate(limit.min(12));
        let results: Vec<serde_json::Value> = items
            .into_iter()
            .map(|i| {
                let excerpt: String = i.body.chars().take(280).collect();
                serde_json::json!({
                    "id": i.id,
                    "title": i.title,
                    "board_id": i.board_id,
                    "status": i.status,
                    "excerpt": excerpt,
                })
            })
            .collect();
        Ok(serde_json::json!({ "notes": results }))
    }

    fn read_note(&self, id: &str) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let Some(item) = store.get_item(id)? else {
            anyhow::bail!("note introuvable : {id}");
        };
        if item.private {
            anyhow::bail!("note privée : accès interdit aux agents cloud");
        }
        Ok(serde_json::json!({
            "id": item.id,
            "title": item.title,
            "body": item.body,
            "board_id": item.board_id,
            "status": item.status,
            "pinned": item.pinned_at.is_some(),
        }))
    }

    fn list_boards(&self) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let boards = store.list_boards()?;
        Ok(serde_json::json!({ "boards": boards }))
    }

    fn get_backlinks(&self, id: &str) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let links: Vec<serde_json::Value> = store
            .backlinks(id)?
            .into_iter()
            .filter(|i| !i.private)
            .map(|i| serde_json::json!({ "id": i.id, "title": i.title }))
            .collect();
        Ok(serde_json::json!({ "backlinks": links }))
    }

    fn list_due_reviews(&self, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let due: Vec<serde_json::Value> = store
            .due_for_review(limit)?
            .into_iter()
            .filter(|i| !i.private)
            .map(|i| {
                let excerpt: String = i.body.chars().take(200).collect();
                serde_json::json!({ "id": i.id, "title": i.title, "excerpt": excerpt })
            })
            .collect();
        Ok(serde_json::json!({ "due": due }))
    }

    fn list_reminders(&self, limit: usize) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        let items: Vec<serde_json::Value> = store
            .list_reminders(false)?
            .into_iter()
            .filter(|r| {
                store
                    .get_item(&r.item_id)
                    .ok()
                    .flatten()
                    .map(|i| !i.private)
                    .unwrap_or(false)
            })
            .take(limit)
            .map(|r| {
                serde_json::json!({
                    "id": r.id,
                    "item_id": r.item_id,
                    "title": r.item_title,
                    "text": r.line_text,
                    "remind_at": r.remind_at,
                    "recurrence": r.recurrence,
                    "status": r.status,
                    "source": r.source,
                })
            })
            .collect();
        Ok(serde_json::json!({ "reminders": items }))
    }

    fn list_events(&self, from: NaiveDate, to: NaiveDate) -> anyhow::Result<serde_json::Value> {
        let store = lock(&self.store);
        if installed_calendars(&store).is_empty() {
            anyhow::bail!("aucun calendrier connecté : l'utilisateur peut en ajouter un dans Réglages > Intégrations > Connecteurs externes");
        }
        Ok(serde_json::json!({ "events": describe_events(&store, from, to)? }))
    }
}
