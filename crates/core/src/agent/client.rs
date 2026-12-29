use super::prompts::{SUMMARY_AGENT, agent_system_prompt, build_system_prompt};
use super::run::Run;
use super::stream::{SseAccumulator, ToolCall};
use super::tools::tool_definitions;
use super::{AgentEvent, AgentResult, AgentToolbox, ChatTurn, DEFAULT_BASE_URL};
use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;

const MAX_TOOL_ITERATIONS: usize = 6;

/// OpenAI-compatible streaming chat & agent runner (supports OpenRouter, Ollama, LM Studio, etc.).
pub struct ChatClient {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
    model: String,
}

impl ChatClient {
    pub fn new(api_key: String, model: String, base_url: Option<String>) -> Self {
        let resolved_base = base_url
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            client,
            api_key,
            base_url: resolved_base,
            model,
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn run_agent(
        &self,
        agent_id: &str,
        history: &[ChatTurn],
        context_block: &str,
        user_prompt: &str,
        toolbox: &dyn AgentToolbox,
        on_event: impl Fn(AgentEvent) + Send + Sync,
    ) -> Result<AgentResult> {
        let tools = tool_definitions();
        let mut messages = conversation(&build_system_prompt(agent_id, context_block), history, user_prompt);
        let mut run = Run::new(&self.client, toolbox, on_event);

        for iteration in 1..=MAX_TOOL_ITERATIONS {
            // The last turn gets no tool, so it has to answer.
            let allow_tools = iteration < MAX_TOOL_ITERATIONS;
            let response = self.request(&messages, allow_tools.then_some(&tools)).await?;
            let (text, calls) = run.read_answer(response).await?;
            if calls.is_empty() || !allow_tools {
                break;
            }
            messages.push(assistant_turn(text, &calls));
            for call in calls {
                messages.push(run.call_tool(call).await);
            }
        }
        Ok(run.finish())
    }

    pub async fn summarize(&self, page: &str) -> Result<String> {
        let messages = conversation(&agent_system_prompt(SUMMARY_AGENT), &[], page);
        let mut stream = self.request(&messages, None).await?.bytes_stream();
        let mut answer = SseAccumulator::default();
        while let Some(chunk) = stream.next().await {
            answer.push_chunk(&chunk.context("erreur pendant le streaming de la réponse")?, &mut |_| {});
        }
        answer.finish(&mut |_| {});
        Ok(answer.into_parts().0)
    }

    async fn request(&self, messages: &[Value], tools: Option<&Vec<Value>>) -> Result<reqwest::Response> {
        let mut body = json!({ "model": self.model, "messages": messages, "stream": true });
        if let Some(tools) = tools {
            body["tools"] = json!(tools);
            body["tool_choice"] = json!("auto");
        }

        let endpoint = format!("{}/chat/completions", self.base_url);
        let mut request = self.client.post(&endpoint).json(&body);
        if !self.api_key.trim().is_empty() {
            request = request.bearer_auth(self.api_key.trim());
        }
        if self.base_url.contains("openrouter.ai") {
            request = request.header("HTTP-Referer", "https://brain.local").header("X-Title", "Brain");
        }

        let response =
            request.send().await.with_context(|| format!("requête chat impossible vers {endpoint}"))?;
        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            bail!("Erreur API ({status}) : {text}");
        }
        Ok(response)
    }
}

fn conversation(system_prompt: &str, history: &[ChatTurn], user_prompt: &str) -> Vec<Value> {
    let turns = history
        .iter()
        .filter(|turn| matches!(turn.role.as_str(), "assistant" | "user") && !turn.content.trim().is_empty())
        .map(|turn| json!({ "role": turn.role, "content": turn.content }));
    std::iter::once(json!({ "role": "system", "content": system_prompt }))
        .chain(turns)
        .chain([json!({ "role": "user", "content": user_prompt })])
        .collect()
}

fn assistant_turn(text: String, calls: &[ToolCall]) -> Value {
    let calls: Vec<Value> = calls
        .iter()
        .map(|call| {
            json!({
                "id": call.id,
                "type": "function",
                "function": { "name": call.name, "arguments": call.arguments }
            })
        })
        .collect();
    json!({
        "role": "assistant",
        "content": if text.is_empty() { Value::Null } else { Value::String(text) },
        "tool_calls": calls,
    })
}

#[cfg(test)]
mod tests {
    use super::super::Citation;
    use super::*;

    #[test]
    fn chat_client_normalizes_base_url_and_events_serialize_snake_case_tags() {
        let default_client = ChatClient::new(String::new(), "qwen2.5".into(), None);
        assert_eq!(default_client.base_url(), DEFAULT_BASE_URL);
        assert_eq!(default_client.model(), "qwen2.5");

        let ollama = ChatClient::new(
            String::new(),
            "llama3.2".into(),
            Some("http://localhost:11434/v1/".into()),
        );
        assert_eq!(ollama.base_url(), "http://localhost:11434/v1");

        let delta = serde_json::to_value(AgentEvent::Delta {
            text: "Salut".into(),
        })
        .unwrap();
        assert_eq!(delta["type"], "delta");
        assert_eq!(delta["text"], "Salut");

        let citation = serde_json::to_value(AgentEvent::Citation {
            citation: Citation {
                id: "n1".into(),
                title: "Notes".into(),
            },
        })
        .unwrap();
        assert_eq!(citation["type"], "citation");
        assert_eq!(citation["citation"]["id"], "n1");
    }
}
