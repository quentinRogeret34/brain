import { el, icon } from "../core/dom.js";
import { UNTITLED, findByTitle, state } from "../core/state.js";
import { AGENT_MENTION } from "./agents.js";
import { NOTE_MENTION } from "./inline.js";
import { chat, effectiveScope, findItemById, isContextPrivate, persistThreadMeta, scopeLabel } from "./state.js";

const MENTIONS = new RegExp(`${NOTE_MENTION.source}|${AGENT_MENTION.source}`, "giu");

function cycleScope() {
  const order = [];
  if (state.view === "note" && state.note) order.push("note");
  if (state.view === "board" ? state.boardId : state.note?.board_id) order.push("board");
  order.push("all");
  const idx = order.indexOf(effectiveScope());
  chat.scope = order[(idx + 1) % order.length];
  renderContextBar();
  persistThreadMeta();
}

export function renderContextBar() {
  if (!chat.refs.context) return;
  const chips = [
    el(
      "button",
      {
        type: "button",
        class: "chat-ctx-chip is-scope",
        title: "Cliquer pour changer le périmètre (Note active / Board / Toutes les notes)",
        onclick: cycleScope,
      },
      icon(effectiveScope() === "note" ? "lines" : effectiveScope() === "board" ? "folder" : "layers"),
      el("span", { class: "chat-ctx-label", text: scopeLabel() }),
    ),
  ];

  for (const id of chat.attachedIds) {
    const item = findItemById(id);
    if (!item) continue;
    chips.push(
      el(
        "span",
        { class: "chat-ctx-chip is-attached" },
        item.private ? icon("lock") : icon("lines"),
        el("span", { class: "chat-ctx-label", text: item.title || UNTITLED }),
        el(
          "button",
          {
            type: "button",
            class: "chat-ctx-remove",
            "aria-label": `Retirer ${item.title || UNTITLED}`,
            onclick: () => {
              chat.attachedIds = chat.attachedIds.filter((x) => x !== id);
              renderContextBar();
            },
          },
          icon("x"),
        ),
      ),
    );
  }

  if (isContextPrivate()) {
    chips.push(
      el(
        "span",
        { class: "chat-ctx-chip is-private", title: "Les notes privées ne sont jamais envoyées vers un modèle cloud" },
        icon("lock"),
        el("span", { text: "Note privée : exclue du cloud" }),
      ),
    );
  }

  chat.refs.context.replaceChildren(...chips);
}

export function updateComposerState() {
  if (!chat.refs.sendBtn || !chat.refs.input) return;
  const hasText = chat.refs.input.value.trim().length > 0;
  if (chat.streaming) {
    chat.refs.sendBtn.className = "btn btn-danger btn-sm chat-send-btn";
    chat.refs.sendBtn.disabled = false;
    chat.refs.sendBtn.title = "Arrêter la génération";
    chat.refs.sendBtn.setAttribute("aria-label", "Arrêter");
    chat.refs.sendBtn.replaceChildren(icon("square"));
  } else {
    chat.refs.sendBtn.className = "btn btn-primary btn-sm chat-send-btn";
    chat.refs.sendBtn.disabled = !hasText;
    chat.refs.sendBtn.title = "Envoyer (Entrée)";
    chat.refs.sendBtn.setAttribute("aria-label", "Envoyer");
    chat.refs.sendBtn.replaceChildren(icon("send"));
  }
}

export function syncInput() {
  const ta = chat.refs.input;
  if (!ta) return;
  ta.style.height = "auto";
  ta.style.height = `${Math.min(ta.scrollHeight, 140)}px`;
  paintInputMentions();
}

/**
 * A text field cannot hold a chip, so a copy of its text laid over it shows them. The brackets keep
 * their width, which leaves both texts aligned: the check mark sits on the opening ones.
 */
function paintInputMentions() {
  const { input, inputOverlay } = chat.refs;
  const text = input.value;
  const nodes = [];
  const mentioned = [];
  let last = 0;
  for (const match of text.matchAll(MENTIONS)) {
    const item = match[1] ? findByTitle(match[1]) : null;
    if (item) mentioned.push(item.id);
    nodes.push(
      text.slice(last, match.index),
      item
        ? el("span", { class: "chat-input-note" }, el("i", {}, "[["), icon(item.private ? "lock" : "check"), el("span", { text: match[0].slice(2, -2) }), el("i", {}, "]]"))
        : el("span", { class: match[1] ? "chat-input-missing" : "chat-agent", text: match[0] }),
    );
    last = match.index + match[0].length;
  }
  input.classList.toggle("is-overlaid", nodes.length > 0);
  inputOverlay.hidden = !nodes.length;
  inputOverlay.replaceChildren(...nodes, nodes.length ? text.slice(last) : "");
  inputOverlay.scrollTop = input.scrollTop;
  if (mentioned.join() === chat.mentionedIds.join()) return;
  chat.mentionedIds = mentioned;
  renderContextBar();
}
