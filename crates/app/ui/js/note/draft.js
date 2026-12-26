import { call, invoke } from "../core/backend.js";
import { refreshNotes } from "../core/notes.js";
import { state } from "../core/state.js";

const DRAFT_KEY = "brain.draft";
let draftId = null;

export function setDraft(id) {
  draftId = id;
  if (id) localStorage.setItem(DRAFT_KEY, id);
  else localStorage.removeItem(DRAFT_KEY);
}

/** The app can be killed while an empty note is open, which happens often on iOS. */
export async function discardStaleDraft() {
  const id = localStorage.getItem(DRAFT_KEY);
  if (!id) return;
  setDraft(null);
  await invoke("discard_blank_note", { id }).catch(() => {});
}

export async function discardDraft() {
  if (!draftId || draftId === state.note?.id) return;
  const id = draftId;
  setDraft(null);
  if (!(await call("discard_blank_note", { id }))) return;
  const tab = state.tabs.indexOf(id);
  if (tab >= 0) {
    state.tabs.splice(tab, 1);
    if (tab < state.tabIndex || state.tabIndex >= state.tabs.length) state.tabIndex = Math.max(0, state.tabIndex - 1);
  }
  await refreshNotes();
}
