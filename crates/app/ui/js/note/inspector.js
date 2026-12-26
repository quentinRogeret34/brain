import { openBoardMenu } from "../boards/actions.js";
import { revealBoard } from "../boards/tree.js";
import { call } from "../core/backend.js";
import { ago } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { noteChanged, onNoteChanged, refreshNotes } from "../core/notes.js";
import { openNote, openSettings } from "../core/routes.js";
import { boardName, state, statusLabel } from "../core/state.js";
import { toast } from "../core/toast.js";
import { onRemindersChanged } from "../reminders/state.js";
import { buildReminderSection } from "../reminders/views.js";
import { openStatusMenu, setNoteStatus, toggleNotePin, toggleNotePrivate, toggleNoteReview } from "./actions.js";
import { openExplore } from "./explore.js";
import { dismissSuggestion, linkSuggestion, onRelatedChanged, refreshAi, textLinks } from "./related.js";
import { suggestionNode } from "./suggestion.js";

let shownLinks = "";

function linksKey() {
  return [...state.ai.linked, ...textLinks()].map((item) => `${item.id}:${item.title}`).join();
}

/** Draws the inspector again when the links it lists are not those of the note any more. */
export function updateInspectorLinks() {
  if (linksKey() !== shownLinks) renderInspector();
}

export async function setInspector(open) {
  state.inspector = open;
  call("set_pref", { key: "inspector", value: open ? "1" : "0" });
  $("#inspector-toggle").classList.toggle("is-active", open);
  if (state.view !== "note") return;
  closeFloating();
  $("#inspector").hidden = !open;
  renderInspector();
}

export function renderInspector() {
  const panel = $("#inspector");
  if (!state.inspector || !state.note || panel.hidden) return;
  const note = state.note;
  const prop = (label, value) => el("div", { class: "prop-row" }, el("span", { class: "prop-label", text: label }), value);
  const boardButton = el("button", { class: "prop-value", text: boardName(note.board_id) ?? "Sans board" });
  boardButton.addEventListener("click", () =>
    openBoardMenu(boardButton, note.board_id, async (boardId) => {
      await call("move_item", { id: note.id, boardId });
      note.board_id = boardId;
      revealBoard(boardId);
      noteChanged();
      await refreshNotes();
    }),
  );
  const statusButton = el("button", { class: "prop-value", "data-status": note.status ?? "" }, el("span", { class: "status-dot" }), statusLabel(note.status));
  statusButton.addEventListener("click", () => openStatusMenu(statusButton, note.status, setNoteStatus));
  const day = new Intl.DateTimeFormat("fr", { day: "numeric", month: "long", year: "numeric" });

  const { related, linked } = state.ai;
  const cited = textLinks();
  shownLinks = linksKey();
  const btn = (label, run) => el("button", { class: "btn btn-secondary btn-sm", text: label, onclick: run });
  const aiBody = !state.settings.has_key
    ? [
        el("p", { class: "sidebar-hint", text: "Ajoute une clé OpenRouter pour que Brain détecte les notes proches." }),
        btn("Ouvrir les réglages", () => openSettings("ai")),
      ]
    : related.length
      ? related.map(({ item, score, terms }) =>
          suggestionNode(item, score, terms, [btn("Lier", () => linkSuggestion(item)), btn("Ignorer", () => dismissSuggestion(item))]),
        )
      : [el("p", { class: "sidebar-hint", text: "Rien de proche pour l'instant. Écris un peu plus ou ajoute d'autres notes." })];

  const revisionsHost = el("section", { class: "inspector-revisions", hidden: true });
  call("list_revisions", { itemId: note.id })
    .then((revs) => {
      if (!revs?.length || state.note?.id !== note.id) return;
      revisionsHost.hidden = false;
      revisionsHost.replaceChildren(
        el("h2", { class: "inspector-title" }, icon("restore"), "Révisions"),
        ...revs.slice(0, 5).map((rev) =>
          el(
            "div",
            { class: "prop-row" },
            el("span", { class: "prop-label", text: `${rev.reason} · ${ago(rev.created_at)}` }),
            btn("Restaurer", async () => {
              const restored = await call("restore_revision", { revisionId: rev.id });
              toast("Révision restaurée");
              await openNote(restored.id);
            }),
          ),
        ),
      );
    })
    .catch(() => {});

  panel.replaceChildren(
    el(
      "div",
      { class: "inspector-mobile-head" },
      el("span", { class: "inspector-mobile-title", text: "Propriétés & Liens" }),
      el(
        "button",
        {
          type: "button",
          class: "icon-btn",
          "aria-label": "Fermer le panneau",
          onclick: () => setInspector(false),
        },
        icon("x"),
      ),
    ),
    el(
      "section",
      {},
      el("h2", { class: "inspector-title", text: "Propriétés" }),
      prop("Board", boardButton),
      prop("Statut", statusButton),
      prop("Épinglée", el("button", { class: "prop-value", text: note.pinned_at ? "Oui" : "Non", onclick: toggleNotePin })),
      prop("Privée (hors IA)", el("button", { class: "prop-value", text: note.private ? "Oui" : "Non", onclick: toggleNotePrivate })),
      prop("À réviser", el("button", { class: "prop-value", text: note.next_review_at ? "Oui" : "Non", onclick: toggleNoteReview })),
      prop("Créée", el("span", { class: "prop-value", text: day.format(new Date(note.created_at)) })),
      prop("Modifiée", el("span", { class: "prop-value", text: ago(note.updated_at) })),
    ),
    buildReminderSection(note),
    el("section", {}, el("h2", { class: "inspector-title is-ai" }, icon("sparkles"), "Notes proches"), ...aiBody),
    el(
      "section",
      {},
      el("h2", { class: "inspector-title" }, icon("link"), "Liées"),
      ...(linked.length || cited.length
        ? [
            ...linked.map((item) =>
              suggestionNode(item, undefined, null, [
                btn("Retirer", async () => {
                  await call("unlink", { a: note.id, b: item.id });
                  await refreshAi();
                }),
              ]),
            ),
            ...cited.map((item) => suggestionNode(item, undefined, null, [])),
          ]
        : [el("p", { class: "sidebar-hint", text: "Aucun lien pour l'instant." })]),
    ),
    revisionsHost,
    el("button", { class: "btn btn-secondary", onclick: () => openExplore(note.id) }, icon("compass"), "Explorer à partir de cette note"),
  );
}

export function bindInspector() {
  onNoteChanged(renderInspector);
  onRelatedChanged(renderInspector);
  onRemindersChanged(renderInspector);
  $("#inspector-toggle").addEventListener("click", () => setInspector(!state.inspector));
}
