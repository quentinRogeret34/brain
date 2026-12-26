import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { refreshNotes } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { UNTITLED, findByTitle, state } from "../core/state.js";
import { plainText } from "../core/text.js";
import { toast } from "../core/toast.js";
import { updateInspectorLinks } from "./inspector.js";
import { hidePreview } from "./link-preview.js";
import { flushSave, onNoteSaved } from "./save.js";

export async function openLink(title) {
  await flushSave();
  hidePreview();
  const item = await call("resolve_or_create", { title, boardId: state.note?.board_id ?? null });
  if (!findByTitle(title)) await refreshNotes();
  await openNote(item.id);
}

function lineMentioning(body, needle) {
  const lower = needle.toLowerCase();
  const line = body.split("\n").find((l) => l.toLowerCase().includes(lower)) ?? "";
  return plainText(line).slice(0, 160);
}

function snippetNode(text, needle) {
  const node = el("p", { class: "links-snippet" });
  const index = text.toLowerCase().indexOf(needle.toLowerCase());
  if (index < 0 || !needle) {
    node.textContent = text;
    return node;
  }
  node.append(
    text.slice(0, index),
    el("mark", { text: text.slice(index, index + needle.length) }),
    text.slice(index + needle.length),
  );
  return node;
}

function linkRow(item, needle, action) {
  const snippet = lineMentioning(item.body, needle);
  const row = el(
    "li",
    { class: "links-row", onclick: () => openNote(item.id) },
    el(
      "div",
      { class: "links-main" },
      el("button", { class: "links-row-title", text: item.title || UNTITLED }),
      snippet ? snippetNode(snippet, needle) : null,
    ),
  );
  if (action) row.append(action);
  return row;
}

export async function refreshNoteLinks() {
  const note = state.note;
  if (!note) return;
  const [backlinks, mentions] = await Promise.all([
    call("backlinks", { id: note.id }),
    call("unlinked_mentions", { id: note.id }),
  ]);
  if (state.note?.id !== note.id) return;
  const title = note.title.trim();
  state.backlinks = backlinks;
  updateInspectorLinks();

  $("#backlinks").replaceChildren(...backlinks.map((item) => linkRow(item, title)));
  $("#backlinks-count").textContent = backlinks.length;
  $("#backlinks-block").hidden = backlinks.length === 0;

  $("#mentions").replaceChildren(
    ...mentions.map((item) =>
      linkRow(
        item,
        title,
        el("button", {
          class: "btn btn-secondary btn-sm",
          text: "Lier",
          onclick: async (event) => {
            event.stopPropagation();
            await call("link_mention", { sourceId: item.id, targetId: note.id });
            toast(`Lien ajouté dans « ${item.title || UNTITLED} »`);
            await refreshNotes();
            await refreshNoteLinks();
          },
        }),
      ),
    ),
  );
  $("#mentions-count").textContent = mentions.length;
  $("#mentions-block").hidden = mentions.length === 0;
  $("#note-links").hidden = backlinks.length === 0 && mentions.length === 0;
}

export function bindNoteLinks() {
  onNoteSaved(refreshNoteLinks);
}
