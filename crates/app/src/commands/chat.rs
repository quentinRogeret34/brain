use crate::chat::backend::Backend;
use crate::chat::context::{
    Scope, build_chat_context, build_now, build_spoken_context, list_boards_for_filing, list_coming_events, list_past_proposals,
};
use crate::chat::proposals::{ApplyProposalResult, apply_proposal};
use crate::commands::search::{SEARCH_LIMIT, add_semantic_results};
use crate::state::{AppState, CmdResult, err, lock};
use brain_core::{
    AgentEvent, AgentResult, ChatMessage, ChatThread, ChatTurn, Proposal, Store, extract_citations,
};
use chrono::Local;
use serde_json::json;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

const HISTORY_TURNS: usize = 12;
/// The agents that file notes in boards.
const FILING_AGENTS: &[&str] = &["chat", "recherche", "classifieur", "coach"];
const SPOKEN_CONTEXT_NOTES: usize = 5;
/// More would leave too little room for the notes that the user attached.
const PROPOSED_CONTEXT_NOTES: usize = 2;

#[tauri::command(async)]
pub(crate) fn list_chat_threads(state: State<AppState>) -> CmdResult<Vec<ChatThread>> {
    state.store().list_chat_threads().map_err(err)
}

#[tauri::command(async)]
pub(crate) fn create_chat_thread(
    state: State<AppState>,
    title: String,
    agent: String,
    scope_kind: String,
    scope_id: Option<String>,
) -> CmdResult<ChatThread> {
    state.store()
        .create_chat_thread(&title, &agent, &scope_kind, scope_id.as_deref())
        .map_err(err)
}

#[tauri::command]
pub(crate) fn update_chat_thread(
    state: State<AppState>,
    id: String,
    title: Option<String>,
    agent: Option<String>,
    scope_kind: Option<String>,
    scope_id: Option<Option<String>>,
) -> CmdResult<()> {
    let scope_id_ref = scope_id.as_ref().map(|inner| inner.as_deref());
    state.store()
        .update_chat_thread(
            &id,
            title.as_deref(),
            agent.as_deref(),
            scope_kind.as_deref(),
            scope_id_ref,
        )
        .map_err(err)
}

#[tauri::command(async)]
pub(crate) fn delete_chat_thread(state: State<AppState>, id: String) -> CmdResult<()> {
    if let Some(handle) = lock(&state.chat_tasks).remove(&id) {
        handle.abort();
    }
    state.store().delete_chat_thread(&id).map_err(err)
}

#[tauri::command(async)]
pub(crate) fn list_chat_messages(state: State<AppState>, thread_id: String) -> CmdResult<Vec<ChatMessage>> {
    state.store()
        .list_chat_messages(&thread_id)
        .map_err(err)
}

#[tauri::command]
pub(crate) fn stop_chat_stream(state: State<AppState>, thread_id: String) -> CmdResult<()> {
    if let Some(handle) = lock(&state.chat_tasks).remove(&thread_id) {
        handle.abort();
    }
    Ok(())
}

fn emit_event(app: &AppHandle, run_id: &str, event: AgentEvent) {
    let (name, payload) = match event {
        AgentEvent::Delta { text } => ("chat-delta", json!({ "run_id": run_id, "text": text })),
        AgentEvent::Step { step } => ("chat-step", json!({ "run_id": run_id, "step": step })),
        AgentEvent::Proposal { proposal } => ("chat-proposal", json!({ "run_id": run_id, "proposal": proposal })),
        AgentEvent::Citation { citation } => ("chat-citation", json!({ "run_id": run_id, "citation": citation })),
    };
    let _ = app.emit_to("main", name, payload);
}

/// What was said before `prompt`, which is saved on the way.
fn open_turn(store: &Store, thread_id: &str, prompt: &str) -> CmdResult<Vec<ChatMessage>> {
    let prior = store.list_chat_messages(thread_id).map_err(err)?;
    store.append_chat_message(thread_id, "user", prompt, "[]", "[]", "[]").map_err(err)?;
    Ok(prior)
}

fn save_answer(
    store: &Store,
    thread_id: &str,
    answer: AgentResult,
    known_notes: &[(String, String)],
) -> CmdResult<ChatMessage> {
    let mut citations = answer.citations;
    for extra in extract_citations(&answer.content, known_notes) {
        if !citations.iter().any(|c| c.id == extra.id) {
            citations.push(extra);
        }
    }
    let steps = serde_json::to_string(&answer.steps).map_err(err)?;
    let proposals = serde_json::to_string(&answer.proposals).map_err(err)?;
    let citations = serde_json::to_string(&citations).map_err(err)?;
    store
        .append_chat_message(thread_id, "assistant", &answer.content, &steps, &proposals, &citations)
        .map_err(err)
}

/// `question` is the prompt without the name of the agent it calls, which would spoil the search in the notes.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn send_chat_message(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
    agent: String,
    prompt: String,
    question: Option<String>,
    scope_kind: String,
    scope_id: Option<String>,
    attached_ids: Option<Vec<String>>,
    spoken: Option<bool>,
    run_id: String,
) -> CmdResult<ChatMessage> {
    let backend = Backend::resolve(&state)?;
    let spoken = spoken.unwrap_or(false);
    let question = question.unwrap_or_else(|| prompt.clone());
    let mut attached_ids = attached_ids.unwrap_or_default();
    if spoken {
        let text = state.store().search_question(&question, SEARCH_LIMIT).map_err(err)?;
        let found = add_semantic_results(&state, question.clone(), text).await?;
        attached_ids.extend(found.into_iter().filter(|i| !i.private).take(SPOKEN_CONTEXT_NOTES).map(|i| i.id));
    }

    let (history, context, known_notes) = {
        let store = state.store();
        let prior = open_turn(&store, &thread_id, &prompt)?;
        let (past_proposals, proposed_notes) = list_past_proposals(&store, &prior);
        attached_ids.extend(proposed_notes.into_iter().take(PROPOSED_CONTEXT_NOTES));
        let scope = Scope { kind: &scope_kind, id: scope_id.as_deref() };
        let (mut context, known_notes) =
            build_chat_context(&store, backend.note_budget(), scope, &attached_ids, &question);
        context.push_str(&past_proposals);
        let now = Local::now();
        context.push_str(&build_now(now));
        if spoken || !backend.has_tools() {
            context.push_str(&list_coming_events(&store, now));
        }
        if spoken {
            context = format!("{context}\n\n{}", build_spoken_context(&store));
        }
        if !backend.has_tools() && FILING_AGENTS.contains(&agent.as_str()) {
            context.push_str(&list_boards_for_filing(&store));
        }
        let oldest = prior.len().saturating_sub(HISTORY_TURNS);
        let history: Vec<ChatTurn> =
            prior.into_iter().skip(oldest).map(|m| ChatTurn { role: m.role, content: m.content }).collect();
        (history, context, known_notes)
    };

    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let store = Arc::clone(&state.store);
    let on_event = {
        let (app, run_id) = (app.clone(), run_id.clone());
        move |event| emit_event(&app, &run_id, event)
    };
    let handle = tauri::async_runtime::spawn(async move {
        let answer = backend.run(store, &agent, &history, &context, &question, on_event).await.map_err(err);
        let _ = tx.send(answer).await;
    });
    if let Some(previous) = lock(&state.chat_tasks).insert(thread_id.clone(), handle) {
        previous.abort();
    }

    // Whoever aborted this run already took its handle out, and a newer run may have put its own there.
    let Some(answer) = rx.recv().await else {
        return Err("Génération interrompue.".into());
    };
    lock(&state.chat_tasks).remove(&thread_id);
    match answer {
        Ok(answer) => {
            let saved = save_answer(&state.store(), &thread_id, answer, &known_notes)?;
            let _ = app.emit_to("main", "chat-done", json!({ "run_id": run_id, "message": saved }));
            Ok(saved)
        }
        Err(error) => {
            let _ = app.emit_to("main", "chat-error", json!({ "run_id": run_id, "error": error }));
            Err(error)
        }
    }
}

#[tauri::command(async)]
pub(crate) fn apply_agent_proposal(state: State<AppState>, proposal: Proposal) -> CmdResult<ApplyProposalResult> {
    let store = state.store();
    let applied = apply_proposal(&store, &proposal)?;
    let note = (proposal.kind != "create_board").then_some(applied.item_id());
    if let Err(e) = store.settle_proposal(&proposal.id, "applied", note) {
        eprintln!("applied proposal not recorded: {e}");
    }
    Ok(applied)
}

#[tauri::command(async)]
pub(crate) fn ignore_agent_proposal(state: State<AppState>, id: String) -> CmdResult<()> {
    state.store().settle_proposal(&id, "ignored", None).map_err(err)
}
