import { revealBoard } from "../boards/tree.js";
import { openCanvas } from "../canvas/canvas.js";
import { refreshChatContext, toggleChat } from "../chat/panel.js";
import { call } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { state } from "../core/state.js";
import { loadFeed, rewindFeed } from "../feed/feed.js";
import { clearSelection } from "../feed/selection.js";
import { resetHome } from "../home/home.js";
import { discardDraft, openDaily } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { prepareTomorrow } from "../reminders/daily.js";
import { toggleFocus } from "./focus-mode.js";
import { syncMobileViewClasses } from "./mobile.js";
import { openPalette } from "./palette.js";
import { renderSidebar } from "./sidebar.js";

let feedTop = 0;

export function showView(name) {
  const feed = $("#feed-view");
  if (!feed.hidden) feedTop = feed.scrollTop;
  $("#note-view").hidden = name !== "note";
  feed.hidden = name !== "feed";
  $("#canvas-view").hidden = name !== "canvas";
  // WebKit forgets how far a hidden element was scrolled.
  if (name === "feed") feed.scrollTop = feedTop;
  syncMobileViewClasses();
}

function showFeed() {
  showView("feed");
}

export async function go(view, boardId = null, { pinnedOnly = false, isBack = false } = {}) {
  await flushSave();
  closeFloating();
  toggleFocus(false);
  clearSelection();
  state.view = view;
  state.boardId = boardId;
  state.pinnedOnly = pinnedOnly;
  if (view === "board" || view === "loose") revealBoard(boardId);
  if (view === "home" && !isBack) resetHome();
  state.note = null;
  state.origin = { view, boardId, pinnedOnly };
  await discardDraft();
  renderSidebar();
  refreshChatContext();
  if (view === "board" && state.layout === "canvas") {
    showView("canvas");
    await openCanvas(boardId);
    return;
  }
  showFeed();
  if (!isBack) rewindFeed();
  await loadFeed();
}

export async function setLayout(layout) {
  state.layout = layout;
  call("set_pref", { key: "layout", value: layout });
  if (state.view === "board") await go("board", state.boardId);
}

export function back() {
  return go(state.origin.view, state.origin.boardId, { pinnedOnly: state.origin.pinnedOnly, isBack: true });
}

export function bindNavigation() {
  $("#nav-today").addEventListener("click", () => openDaily());
  $("#nav-home").addEventListener("click", () => go("home"));
  $("#nav-tasks").addEventListener("click", () => go("tasks"));
  document.querySelectorAll("#layout-toggle button, #canvas-layout-toggle button").forEach((button) =>
    button.addEventListener("click", () => setLayout(button.dataset.layout)),
  );
  $("#prepare-tomorrow-btn")?.addEventListener("click", () => prepareTomorrow({ carryOver: true }));
  $("#nav-chat")?.addEventListener("click", () => toggleChat());
  $("#nav-trash").addEventListener("click", () => go("trash"));
  $("#nav-search").addEventListener("click", openPalette);
}
