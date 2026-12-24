import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { openLink } from "../note/links.js";
import { openNote } from "../note/note.js";
import { openSettings } from "../shell/settings.js";
import { refreshBoards } from "../shell/sidebar.js";
import { AGENT_STARTERS, TOOL_LABELS } from "./agents.js";
import { renderUserMentions } from "./inline.js";
import { insertTextIntoActiveNote, renderMarkdownDom } from "./markdown.js";
import { renderProposalCard } from "./proposals.js";
import { chat, currentAgentSpec, withoutProposalBlocks } from "./state.js";
import { sendPrompt } from "./stream.js";

function renderSteps(msg) {
  if (!msg.steps?.length) return null;
  const hasRunning = msg.steps.some((s) => s.status === "running");
  const collapsed = chat.stepsCollapsed.has(msg.id) ? chat.stepsCollapsed.get(msg.id) : !hasRunning && !msg.streaming;

  const wrap = el("div", { class: collapsed ? "chat-steps is-collapsed" : "chat-steps" });
  const count = msg.steps.length;
  const summaryText = hasRunning
    ? TOOL_LABELS[msg.steps[msg.steps.length - 1]?.tool] ?? msg.steps[msg.steps.length - 1]?.label ?? "En cours…"
    : `${count} étape${count > 1 ? "s" : ""}`;

  const toggle = el(
    "button",
    {
      type: "button",
      class: "chat-steps-toggle",
      "aria-expanded": String(!collapsed),
      onclick: () => {
        chat.stepsCollapsed.set(msg.id, !collapsed);
        renderMessages();
      },
    },
    icon(collapsed ? "chevron-right" : "chevron-down"),
    hasRunning ? el("span", { class: "chat-step-spinner", "aria-hidden": "true" }) : null,
    el("span", { class: "chat-steps-label", text: summaryText }),
  );
  wrap.append(toggle);

  if (!collapsed) {
    const list = el("ul", { class: "chat-steps-list" });
    for (const step of msg.steps) {
      const status = step.status || "done";
      const friendly = step.label || TOOL_LABELS[step.tool] || step.tool || "Outil";
      list.append(
        el(
          "li",
          { class: `chat-step is-${status}` },
          status === "running"
            ? el("span", { class: "chat-step-spinner", "aria-hidden": "true" })
            : el("span", { class: `chat-step-dot is-${status}`, "aria-hidden": "true" }),
          el("span", { class: "chat-step-tool", text: friendly }),
          step.summary ? el("span", { class: "chat-step-summary", text: step.summary }) : null,
        ),
      );
    }
    wrap.append(list);
  }

  return wrap;
}

function renderCitations(citations) {
  if (!citations?.length) return null;
  const seen = new Set();
  const unique = citations.filter((c) => {
    const key = (c.id || c.title || "").toLowerCase();
    if (!key || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  if (!unique.length) return null;

  return el(
    "div",
    { class: "chat-citations" },
    ...unique.map((c) =>
      el(
        "button",
        {
          type: "button",
          class: "chat-citation",
          title: `Ouvrir « ${c.title || UNTITLED} »`,
          onclick: () => {
            if (c.id) openNote(c.id);
            else if (c.title) openLink(c.title);
          },
        },
        icon("link"),
        el("span", { text: c.title || UNTITLED }),
      ),
    ),
  );
}

async function createNoteFromMessage(content) {
  const firstHeading = content.match(/^#\s+(.+)$/m)?.[1]?.trim();
  const firstLine = content.trim().split("\n")[0]?.replace(/^[#>*-\s]+/, "").slice(0, 64).trim();
  const title = firstHeading || firstLine || "Note depuis le chat";
  const boardId = state.view === "board" ? state.boardId : state.note?.board_id ?? null;
  const item = await call("create_note", { boardId: boardId ?? null });
  await call("save_item", { id: item.id, title, body: content.trim() });
  await refreshBoards();
  await openNote(item.id);
  toast("Nouvelle note créée");
}

function renderMessageNode(msg) {
  if (msg.role === "user") {
    return el(
      "article",
      { class: "chat-msg is-user" },
      el("div", { class: "chat-msg-bubble" }, renderUserMentions(msg.content)),
    );
  }

  const article = el("article", { class: msg.streaming ? "chat-msg is-assistant is-streaming" : "chat-msg is-assistant" });

  const stepsNode = renderSteps(msg);
  if (stepsNode) article.append(stepsNode);

  const content = msg.streaming ? withoutProposalBlocks(msg.content) : msg.content;
  const preparing = msg.streaming && msg.content.includes("```brain-proposal");
  if (content) {
    const body = el("div", { class: "chat-msg-body" }, renderMarkdownDom(content));
    article.append(body);
  }
  if (preparing || (msg.streaming && !msg.content && !msg.steps?.length)) {
    article.append(
      el(
        "div",
        { class: "chat-thinking" },
        el("span", { class: "chat-step-spinner", "aria-hidden": "true" }),
        el("span", { text: preparing ? "Préparation du changement…" : "Réflexion en cours…" }),
      ),
    );
  }

  if (msg.error) {
    article.append(
      el("div", { class: "chat-msg-error" }, icon("alert-circle"), el("span", { text: msg.error })),
    );
  }

  const citationsNode = renderCitations(msg.citations);
  if (citationsNode) article.append(citationsNode);

  if (msg.proposals?.length) {
    const propWrap = el("div", { class: "chat-proposals" });
    for (const proposal of msg.proposals) {
      propWrap.append(renderProposalCard(proposal));
    }
    article.append(propWrap);
  }

  if (!msg.streaming && msg.content) {
    article.append(
      el(
        "div",
        { class: "chat-msg-actions" },
        el(
          "button",
          {
            type: "button",
            class: "chat-mini-btn",
            title: "Copier la réponse",
            onclick: async () => {
              await navigator.clipboard.writeText(msg.content);
              toast("Réponse copiée");
            },
          },
          icon("copy"),
          el("span", { text: "Copier" }),
        ),
        el(
          "button",
          {
            type: "button",
            class: "chat-mini-btn",
            title: "Insérer dans la note active",
            onclick: () => insertTextIntoActiveNote(msg.content),
          },
          icon("corner-down-left"),
          el("span", { text: "Insérer" }),
        ),
        el(
          "button",
          {
            type: "button",
            class: "chat-mini-btn",
            title: "Créer une nouvelle note",
            onclick: () => createNoteFromMessage(msg.content),
          },
          icon("file-plus"),
          el("span", { text: "Nouvelle note" }),
        ),
      ),
    );
  }

  return article;
}

export function scrollToBottom(force = false) {
  const feed = chat.refs.messages;
  if (!feed) return;
  const nearBottom = feed.scrollHeight - feed.scrollTop - feed.clientHeight < 96;
  if (force || nearBottom) {
    feed.scrollTop = feed.scrollHeight;
  }
}

function renderEmptyState() {
  const spec = currentAgentSpec();
  const starters = AGENT_STARTERS[spec.id] ?? AGENT_STARTERS.chat;
  const noKey = chat.effectiveBackend === "api" && state.settings && !state.settings.has_key;

  return el(
    "div",
    { class: "chat-empty" },
    el("h3", { class: "chat-empty-title", text: spec.label }),
    el("p", { class: "chat-empty-desc", text: spec.description }),
    noKey
      ? el(
          "button",
          {
            type: "button",
            class: "btn btn-secondary btn-sm",
            onclick: () => openSettings("ai"),
          },
          icon("settings"),
          el("span", { text: "Configurer la clé IA" }),
        )
      : null,
    el(
      "div",
      { class: "chat-starters" },
      ...starters.map((prompt) =>
        el("button", {
          type: "button",
          class: "chat-starter",
          text: prompt,
          onclick: () => sendPrompt(prompt),
        }),
      ),
    ),
  );
}

export function renderMessages() {
  const feed = chat.refs.messages;
  if (!feed) return;
  if (!chat.messages.length) {
    feed.replaceChildren(renderEmptyState());
    return;
  }
  feed.replaceChildren(...chat.messages.map((m) => renderMessageNode(m)));
  scrollToBottom();
}

export function scheduleRenderMessages() {
  if (chat.rafId) return;
  chat.rafId = requestAnimationFrame(() => {
    chat.rafId = null;
    const last = chat.refs.messages?.lastElementChild;
    if (!last || !chat.streamMsg || chat.messages.at(-1) !== chat.streamMsg) return renderMessages();
    last.replaceWith(renderMessageNode(chat.streamMsg));
    scrollToBottom();
  });
}
