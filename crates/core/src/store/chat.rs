use super::{Store, now_ms};
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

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

impl Store {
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

    /// Keeps what became of a proposal, with the note it created. Does nothing for a proposal that is not saved.
    pub fn settle_proposal(&self, proposal_id: &str, status: &str, item_id: Option<&str>) -> Result<()> {
        let saved: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT id, proposals_json FROM chat_messages WHERE instr(proposals_json, ?1)",
                [proposal_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((message_id, json)) = saved else { return Ok(()) };
        let mut proposals: Vec<serde_json::Value> = serde_json::from_str(&json)?;
        for proposal in proposals.iter_mut().filter(|proposal| proposal["id"] == proposal_id) {
            proposal["status"] = status.into();
            if let Some(item_id) = item_id {
                proposal["payload"]["item_id"] = item_id.into();
            }
        }
        self.conn.execute(
            "UPDATE chat_messages SET proposals_json = ?2 WHERE id = ?1",
            params![message_id, serde_json::to_string(&proposals)?],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_proposal_keeps_its_status_and_its_note() {
        let store = Store::open_in_memory().unwrap();
        let thread = store.create_chat_thread("Bébé", "chat", "all", None).unwrap();
        let proposals = r#"[{"id":"p1","kind":"create_note","payload":{"title":"A"},"status":"pending"},{"id":"p2","status":"pending"}]"#;
        store.append_chat_message(&thread.id, "assistant", "", "[]", proposals, "[]").unwrap();
        store.settle_proposal("p1", "applied", Some("n1")).unwrap();
        store.settle_proposal("p2", "ignored", None).unwrap();
        store.settle_proposal("unknown", "applied", None).unwrap();

        let saved: serde_json::Value =
            serde_json::from_str(&store.list_chat_messages(&thread.id).unwrap()[0].proposals_json).unwrap();
        assert_eq!(saved[0]["status"], "applied");
        assert_eq!(saved[0]["payload"], serde_json::json!({ "title": "A", "item_id": "n1" }));
        assert_eq!(saved[1], serde_json::json!({ "id": "p2", "status": "ignored" }));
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
}
