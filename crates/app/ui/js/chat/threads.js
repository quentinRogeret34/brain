import { call, invoke } from "../core/backend.js";
import { ago } from "../core/dates.js";
import { el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { renderContextBar, updateComposerState } from "./composer.js";
import { renderMessages, scrollToBottom } from "./messages.js";
import { chat, normalizeMessage } from "./state.js";

export function renderHeader() {
  if (!chat.refs.threadTitle) return;
  const current = chat.threads.find((t) => t.id === chat.threadId);
  chat.refs.threadTitle.textContent = current?.title || "Nouvelle conversation";
  chat.refs.deleteBtn.hidden = !chat.threadId;
  renderThreadMenu();
}

export function renderThreadMenu() {
  const menu = chat.refs.threadMenu;
  if (!menu) return;
  menu.hidden = !chat.threadMenuOpen;
  if (!chat.threadMenuOpen) return;

  const rows = [
    el(
      "button",
      {
        type: "button",
        class: !chat.threadId ? "menu-item is-active" : "menu-item",
        onclick: () => {
          chat.threadMenuOpen = false;
          startNewThread();
        },
      },
      icon("plus"),
      el("span", { class: "chat-thread-menu-title", text: "Nouvelle conversation" }),
    ),
  ];

  if (chat.threads.length) {
    rows.push(el("div", { class: "menu-sep" }));
    for (const thread of chat.threads) {
      const active = thread.id === chat.threadId;
      const check = active ? icon("check") : null;
      check?.classList.add("check");
      rows.push(
        el(
          "button",
          {
            type: "button",
            class: active ? "menu-item is-active" : "menu-item",
            onclick: () => {
              chat.threadMenuOpen = false;
              selectThread(thread.id);
            },
          },
          el(
            "span",
            { class: "chat-thread-menu-main" },
            el("span", { class: "chat-thread-menu-title", text: thread.title || "Conversation" }),
            el("span", { class: "chat-thread-menu-meta", text: ago(thread.updated_at) }),
          ),
          check,
        ),
      );
    }
  }

  menu.replaceChildren(...rows);
}

export async function ensureLoaded() {
  if (chat.loaded) return;
  chat.loaded = true;
  try {
    const threads = await invoke("list_chat_threads");
    if (Array.isArray(threads)) {
      chat.threads = threads;
      if (!chat.threadId && threads.length) {
        await selectThread(threads[0].id);
      }
    }
  } catch {
    chat.threads = [];
  }
  renderHeader();
}

async function selectThread(id) {
  chat.threadId = id;
  chat.streamMsg = null;
  chat.streaming = false;
  updateComposerState();
  const thread = chat.threads.find((t) => t.id === id);
  if (thread?.scope_kind) chat.scope = thread.scope_kind;
  renderHeader();
  renderContextBar();
  try {
    const msgs = await call("list_chat_messages", { threadId: id });
    chat.messages = (msgs || []).map(normalizeMessage);
  } catch {
    chat.messages = [];
  }
  renderMessages();
  scrollToBottom(true);
}

export function startNewThread() {
  chat.threadId = null;
  chat.messages = [];
  chat.streamMsg = null;
  chat.streaming = false;
  chat.attachedIds = [];
  chat.scope = state.view === "note" && state.note ? "note" : state.view === "board" && state.boardId ? "board" : "all";
  renderHeader();
  renderContextBar();
  renderMessages();
  updateComposerState();
  chat.refs.input?.focus();
}

export async function deleteActiveThread() {
  if (!chat.threadId) return;
  const id = chat.threadId;
  await call("delete_chat_thread", { id });
  chat.threads = chat.threads.filter((t) => t.id !== id);
  toast("Conversation supprimée");
  if (chat.threads.length) await selectThread(chat.threads[0].id);
  else startNewThread();
}

export async function refreshChatThreads() {
  if (!chat.loaded) return;
  chat.threads = await invoke("list_chat_threads").catch(() => chat.threads);
  renderHeader();
}
