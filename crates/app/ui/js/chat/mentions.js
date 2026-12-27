import { searchResources } from "../connectors/resources.js";
import { el, icon } from "../core/dom.js";
import { UNTITLED, boardName, findByTitle, state } from "../core/state.js";
import { linkOption } from "../note/actions.js";
import { findAgents, readAgent } from "./agents.js";
import { renderContextBar, syncInput, updateComposerState } from "./composer.js";
import { NOTE_MENTION } from "./inline.js";
import { chat } from "./state.js";

let mentionSearchSeq = 0;

export function mentionCandidates() {
  const q = chat.mention.query.trim().toLowerCase();
  const { triggerStart } = chat.mention;
  const text = chat.refs.input?.value ?? "";
  // A message calls one agent, and [[ only names notes.
  const callsAgent = text.startsWith("[[", triggerStart) || readAgent(text).agent !== "chat";
  const agents = callsAgent ? [] : findAgents(q).map((agent) => ({ kind: "agent", agent }));
  const excluded = new Set(chat.mention.triggerStart >= 0 ? [] : chat.attachedIds);
  const notes = state.allItems
    .filter((item) => !excluded.has(item.id))
    .filter((item) => !q || (item.title || UNTITLED).toLowerCase().includes(q))
    .slice(0, 6)
    .map((item) => ({ kind: "note", item }));
  const external = (chat.mention.resources || []).slice(0, 6).map((res) => ({ kind: "resource", res }));
  return [...agents, ...notes, ...external];
}

export function openMentionPicker(triggerStart = -1, query = "") {
  chat.mention = { open: true, query, index: 0, triggerStart, resources: chat.mention.resources || [] };
  renderMentionPicker();
  if (searchResources) {
    const seq = ++mentionSearchSeq;
    searchResources(query, null).then((list) => {
      if (seq !== mentionSearchSeq || !chat.mention.open) return;
      chat.mention.resources = Array.isArray(list) ? list : [];
      renderMentionPicker();
    });
  }
}

export function closeMentionPicker() {
  if (!chat.mention.open) return;
  chat.mention.open = false;
  chat.mention.triggerStart = -1;
  chat.mention.resources = [];
  if (chat.refs.mentionPop) chat.refs.mentionPop.hidden = true;
}

function insertMention(markdown) {
  const ta = chat.refs.input;
  if (ta) {
    const pos = ta.selectionStart ?? ta.value.length;
    const start = chat.mention.triggerStart >= 0 ? chat.mention.triggerStart : pos;
    const head = ta.value.slice(0, start);
    const before = markdown.startsWith("@") && /\S$/.test(head) ? `${head} ` : head;
    const after = ta.value.slice(pos);
    const snippet = `${markdown} `;
    ta.value = `${before}${snippet}${after}`;
    ta.selectionStart = ta.selectionEnd = before.length + snippet.length;
    syncInput();
    updateComposerState();
  }
  closeMentionPicker();
  ta?.focus();
}

export function pickMentionEntry(entry) {
  if (!entry) return;
  if (entry.kind === "agent") insertMention(`@${entry.agent.label}`);
  else if (entry.kind === "resource") insertMention(entry.res.markdown);
  // Two notes can share a title, and the link leads to the first one.
  else if (chat.mention.triggerStart >= 0 && findByTitle(entry.item.title)?.id === entry.item.id && linkOption(entry.item.title).length)
    insertMention(`[[${entry.item.title.trim()}]]`);
  else attachNote(entry.item);
}

function attachNote(item) {
  if (!chat.attachedIds.includes(item.id)) {
    chat.attachedIds.push(item.id);
  }
  const ta = chat.refs.input;
  if (ta && chat.mention.triggerStart >= 0) {
    const pos = ta.selectionStart ?? ta.value.length;
    const before = ta.value.slice(0, chat.mention.triggerStart);
    const after = ta.value.slice(pos);
    ta.value = `${before}${after}`;
    ta.selectionStart = ta.selectionEnd = before.length;
    syncInput();
    updateComposerState();
  }
  closeMentionPicker();
  renderContextBar();
  ta?.focus();
}

/** Joins the notes that a text links to with [[Titre]], so that the model gets their content. */
export function attachLinkedNotes(text) {
  for (const [, title] of text.matchAll(NOTE_MENTION)) {
    const item = findByTitle(title);
    if (item && !chat.attachedIds.includes(item.id)) chat.attachedIds.push(item.id);
  }
  renderContextBar();
}

export function renderMentionPicker() {
  const pop = chat.refs.mentionPop;
  if (!pop) return;
  if (!chat.mention.open) {
    pop.hidden = true;
    return;
  }
  const items = mentionCandidates();
  pop.hidden = false;
  if (!items.length) {
    pop.replaceChildren(el("div", { class: "chat-mention-empty", text: "Aucun résultat." }));
    return;
  }
  chat.mention.index = Math.max(0, Math.min(chat.mention.index, items.length - 1));
  pop.replaceChildren(
    ...items.map((entry, idx) => {
      const isRes = entry.kind === "resource";
      const iconName = entry.agent ? "sparkles" : isRes
        ? entry.res.kind === "image"
          ? "image"
          : entry.res.kind === "commit"
            ? "git-commit"
            : entry.res.kind === "branch" || entry.res.kind === "repo"
              ? "git-branch"
              : "file-text"
        : entry.item.private
          ? "lock"
          : "lines";
      const titleText = entry.agent?.label ?? (isRes ? entry.res.title : entry.item.title || UNTITLED);
      const badgeText = entry.agent ? entry.agent.hint : isRes
        ? `${entry.res.connector} · ${entry.res.kind}`
        : boardName(entry.item.board_id);
      return el(
        "button",
        {
          type: "button",
          class: idx === chat.mention.index ? "chat-mention-item is-selected" : "chat-mention-item",
          onmousedown: (e) => {
            e.preventDefault();
            pickMentionEntry(entry);
          },
          onmousemove: () => {
            if (chat.mention.index !== idx) {
              chat.mention.index = idx;
              renderMentionPicker();
            }
          },
        },
        icon(iconName),
        el("span", { class: "chat-mention-title", text: titleText }),
        badgeText ? el("span", { class: "chat-mention-board", text: badgeText }) : null,
      );
    }),
  );
}

/** The arrows can move past what the list shows. */
export function revealMention() {
  chat.refs.mentionPop.children[chat.mention.index]?.scrollIntoView({ block: "nearest" });
}

export function checkMentionTrigger() {
  const ta = chat.refs.input;
  if (!ta) return;
  const pos = ta.selectionStart ?? 0;
  const textBefore = ta.value.slice(0, pos);
  const match = textBefore.match(/(?:^|\s)(@)([^\s@]*)$/) ?? textBefore.match(/(\[\[)([^\[\]\n]*)$/);
  if (match) {
    openMentionPicker(textBefore.lastIndexOf(match[1]), match[2]);
  } else if (chat.mention.triggerStart >= 0) {
    closeMentionPicker();
  }
}
