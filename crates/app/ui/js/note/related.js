import { call } from "../core/backend.js";
import { $, el, icon } from "../core/dom.js";
import { addFloatingLayer, closeFloating, placeBelow } from "../core/menu.js";
import { openNote, openSettings } from "../core/routes.js";
import { signal } from "../core/signal.js";
import { UNTITLED, findByTitle, state } from "../core/state.js";
import { NOTE_LINK } from "../core/text.js";
import { toast } from "../core/toast.js";
import { editor } from "./editor.js";
import { openExplore } from "./explore.js";
import { suggestionTerms } from "./suggestion.js";

let headsTimer = null;
export const HEADS_MIN_SCORE = 0.6;

const related = signal();

/** After the notes close to the open one, or linked to it, changed. */
export const onRelatedChanged = related.on;

/** Notes linked by a `[[link]]`, in either direction, without the ones linked by hand. */
export function textLinks() {
  const manual = state.ai.linked.map((item) => item.id);
  const cited = [...editor.getDoc().matchAll(NOTE_LINK)].map((match) => findByTitle(match[1]));
  const found = new Map([...cited, ...state.backlinks].filter(Boolean).map((item) => [item.id, item]));
  return [...found.values()].filter((item) => item.id !== state.note.id && !manual.includes(item.id));
}

export async function refreshAi({ afterIndex = false } = {}) {
  const note = state.note;
  if (!note) return;
  const [linked, found] = await Promise.all([call("linked", { id: note.id }), call("related", { id: note.id })]);
  if (state.note?.id !== note.id) return;
  state.ai = { linked, related: found };
  const cited = new Set(textLinks().map((item) => item.id));
  const close = found.filter(({ item }) => !cited.has(item.id));
  state.ai.related = close;
  $("#ai-toggle").classList.toggle("has-signal", close.length > 0);
  if (!$("#ai-pop").hidden) renderAiPop();
  related.emit();
  if (afterIndex) showHeadsUp(note.id, close[0]);
}

function showHeadsUp(noteId, top) {
  const seen = (state.seenHeads[noteId] ??= new Set());
  if (!top || top.score < HEADS_MIN_SCORE || seen.has(top.item.id)) return;
  seen.add(top.item.id);
  const heads = $("#ai-heads");
  heads.replaceChildren("Note proche détectée", el("strong", { text: top.item.title || UNTITLED }));
  heads.hidden = false;
  clearTimeout(headsTimer);
  headsTimer = setTimeout(() => (heads.hidden = true), 8000);
}

export async function linkSuggestion(item) {
  await call("link", { a: state.note.id, b: item.id });
  await refreshAi();
}

export async function dismissSuggestion(item) {
  await call("dismiss_suggestion", { a: state.note.id, b: item.id });
  toast(`« ${item.title || UNTITLED} » ne sera plus proposée ici`);
  await refreshAi();
}

function popRow(item, label, action, score, terms) {
  return el(
    "div",
    { class: "pop-row" },
    el(
      "div",
      { class: "pop-row-main" },
      el("button", { class: "pop-row-title", text: item.title || UNTITLED, onclick: () => openNote(item.id) }),
      terms?.length ? el("span", { class: "pop-row-terms", text: suggestionTerms(terms) }) : null,
    ),
    score === undefined ? null : el("span", { class: "pop-row-score", text: `${Math.round(score * 100)} %` }),
    label
      ? el("button", {
          class: "pop-row-btn",
          text: label,
          onclick: async () => {
            await action();
            await refreshAi();
          },
        })
      : null,
    score === undefined
      ? null
      : el(
          "button",
          {
            class: "icon-btn icon-btn-sm pop-row-ignore",
            title: "Ignorer cette suggestion",
            "aria-label": "Ignorer cette suggestion",
            onclick: () => dismissSuggestion(item),
          },
          icon("x"),
        ),
  );
}

function renderAiPop() {
  const body = $("#ai-pop-body");
  const id = state.note.id;
  if (!state.settings.has_key) {
    body.replaceChildren(
      el("p", { class: "pop-text", text: "Ajoute une clé OpenRouter pour que Brain détecte les notes proches de celle-ci." }),
      el("button", { class: "pop-action", onclick: () => openSettings("ai") }, "Ouvrir les réglages", icon("arrow-right")),
    );
    return;
  }
  const { related, linked } = state.ai;
  const cited = textLinks();
  body.replaceChildren(
    el("div", { class: "pop-label", text: "Notes proches" }),
    ...(related.length
      ? related.map(({ item, score, terms }) => popRow(item, "Lier", () => call("link", { a: id, b: item.id }), score, terms))
      : [el("p", { class: "pop-text", text: "Rien de proche pour l'instant. Écris un peu plus ou ajoute d'autres notes." })]),
    el("div", { class: "pop-label", text: "Liées" }),
    ...(linked.length || cited.length
      ? [...linked.map((item) => popRow(item, "Retirer", () => call("unlink", { a: id, b: item.id }))), ...cited.map((item) => popRow(item))]
      : [el("p", { class: "pop-text", text: "Aucun lien pour l'instant." })]),
    el("button", { class: "pop-action", onclick: () => openExplore(id) }, icon("compass"), "Explorer à partir de cette note"),
  );
}

function toggleAi() {
  if (state.inspector) {
    $("#inspector").scrollTop = 0;
    return;
  }
  if (!$("#ai-pop").hidden) return closeFloating();
  closeFloating();
  renderAiPop();
  placeBelow($("#ai-pop"), $("#ai-toggle"), "end");
  $("#ai-toggle").classList.add("is-active");
}

function closeAi() {
  $("#ai-pop").hidden = true;
  $("#ai-toggle").classList.remove("is-active");
}

export function bindRelatedNotes() {
  addFloatingLayer(closeAi);
  $("#ai-heads").addEventListener("click", () => {
    $("#ai-heads").hidden = true;
    toggleAi();
  });
  $("#ai-toggle").addEventListener("click", toggleAi);
}
