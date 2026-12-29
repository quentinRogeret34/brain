import { invoke } from "../core/backend.js";
import { onOutsideChange } from "../core/notes.js";
import { state } from "../core/state.js";
import { changedChars } from "../core/text.js";
import { toast } from "../core/toast.js";
import { refreshAi } from "./related.js";
import { onNoteSaved } from "./save.js";

const INDEX_MIN_CHANGE = 40;
let indexTimer = null;

async function indexNote(id) {
  try {
    if ((await invoke("index_item", { id })) && state.note?.id === id) await refreshAi({ afterIndex: true });
  } catch (error) {
    toast(`Indexation impossible : ${error}`, { error: true });
  }
}

export async function indexPending() {
  try {
    const count = await invoke("index_pending");
    if (count) toast(`${count} note${count > 1 ? "s" : ""} indexée${count > 1 ? "s" : ""}`);
    if (state.view === "note") await refreshAi();
  } catch (error) {
    toast(`Indexation impossible : ${error}`, { error: true });
  }
}

function indexLater({ id, title, body }) {
  const text = `${title}\n\n${body}`;
  if (changedChars(state.indexedText[id] ?? "", text) < INDEX_MIN_CHANGE) return;
  clearTimeout(indexTimer);
  indexTimer = setTimeout(() => {
    state.indexedText[id] = text;
    indexNote(id);
  }, 1500);
}

export function bindIndexing() {
  onNoteSaved(indexLater);
  onOutsideChange(indexPending);
}
