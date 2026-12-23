use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";
const MAX_TOOL_ITERATIONS: usize = 6;
const MAX_WEB_RESULTS: usize = 5;
const MAX_TOOL_RESULT_BYTES: usize = 48_000;

/// Metadata describing one built-in specialized agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: String,
    pub label: String,
    pub description: String,
    pub placeholder: String,
    pub supports_web: bool,
}

/// Returns the 6 built-in Brain agents (in French).
pub fn builtin_agents() -> Vec<AgentSpec> {
    vec![
        AgentSpec {
            id: "chat".into(),
            label: "Chat".into(),
            description: "Interroge tes notes avec citations [[Titre]].".into(),
            placeholder: "Pose une question sur tes notes…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "redacteur".into(),
            label: "Rédacteur".into(),
            description: "Reformule, structure ou améliore une note via proposition de diff.".into(),
            placeholder: "Demande une reformulation, un plan ou une amélioration…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "recherche".into(),
            label: "Recherche web".into(),
            description: "Cherche sur le web et propose une note sourcée reliée à ton savoir."
                .into(),
            placeholder: "Sujet à rechercher sur le web et relier à tes notes…".into(),
            supports_web: true,
        },
        AgentSpec {
            id: "mermaid".into(),
            label: "Mermaid".into(),
            description: "Crée ou corrige des diagrammes Mermaid à insérer dans la note.".into(),
            placeholder: "Décris le diagramme Mermaid à créer ou corriger…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "classifieur".into(),
            label: "Classifieur".into(),
            description:
                "Propose board, statut, épinglage et liens [[ ]] sans toucher aux notes seul."
                    .into(),
            placeholder: "Analyse cette note pour proposer board, statut et liens…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "coach".into(),
            label: "Coach cognitif".into(),
            description: "Interrogation élaborative & rappel actif : pose des questions pour ancrer tes idées au lieu de résumer passivement.".into(),
            placeholder: "Teste ta compréhension ou demande une question de rappel actif…".into(),
            supports_web: false,
        },
    ]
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct WebSearchHit {
    title: String,
    url: String,
    snippet: String,
}

/// Lightweight keyless web search via DuckDuckGo HTML with Instant Answer API fallback.
pub async fn web_search(client: &reqwest::Client, query: &str) -> Result<Value> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(json!({ "query": "", "results": [] }));
    }

    let encoded = percent_encode(trimmed);
    let mut hits = fetch_ddg_html(client, &encoded).await.unwrap_or_default();

    let mut fallback_error: Option<String> = None;
    if hits.is_empty() {
        match fetch_ddg_instant_answer(client, &encoded).await {
            Ok(found) => hits = found,
            Err(err) => fallback_error = Some(err.to_string()),
        }
    }

    hits.truncate(MAX_WEB_RESULTS);

    if hits.is_empty()
        && let Some(err) = fallback_error
    {
        return Ok(json!({
            "query": trimmed,
            "results": [],
            "warning": format!("Recherche web indisponible : {err}")
        }));
    }

    Ok(json!({
        "query": trimmed,
        "results": hits
    }))
}

async fn fetch_ddg_html(client: &reqwest::Client, encoded_query: &str) -> Result<Vec<WebSearchHit>> {
    let url = format!("https://html.duckduckgo.com/html/?q={encoded_query}");
    let response = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
        )
        .header(reqwest::header::ACCEPT_LANGUAGE, "fr-FR,fr;q=0.9,en;q=0.8")
        .send()
        .await
        .context("requête DuckDuckGo HTML impossible")?;

    if !response.status().is_success() {
        bail!("DuckDuckGo HTML {}", response.status());
    }

    let html = response.text().await.context("lecture HTML DuckDuckGo impossible")?;
    Ok(parse_ddg_html(&html, MAX_WEB_RESULTS))
}

async fn fetch_ddg_instant_answer(
    client: &reqwest::Client,
    encoded_query: &str,
) -> Result<Vec<WebSearchHit>> {
    let url = format!(
        "https://api.duckduckgo.com/?q={encoded_query}&format=json&no_html=1&skip_disambig=1"
    );
    let response = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(reqwest::header::USER_AGENT, "Brain/0.1")
        .send()
        .await
        .context("requête DuckDuckGo Instant Answer impossible")?;

    if !response.status().is_success() {
        bail!("DuckDuckGo API {}", response.status());
    }

    let body: Value = response
        .json()
        .await
        .context("réponse JSON DuckDuckGo invalide")?;

    let mut hits = Vec::new();
    let mut seen_urls = HashSet::new();

    if let (Some(abstract_text), Some(abstract_url)) = (
        body.get("AbstractText").and_then(Value::as_str),
        body.get("AbstractURL").and_then(Value::as_str),
    ) && !abstract_text.trim().is_empty()
        && !abstract_url.trim().is_empty()
    {
        let title = body
            .get("Heading")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(abstract_url)
            .trim()
            .to_string();
        let url_str = abstract_url.trim().to_string();
        if seen_urls.insert(url_str.clone()) {
            hits.push(WebSearchHit {
                title,
                url: url_str,
                snippet: abstract_text.trim().to_string(),
            });
        }
    }

    if let Some(topics) = body.get("RelatedTopics").and_then(Value::as_array) {
        collect_ddg_topics(topics, &mut hits, &mut seen_urls, MAX_WEB_RESULTS);
    }

    Ok(hits)
}

fn collect_ddg_topics(
    topics: &[Value],
    hits: &mut Vec<WebSearchHit>,
    seen_urls: &mut HashSet<String>,
    limit: usize,
) {
    for topic in topics {
        if hits.len() >= limit {
            break;
        }
        if let Some(nested) = topic.get("Topics").and_then(Value::as_array) {
            collect_ddg_topics(nested, hits, seen_urls, limit);
            continue;
        }
        let Some(text) = topic.get("Text").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = topic.get("FirstURL").and_then(Value::as_str) else {
            continue;
        };
        let clean_text = text.trim();
        let clean_url = url.trim();
        if clean_text.is_empty() || clean_url.is_empty() {
            continue;
        }
        if !seen_urls.insert(clean_url.to_string()) {
            continue;
        }
        let (title, snippet) = match clean_text.split_once(" - ") {
            Some((head, rest)) => (head.trim().to_string(), rest.trim().to_string()),
            None => (clean_text.to_string(), clean_text.to_string()),
        };
        hits.push(WebSearchHit {
            title,
            url: clean_url.to_string(),
            snippet,
        });
    }
}

fn parse_ddg_html(html: &str, limit: usize) -> Vec<WebSearchHit> {
    let mut hits = Vec::new();
    let mut seen_urls = HashSet::new();
    let mut cursor = 0;

    while hits.len() < limit {
        let Some(rel_anchor_class) = html[cursor..].find("result__a") else {
            break;
        };
        let class_pos = cursor + rel_anchor_class;
        let Some(tag_start) = html[..class_pos].rfind("<a") else {
            cursor = class_pos + "result__a".len();
            continue;
        };
        let Some(rel_tag_end) = html[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_tag_end;
        let open_tag = &html[tag_start..=tag_end];

        let Some(rel_close_a) = html[tag_end + 1..].find("</a>") else {
            break;
        };
        let close_a = tag_end + 1 + rel_close_a;
        let raw_title = &html[tag_end + 1..close_a];

        cursor = close_a + "</a>".len();

        let Some(raw_href) = extract_html_attr(open_tag, "href") else {
            continue;
        };
        let decoded_href = decode_html_entities(raw_href);
        let url = unwrap_ddg_url(&decoded_href);
        if !url.starts_with("http://") && !url.starts_with("https://") {
            continue;
        }
        if !seen_urls.insert(url.clone()) {
            continue;
        }

        let title = collapse_whitespace(&decode_html_entities(&strip_html_tags(raw_title)));
        if title.is_empty() {
            continue;
        }

        let next_result_end = html[cursor..]
            .find("result__a")
            .map(|offset| cursor + offset)
            .unwrap_or(html.len());
        let block = &html[cursor..next_result_end];
        let snippet = extract_class_inner_text(block, "result__snippet").unwrap_or_default();

        hits.push(WebSearchHit {
            title,
            url,
            snippet,
        });
    }

    hits
}

fn extract_class_inner_text(fragment: &str, class_needle: &str) -> Option<String> {
    let class_pos = fragment.find(class_needle)?;
    let tag_start = fragment[..class_pos].rfind('<')?;
    let tag_end = tag_start + fragment[tag_start..].find('>')?;
    let tag_name: String = fragment[tag_start + 1..tag_end]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if tag_name.is_empty() {
        return None;
    }
    let close_needle = format!("</{tag_name}>");
    let close_pos = tag_end + 1 + fragment[tag_end + 1..].find(&close_needle)?;
    let raw_inner = &fragment[tag_end + 1..close_pos];
    let text = collapse_whitespace(&decode_html_entities(&strip_html_tags(raw_inner)));
    if text.is_empty() { None } else { Some(text) }
}

fn extract_html_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(start) = tag.find(&needle) {
            let value_start = start + needle.len();
            if let Some(end) = tag[value_start..].find(quote) {
                return Some(&tag[value_start..value_start + end]);
            }
        }
    }
    None
}

fn unwrap_ddg_url(href: &str) -> String {
    let trimmed = href.trim();
    if let Some(query_pos) = trimmed.find('?') {
        for pair in trimmed[query_pos + 1..].split('&') {
            if let Some(encoded) = pair.strip_prefix("uddg=") {
                let decoded = percent_decode(encoded);
                if decoded.starts_with("http://") || decoded.starts_with("https://") {
                    return decoded;
                }
            }
        }
    }
    if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(rel_semi) = input[i..].find(';')
            && rel_semi <= 10
        {
            let entity = &input[i + 1..i + rel_semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" | "#x27" => Some('\''),
                "nbsp" => Some(' '),
                s if s.starts_with("#x") || s.starts_with("#X") => {
                    u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32)
                }
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                i += rel_semi + 1;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            other => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(other >> 4) as usize] as char);
                out.push(HEX[(other & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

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
        let system_prompt = build_system_prompt(agent_id, context_block);
        let tools = tool_definitions();

        let mut messages = Vec::with_capacity(history.len() + 2);
        messages.push(json!({
            "role": "system",
            "content": system_prompt,
        }));

        for turn in history {
            let role = match turn.role.as_str() {
                "assistant" => "assistant",
                "user" => "user",
                _ => continue,
            };
            if !turn.content.trim().is_empty() {
                messages.push(json!({
                    "role": role,
                    "content": turn.content,
                }));
            }
        }

        messages.push(json!({
            "role": "user",
            "content": user_prompt,
        }));

        let mut full_content = String::new();
        let mut steps: Vec<ToolStep> = Vec::new();
        let mut proposals: Vec<Proposal> = Vec::new();
        let mut citations: Vec<Citation> = Vec::new();
        let mut cited_ids: HashSet<String> = HashSet::new();
        let mut known_notes: Vec<(String, String)> = Vec::new();
        let mut known_note_ids: HashSet<String> = HashSet::new();
        let mut search_hits: Vec<(String, String)> = Vec::new();

        for iteration in 0..MAX_TOOL_ITERATIONS {
            let allow_tools = iteration + 1 < MAX_TOOL_ITERATIONS;
            let mut body = json!({
                "model": self.model,
                "messages": messages,
                "stream": true,
            });
            if allow_tools {
                body["tools"] = Value::Array(tools.clone());
                body["tool_choice"] = json!("auto");
            }

            let endpoint = format!("{}/chat/completions", self.base_url);
            let mut request = self.client.post(&endpoint).json(&body);
            if !self.api_key.trim().is_empty() {
                request = request.bearer_auth(self.api_key.trim());
            }
            if self.base_url.contains("openrouter.ai") {
                request = request
                    .header("HTTP-Referer", "https://brain.local")
                    .header("X-Title", "Brain");
            }

            let response = request
                .send()
                .await
                .with_context(|| format!("requête chat impossible vers {endpoint}"))?;

            let status = response.status();
            if !status.is_success() {
                let err_text = response.text().await.unwrap_or_default();
                bail!("Erreur API ({status}) : {err_text}");
            }

            let mut accumulator = SseAccumulator::default();
            let mut turn_started_text = false;
            let mut stream = response.bytes_stream();

            while let Some(chunk_res) = stream.next().await {
                let chunk = chunk_res.context("erreur pendant le streaming de la réponse")?;
                accumulator.push_chunk(&chunk, &mut |delta| {
                    if !turn_started_text
                        && !full_content.is_empty()
                        && !full_content.ends_with('\n')
                    {
                        let sep = "\n\n".to_string();
                        full_content.push_str(&sep);
                        on_event(AgentEvent::Delta { text: sep });
                    }
                    turn_started_text = true;
                    full_content.push_str(&delta);
                    on_event(AgentEvent::Delta { text: delta });
                });
            }

            accumulator.finish(&mut |delta| {
                if !turn_started_text
                    && !full_content.is_empty()
                    && !full_content.ends_with('\n')
                {
                    let sep = "\n\n".to_string();
                    full_content.push_str(&sep);
                    on_event(AgentEvent::Delta { text: sep });
                }
                turn_started_text = true;
                full_content.push_str(&delta);
                on_event(AgentEvent::Delta { text: delta });
            });

            let (turn_text, mut tool_calls) = accumulator.into_parts();
            if tool_calls.is_empty() || !allow_tools {
                break;
            }

            for call in &mut tool_calls {
                if call.id.trim().is_empty() {
                    call.id = format!("call_{}", Uuid::new_v4().simple());
                }
            }

            let serialized_calls: Vec<Value> = tool_calls
                .iter()
                .map(|call| {
                    json!({
                        "id": call.id,
                        "type": "function",
                        "function": {
                            "name": call.name,
                            "arguments": call.arguments,
                        }
                    })
                })
                .collect();

            messages.push(json!({
                "role": "assistant",
                "content": if turn_text.is_empty() { Value::Null } else { Value::String(turn_text) },
                "tool_calls": serialized_calls,
            }));

            for call in tool_calls {
                let step_id = Uuid::new_v4().to_string();
                let label = tool_label(&call.name).to_string();
                let parsed_args = parse_tool_arguments(&call.arguments);

                let running_summary = match &parsed_args {
                    Ok(args) => summarize_tool_call(&call.name, args),
                    Err(_) => "Analyse des arguments…".into(),
                };
                on_event(AgentEvent::Step {
                    step: ToolStep {
                        id: step_id.clone(),
                        tool: call.name.clone(),
                        label: label.clone(),
                        status: "running".into(),
                        summary: running_summary,
                    },
                });

                let outcome = match parsed_args {
                    Ok(args) => {
                        self.execute_tool(
                            &call.name,
                            &args,
                            toolbox,
                            &mut proposals,
                            &mut citations,
                            &mut cited_ids,
                            &mut known_notes,
                            &mut known_note_ids,
                            &mut search_hits,
                            &on_event,
                        )
                        .await
                    }
                    Err(err) => Err(err),
                };

                let (status_str, done_summary, tool_content) = match outcome {
                    Ok(value) => {
                        let summary = summarize_tool_result(&call.name, &value);
                        let content = encode_tool_output(&value);
                        ("done".to_string(), summary, content)
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        (
                            "error".to_string(),
                            truncate_chars(&msg, 120),
                            json!({ "error": msg }).to_string(),
                        )
                    }
                };

                let final_step = ToolStep {
                    id: step_id,
                    tool: call.name,
                    label,
                    status: status_str,
                    summary: done_summary,
                };
                on_event(AgentEvent::Step {
                    step: final_step.clone(),
                });
                steps.push(final_step);

                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call.id,
                    "content": tool_content,
                }));
            }
        }

        // Match any [[Title]] references in the final text against notes discovered during tool calls.
        for citation in extract_citations(&full_content, &known_notes) {
            if cited_ids.insert(citation.id.clone()) {
                on_event(AgentEvent::Citation {
                    citation: citation.clone(),
                });
                citations.push(citation);
            }
        }

        // If search_notes returned hits but no explicit citation was emitted yet, attach up to 3 top hits.
        if citations.is_empty() {
            for (id, title) in search_hits.into_iter().take(3) {
                if cited_ids.insert(id.clone()) {
                    let citation = Citation { id, title };
                    on_event(AgentEvent::Citation {
                        citation: citation.clone(),
                    });
                    citations.push(citation);
                }
            }
        }

        Ok(AgentResult {
            content: full_content,
            steps,
            proposals,
            citations,
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_tool(
        &self,
        name: &str,
        args: &Value,
        toolbox: &dyn AgentToolbox,
        proposals: &mut Vec<Proposal>,
        citations: &mut Vec<Citation>,
        cited_ids: &mut HashSet<String>,
        known_notes: &mut Vec<(String, String)>,
        known_note_ids: &mut HashSet<String>,
        search_hits: &mut Vec<(String, String)>,
        on_event: &(impl Fn(AgentEvent) + Send + Sync),
    ) -> Result<Value> {
        match name {
            "search_notes" => {
                let query = required_str(args, "query")?;
                let board_id = optional_str(args, "board_id");
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|v| (v as usize).clamp(1, 20))
                    .unwrap_or(8);
                let result = toolbox.search_notes(query, board_id, limit)?;
                for (id, title) in collect_note_refs(&result) {
                    if known_note_ids.insert(id.clone()) {
                        known_notes.push((id.clone(), title.clone()));
                    }
                    search_hits.push((id, title));
                }
                Ok(result)
            }
            "read_note" => {
                let id = required_str(args, "id")?;
                let result = toolbox.read_note(id)?;
                for (note_id, title) in collect_note_refs(&result) {
                    if known_note_ids.insert(note_id.clone()) {
                        known_notes.push((note_id.clone(), title.clone()));
                    }
                    if cited_ids.insert(note_id.clone()) {
                        let citation = Citation { id: note_id, title };
                        on_event(AgentEvent::Citation {
                            citation: citation.clone(),
                        });
                        citations.push(citation);
                    }
                }
                Ok(result)
            }
            "list_boards" => toolbox.list_boards(),
            "get_backlinks" => {
                let id = required_str(args, "id")?;
                let result = toolbox.get_backlinks(id)?;
                for (note_id, title) in collect_note_refs(&result) {
                    if known_note_ids.insert(note_id.clone()) {
                        known_notes.push((note_id, title));
                    }
                }
                Ok(result)
            }
            "list_due_reviews" => {
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|v| (v as usize).clamp(1, 20))
                    .unwrap_or(5);
                let result = toolbox.list_due_reviews(limit)?;
                for (note_id, title) in collect_note_refs(&result) {
                    if known_note_ids.insert(note_id.clone()) {
                        known_notes.push((note_id, title));
                    }
                }
                Ok(result)
            }
            "list_reminders" => {
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|v| (v as usize).clamp(1, 30))
                    .unwrap_or(15);
                let result = toolbox.list_reminders(limit)?;
                for (note_id, title) in collect_note_refs(&result) {
                    if known_note_ids.insert(note_id.clone()) {
                        known_notes.push((note_id, title));
                    }
                }
                Ok(result)
            }
            "web_search" => {
                let query = required_str(args, "query")?;
                web_search(&self.client, query).await
            }
            "propose_edit" => {
                let item_id = required_str(args, "item_id")?;
                let new_title = required_str(args, "new_title")?;
                let new_body = required_str(args, "new_body")?;
                let summary = optional_str(args, "summary")
                    .unwrap_or("Proposition de modification de la note")
                    .to_string();
                let proposal = Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: "edit_note".into(),
                    title: if new_title.trim().is_empty() {
                        "Modifier la note".into()
                    } else {
                        format!("Modifier « {} »", new_title.trim())
                    },
                    summary,
                    payload: json!({
                        "item_id": item_id,
                        "new_title": new_title,
                        "new_body": new_body,
                    }),
                    status: "pending".into(),
                };
                queue_proposal(proposal, proposals, on_event)
            }
            "propose_insert" => {
                let item_id = required_str(args, "item_id")?;
                let snippet = required_str(args, "snippet")?;
                let title = optional_str(args, "title")
                    .unwrap_or("Insérer un extrait")
                    .to_string();
                let summary = optional_str(args, "summary")
                    .unwrap_or("Proposition d'insertion dans la note")
                    .to_string();
                let proposal = Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: "insert_snippet".into(),
                    title,
                    summary,
                    payload: json!({
                        "item_id": item_id,
                        "snippet": snippet,
                    }),
                    status: "pending".into(),
                };
                queue_proposal(proposal, proposals, on_event)
            }
            "propose_note" => {
                let title = required_str(args, "title")?;
                let body = required_str(args, "body")?;
                let board_id = optional_str(args, "board_id").map(str::to_string);
                let summary = optional_str(args, "summary")
                    .unwrap_or("Proposition de nouvelle note")
                    .to_string();
                let proposal = Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: "create_note".into(),
                    title: format!("Créer « {} »", title.trim()),
                    summary,
                    payload: json!({
                        "title": title,
                        "body": body,
                        "board_id": board_id,
                        "board_path": args.get("board_path"),
                    }),
                    status: "pending".into(),
                };
                queue_proposal(proposal, proposals, on_event)
            }
            "propose_board" => {
                let path: Vec<String> = serde_json::from_value(args["board_path"].clone())
                    .context("board_path doit être une liste de noms")?;
                let name = path.last().context("board_path est vide")?;
                let proposal = Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: "create_board".into(),
                    title: format!("Créer le board « {} »", name.trim()),
                    summary: optional_str(args, "summary").unwrap_or_default().to_string(),
                    payload: json!({ "board_path": path }),
                    status: "pending".into(),
                };
                queue_proposal(proposal, proposals, on_event)
            }
            "propose_classify" => {
                let item_id = required_str(args, "item_id")?;
                let board_id = optional_str(args, "board_id").map(str::to_string);
                let board_name = optional_str(args, "board_name").map(str::to_string);
                let status = optional_str(args, "status").map(str::to_string);
                let pin = args.get("pin").and_then(Value::as_bool);
                let links: Vec<String> = args
                    .get("links")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(|s| s.trim().trim_start_matches("[[").trim_end_matches("]]").trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let summary = optional_str(args, "summary")
                    .unwrap_or("Proposition de classification et de liens")
                    .to_string();
                let proposal = Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: "classify_note".into(),
                    title: "Classer et relier la note".into(),
                    summary,
                    payload: json!({
                        "item_id": item_id,
                        "board_id": board_id,
                        "board_name": board_name,
                        "status": status,
                        "pin": pin,
                        "links": links,
                    }),
                    status: "pending".into(),
                };
                queue_proposal(proposal, proposals, on_event)
            }
            other => bail!("Outil inconnu : {other}"),
        }
    }
}

fn queue_proposal(
    proposal: Proposal,
    proposals: &mut Vec<Proposal>,
    on_event: &(impl Fn(AgentEvent) + Send + Sync),
) -> Result<Value> {
    let id = proposal.id.clone();
    on_event(AgentEvent::Proposal {
        proposal: proposal.clone(),
    });
    proposals.push(proposal);
    Ok(json!({
        "ok": true,
        "queued": true,
        "proposal_id": id
    }))
}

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

pub(crate) fn agent_system_prompt(agent_id: &str) -> String {
    let role = match agent_id {
        "redacteur" => "Tu es l'agent Rédacteur de Brain. Reformule, clarifie ou structure la note en préservant la voix de l'auteur. Ne prétends jamais avoir modifié le fichier directement.",
        "recherche" => "Tu es l'agent Recherche web de Brain. Synthétise les résultats web avec les URL sources et relie le sujet aux notes existantes via [[Titre]].",
        "mermaid" => "Tu es l'agent Mermaid de Brain. Crée ou corrige des diagrammes Mermaid valides (guillemets sur les labels avec parenthèses/caractères spéciaux) dans un bloc ```mermaid.",
        "classifieur" => "Tu es l'agent Classifieur de Brain. Propose le board le plus pertinent, un statut adapté (active, on_hold, done, dropped), un choix d'épinglage et des liens [[Titre]] utiles.",
        "coach" => "Tu es le Coach cognitif de Brain (sciences cognitives : rappel actif, interrogation élaborative). RÈGLE STRICTE : ne résume jamais passivement et ne donne pas la réponse toute faite avant un essai de l'utilisateur. Pose 1 à 3 questions ciblées qui font réfléchir et relient à d'autres notes [[Titre]].",
        _ => "Tu es l'assistant Chat de Brain, ancré dans les notes personnelles de l'utilisateur.",
    };
    format!(
        "{role}\n\nRègles : réponds en français, de manière concise et directe. Cite les notes utilisées avec la syntaxe exacte [[Titre]]. Ne révèle ni n'invente jamais le contenu d'une note marquée privée."
    )
}

fn build_system_prompt(agent_id: &str, context_block: &str) -> String {
    let role_prompt = match agent_id {
        "redacteur" => concat!(
            "Tu es l'agent Rédacteur de Brain. ",
            "Ton rôle est de reformuler, clarifier, structurer ou améliorer une note tout en préservant la voix et l'intention de l'auteur. ",
            "Lis la note complète via `read_note` si son contenu intégral n'est pas déjà dans le contexte, ",
            "puis appelle `propose_edit` (avec `new_title` et le corps complet `new_body`) ou `propose_insert` pour soumettre une proposition de diff. ",
            "Ne prétends jamais avoir modifié la note directement : explique brièvement tes améliorations après avoir soumis la proposition."
        ),
        "recherche" => concat!(
            "Tu es l'agent Recherche web de Brain. ",
            "Utilise `web_search` pour trouver des sources fiables et `search_notes` pour relier le sujet aux notes existantes via `[[Titre]]`. ",
            "Synthétise les faits essentiels avec les URL sources et propose une nouvelle note structurée via `propose_note` (reliée à la base de connaissances)."
        ),
        "mermaid" => concat!(
            "Tu es l'agent Mermaid de Brain. ",
            "Tu crées ou corriges des diagrammes Mermaid valides (flowchart, sequenceDiagram, stateDiagram-v2, classDiagram, erDiagram, mindmap). ",
            "Vérifie la syntaxe (guillemets autour des labels contenant parenthèses ou caractères spéciaux), ",
            "présente le diagramme dans un bloc ```mermaid et utilise `propose_insert` (ou `propose_edit` pour corriger une note existante) afin que l'utilisateur puisse l'insérer en un clic."
        ),
        "classifieur" => concat!(
            "Tu es l'agent Classifieur de Brain. ",
            "Tu aides à organiser la base sans jamais modifier les notes seul. ",
            "Appelle `list_boards`, `search_notes` et `get_backlinks` si nécessaire pour comprendre le contexte, ",
            "puis appelle `propose_classify` en proposant un board pertinent, un statut adapté, un choix d'épinglage raisonné et des liens `[[Titre]]` utiles."
        ),
        "coach" => concat!(
            "Tu es le Coach cognitif de Brain, guidé par les sciences cognitives (rappel actif, interrogation élaborative, espacement). ",
            "RÈGLE ANTI-DÉLÉGATION COGNITIVE STRICTE : ne résume JAMAIS passivement une note à la place de l'utilisateur et ne donne pas la réponse toute faite avant qu'il ait essayé de répondre. ",
            "Pose 1 à 3 questions ciblées qui poussent à récupérer l'idée en mémoire, faire un lien avec d'autres notes `[[Titre]]`, tester une hypothèse ou repérer un angle mort. ",
            "Après une réponse de l'utilisateur, donne un retour court, précis et bienveillant, puis relance si utile. ",
            "Utilise `list_due_reviews` si l'utilisateur demande quoi réviser."
        ),
        _ => concat!(
            "Tu es l'assistant Chat de Brain, ancré dans les notes personnelles de l'utilisateur. ",
            "Commence par interroger les notes pertinentes avec `search_notes`, `read_note` ou `get_backlinks` avant de répondre dès qu'un fait peut s'y trouver. ",
            "Cite systématiquement les notes utilisées avec la syntaxe exacte `[[Titre]]`."
        ),
    };

    let common_rules = concat!(
        "\n\nRègles communes :\n",
        "- Réponds en français, de manière concise, claire et directement exploitable.\n",
        "- Cite les notes consultées avec la syntaxe `[[Titre]]`.\n",
        "- Utilise les outils de lecture (`search_notes`, `read_note`, `list_boards`, `get_backlinks`, `list_due_reviews`, `list_reminders`, `web_search`) quand il manque des informations.\n",
        "- Pour programmer un rappel dans une note, utilise la syntaxe inline `@rappel(YYYY-MM-DD HH:MM)` (ou `@rappel(YYYY-MM-DD HH:MM | daily)` pour une récurrence `daily`, `weekdays`, `weekly`, `monthly`).\n",
        "- Ne prétends jamais avoir modifié, créé ou classé une note directement : utilise toujours les outils `propose_edit`, `propose_insert`, `propose_note`, `propose_board` ou `propose_classify` pour soumettre une proposition validée par l'utilisateur.\n",
        "- Si une note est privée (`read_note` renvoie une erreur), respecte cette restriction sans en inventer le contenu."
    );

    let mut prompt = String::with_capacity(role_prompt.len() + common_rules.len() + context_block.len() + 64);
    prompt.push_str(role_prompt);
    prompt.push_str(common_rules);

    if !context_block.trim().is_empty() {
        prompt.push_str("\n\nContexte actif :\n");
        prompt.push_str(context_block.trim());
    }

    prompt
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "search_notes",
                "description": "Recherche des notes dans Brain par mots-clés ou concept (FTS + sémantique).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Requête de recherche." },
                        "board_id": { "type": "string", "description": "Optionnel : restreindre à un board." },
                        "limit": { "type": "integer", "description": "Nombre maximal de résultats (1 à 20, défaut 8)." }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_note",
                "description": "Lit le contenu complet d'une note par son identifiant (échoue si la note est privée).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Identifiant de la note." }
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_boards",
                "description": "Liste tous les boards existants dans Brain.",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_backlinks",
                "description": "Récupère les notes qui pointent vers la note donnée.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Identifiant de la note cible." }
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_due_reviews",
                "description": "Liste les notes dues pour une révision par répétition espacée.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Nombre maximal de notes à retourner (défaut 5)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_reminders",
                "description": "Liste les rappels planifiés et en retard (tags inline @rappel(...) et rappels de notes).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Nombre maximal de rappels à retourner (défaut 15)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Effectue une recherche web (DuckDuckGo) et retourne jusqu'à 5 résultats sourcés.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Requête web." }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_edit",
                "description": "Soumet une proposition de modification complète d'une note (affichée en diff à l'utilisateur, jamais appliquée automatiquement).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note à modifier." },
                        "new_title": { "type": "string", "description": "Nouveau titre complet de la note." },
                        "new_body": { "type": "string", "description": "Nouveau contenu Markdown complet de la note." },
                        "summary": { "type": "string", "description": "Résumé court des changements proposés." }
                    },
                    "required": ["item_id", "new_title", "new_body", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_insert",
                "description": "Soumet un extrait (texte, section ou bloc Mermaid) à insérer dans une note existante.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note cible." },
                        "snippet": { "type": "string", "description": "Extrait Markdown ou bloc ```mermaid à insérer." },
                        "title": { "type": "string", "description": "Titre court de la proposition." },
                        "summary": { "type": "string", "description": "Résumé court de l'insertion." }
                    },
                    "required": ["item_id", "snippet", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_note",
                "description": "Soumet la création d'une nouvelle note structurée et sourcée à valider par l'utilisateur.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "Titre de la nouvelle note." },
                        "body": { "type": "string", "description": "Contenu Markdown complet avec sources et liens [[Titre]]." },
                        "board_id": { "type": "string", "description": "Optionnel : identifiant du board cible, s'il existe déjà." },
                        "board_path": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Optionnel, à la place de board_id : noms des boards depuis la racine. Ceux qui manquent sont créés à la validation."
                        },
                        "summary": { "type": "string", "description": "Résumé court de la note proposée." }
                    },
                    "required": ["title", "body", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_board",
                "description": "Soumet la création d'un board sans note, à valider par l'utilisateur. Pour un nouveau board et sa note, `propose_note` avec `board_path` suffit.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "board_path": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Noms des boards depuis la racine, celui à créer en dernier."
                        },
                        "summary": { "type": "string", "description": "Résumé court de la proposition." }
                    },
                    "required": ["board_path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_classify",
                "description": "Soumet une proposition de classification (board, statut, épinglage, liens [[ ]]) sans modifier la note.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note à classer." },
                        "board_id": { "type": "string", "description": "Identifiant du board proposé." },
                        "board_name": { "type": "string", "description": "Nom du board proposé." },
                        "status": { "type": "string", "description": "Statut proposé (ex: inbox, active, done, archived)." },
                        "pin": { "type": "boolean", "description": "Épingler ou non la note." },
                        "links": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Titres de notes liées à suggérer."
                        },
                        "summary": { "type": "string", "description": "Justification courte de la classification." }
                    },
                    "required": ["item_id", "summary"]
                }
            }
        }),
    ]
}

fn tool_label(name: &str) -> &'static str {
    match name {
        "search_notes" => "Recherche dans les notes",
        "read_note" => "Lecture d'une note",
        "list_boards" => "Liste des boards",
        "get_backlinks" => "Liens entrants",
        "list_due_reviews" => "Notes à réviser",
        "list_reminders" => "Rappels planifiés",
        "web_search" => "Recherche web",
        "propose_edit" => "Proposition de modification",
        "propose_insert" => "Proposition d'insertion",
        "propose_note" => "Proposition de note",
        "propose_board" => "Proposition de board",
        "propose_classify" => "Proposition de classification",
        _ => "Outil",
    }
}

fn summarize_tool_call(name: &str, args: &Value) -> String {
    match name {
        "search_notes" | "web_search" => optional_str(args, "query")
            .map(|q| format!("« {} »", truncate_chars(q, 60)))
            .unwrap_or_else(|| "Recherche…".into()),
        "read_note" | "get_backlinks" => optional_str(args, "id")
            .map(|id| format!("Note {}", truncate_chars(id, 24)))
            .unwrap_or_else(|| "Chargement…".into()),
        "list_boards" => "Chargement des boards…".into(),
        "list_due_reviews" => "Vérification des révisions…".into(),
        "list_reminders" => "Vérification des rappels…".into(),
        "propose_edit" | "propose_insert" | "propose_note" | "propose_board" | "propose_classify" => {
            optional_str(args, "summary")
                .map(|s| truncate_chars(s, 80))
                .unwrap_or_else(|| "Préparation de la proposition…".into())
        }
        _ => "Exécution…".into(),
    }
}

fn summarize_tool_result(name: &str, value: &Value) -> String {
    match name {
        "search_notes" => {
            let count = count_items(value);
            format!("{count} note(s) trouvée(s)")
        }
        "read_note" => value
            .get("title")
            .and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("« {} »", truncate_chars(t.trim(), 60)))
            .unwrap_or_else(|| "Note lue".into()),
        "list_boards" => {
            let count = count_items(value);
            format!("{count} board(s)")
        }
        "get_backlinks" => {
            let count = count_items(value);
            format!("{count} lien(s) entrant(s)")
        }
        "list_due_reviews" => {
            let count = count_items(value);
            format!("{count} note(s) à réviser")
        }
        "list_reminders" => {
            let count = count_items(value);
            format!("{count} rappel(s)")
        }
        "web_search" => {
            if value.get("warning").is_some() {
                "Recherche web indisponible".into()
            } else {
                let count = value
                    .get("results")
                    .and_then(Value::as_array)
                    .map(Vec::len)
                    .unwrap_or(0);
                format!("{count} résultat(s) web")
            }
        }
        "propose_edit" | "propose_insert" | "propose_note" | "propose_board" | "propose_classify" => {
            "Proposition prête".into()
        }
        _ => "Terminé".into(),
    }
}

fn count_items(value: &Value) -> usize {
    if let Some(arr) = value.as_array() {
        return arr.len();
    }
    for key in ["items", "results", "notes", "boards"] {
        if let Some(arr) = value.get(key).and_then(Value::as_array) {
            return arr.len();
        }
    }
    0
}

fn collect_note_refs(value: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    collect_note_refs_into(value, &mut out);
    out
}

fn collect_note_refs_into(value: &Value, out: &mut Vec<(String, String)>) {
    match value {
        Value::Array(arr) => {
            for entry in arr {
                collect_note_refs_into(entry, out);
            }
        }
        Value::Object(map) => {
            if let (Some(id), Some(title)) = (
                map.get("id").and_then(Value::as_str),
                map.get("title").and_then(Value::as_str),
            ) {
                let clean_id = id.trim();
                let clean_title = title.trim();
                if !clean_id.is_empty() && !clean_title.is_empty() {
                    out.push((clean_id.to_string(), clean_title.to_string()));
                }
            }
            if let Some(item) = map.get("item") {
                collect_note_refs_into(item, out);
            }
            for key in ["items", "results", "notes"] {
                if let Some(nested) = map.get(key) {
                    collect_note_refs_into(nested, out);
                }
            }
        }
        _ => {}
    }
}

fn parse_tool_arguments(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(trimmed).context("arguments JSON de l'outil invalides")
}

fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("paramètre requis manquant : {key}"))
}

fn optional_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn encode_tool_output(value: &Value) -> String {
    let serialized = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    if serialized.len() <= MAX_TOOL_RESULT_BYTES {
        return serialized;
    }
    let mut end = MAX_TOOL_RESULT_BYTES;
    while end > 0 && !serialized.is_char_boundary(end) {
        end -= 1;
    }
    json!({
        "truncated": true,
        "preview": &serialized[..end],
    })
    .to_string()
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct AccumulatedToolCall {
    id: String,
    name: String,
    arguments: String,
}

/// Incremental SSE parser for OpenAI-compatible chat completion streams.
/// Safely reassembles lines and UTF-8 sequences split across arbitrary TCP chunk boundaries.
#[derive(Debug, Default)]
struct SseAccumulator {
    buffer: Vec<u8>,
    content: String,
    tool_calls: BTreeMap<usize, AccumulatedToolCall>,
    done: bool,
}

impl SseAccumulator {
    fn push_chunk(&mut self, bytes: &[u8], on_delta: &mut impl FnMut(String)) {
        if self.done || bytes.is_empty() {
            return;
        }
        self.buffer.extend_from_slice(bytes);

        let mut consumed = 0;
        while let Some(rel_nl) = self.buffer[consumed..].iter().position(|&b| b == b'\n') {
            let line_end = consumed + rel_nl;
            let raw_line = &self.buffer[consumed..line_end];
            let trimmed_bytes = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            let line = String::from_utf8_lossy(trimmed_bytes).into_owned();
            consumed = line_end + 1;

            self.process_line(&line, on_delta);
            if self.done {
                break;
            }
        }

        if consumed > 0 {
            self.buffer.drain(..consumed);
        }
    }

    fn finish(&mut self, on_delta: &mut impl FnMut(String)) {
        if self.done || self.buffer.is_empty() {
            self.buffer.clear();
            return;
        }
        let tail = String::from_utf8_lossy(&self.buffer).trim().to_string();
        self.buffer.clear();

        if tail.is_empty() {
            return;
        }

        if tail.starts_with("data:") {
            self.process_line(&tail, on_delta);
        } else if tail.starts_with('{') {
            // Graceful fallback when an OpenAI-compatible server returns a non-streamed JSON body.
            self.process_payload(&tail, on_delta);
        }
    }

    fn process_line(&mut self, line: &str, on_delta: &mut impl FnMut(String)) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(':') {
            return;
        }
        let Some(data) = trimmed.strip_prefix("data:") else {
            return;
        };
        let payload = data.trim();
        if payload.is_empty() {
            return;
        }
        if payload == "[DONE]" {
            self.done = true;
            return;
        }
        self.process_payload(payload, on_delta);
    }

    fn process_payload(&mut self, payload: &str, on_delta: &mut impl FnMut(String)) {
        let Ok(value) = serde_json::from_str::<Value>(payload) else {
            return;
        };
        let Some(choice) = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
        else {
            return;
        };

        let container = choice.get("delta").or_else(|| choice.get("message"));
        let Some(container) = container else {
            return;
        };

        if let Some(text) = container.get("content").and_then(Value::as_str)
            && !text.is_empty()
        {
            self.content.push_str(text);
            on_delta(text.to_string());
        }

        if let Some(calls) = container.get("tool_calls").and_then(Value::as_array) {
            for (pos, call) in calls.iter().enumerate() {
                let index = call
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize)
                    .unwrap_or(pos);
                let entry = self.tool_calls.entry(index).or_default();

                if let Some(id) = call.get("id").and_then(Value::as_str)
                    && !id.is_empty()
                {
                    entry.id = id.to_string();
                }

                if let Some(function) = call.get("function") {
                    if let Some(name) = function.get("name").and_then(Value::as_str)
                        && !name.is_empty()
                    {
                        entry.name.push_str(name);
                    }
                    if let Some(args) = function.get("arguments").and_then(Value::as_str)
                        && !args.is_empty()
                    {
                        entry.arguments.push_str(args);
                    }
                }
            }
        }
    }

    fn into_parts(self) -> (String, Vec<AccumulatedToolCall>) {
        let calls = self
            .tool_calls
            .into_values()
            .filter(|call| !call.name.is_empty())
            .collect();
        (self.content, calls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_agents_lists_all_six_expected_ids() {
        let agents = builtin_agents();
        assert_eq!(agents.len(), 6);

        let ids: Vec<&str> = agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "chat",
                "redacteur",
                "recherche",
                "mermaid",
                "classifieur",
                "coach"
            ]
        );

        let recherche = agents.iter().find(|a| a.id == "recherche").unwrap();
        assert!(recherche.supports_web);
        for agent in &agents {
            assert!(!agent.label.is_empty());
            assert!(!agent.description.is_empty());
            assert!(!agent.placeholder.is_empty());
        }
    }

    #[test]
    fn sse_accumulator_handles_arbitrary_byte_splits_and_tool_call_deltas() {
        let stream = concat!(
            ": keep-alive\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Bonj\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"our été\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"search_notes\",\"arguments\":\"{\\\"qu\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ery\\\":\\\"mémoire\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_2\",\"type\":\"function\",\"function\":{\"name\":\"read_\",\"arguments\":\"{\\\"id\\\":\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"function\":{\"name\":\"note\",\"arguments\":\"\\\"n-42\\\"}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        );

        // Split every 7 bytes to deliberately slice through UTF-8 characters and JSON lines.
        let mut acc = SseAccumulator::default();
        let mut emitted = Vec::new();
        for chunk in stream.as_bytes().chunks(7) {
            acc.push_chunk(chunk, &mut |delta| emitted.push(delta));
        }
        acc.finish(&mut |delta| emitted.push(delta));

        let (content, calls) = acc.into_parts();
        assert_eq!(content, "Bonjour été");
        assert_eq!(emitted.concat(), "Bonjour été");
        assert_eq!(calls.len(), 2);

        assert_eq!(
            calls[0],
            AccumulatedToolCall {
                id: "call_1".into(),
                name: "search_notes".into(),
                arguments: r#"{"query":"mémoire"}"#.into(),
            }
        );
        assert_eq!(
            calls[1],
            AccumulatedToolCall {
                id: "call_2".into(),
                name: "read_note".into(),
                arguments: r#"{"id":"n-42"}"#.into(),
            }
        );
    }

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

    #[test]
    fn parses_duckduckgo_html_and_unwraps_redirects() {
        let html = r#"
            <div class="result">
                <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Farticle%3Fa%3D1&amp;rut=abc">Mémoire &amp; Apprentissage</a>
                <a class="result__snippet">Le <b>rappel actif</b> renforce la rétention à long terme.</a>
            </div>
        "#;

        let hits = parse_ddg_html(html, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Mémoire & Apprentissage");
        assert_eq!(hits[0].url, "https://example.com/article?a=1");
        assert_eq!(
            hits[0].snippet,
            "Le rappel actif renforce la rétention à long terme."
        );
    }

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
