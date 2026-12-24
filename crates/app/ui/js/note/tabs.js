import { $, el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { back } from "../shell/navigation.js";
import { openNote } from "./note.js";
import { flushSave } from "./save.js";

export function renderTabs() {
  $("#tabs").hidden = state.tabs.length < 2;
  $("#tabs").replaceChildren(
    ...state.tabs.map((id, index) => {
      const item = state.allItems.find((i) => i.id === id) ?? (state.note?.id === id ? state.note : null);
      return el(
        "div",
        {
          class: index === state.tabIndex ? "tab is-active" : "tab",
          role: "tab",
          "aria-selected": index === state.tabIndex,
          onclick: () => {
            state.tabIndex = index;
            openNote(id);
          },
        },
        el("span", { class: "tab-title", text: item?.title || UNTITLED }),
        el(
          "button",
          {
            class: "icon-btn",
            "aria-label": "Fermer l'onglet",
            title: "Fermer l'onglet (⌘W)",
            onclick: (event) => {
              event.stopPropagation();
              closeTab(index);
            },
          },
          icon("x"),
        ),
      );
    }),
  );
}

export async function closeTab(index) {
  await flushSave();
  state.tabs.splice(index, 1);
  if (!state.tabs.length) return back();
  state.tabIndex = Math.min(index, state.tabs.length - 1);
  await openNote(state.tabs[state.tabIndex]);
}
