import { call, invoke, listen } from "../core/backend.js";
import { $, autosize } from "../core/dom.js";
import { notesByTitle, state } from "../core/state.js";
import { changedChars } from "../core/text.js";
import { refreshReminders } from "../reminders/reminders.js";
import { renderSidebar } from "../shell/sidebar.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { editor } from "./editor.js";
import { INDEX_MIN_CHANGE, indexNote } from "./indexing.js";
import { refreshNoteLinks } from "./links.js";
import { renderNoteChrome } from "./note.js";

let saveTimer = null;
let indexTimer = null;

export function onEdit(event) {
  if (event?.target === $("#title")) autosize(event.target);
  renderNoteChrome();
  $("#saved-state").textContent = "Modifié";
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 600);
}

async function save() {
  saveTimer = null;
  const note = state.note;
  if (!note) return;
  const updated = await call("save_item", { id: note.id, title: $("#title").value, body: editor.getDoc() });
  const cached = state.allItems.find((i) => i.id === updated.id);
  if (cached) {
    if (cached.title !== updated.title) notesByTitle.items = null;
    Object.assign(cached, updated);
  }
  if (state.note?.id === note.id) {
    state.note = updated;
    $("#saved-state").textContent = "Enregistré";
    renderSidebar();
    editor.refreshLinks();
    refreshNoteLinks();
    refreshReminders();
    scheduleAutoSync();
  }
  const text = `${updated.title}\n\n${updated.body}`;
  if (changedChars(state.indexedText[note.id] ?? "", text) >= INDEX_MIN_CHANGE) {
    clearTimeout(indexTimer);
    indexTimer = setTimeout(() => {
      state.indexedText[note.id] = text;
      indexNote(note.id);
    }, 1500);
  }
}

export function cancelSave() {
  clearTimeout(saveTimer);
  saveTimer = null;
}

export function hasUnsavedEdits() {
  return saveTimer !== null;
}

export async function flushSave() {
  if (!saveTimer) return;
  clearTimeout(saveTimer);
  await save();
}

export function bindAutosave() {
  window.addEventListener("beforeunload", () => flushSave());
  listen("quit-requested", async () => {
    await flushSave().catch(() => {});
    invoke("quit");
  });
}
