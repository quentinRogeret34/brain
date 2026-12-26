import { call } from "./backend.js";
import { signal } from "./signal.js";
import { notesByTitle, state } from "./state.js";

const notes = signal();
const current = signal();
const outside = signal();

/** After the boards, the notes or the trash of `state` changed. */
export const onNotesChanged = notes.on;

/** After a property of the open note changed: its board, its status, its pin. */
export const onNoteChanged = current.on;
export const noteChanged = current.emit;

/** After a sync, an agent or another window wrote in the store. */
export const onOutsideChange = outside.on;

/** Only the texts that changed are read again: they are most of the weight of a note. */
async function loadItems() {
  const known = new Map(state.allItems.map((item) => [item.id, item]));
  if (!known.size) return call("list_items", { boardId: null });
  const items = await call("list_items_without_text");
  const changed = items.filter((item) => known.get(item.id)?.updated_at !== item.updated_at);
  const texts = changed.length ? await call("item_texts", { ids: changed.map((item) => item.id) }) : {};
  for (const item of items) item.body = texts[item.id] ?? known.get(item.id)?.body ?? "";
  return items;
}

export async function refreshNotes() {
  const [boards, trash, allItems] = await Promise.all([call("list_boards"), call("list_trash"), loadItems()]);
  Object.assign(state, { boards, trash, allItems });
  notes.emit();
}

/** Puts a saved note in the list without reading the others. */
export function replaceNote(note) {
  const known = state.allItems.find((item) => item.id === note.id);
  if (known) {
    if (known.title !== note.title) notesByTitle.items = null;
    Object.assign(known, note);
  }
  notes.emit();
}

export async function refreshFromOutside() {
  await refreshNotes();
  await outside.emit();
}
