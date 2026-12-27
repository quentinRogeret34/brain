import { call, invoke, listen } from "../core/backend.js";
import { flushSave } from "../note/save.js";
import { readAgent } from "./agents.js";
import { syncInput, updateComposerState } from "./composer.js";
import { NOTE_MENTION } from "./inline.js";
import { attachLinkedNotes, closeMentionPicker } from "./mentions.js";
import { renderMessages, scheduleRenderMessages, scrollToBottom } from "./messages.js";
import { adoptFinalMessage, chat, currentScopeId, effectiveScope, normalizeMessage, withoutProposalBlocks } from "./state.js";
import { renderHeader } from "./threads.js";

export async function stopStreaming() {
  if (!chat.streaming) return;
  chat.cancelledRunId = chat.streamRunId;
  const tid = chat.threadId;
  chat.streaming = false;
  if (chat.streamMsg) {
    chat.streamMsg.streaming = false;
    chat.streamMsg.content = withoutProposalBlocks(chat.streamMsg.content) || "_Génération interrompue._";
    chat.streamMsg = null;
  }
  updateComposerState();
  renderMessages();
  if (tid) {
    try {
      await invoke("stop_chat_stream", { threadId: tid });
    } catch {
      // Backend cancellation is optional
    }
  }
}

export async function sendPrompt(explicitPrompt) {
  if (chat.streaming) return;
  const ta = chat.refs.input;
  const text = (explicitPrompt ?? ta?.value ?? "").trim();
  if (!text) return;
  attachLinkedNotes(text);
  const { agent, question } = readAgent(text);

  if (!explicitPrompt && ta) {
    ta.value = "";
    syncInput();
  }
  closeMentionPicker();

  const scopeKind = effectiveScope();
  const scopeId = currentScopeId();

  if (!chat.threadId) {
    try {
      const plain = question.replace(NOTE_MENTION, (_, title, label) => label ?? title);
      const title = plain.length > 48 ? `${plain.slice(0, 48).trim()}…` : plain;
      const created = await call("create_chat_thread", {
        title,
        agent,
        scopeKind,
        scopeId,
      });
      chat.threadId = created.id;
      chat.threads = [created, ...chat.threads.filter((t) => t.id !== created.id)];
      renderHeader();
    } catch {
      return;
    }
  }

  const userMsg = normalizeMessage({ role: "user", content: text, created_at: Date.now() });
  const assistantMsg = normalizeMessage({
    id: `stream-${Date.now()}`,
    role: "assistant",
    content: "",
    steps: [],
    proposals: [],
    citations: [],
    streaming: true,
  });

  chat.messages.push(userMsg, assistantMsg);
  chat.streaming = true;
  chat.streamMsg = assistantMsg;
  chat.streamRunId += 1;
  const runId = chat.streamRunId;

  updateComposerState();
  renderMessages();
  scrollToBottom(true);

  try {
    await flushSave();
    const result = await invoke("send_chat_message", {
      threadId: chat.threadId,
      agent,
      prompt: text,
      question,
      scopeKind,
      scopeId,
      attachedIds: [...chat.attachedIds],
      runId: assistantMsg.id,
    });

    if (chat.cancelledRunId === runId || chat.streamRunId !== runId) return;

    if (result && chat.streamMsg === assistantMsg) adoptFinalMessage(assistantMsg, result);

    assistantMsg.streaming = false;
    chat.streaming = false;
    chat.streamMsg = null;

    // Refresh thread list ordering
    try {
      const threads = await invoke("list_chat_threads");
      if (Array.isArray(threads)) chat.threads = threads;
    } catch {
      // ignore
    }
    renderHeader();
    updateComposerState();
    renderMessages();
    scrollToBottom(true);
  } catch (error) {
    if (chat.cancelledRunId === runId || chat.streamRunId !== runId) return;
    assistantMsg.streaming = false;
    assistantMsg.error = String(error);
    chat.streaming = false;
    chat.streamMsg = null;
    updateComposerState();
    renderMessages();
    scrollToBottom(true);
  }
}

export function bindStreamEvents() {
  if (chat.listenersBound) return;
  chat.listenersBound = true;

  const matchesActive = (payload) => chat.streaming && chat.streamMsg && payload?.run_id === chat.streamMsg.id;

  listen("chat-delta", ({ payload }) => {
    if (!matchesActive(payload)) return;
    const chunk = typeof payload === "string" ? payload : payload?.text ?? "";
    if (!chunk) return;
    chat.streamMsg.content += chunk;
    scheduleRenderMessages();
  });

  listen("chat-step", ({ payload }) => {
    if (!matchesActive(payload)) return;
    const step = payload?.step ?? payload;
    if (!step || !step.tool) return;
    const idx = chat.streamMsg.steps.findIndex((s) => s.id && step.id && s.id === step.id);
    if (idx >= 0) chat.streamMsg.steps[idx] = { ...chat.streamMsg.steps[idx], ...step };
    else chat.streamMsg.steps.push(step);
    scheduleRenderMessages();
  });

  listen("chat-proposal", ({ payload }) => {
    if (!matchesActive(payload)) return;
    const proposal = payload?.proposal ?? payload;
    if (!proposal || !proposal.kind) return;
    if (!chat.streamMsg.proposals.some((p) => p.id && proposal.id && p.id === proposal.id)) {
      chat.streamMsg.proposals.push(proposal);
    }
    scheduleRenderMessages();
  });

  listen("chat-citation", ({ payload }) => {
    if (!matchesActive(payload)) return;
    const citation = payload?.citation ?? payload;
    if (!citation || (!citation.id && !citation.title)) return;
    chat.streamMsg.citations.push(citation);
    scheduleRenderMessages();
  });

  listen("chat-done", ({ payload }) => {
    if (!matchesActive(payload)) return;
    if (payload?.message) adoptFinalMessage(chat.streamMsg, payload.message);
    chat.streamMsg.streaming = false;
    chat.streaming = false;
    chat.streamMsg = null;
    updateComposerState();
    renderMessages();
    scrollToBottom(true);
  });

  listen("chat-error", ({ payload }) => {
    if (!matchesActive(payload)) return;
    const errText = typeof payload === "string" ? payload : payload?.error ?? "Erreur pendant la génération";
    chat.streamMsg.streaming = false;
    chat.streamMsg.error = errText;
    chat.streaming = false;
    chat.streamMsg = null;
    updateComposerState();
    renderMessages();
  });
}
