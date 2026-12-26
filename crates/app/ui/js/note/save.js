import { call, invoke, listen } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { replaceNote } from "../core/notes.js";
import { signal } from "../core/signal.js";
import { state } from "../core/state.js";
import { editor } from "./editor.js";

const saved = signal();

/** After a note was written, open or not. */
export const onNoteSaved = saved.on;

let saveTimer = null;
let writing = Promise.resolve();

export function scheduleSave() {
  $("#saved-state").textContent = "Modifié";
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 600);
}

function save() {
  saveTimer = null;
  const note = state.note;
  if (!note) return;
  const text = { id: note.id, title: $("#title").value, body: editor.getDoc() };
  // Commands can overtake each other: the last text has to be written last.
  writing = writing.catch(() => {}).then(() => write(text));
  return writing;
}

async function write(text) {
  const note = await call("save_item", text);
  if (state.note?.id === note.id) {
    state.note = note;
    $("#saved-state").textContent = "Enregistré";
  }
  replaceNote(note);
  saved.emit(note);
}

export function cancelSave() {
  clearTimeout(saveTimer);
  saveTimer = null;
}

export function hasUnsavedEdits() {
  return saveTimer !== null;
}

export async function flushSave() {
  if (!saveTimer) return writing.catch(() => {});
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
