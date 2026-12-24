import { invoke } from "../core/backend.js";
import { addDays, ago } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { UNTITLED, boardName, findByTitle, state } from "../core/state.js";
import { NOTE_LINK } from "../core/text.js";
import { entryPreview } from "../feed/entry.js";
import { openNote } from "../note/note.js";
import { HEADS_MIN_SCORE } from "../note/related.js";
import { reviewActions } from "../note/review.js";
import { go } from "../shell/navigation.js";
import { home, reminders } from "./day.js";
import { byEdit, dailyOf, homeLink, shortAgo, sourceName, todayKey } from "./rows.js";

const MAX_USEFUL = 3;
const MAX_RECENT = 4;
const MAX_PINNED = 2;
const REASON_ICONS = { link: "link", near: "sparkles", review: "restore" };

export function memoryRow(item) {
  const board = boardName(item.board_id);
  return el(
    "li",
    { "data-id": item.id },
    el(
      "button",
      { type: "button", class: item.pinned_at ? "memory-row is-pinned" : "memory-row", onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) },
      icon(item.pinned_at ? "pin" : "file-text"),
      el("span", { class: "memory-title", text: item.title || UNTITLED }),
      board && el("span", { class: "memory-board", text: board }),
      el("span", { class: "memory-ago", text: shortAgo(item.updated_at) }),
    ),
  );
}

/** Notes cited today, notes close in meaning to what is worked on, and notes to review, in turn. */
async function usefulNotes() {
  const daily = dailyOf(todayKey());
  const midnight = addDays(new Date(), 1).getTime();
  const latest = state.allItems.filter((item) => !item.daily_date).sort(byEdit)[0];
  const sources = [...new Set([daily?.id, ...reminders().filter((rem) => rem.remind_at < midnight).map((rem) => rem.item_id), latest?.id])]
    .map((id) => state.allItems.find((item) => item.id === id))
    .filter(Boolean)
    .slice(0, 3);
  const [due, ...near] = await Promise.all([
    invoke("due_for_review", { limit: MAX_USEFUL }).catch(() => []),
    ...sources.map(({ id }) => invoke("related", { id }).catch(() => [])),
  ]);
  const groups = [
    [...(daily?.body ?? "").matchAll(NOTE_LINK)].map((match) => ({ item: findByTitle(match[1]), kind: "link", reason: "Citée dans ta note du jour" })),
    near
      .flatMap((list, index) =>
        list
          .filter(({ item, score }) => score >= HEADS_MIN_SCORE && !sources.some(({ id }) => id === item.id))
          .map(({ item, score }) => ({
            item,
            score,
            kind: "near",
            reason: sources[index] === daily ? "Proche de ta note du jour" : `Proche de « ${sourceName(sources[index])} »`,
          })),
      )
      .sort((a, b) => b.score - a.score),
    due.map((item) => ({ item, kind: "review", reason: `À revoir, vue ${ago(item.updated_at)}` })),
  ].map((group) => group.filter(({ item }) => item && !item.daily_date));
  const picked = [];
  while (picked.length < MAX_USEFUL && groups.some((group) => group.length)) {
    for (const group of groups) {
      const candidate = group.shift();
      if (candidate && picked.length < MAX_USEFUL && !picked.some(({ item }) => item.id === candidate.item.id)) picked.push(candidate);
    }
  }
  return picked;
}

function usefulRow({ item, kind, reason }) {
  const text = entryPreview(item);
  return el(
    "li",
    {},
    el(
      "button",
      { type: "button", class: "passage", onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) },
      el("span", { class: "passage-title", text: item.title || UNTITLED }),
      el("span", { class: `passage-reason is-${kind}` }, icon(REASON_ICONS[kind]), el("span", { text: reason })),
      text && el("span", { class: "passage-text", text }),
    ),
    kind === "review" && reviewActions(item, renderMemory),
  );
}

function recentNotes(shown) {
  const notes = state.allItems.filter((item) => item.daily_date !== todayKey() && !shown.includes(item.id)).sort(byEdit);
  const pinned = notes.filter((item) => item.pinned_at).slice(0, MAX_PINNED);
  return [...pinned, ...notes.filter((item) => !pinned.includes(item))].slice(0, MAX_RECENT);
}

export async function renderMemory() {
  const run = ++home.memoryRun;
  const useful = await usefulNotes();
  if (run !== home.memoryRun || state.view !== "home") return;
  const recent = recentNotes(useful.map(({ item }) => item.id));
  $("#home-memory").replaceChildren(
    ...[
      useful.length > 0 && el("h2", { class: "home-title", text: "Utile aujourd'hui" }),
      useful.length > 0 && el("ul", { class: "passages" }, ...useful.map(usefulRow)),
      el("div", { class: "home-label-row" }, el("h2", { class: "home-label", text: "Reprendre" }), homeLink("Toutes les notes", () => go("all"))),
      el("ul", { class: "memory-list" }, ...recent.map(memoryRow)),
    ].filter(Boolean),
  );
}
