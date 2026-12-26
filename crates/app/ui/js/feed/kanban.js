import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { refreshNotes } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { STATUS_ORDER, UNTITLED, state, statusLabel } from "../core/state.js";
import { plainText } from "../core/text.js";
import { openStatusMenu } from "../note/actions.js";

export function renderKanban() {
  $("#kanban").replaceChildren(
    ...STATUS_ORDER.map((status) => {
      const items = state.items.filter((i) => (i.status ?? null) === status);
      const column = el(
        "div",
        { class: "kanban-col", "data-status": status ?? "" },
        el(
          "div",
          { class: "kanban-head", "data-status": status },
          el("span", { class: "status-dot" }),
          statusLabel(status),
          el("span", { class: "links-count", text: items.length }),
        ),
        ...items.map((item) => {
          const statusBtn = el(
            "button",
            {
              type: "button",
              tabindex: "0",
              class: "kanban-status-btn",
              "data-status": status ?? "",
              onclick: (event) => {
                event.stopPropagation();
                openStatusMenu(statusBtn, item.status, async (nextStatus) => {
                  await call("set_status", { id: item.id, status: nextStatus });
                  await refreshNotes();
                });
              },
            },
            el("span", { class: "status-dot" }),
            el("span", { text: "Déplacer" }),
          );
          const card = el(
            "div",
            {
              class: "kanban-card",
              draggable: "true",
              onclick: () => openNote(item.id),
              ondragstart: (event) => {
                event.dataTransfer.setData("text/plain", item.id);
                card.classList.add("is-dragging");
              },
              ondragend: () => card.classList.remove("is-dragging"),
            },
            el("button", { type: "button", tabindex: "0", class: "kanban-card-title", text: item.title || UNTITLED }),
            plainText(item.body) ? el("div", { class: "kanban-card-body", text: plainText(item.body) }) : null,
            el("div", { class: "kanban-card-foot" }, statusBtn),
          );
          return card;
        }),
      );
      column.addEventListener("dragover", (event) => {
        event.preventDefault();
        column.classList.add("is-over");
      });
      column.addEventListener("dragleave", () => column.classList.remove("is-over"));
      column.addEventListener("drop", async (event) => {
        event.preventDefault();
        column.classList.remove("is-over");
        const id = event.dataTransfer.getData("text/plain");
        await call("set_status", { id, status });
        await refreshNotes();
      });
      return column;
    }),
  );
}
