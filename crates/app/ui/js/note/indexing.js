import { invoke } from "../core/backend.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { refreshAi } from "./related.js";

export const INDEX_MIN_CHANGE = 40;

export async function indexNote(id) {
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
