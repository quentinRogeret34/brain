import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { refreshNotes } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { UNTITLED, boardName, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { suggestionNode } from "./suggestion.js";

export async function openExplore(startId) {
  closeFloating();
  state.explore = { trail: [startId], boardId: state.note?.board_id ?? null };
  $("#explore").showModal();
  $("#explore").focus({ preventScroll: true });
  await renderExplore();
}

function titleOf(id) {
  return (state.allItems.find((i) => i.id === id) ?? (state.note?.id === id ? state.note : null))?.title || UNTITLED;
}

async function renderExplore() {
  const { trail, boardId } = state.explore;
  const current = trail.at(-1);
  $("#explore-trail").replaceChildren(
    ...trail.flatMap((id, index) => [
      index ? el("span", { text: "›" }) : null,
      el("button", {
        class: index === trail.length - 1 ? "is-current" : "",
        text: titleOf(id),
        onclick: () => {
          state.explore.trail = trail.slice(0, index + 1);
          renderExplore();
        },
      }),
    ]).filter(Boolean),
  );
  const related = await call("related", { id: current });
  const btn = (label, run) => el("button", { class: "btn btn-secondary btn-sm", text: label, onclick: run });
  $("#explore-list").replaceChildren(
    ...(related.length
      ? related.map(({ item, score, terms }) =>
          suggestionNode(item, score, terms, [
            btn("Explorer", () => {
              state.explore.trail.push(item.id);
              renderExplore();
            }),
            btn("Ouvrir", () => {
              $("#explore").close();
              openNote(item.id);
            }),
            boardId && item.board_id !== boardId
              ? btn(`Ajouter à « ${boardName(boardId)} »`, async () => {
                  await call("move_item", { id: item.id, boardId });
                  toast(`« ${item.title || UNTITLED} » ajoutée au board`);
                  await refreshNotes();
                  await renderExplore();
                })
              : null,
          ].filter(Boolean)),
        )
      : [el("li", { class: "palette-empty", text: "Aucune note proche : cette note n'est peut-être pas encore indexée." })]),
  );
}

export function bindExplore() {
  $("#explore-close").addEventListener("click", () => $("#explore").close());
}
