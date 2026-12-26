import { openBoardMenu } from "../boards/actions.js";
import { call } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { refreshNotes } from "../core/notes.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { openStatusMenu } from "../note/actions.js";
import { sortedItems } from "./order.js";

export function clearSelection() {
  state.selected.clear();
  state.lastSelected = null;
  document.querySelectorAll(".entry.is-selected").forEach((n) => n.classList.remove("is-selected"));
  renderBulk();
}

export function selectEntry(id, range) {
  if (range && state.lastSelected) {
    const ids = sortedItems().map((i) => i.id);
    const [from, to] = [ids.indexOf(state.lastSelected), ids.indexOf(id)].sort((a, b) => a - b);
    ids.slice(from, to + 1).forEach((i) => state.selected.add(i));
  } else if (state.selected.has(id)) {
    state.selected.delete(id);
  } else {
    state.selected.add(id);
  }
  state.lastSelected = id;
  document.querySelectorAll(".entry[data-id]").forEach((n) => n.classList.toggle("is-selected", state.selected.has(n.dataset.id)));
  renderBulk();
}

export function renderBulk() {
  const count = state.selected.size;
  $("#bulkbar").hidden = count === 0;
  $("#bulk-count").textContent = `${count} sélectionnée${count > 1 ? "s" : ""}`;
}

async function bulkApply(run, message) {
  const ids = [...state.selected];
  for (const id of ids) await run(id);
  toast(message(ids.length));
  clearSelection();
  await refreshNotes();
}

export function bindBulkBar() {
  $("#bulk-clear").addEventListener("click", clearSelection);
  $("#bulk-move").addEventListener("click", (event) =>
    openBoardMenu(event.currentTarget, undefined, (boardId) =>
      bulkApply((id) => call("move_item", { id, boardId }), (n) => `${n} note${n > 1 ? "s" : ""} déplacée${n > 1 ? "s" : ""}`),
    ),
  );
  $("#bulk-status").addEventListener("click", (event) =>
    openStatusMenu(event.currentTarget, undefined, (status) =>
      bulkApply((id) => call("set_status", { id, status }), (n) => `Statut changé pour ${n} note${n > 1 ? "s" : ""}`),
    ),
  );
  $("#bulk-pin").addEventListener("click", () =>
    bulkApply((id) => call("set_pinned", { id, pinned: true }), (n) => `${n} note${n > 1 ? "s" : ""} épinglée${n > 1 ? "s" : ""}`),
  );
  $("#bulk-trash").addEventListener("click", async () => {
    const ids = [...state.selected];
    await bulkApply((id) => call("trash_item", { id }), (n) => `${n} note${n > 1 ? "s" : ""} à la corbeille`);
    toast("Mises à la corbeille", {
      icon: "trash",
      action: "Annuler",
      onAction: async () => {
        for (const id of ids) await call("restore_item", { id });
        await refreshNotes();
      },
    });
  });
}
