import { openBoardMenu } from "../boards/actions.js";
import { call } from "../core/backend.js";
import { ago } from "../core/dates.js";
import { armable, el, icon } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { refreshNotes } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { UNTITLED, boardName, state, statusLabel } from "../core/state.js";
import { normalize, plainText } from "../core/text.js";
import { toast } from "../core/toast.js";
import { findWebLinks } from "../core/web-links.js";
import { copyLink, copyMarkdown, linkOption, togglePin, trashNote } from "../note/actions.js";
import { createListLinkChip, openWebLink } from "../note/web-links.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { selectEntry } from "./selection.js";

/** On one line, without the heading that repeats the title. */
export function entryPreview(item) {
  const lines = plainText(item.body)
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  if (lines[0] && normalize(lines[0]) === normalize(item.title)) lines.shift();
  return lines.join(" ").slice(0, 300);
}

// A character of the private use area stands for each link, so that plainText leaves the addresses alone.
const LINK_MARK = 0xe000;
const MAX_LINKS = 10;

function linkChip(link) {
  const chip = createListLinkChip(link);
  chip.addEventListener("click", (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || state.selected.size) return;
    event.stopPropagation();
    openWebLink(link.url);
  });
  return chip;
}

function entryBody(item) {
  const links = findWebLinks(item.body).slice(0, MAX_LINKS);
  let body = "";
  let end = 0;
  links.forEach(({ from, to }, index) => {
    body += item.body.slice(end, from) + String.fromCharCode(LINK_MARK + index);
    end = to;
  });
  const preview = entryPreview({ title: item.title, body: body + item.body.slice(end) });
  if (!preview) return null;
  const parts = preview.split(/([\ue000-\ue009])/).map((part) => {
    const link = links[part.charCodeAt(0) - LINK_MARK];
    return link ? linkChip(link) : part;
  });
  return el("p", { class: "entry-body" }, ...parts);
}

function statusChip(status) {
  return el("span", { class: "status-chip", "data-status": status }, el("span", { class: "status-dot" }), statusLabel(status));
}

export function entryNode(item) {
  const trash = state.view === "trash";
  const meta = el("div", { class: "entry-meta" }, el("span", { text: ago(trash ? item.deleted_at : item.updated_at) }));
  if (item.kind === "daily") meta.append(el("span", { class: "dot" }), el("span", { class: "chip", text: "Journal" }));
  const board = boardName(item.board_id);
  if (board && state.view !== "board") meta.append(el("span", { class: "dot" }), el("span", { class: "chip", text: board }));
  if (item.status) meta.append(el("span", { class: "dot" }), statusChip(item.status));

  const title = el("button", {
    class: item.title ? "entry-title" : "entry-title is-untitled",
    text: item.title || UNTITLED,
    disabled: trash,
  });
  const main = el("div", { class: "entry-main" }, title, meta);
  const body = entryBody(item);
  if (body) main.append(body);

  const actions = el("div", { class: "entry-actions" });
  if (trash) {
    actions.append(
      el(
        "button",
        {
          class: "icon-btn",
          title: "Restaurer",
          "aria-label": "Restaurer",
          onclick: async (event) => {
            event.stopPropagation();
            await call("restore_item", { id: item.id });
            toast("Note restaurée");
            await refreshNotes();
          },
        },
        icon("restore"),
      ),
      armable(
        el("button", { class: "icon-btn", title: "Supprimer définitivement", "aria-label": "Supprimer définitivement" }, icon("x")),
        async () => {
          await call("delete_item", { id: item.id });
          scheduleAutoSync();
          await refreshNotes();
        },
      ),
    );
  } else {
    actions.append(
      el(
        "button",
        {
          class: "icon-btn",
          title: item.pinned_at ? "Désépingler" : "Épingler",
          "aria-label": item.pinned_at ? "Désépingler" : "Épingler",
          onclick: async (event) => {
            event.stopPropagation();
            await call("set_pinned", { id: item.id, pinned: !item.pinned_at });
            await refreshNotes();
          },
        },
        icon("pin"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Copier en Markdown",
          "aria-label": "Copier en Markdown",
          onclick: (event) => {
            event.stopPropagation();
            copyMarkdown(item);
          },
        },
        icon("copy"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Déplacer vers un board",
          "aria-label": "Déplacer vers un board",
          onclick: (event) => {
            event.stopPropagation();
            openBoardMenu(event.currentTarget, item.board_id, async (boardId) => {
              await call("move_item", { id: item.id, boardId });
              await refreshNotes();
            });
          },
        },
        icon("folder"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Mettre à la corbeille",
          "aria-label": "Mettre à la corbeille",
          onclick: (event) => {
            event.stopPropagation();
            trashNote(item.id);
          },
        },
        icon("trash"),
      ),
      el(
        "button",
        {
          class: "icon-btn entry-more",
          title: "Actions",
          "aria-label": "Actions",
          onclick: (event) => {
            event.stopPropagation();
            openEntryMenu(event.currentTarget, item);
          },
        },
        icon("more"),
      ),
    );
  }

  const classes = ["entry", trash && "is-static", item.pinned_at && "is-pinned", state.selected.has(item.id) && "is-selected"];
  const entry = el("li", { class: classes.filter(Boolean).join(" "), "data-id": item.id }, main, actions);
  if (!trash) {
    entry.addEventListener("click", (event) => {
      if (event.metaKey || event.ctrlKey) openNote(item.id, { newTab: true });
      else if (event.shiftKey || event.altKey || state.selected.size) selectEntry(item.id, event.shiftKey);
      else openNote(item.id);
    });
    entry.addEventListener("auxclick", (event) => {
      if (event.button === 1) openNote(item.id, { newTab: true });
    });
  }
  return entry;
}

export function openEntryMenu(anchor, item) {
  const actions = {
    pin: () => togglePin(item),
    link: () => copyLink(item.title),
    copy: () => copyMarkdown(item),
    move: () =>
      openBoardMenu(anchor, item.board_id, async (boardId) => {
        await call("move_item", { id: item.id, boardId });
        await refreshNotes();
      }),
    trash: () => trashNote(item.id),
  };
  openMenu(
    anchor,
    [
      { value: "pin", label: item.pinned_at ? "Désépingler" : "Épingler", icon: "pin" },
      ...linkOption(item.title),
      { value: "copy", label: "Copier en Markdown", icon: "copy" },
      { value: "move", label: "Déplacer vers un board", icon: "folder" },
      { value: "trash", label: "Mettre à la corbeille", icon: "trash" },
    ],
    null,
    (action) => actions[action](),
  );
}
