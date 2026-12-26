import { openBoardMenu } from "../boards/actions.js";
import { boardPath, revealBoard } from "../boards/tree.js";
import { refreshChatContext, toggleChat } from "../chat/panel.js";
import { call, invoke } from "../core/backend.js";
import { addDays, dailyTitle, dateKey, parseKey } from "../core/dates.js";
import { $, autosize, el, icon } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { UNTITLED, boardName, state, statusLabel } from "../core/state.js";
import { wordCount } from "../core/text.js";
import { clearSelection } from "../feed/selection.js";
import { renderDailyBanner } from "../reminders/daily.js";
import { updateNoteBell } from "../reminders/views.js";
import { back, go, showView } from "../shell/navigation.js";
import { refreshBoards, renderSidebar } from "../shell/sidebar.js";
import { editor } from "./editor.js";
import { renderInspector } from "./inspector.js";
import { hidePreview } from "./link-preview.js";
import { refreshNoteLinks } from "./links.js";
import { refreshAi } from "./related.js";
import { flushSave, onEdit } from "./save.js";
import { renderTabs } from "./tabs.js";
import { NOTE_TEMPLATES, NOTE_TEMPLATE_GROUPS, fillTemplate } from "./templates.js";

const DRAFT_KEY = "brain.draft";
let draftId = null;

const openBoardId = () => (state.view === "board" ? state.boardId : state.view === "note" ? state.note?.board_id : null);

export async function newNote(boardId = openBoardId()) {
  await flushSave();
  const item = await call("create_note", { boardId: boardId ?? null });
  await openNote(item.id);
  refreshBoards();
  $("#title").focus();
}

function setDraft(id) {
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
  await refreshBoards();
}

export async function openNote(id, { newTab = false, lineIndex = null } = {}) {
  await flushSave();
  closeFloating();
  clearSelection();
  const note = await call("get_item", { id });
  if (!note) return;
  if (state.view !== "note") state.origin = { view: state.view, boardId: state.boardId, pinnedOnly: state.pinnedOnly };
  const existing = state.tabs.indexOf(id);
  if (existing >= 0) state.tabIndex = existing;
  else if (newTab || !state.tabs.length) {
    state.tabs.push(id);
    state.tabIndex = state.tabs.length - 1;
  } else state.tabs[state.tabIndex] = id;
  state.view = "note";
  state.note = note;
  state.ai = { linked: [], related: [] };
  state.backlinks = [];
  state.indexedText[id] ??= `${note.title}\n\n${note.body}`;
  $("#ai-heads").hidden = true;

  $("#title").value = note.title;
  editor.setDoc(note.body);
  $("#saved-state").textContent = "";
  showView("note");
  $(".note-scroll").scrollTop = 0;
  autosize($("#title"));
  renderNoteChrome();
  hidePreview();
  $("#ai-toggle").classList.remove("has-signal");

  await discardDraft();
  if (!note.body.trim() && note.created_at === note.updated_at && (note.daily_date || !note.title.trim())) setDraft(id);
  renderTabs();
  $("#inspector").hidden = !state.inspector;
  renderInspector();
  renderDailyBanner($("#daily-ritual-banner"), note);
  if (lineIndex !== null && lineIndex !== undefined) {
    requestAnimationFrame(() => editor.scrollToLine(lineIndex));
  }
  await Promise.all([revealNoteBoard(), refreshAi(), refreshNoteLinks()]);
}

export async function openDaily(date = new Date()) {
  await flushSave();
  const item = await call("open_daily", { date: dateKey(date), title: dailyTitle(date) });
  if (!state.allItems.some((i) => i.id === item.id)) await refreshBoards();
  await openNote(item.id);
}

export function renderNoteChrome() {
  const note = state.note;
  $("#day-nav").hidden = !note.daily_date;
  $("#note-board-name").textContent = boardName(note.board_id) ?? "Sans board";
  const parents = boardPath(note.board_id).slice(1).reverse();
  $("#note-path").hidden = !parents.length;
  $("#note-path").replaceChildren(
    ...parents.flatMap((board) => [
      el("button", { type: "button", class: "crumb-link", title: `Ouvrir ${board.name}`, onclick: () => go("board", board.id) }, board.name),
      icon("chevron-right"),
    ]),
  );
  $("#crumb-title").textContent = $("#title").value || UNTITLED;
  const words = wordCount(`${$("#title").value} ${editor.getDoc()}`);
  $("#word-count").textContent = `${words} mot${words > 1 ? "s" : ""}`;
  $("#note-templates").hidden = Boolean(note.daily_date || editor.getDoc().trim());
  $("#note-status").hidden = !note.status;
  $("#note-status").dataset.status = note.status ?? "";
  $("#note-status-name").textContent = statusLabel(note.status);
  $("#pin-note").hidden = !note.pinned_at;
  $("#private-note").hidden = !note.private;
  updateNoteBell(note);
  refreshChatContext();
}

function applyNoteTemplate(template) {
  const { title, body } = fillTemplate(template);
  if (!$("#title").value.trim()) $("#title").value = title;
  autosize($("#title"));
  editor.replaceAll(body);
  onEdit();
  $("#title").focus();
}

export function revealNoteBoard() {
  if (!state.note) return;
  revealBoard(state.note.board_id);
  renderSidebar();
}

export function bindNote() {
  $("#note-templates-list").replaceChildren(
    ...NOTE_TEMPLATE_GROUPS.map(({ label, ids }) =>
      el(
        "div",
        { class: "note-templates-group", role: "group", "aria-label": label },
        el("span", { class: "note-templates-label", text: label }),
        ...ids
          .map((id) => NOTE_TEMPLATES[id])
          .map((template) =>
            el("button", { type: "button", class: "btn btn-secondary btn-sm", onclick: () => applyNoteTemplate(template) }, icon(template.icon), template.label),
          ),
      ),
    ),
  );
  $("#day-prev").addEventListener("click", () => openDaily(addDays(parseKey(state.note.daily_date), -1)));
  $("#day-next").addEventListener("click", () => openDaily(addDays(parseKey(state.note.daily_date), 1)));
  $("#chat-note")?.addEventListener("click", () => toggleChat());
  $("#note-back").addEventListener("click", back);
  $("#note-board").addEventListener("click", (event) => {
    openBoardMenu(event.currentTarget, state.note.board_id, async (boardId) => {
      await call("move_item", { id: state.note.id, boardId });
      state.note.board_id = boardId;
      renderNoteChrome();
      await Promise.all([refreshBoards(), revealNoteBoard()]);
    });
  });
}
