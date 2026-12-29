use crate::chat::context::NoteBudget;
use crate::chat::toolbox::StoreToolbox;
use crate::state::{AppState, CmdResult, lock};
use brain_core::{AgentEvent, AgentResult, ChatClient, ChatTurn, Store, run_cli_agent, summarize_with_cli};
use std::sync::{Arc, Mutex};

/// Who answers the chat: an API that calls tools on the notes, or a command line tool of this machine.
pub(crate) enum Backend {
    Api(ChatClient),
    Cli { id: String, model: Option<String> },
}

impl Backend {
    pub(crate) fn resolve(state: &AppState) -> CmdResult<Self> {
        let id = state.effective_backend();
        if id != "api" {
            let model = Some(state.chat_cli_model()).filter(|model| !model.trim().is_empty());
            return Ok(Self::Cli { id, model });
        }
        let api_key = lock(&state.api_key).clone().unwrap_or_default();
        if api_key.is_empty() && !state.has_local_api() {
            return Err(if cfg!(mobile) {
                "Ajoute une clé OpenRouter (ou une URL Ollama accessible sur ton réseau) dans Réglages."
            } else {
                "Ajoute une clé OpenRouter dans Réglages, ou choisis un CLI local (Claude Code, agy, Gemini)."
            }
            .into());
        }
        Ok(Self::Api(ChatClient::new(api_key, state.chat_model(), Some(state.chat_base_url()))))
    }

    pub(crate) fn has_tools(&self) -> bool {
        matches!(self, Self::Api(_))
    }

    pub(crate) fn note_budget(&self) -> NoteBudget {
        if self.has_tools() { NoteBudget::API } else { NoteBudget::CLI }
    }

    pub(crate) async fn summarize(self, page: &str) -> anyhow::Result<String> {
        match self {
            Self::Api(client) => client.summarize(page).await,
            Self::Cli { id, model } => summarize_with_cli(&id, model.as_deref(), page).await,
        }
    }

    pub(crate) async fn run(
        self,
        store: Arc<Mutex<Store>>,
        agent: &str,
        history: &[ChatTurn],
        context: &str,
        prompt: &str,
        on_event: impl Fn(AgentEvent) + Send + Sync + 'static,
    ) -> anyhow::Result<AgentResult> {
        match self {
            Self::Api(client) => {
                client.run_agent(agent, history, context, prompt, &StoreToolbox { store }, on_event).await
            }
            Self::Cli { id, model } => {
                run_cli_agent(&id, model.as_deref(), agent, history, context, prompt, on_event).await
            }
        }
    }
}
