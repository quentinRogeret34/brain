import { openBoardActions, openLooseActions } from "../boards/actions.js";
import { closeChat, isChatOpen } from "../chat/panel.js";
import { call, listen } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { closeFloating, moveMenuFocus } from "../core/menu.js";
import { refreshNotes } from "../core/notes.js";
import { back, go, newNote, openDaily, openNote, openPalette, openSettings, toggleChat } from "../core/routes.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { openEntryMenu } from "../feed/entry.js";
import { moveFeedFocus } from "../feed/feed.js";
import { clearSelection } from "../feed/selection.js";
import { openNoteMenu } from "../note/actions.js";
import { editor } from "../note/editor.js";
import { setInspector } from "../note/inspector.js";
import { hidePreview } from "../note/link-preview.js";
import { flushSave } from "../note/save.js";
import { closeTab } from "../note/tabs.js";
import { refreshReminders } from "../reminders/state.js";
import { describeReminderTag, extractReminderTag } from "../reminders/tags.js";
import { syncPending } from "../sync/engine.js";
import { openVoiceMode } from "../voice/voice-mode.js";
import { toggleFocus } from "./focus-mode.js";
import { toggleSidebar } from "./sidebar.js";
import { endTour, showTourStep, startTour, tourStep } from "./tour.js";

const MENU_ACTIONS = {
  settings: () => openSettings(),
  "new-note": () => newNote(),
  today: () => openDaily(),
  "close-tab": () => state.view === "note" && closeTab(state.tabIndex),
  search: () => openPalette(),
  home: () => go("home"),
  tasks: () => go("tasks"),
  trash: () => go("trash"),
  sidebar: () => toggleSidebar(),
  inspector: () => setInspector(!state.inspector),
  chat: () => toggleChat(),
  voice: () => openVoiceMode(),
  focus: () => toggleFocus(),
  tour: () => startTour(),
};

export function bindGlobalEvents() {
  let dismissing = false;
  document.addEventListener("pointerdown", (event) => {
    dismissing = false;
    if (event.target.closest("#link-preview")) return;
    if ($("#link-preview")?.classList.contains("is-mobile-pill")) hidePreview();
    if (event.target.closest("#reminder-popover, #ai-pop, #board-menu, #ai-toggle, #note-board, #note-status, .entry-actions, #bulkbar, .inspector, .canvas-node, .kanban-status-btn")) return;
    dismissing = event.pointerType === "touch" && Boolean(document.querySelector("#board-menu:not([hidden]), #ai-pop:not([hidden]), #reminder-popover:not([hidden])"));
    closeFloating();
  });
  // As everywhere on iOS, a tap outside a menu only closes it.
  document.addEventListener(
    "touchend",
    (event) => {
      if (dismissing && event.cancelable) event.preventDefault();
      dismissing = false;
    },
    { passive: false },
  );

  document.addEventListener("click", (event) => {
    const link = event.target.closest("a[target='_blank']");
    if (!link || event.defaultPrevented) return;
    event.preventDefault();
    call("open_link", { url: link.href });
  });

  document.addEventListener("contextmenu", (event) => {
    const boardRow = event.target.closest(".board-row");
    if (boardRow && !event.target.closest("input")) {
      event.preventDefault();
      const board = state.boards.find(({ id }) => id === boardRow.dataset.board);
      if (board) openBoardActions(boardRow, board);
      else openLooseActions(boardRow);
      return;
    }
    const row = event.target.closest("li[data-id]");
    const item = row && state.allItems.find((note) => note.id === row.dataset.id);
    if (!item) return;
    event.preventDefault();
    const anchor = row.querySelector(".entry-title") ?? row;
    if (item.id === state.note?.id) openNoteMenu(anchor);
    else openEntryMenu(anchor, item);
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Meta" || event.key === "Control") document.body.classList.add("mod-down");
    if (event.defaultPrevented) return;
    const mod = event.metaKey || event.ctrlKey;
    // On AZERTY the digits need Shift, so the key pressed reads "&" or "é" instead of "1" or "2".
    const digit = /^(?:Digit|Numpad)([1-4])$/.exec(event.code)?.[1];
    if (mod && event.shiftKey && event.key.toLowerCase() === "f") {
      event.preventDefault();
      toggleFocus();
    } else if (mod && event.shiftKey && event.key.toLowerCase() === "i") {
      event.preventDefault();
      setInspector(!state.inspector);
    } else if (mod && event.key.toLowerCase() === "w" && state.view === "note") {
      event.preventDefault();
      closeTab(state.tabIndex);
    } else if (mod && event.key.toLowerCase() === "k") {
      event.preventDefault();
      openPalette();
    } else if (mod && event.key.toLowerCase() === "j") {
      event.preventDefault();
      if ($("#palette").open) $("#palette").close();
      toggleChat();
    } else if (mod && event.key.toLowerCase() === "d") {
      event.preventDefault();
      if ($("#palette").open) $("#palette").close();
      openDaily();
    } else if (mod && event.key.toLowerCase() === "n") {
      event.preventDefault();
      if ($("#palette").open) $("#palette").close();
      newNote();
    } else if (mod && event.key === ",") {
      event.preventDefault();
      if ($("#palette").open) $("#palette").close();
      openSettings();
    } else if (mod && event.key === "\\") {
      event.preventDefault();
      toggleSidebar();
    } else if (mod && !event.shiftKey && digit) {
      event.preventDefault();
      if ($("#palette").open) $("#palette").close();
      if (digit === "1") openDaily();
      else if (digit === "2") go("home");
      else if (digit === "3") go("tasks");
      else if (digit === "4") go("trash");
    } else if (!mod && !$("#board-menu").hidden && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      moveMenuFocus(event.key === "ArrowDown" ? 1 : -1);
    } else if (event.key === "Escape" && !document.querySelector("dialog[open]")) {
      if (tourStep >= 0) endTour();
      else if (!$("#ai-pop").hidden || !$("#board-menu").hidden) closeFloating();
      else if (isChatOpen()) closeChat();
      else if (document.body.classList.contains("focus-mode")) toggleFocus(false);
      else if (state.selected.size) clearSelection();
      else if (state.view === "note") back();
    } else if (
      !mod &&
      $("#board-menu").hidden &&
      !document.querySelector("dialog[open]") &&
      !event.target.closest("input, textarea, select, [contenteditable], .cm-editor") &&
      !$("#feed-view").hidden &&
      !$("#feed").hidden
    ) {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        moveFeedFocus(1);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        moveFeedFocus(-1);
      } else if (event.key === "Enter") {
        const focused = $("#feed .entry.is-kb-focus");
        if (focused) {
          event.preventDefault();
          focused.click();
        }
      }
    }
  });

  // A file dropped outside the editor would open in place of the app.
  for (const type of ["dragover", "drop"]) {
    document.addEventListener(type, (event) => {
      if (event.dataTransfer?.types.includes("Files")) event.preventDefault();
    });
  }

  document.addEventListener("keyup", (event) => {
    if (event.key === "Meta" || event.key === "Control") document.body.classList.remove("mod-down");
  });
  window.addEventListener("blur", () => document.body.classList.remove("mod-down"));

  window.addEventListener("resize", () => {
    closeFloating();
    if (tourStep >= 0) showTourStep();
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) flushSave().then(() => syncPending());
    else refreshReminders();
  });

  listen("menu-action", ({ payload }) => {
    if ($("#palette").open) $("#palette").close();
    if (!document.querySelector("dialog[open]")) MENU_ACTIONS[payload]?.();
  });

  listen("capture-saved", async ({ payload: [item, line] }) => {
    if (state.note?.id === item.id) {
      const doc = editor.getDoc();
      editor.view.dispatch({ changes: { from: doc.length, insert: (doc && !doc.endsWith("\n") ? "\n" : "") + line } });
    }
    await refreshReminders();
    await refreshNotes();
    const tag = extractReminderTag(line);
    const due = tag && describeReminderTag(tag.inner)?.label;
    toast(due ? "Rappel programmé" : "Ajouté à la note du jour", { icon: due && "bell", detail: due, action: "Ouvrir", onAction: () => openNote(item.id) });
  });

  for (const dlgId of ["palette", "board-dialog", "explore", "settings", "connectors", "diagram-dialog", "diagram-viewer"]) {
    const dlg = document.getElementById(dlgId);
    dlg?.addEventListener("click", (event) => {
      if (event.target === dlg) dlg.close("cancel");
    });
  }
}
