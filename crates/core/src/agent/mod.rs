//! The chat agents: what they are told, the tools they can call, and the loop that runs them.

mod citations;
mod client;
mod prompts;
mod run;
mod stream;
mod tools;
mod web_search;

pub use citations::extract_citations;
pub use client::ChatClient;
pub use prompts::builtin_agents;
pub use web_search::web_search;
pub(crate) use prompts::agent_system_prompt;

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";

/// Metadata describing one built-in specialized agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: String,
    pub label: String,
    pub description: String,
    pub placeholder: String,
    pub supports_web: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStep {
    pub id: String,
    pub tool: String,
    pub label: String,
    pub status: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub payload: Value,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    Delta { text: String },
    Step { step: ToolStep },
    Proposal { proposal: Proposal },
    Citation { citation: Citation },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentResult {
    pub content: String,
    pub steps: Vec<ToolStep>,
    pub proposals: Vec<Proposal>,
    pub citations: Vec<Citation>,
}

/// Read-only toolbox executed synchronously by the host so no storage lock is held across `.await`.
pub trait AgentToolbox: Send + Sync {
    fn search_notes(
        &self,
        query: &str,
        board_id: Option<&str>,
        limit: usize,
    ) -> Result<Value>;
    fn read_note(&self, id: &str) -> Result<Value>;
    fn list_boards(&self) -> Result<Value>;
    fn get_backlinks(&self, id: &str) -> Result<Value>;
    fn list_due_reviews(&self, limit: usize) -> Result<Value>;
    fn list_reminders(&self, _limit: usize) -> Result<Value> {
        Ok(json!({ "reminders": [] }))
    }
    /// The meetings from one day to another, both included.
    fn list_events(&self, _from: NaiveDate, _to: NaiveDate) -> Result<Value> {
        Ok(json!({ "events": [] }))
    }
}
