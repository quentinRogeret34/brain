import { call, invoke } from "../core/backend.js";
import { armable, el, icon } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { findByTitle, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { backendLogo, backendShortLabel, refreshChatBackend } from "./backend.js";
import { renderContextBar, syncInput, updateComposerState } from "./composer.js";
import {
  checkMentionTrigger,
  closeMentionPicker,
  mentionCandidates,
  openMentionPicker,
  pickMentionEntry,
  renderMentionPicker,
} from "./mentions.js";
import { renderMessages } from "./messages.js";
import { chat } from "./state.js";
import { bindStreamEvents, sendPrompt, stopStreaming } from "./stream.js";
import { deleteActiveThread, ensureLoaded, renderAgents, renderThreadMenu, startNewThread } from "./threads.js";

function setupResizer(handle) {
  handle.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth = chat.container.getBoundingClientRect().width;
    handle.setPointerCapture(event.pointerId);
    document.body.classList.add("is-resizing-chat");

    const onMove = (ev) => {
      const next = Math.max(320, Math.min(420, Math.round(startWidth + (startX - ev.clientX))));
      chat.container.style.setProperty("--chat-width", `${next}px`);
    };
    const onUp = () => {
      document.body.classList.remove("is-resizing-chat");
      handle.removeEventListener("pointermove", onMove);
      handle.removeEventListener("pointerup", onUp);
      handle.removeEventListener("pointercancel", onUp);
    };
    handle.addEventListener("pointermove", onMove);
    handle.addEventListener("pointerup", onUp);
    handle.addEventListener("pointercancel", onUp);
  });
}

function chatHeader() {
  const threadTitle = el("span", { class: "chat-thread-title", text: "Nouvelle conversation" });
  const threadBtn = el(
    "button",
    {
      type: "button",
      class: "chat-thread-btn",
      title: "Changer de conversation",
      onclick: (e) => {
        e.stopPropagation();
        chat.threadMenuOpen = !chat.threadMenuOpen;
        renderThreadMenu();
      },
    },
    icon("message-square"),
    threadTitle,
    icon("chevron-down"),
  );

  const threadMenu = el("div", { class: "menu chat-thread-menu", role: "menu", hidden: true });

  const newBtn = el(
    "button",
    {
      type: "button",
      class: "icon-btn",
      title: "Nouvelle conversation",
      "aria-label": "Nouvelle conversation",
      onclick: () => {
        chat.threadMenuOpen = false;
        renderThreadMenu();
        startNewThread();
      },
    },
    icon("plus"),
  );

  const deleteBtn = el(
    "button",
    {
      type: "button",
      class: "icon-btn",
      title: "Supprimer la conversation",
      "aria-label": "Supprimer la conversation",
      hidden: true,
    },
    icon("trash"),
  );
  armable(deleteBtn, deleteActiveThread);

  const closeBtn = el(
    "button",
    {
      type: "button",
      class: "icon-btn",
      title: "Fermer (Échap / ⌘J)",
      "aria-label": "Fermer le chat",
      onclick: () => closeChat(),
    },
    icon("x"),
  );

  Object.assign(chat.refs, { threadTitle, threadMenu, deleteBtn });
  return el(
    "header",
    { class: "chat-head" },
    threadBtn,
    el("div", { class: "chat-head-actions" }, newBtn, deleteBtn, closeBtn),
    threadMenu,
  );
}

function onInputKey(event) {
  const textarea = event.currentTarget;
  if (event.key === "Backspace" && textarea.selectionStart === textarea.selectionEnd) {
    const mention = /\[\[([^\[\]\n|]+)(?:\|[^\[\]\n]+)?\]\]$/.exec(textarea.value.slice(0, textarea.selectionStart));
    // The browser then deletes the selection, which keeps the change undoable.
    if (mention && findByTitle(mention[1])) textarea.setSelectionRange(mention.index, textarea.selectionStart);
  }
  if (chat.mention.open) {
    const items = mentionCandidates();
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (items.length) {
        chat.mention.index = (chat.mention.index + 1) % items.length;
        renderMentionPicker();
      }
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (items.length) {
        chat.mention.index = (chat.mention.index + items.length - 1) % items.length;
        renderMentionPicker();
      }
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (items[chat.mention.index]) pickMentionEntry(items[chat.mention.index]);
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closeMentionPicker();
      return;
    }
  }

  if (event.key === "Enter" && !event.shiftKey) {
    event.preventDefault();
    if (!chat.streaming) sendPrompt();
  } else if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (chat.streaming) stopStreaming();
    else if (chat.threadMenuOpen) {
      chat.threadMenuOpen = false;
      renderThreadMenu();
    } else closeChat();
  }
}

async function chooseBackend(event) {
  const button = event.currentTarget;
  event.stopPropagation();
  const info = await invoke("detect_chat_backends").catch(() => null);
  const clis = info?.clis ?? [];
  const options = [
    { value: "auto", label: "Auto (CLI local)", icon: backendLogo("auto") },
    ...clis.map((c) => ({
      value: c.id,
      label: c.installed ? c.label : `${c.label} (non installé)`,
      icon: backendLogo(c.id),
    })),
    { value: "api", label: "API (OpenRouter / Ollama)", icon: backendLogo("api") },
  ];
  openMenu(button, options, info?.configured ?? "auto", async (choice) => {
    await call("save_settings", {
      apiKey: null,
      model: state.settings.model || "",
      chatBackend: choice,
      chatCliModel: null,
      chatModel: null,
      chatBaseUrl: null,
    });
    state.settings = await call("get_settings");
    await refreshChatBackend();
    toast(`Moteur chat : ${backendShortLabel(choice)}`);
  });
}

function chatComposer() {
  const mentionPop = el("div", { class: "chat-mention-pop", role: "listbox", hidden: true });
  const inputOverlay = el("div", { class: "chat-input chat-input-overlay", "aria-hidden": "true", hidden: true });
  const textarea = el("textarea", {
    class: "chat-input",
    rows: "1",
    placeholder: "Pose une question sur tes notes...",
    "aria-label": "Message au chat",
  });

  textarea.addEventListener("input", () => {
    syncInput();
    updateComposerState();
    checkMentionTrigger();
  });

  textarea.addEventListener("scroll", () => (inputOverlay.scrollTop = textarea.scrollTop));

  textarea.addEventListener("keydown", onInputKey);

  const attachBtn = el(
    "button",
    {
      type: "button",
      class: "icon-btn icon-btn-sm",
      title: "Joindre une note (@)",
      "aria-label": "Joindre une note",
      onclick: () => {
        if (chat.mention.open) closeMentionPicker();
        else openMentionPicker(-1, "");
      },
    },
    icon("at-sign"),
  );

  const agentBadge = el("span", { class: "chat-composer-agent", text: "Chat" });

  const backendBtn = el(
    "button",
    {
      type: "button",
      class: "chat-context-pill chat-backend-btn desktop-only",
      title: "Choisir le moteur IA (CLI local ou API)",
      onclick: chooseBackend,
    },
    backendLogo("auto"),
    el("span", { text: "Auto" }),
  );

  const sendBtn = el(
    "button",
    {
      type: "button",
      class: "btn btn-primary btn-sm chat-send-btn",
      disabled: true,
      title: "Envoyer (Entrée)",
      "aria-label": "Envoyer",
      onclick: () => {
        if (chat.streaming) stopStreaming();
        else sendPrompt();
      },
    },
    icon("send"),
  );

  Object.assign(chat.refs, { mentionPop, input: textarea, inputOverlay, agentBadge, backendBtn, sendBtn });
  return el(
    "div",
    { class: "chat-composer-wrap" },
    mentionPop,
    el(
      "div",
      { class: "chat-composer" },
      el("div", { class: "chat-input-box" }, textarea, inputOverlay),
      el(
        "div",
        { class: "chat-composer-foot" },
        attachBtn,
        agentBadge,
        backendBtn,
        sendBtn,
      ),
    ),
  );
}

export function initChat(host) {
  if (!host || chat.initialized) return;
  chat.container = host;
  chat.initialized = true;

  const resizeHandle = el("div", { class: "chat-resizer", title: "Redimensionner le panneau" });
  setupResizer(resizeHandle);
  chat.refs.agents = el("div", { class: "chat-agents", role: "tablist", "aria-label": "Agents" });
  chat.refs.context = el("div", { class: "chat-context" });
  chat.refs.messages = el("div", { id: "chat-messages", class: "chat-messages", "aria-live": "polite" });
  const { agents, context, messages } = chat.refs;
  host.replaceChildren(resizeHandle, chatHeader(), agents, context, messages, chatComposer());

  document.addEventListener("pointerdown", (event) => {
    if (chat.threadMenuOpen && !event.target.closest(".chat-head")) {
      chat.threadMenuOpen = false;
      renderThreadMenu();
    }
    if (chat.mention.open && !event.target.closest(".chat-composer-wrap")) {
      closeMentionPicker();
    }
  });

  bindStreamEvents();
  renderAgents();
  renderContextBar();
  renderMessages();
  updateComposerState();
  refreshChatBackend();
}

export async function openChat({ agent, prompt, focus = true } = {}) {
  if (!chat.initialized) initChat(document.getElementById("chat-panel"));
  if (!chat.container) return;

  chat.open = true;
  chat.container.hidden = false;
  document.body.classList.add("chat-open");
  window.dispatchEvent(new CustomEvent("brain:chat-toggle", { detail: { open: true } }));

  await ensureLoaded();

  if (agent && chat.agents.some((a) => a.id === agent)) {
    if (prompt && chat.messages.length && chat.agent !== agent) {
      startNewThread();
    }
    chat.agent = agent;
    renderAgents();
  }

  refreshChatContext();
  renderMessages();

  if (prompt) {
    await sendPrompt(prompt);
  } else if (focus && !document.body.classList.contains("is-mobile")) {
    requestAnimationFrame(() => chat.refs.input?.focus());
  }
}

export function closeChat() {
  chat.open = false;
  chat.threadMenuOpen = false;
  closeMentionPicker();
  if (chat.container) chat.container.hidden = true;
  document.body.classList.remove("chat-open");
  window.dispatchEvent(new CustomEvent("brain:chat-toggle", { detail: { open: false } }));
}

export function toggleChat(opts) {
  if (chat.open) closeChat();
  else openChat(opts);
}

export function isChatOpen() {
  return chat.open;
}

export function refreshChatContext() {
  if (!chat.initialized) return;
  renderContextBar();
}
