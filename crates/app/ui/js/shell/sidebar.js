import { boardTree } from "../boards/tree-rows.js";
import { call } from "../core/backend.js";
import { dateKey } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { onNoteChanged, onNotesChanged } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { UNTITLED, state } from "../core/state.js";
import { collectTasks } from "../feed/tasks.js";

export function renderSidebar() {
  $("#nav-today").classList.toggle("is-active", state.view === "note" && state.note?.daily_date === dateKey(new Date()));
  $("#nav-home").classList.toggle("is-active", ["home", "all"].includes(state.view));
  $("#trash-count").textContent = state.trash.length || "";
  $("#nav-trash").classList.toggle("is-active", state.view === "trash");
  $("#nav-tasks").classList.toggle("is-active", state.view === "tasks");
  const openTasks = collectTasks(false).reduce((sum, group) => sum + group.tasks.length, 0);
  $("#tasks-count").textContent = openTasks || "";

  const pinned = state.allItems.filter((item) => item.pinned_at).sort((a, b) => b.pinned_at - a.pinned_at);
  $("#pinned-section").hidden = pinned.length === 0;
  $("#pinned-list").replaceChildren(
    ...pinned.map((item) =>
      el(
        "li",
        { "data-id": item.id },
        el(
          "button",
          {
            class: item.id === state.note?.id ? "nav-item is-active" : "nav-item",
            onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }),
          },
          icon("pin"),
          el("span", { class: "nav-label", text: item.title || UNTITLED }),
        ),
      ),
    ),
  );

  if (!$("#board-list .board-rename")) $("#board-list").replaceChildren(...boardTree(renderSidebar));
  $("#boards-empty").hidden = state.boards.length > 0;
}

export function toggleSidebar(force) {
  const collapsed = force ?? !document.body.classList.contains("sidebar-collapsed");
  if (collapsed !== document.body.classList.contains("sidebar-collapsed")) call("set_pref", { key: "sidebar", value: collapsed ? "collapsed" : "open" });
  applySidebar(collapsed);
}

export function applySidebar(collapsed) {
  document.body.classList.toggle("sidebar-collapsed", collapsed);
  const label = collapsed ? "Déplier le menu" : "Réduire le menu";
  $("#sidebar-toggle").setAttribute("aria-label", label);
  $("#sidebar-toggle").title = `${label} (⌘ \\)`;
  document.querySelectorAll(".sidebar .nav > .nav-item").forEach((item) => {
    if (collapsed) item.title = item.querySelector(".nav-label").textContent;
    else item.removeAttribute("title");
  });
}

export function bindSidebar() {
  onNotesChanged(renderSidebar);
  onNoteChanged(renderSidebar);
  $("#sidebar-toggle").addEventListener("click", () => toggleSidebar());
}
