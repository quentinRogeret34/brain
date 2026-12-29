import { call } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { refreshFromOutside } from "../core/notes.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { flushSave } from "./save.js";

const PAGE_HEADING = "\n## Contenu de la page\n";
const running = new Set();

export function renderSummaryButton() {
  const note = state.note;
  const button = $("#summarize-link");
  button.hidden = !note || note.private || !note.body.includes(PAGE_HEADING);
  button.disabled = running.has(note?.id);
  button.querySelector(".btn-label").textContent = button.disabled ? "Résumé en cours..." : "Résumer";
}

async function summarize() {
  const { id } = state.note;
  running.add(id);
  renderSummaryButton();
  try {
    await flushSave();
    const summary = await call("summarize_link", { id });
    await flushSave();
    await call("set_link_summary", { id, summary });
    await refreshFromOutside();
    scheduleAutoSync();
    toast("Résumé ajouté à la note");
  } catch (error) {
    toast(`Résumé impossible : ${error}`, { error: true });
  } finally {
    running.delete(id);
    renderSummaryButton();
  }
}

export function bindLinkSummary() {
  $("#summarize-link").addEventListener("click", summarize);
}
