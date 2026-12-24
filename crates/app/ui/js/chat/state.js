import { call } from "../core/backend.js";
import { boardName, state } from "../core/state.js";
import { DEFAULT_AGENTS } from "./agents.js";

function safeJsonParse(raw, fallback) {
  if (Array.isArray(raw)) return raw;
  if (!raw || typeof raw !== "string") return fallback;
  try {
    const parsed = JSON.parse(raw);
    return parsed ?? fallback;
  } catch {
    return fallback;
  }
}

export const chat = {
  container: null,
  initialized: false,
  loaded: false,
  open: false,
  agents: [...DEFAULT_AGENTS],
  agent: "chat",
  scope: "note", // "note" | "board" | "all"
  attachedIds: [],
  /** The notes named in the message being written. They join `attachedIds` when it is sent. */
  mentionedIds: [],
  threads: [],
  threadId: null,
  messages: [],
  streaming: false,
  streamMsg: null,
  streamRunId: 0,
  cancelledRunId: 0,
  stepsCollapsed: new Map(),
  proposalStates: new Map(), // proposal.id -> "applied" | "ignored"
  threadMenuOpen: false,
  mention: { open: false, query: "", index: 0, triggerStart: -1 },
  effectiveBackend: null,
  rafId: null,
  listenersBound: false,
  refs: {},
};

export function currentAgentSpec() {
  return chat.agents.find((a) => a.id === chat.agent) ?? chat.agents[0] ?? DEFAULT_AGENTS[0];
}

export function currentScopeId() {
  if (chat.scope === "note") return state.view === "note" ? state.note?.id ?? null : null;
  if (chat.scope === "board") {
    if (state.view === "board") return state.boardId ?? null;
    if (state.view === "note") return state.note?.board_id ?? null;
    return null;
  }
  return null;
}

export function effectiveScope() {
  if (chat.scope === "note" && state.view === "note" && state.note) return "note";
  if (chat.scope === "board" && currentScopeId()) return "board";
  if (chat.scope === "note" && currentScopeId()) return "note";
  if (chat.scope === "note") {
    if (state.view === "board" && state.boardId) return "board";
    return "all";
  }
  if (chat.scope === "board") return "all";
  return "all";
}

export function findItemById(id) {
  if (!id) return null;
  if (state.note?.id === id) return state.note;
  return state.allItems.find((i) => i.id === id) ?? null;
}

export function isContextPrivate() {
  const scope = effectiveScope();
  if (scope === "note" && state.note?.private) return true;
  return [...chat.attachedIds, ...chat.mentionedIds].some((id) => Boolean(findItemById(id)?.private));
}

export function scopeLabel() {
  const scope = effectiveScope();
  if (scope === "note") {
    const title = state.note?.title?.trim();
    return title ? `Note : ${title}` : "Note active";
  }
  if (scope === "board") {
    const name = boardName(currentScopeId());
    return name ? `Board : ${name}` : "Board courant";
  }
  return "Toutes les notes";
}

export async function persistThreadMeta() {
  if (!chat.threadId) return;
  try {
    await call("update_chat_thread", {
      id: chat.threadId,
      title: null,
      agent: chat.agent,
      scopeKind: effectiveScope(),
      scopeId: currentScopeId(),
    });
  } catch {
    // Non-blocking
  }
}

export function normalizeMessage(raw) {
  return {
    id: raw.id ?? `msg-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    thread_id: raw.thread_id ?? chat.threadId,
    role: raw.role ?? "assistant",
    content: raw.content ?? "",
    steps: raw.steps ?? safeJsonParse(raw.steps_json, []),
    proposals: raw.proposals ?? safeJsonParse(raw.proposals_json, []),
    citations: raw.citations ?? safeJsonParse(raw.citations_json, []),
    created_at: raw.created_at ?? Date.now(),
    streaming: Boolean(raw.streaming),
    error: raw.error ?? null,
  };
}

/** The backend's version replaces the streamed text: it has the proposals taken out of the answer. */
export function adoptFinalMessage(target, raw) {
  const final = normalizeMessage(raw);
  if (final.content || final.proposals.length) target.content = final.content;
  for (const key of ["steps", "proposals", "citations"]) {
    if (final[key].length) target[key] = final[key];
  }
  if (raw.id) target.id = raw.id;
}

export function withoutProposalBlocks(content) {
  return content.replace(/```brain-proposal[\s\S]*?(\n```|$)/g, "").trimEnd();
}
