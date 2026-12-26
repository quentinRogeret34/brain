use super::citations::extract_citations;
use super::stream::{SseAccumulator, ToolCall};
use super::tools::{
    collect_note_refs, encode_tool_output, limit, optional_str, parse_tool_arguments, proposal_from, required_str,
    summarize_tool_call, summarize_tool_result, tool_label,
};
use super::web_search::web_search;
use super::{AgentEvent, AgentResult, AgentToolbox, Citation, ToolStep};
use crate::text::truncate_chars;
use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use futures_util::StreamExt;
use serde_json::{Value, json};
use uuid::Uuid;

/// Notes cited when the answer names none of those the search found.
const FALLBACK_CITATIONS: usize = 3;

/// One question being answered: what the model wrote, did and cited so far.
pub(super) struct Run<'a, F> {
    client: &'a reqwest::Client,
    toolbox: &'a dyn AgentToolbox,
    on_event: F,
    answer: AgentResult,
    /// The id and title of the notes the tools returned, for the `[[Title]]` in the answer.
    known_notes: Vec<(String, String)>,
    search_hits: Vec<(String, String)>,
}

impl<'a, F: Fn(AgentEvent) + Send + Sync> Run<'a, F> {
    pub(super) fn new(client: &'a reqwest::Client, toolbox: &'a dyn AgentToolbox, on_event: F) -> Self {
        let answer = AgentResult { content: String::new(), steps: vec![], proposals: vec![], citations: vec![] };
        Self { client, toolbox, on_event, answer, known_notes: vec![], search_hits: vec![] }
    }

    /// Streams one turn of the model. Returns its text and the tools it wants to call.
    pub(super) async fn read_answer(&mut self, response: reqwest::Response) -> Result<(String, Vec<ToolCall>)> {
        let mut accumulator = SseAccumulator::default();
        let mut started = false;
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("erreur pendant le streaming de la réponse")?;
            accumulator.push_chunk(&chunk, &mut |delta| self.write(&mut started, delta));
        }
        accumulator.finish(&mut |delta| self.write(&mut started, delta));

        let (text, mut calls) = accumulator.into_parts();
        for call in calls.iter_mut().filter(|call| call.id.trim().is_empty()) {
            call.id = format!("call_{}", Uuid::new_v4().simple());
        }
        Ok((text, calls))
    }

    /// `started` tells whether this turn already wrote something: turns are separated by a blank line.
    fn write(&mut self, started: &mut bool, delta: String) {
        let content = &mut self.answer.content;
        if !*started && !content.is_empty() && !content.ends_with('\n') {
            content.push_str("\n\n");
            (self.on_event)(AgentEvent::Delta { text: "\n\n".into() });
        }
        *started = true;
        content.push_str(&delta);
        (self.on_event)(AgentEvent::Delta { text: delta });
    }

    /// Runs a tool and returns the message that gives its result to the model.
    pub(super) async fn call_tool(&mut self, call: ToolCall) -> Value {
        let args = parse_tool_arguments(&call.arguments);
        let mut step = ToolStep {
            id: Uuid::new_v4().to_string(),
            label: tool_label(&call.name).to_string(),
            status: "running".into(),
            summary: match &args {
                Ok(args) => summarize_tool_call(&call.name, args),
                Err(_) => "Analyse des arguments…".into(),
            },
            tool: call.name,
        };
        (self.on_event)(AgentEvent::Step { step: step.clone() });

        let outcome = match args {
            Ok(args) => self.execute(&step.tool, &args).await,
            Err(error) => Err(error),
        };
        let content = match outcome {
            Ok(value) => {
                step.status = "done".into();
                step.summary = summarize_tool_result(&step.tool, &value);
                encode_tool_output(&value)
            }
            Err(error) => {
                let message = error.to_string();
                step.status = "error".into();
                step.summary = truncate_chars(&message, 120);
                json!({ "error": message }).to_string()
            }
        };
        (self.on_event)(AgentEvent::Step { step: step.clone() });
        self.answer.steps.push(step);
        json!({ "role": "tool", "tool_call_id": call.id, "content": content })
    }

    async fn execute(&mut self, name: &str, args: &Value) -> Result<Value> {
        match name {
            "search_notes" => {
                let query = required_str(args, "query")?;
                let found = self.toolbox.search_notes(query, optional_str(args, "board_id"), limit(args, 8, 20))?;
                let notes = self.learn(&found);
                self.search_hits.extend(notes);
                Ok(found)
            }
            "read_note" => {
                let note = self.toolbox.read_note(required_str(args, "id")?)?;
                for (id, title) in self.learn(&note) {
                    self.cite(Citation { id, title });
                }
                Ok(note)
            }
            "list_boards" => self.toolbox.list_boards(),
            "get_backlinks" => {
                let links = self.toolbox.get_backlinks(required_str(args, "id")?)?;
                self.learn(&links);
                Ok(links)
            }
            "list_due_reviews" => {
                let due = self.toolbox.list_due_reviews(limit(args, 5, 20))?;
                self.learn(&due);
                Ok(due)
            }
            "list_reminders" => {
                let reminders = self.toolbox.list_reminders(limit(args, 15, 30))?;
                self.learn(&reminders);
                Ok(reminders)
            }
            "list_events" => {
                let day = |key: &str| -> Result<NaiveDate> {
                    let text = required_str(args, key)?;
                    text.parse().with_context(|| format!("date invalide : {text}, écris-la AAAA-MM-JJ"))
                };
                self.toolbox.list_events(day("from")?, day("to")?)
            }
            "web_search" => web_search(self.client, required_str(args, "query")?).await,
            _ => {
                let Some(proposal) = proposal_from(name, args)? else {
                    bail!("Outil inconnu : {name}");
                };
                (self.on_event)(AgentEvent::Proposal { proposal: proposal.clone() });
                let id = proposal.id.clone();
                self.answer.proposals.push(proposal);
                Ok(json!({ "ok": true, "queued": true, "proposal_id": id }))
            }
        }
    }

    /// Remembers the notes a tool returned, and lists them.
    fn learn(&mut self, result: &Value) -> Vec<(String, String)> {
        let notes = collect_note_refs(result);
        for (id, title) in &notes {
            if !self.known_notes.iter().any(|(known, _)| known == id) {
                self.known_notes.push((id.clone(), title.clone()));
            }
        }
        notes
    }

    fn cite(&mut self, citation: Citation) {
        if !self.answer.citations.iter().any(|cited| cited.id == citation.id) {
            (self.on_event)(AgentEvent::Citation { citation: citation.clone() });
            self.answer.citations.push(citation);
        }
    }

    pub(super) fn finish(mut self) -> AgentResult {
        for citation in extract_citations(&self.answer.content, &self.known_notes) {
            self.cite(citation);
        }
        if self.answer.citations.is_empty() {
            for (id, title) in self.search_hits.drain(..).take(FALLBACK_CITATIONS).collect::<Vec<_>>() {
                self.cite(Citation { id, title });
            }
        }
        self.answer
    }
}
