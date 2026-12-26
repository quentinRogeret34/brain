import { el } from "../core/dom.js";
import { openNote } from "../core/routes.js";
import { UNTITLED } from "../core/state.js";

export const suggestionTerms = (terms) => (terms?.length ? `En commun : ${terms.join(", ")}` : "");

export function suggestionNode(item, score, terms, actions) {
  return el(
    "div",
    { class: "suggestion" },
    el(
      "div",
      { class: "suggestion-top" },
      el("button", { class: "suggestion-title", text: item.title || UNTITLED, onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) }),
      score === undefined ? null : el("span", { class: "suggestion-score", text: `${Math.round(score * 100)} %` }),
    ),
    terms?.length ? el("div", { class: "suggestion-terms", text: suggestionTerms(terms) }) : null,
    actions.length ? el("div", { class: "suggestion-actions" }, ...actions) : null,
  );
}
