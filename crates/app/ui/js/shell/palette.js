import { showBoardForm } from "../boards/actions.js";
import { toggleChat } from "../chat/panel.js";
import { openConnectors } from "../connectors/mcp-servers.js";
import { call } from "../core/backend.js";
import { $, el, icon } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { UNTITLED, boardName, state } from "../core/state.js";
import { normalize } from "../core/text.js";
import { reminderAnchor, toggleNotePrivate, toggleNoteReview } from "../note/actions.js";
import { setInspector } from "../note/inspector.js";
import { newNote, openDaily, openNote } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { prepareTomorrow } from "../reminders/daily.js";
import { openNoteReminderPicker } from "../reminders/picker.js";
import { syncNow } from "../sync/engine.js";
import { openVoiceMode } from "../voice/voice-mode.js";
import { toggleFocus } from "./focus-mode.js";
import { go } from "./navigation.js";
import { openSettings } from "./settings.js";
import { toggleSidebar } from "./sidebar.js";
import { cycleTheme } from "./theme.js";

let paletteTimer = null;
let palette = { results: [], index: 0 };

export async function openPalette() {
  await flushSave();
  closeFloating();
  state.scopeAll = true;
  $("#palette-input").value = "";
  $("#palette").showModal();
  await updatePalette();
}

const ACTIONS = [
  { label: "Chat & Agents IA", icon: "message-square", kbd: "⌘ J", run: () => toggleChat() },
  { label: "Mode vocal", icon: "mic", kbd: "⌘ ⇧ J", when: () => !state.platform?.mobile, run: () => openVoiceMode() },
  { label: "Nouvelle note", icon: "plus", kbd: "⌘ N", run: () => newNote() },
  { label: "Note du jour", icon: "calendar", kbd: "⌘ D", run: () => openDaily() },
  { label: "Préparer demain", icon: "sunrise", run: () => prepareTomorrow({ carryOver: true }) },
  { label: "Rappel sur cette note", icon: "bell", when: () => state.view === "note", run: () => openNoteReminderPicker(reminderAnchor(), state.note) },
  { label: "Nouveau board", icon: "folder", run: () => showBoardForm() },
  { label: "Déplacer vers...", icon: "folder", when: () => state.view === "note", run: () => $("#note-board").click() },
  { label: "Basculer note privée", icon: "lock", when: () => state.view === "note", run: () => toggleNotePrivate() },
  { label: "Ajouter ou retirer des révisions", icon: "restore", when: () => state.view === "note", run: () => toggleNoteReview() },
  { label: "Toutes les notes", icon: "lines", run: () => go("all") },
  { label: "Tâches", icon: "square-check", kbd: "⌘ 3", run: () => go("tasks") },
  { label: "Synchroniser maintenant", icon: "cloud", run: () => syncNow() },
  { label: "Basculer la barre latérale", icon: "panel-left", kbd: "⌘ \\", when: () => !state.platform?.mobile, run: () => toggleSidebar() },
  { label: "Basculer le thème", icon: "palette", run: () => cycleTheme() },
  { label: "Mode focus", icon: "maximize", kbd: "⌘ ⇧ F", when: () => state.view === "note" && !state.platform?.mobile, run: () => toggleFocus(true) },
  { label: "Panneau latéral", icon: "panel-right", kbd: "⌘ ⇧ I", when: () => state.view === "note", run: () => setInspector(!state.inspector) },
  { label: "Réglages", icon: "settings", kbd: "⌘ ,", run: () => openSettings() },
  { label: "Connecteurs MCP", icon: "plug", run: () => openConnectors() },
];

function paletteScope() {
  if (state.scopeAll) return null;
  if (state.view === "board") return state.boardId;
  if (state.view === "note") return state.note?.board_id ?? null;
  return null;
}

async function updatePalette() {
  const query = $("#palette-input").value.trim();
  const scope = paletteScope();
  const scopeName = boardName(scope ?? (state.view === "board" ? state.boardId : state.note?.board_id));
  $("#palette-scope").hidden = !scopeName;
  $("#palette-scope").textContent = scope ? `Dans « ${scopeName} »` : "Partout";
  let items = query ? await call("search", { query }) : await call("list_items", { boardId: null });
  if ($("#palette-input").value.trim() !== query) return;
  if (scope) items = items.filter((i) => i.board_id === scope);
  if (!query) items = items.slice(0, 8);
  const wanted = normalize(query);
  const actions = ACTIONS.filter((a) => (!a.when || a.when()) && (!wanted || normalize(a.label).includes(wanted)));
  palette = { results: [...actions, ...items], actions: actions.length, index: 0 };
  renderPalette(query);
}

function renderPalette(query) {
  const list = $("#palette-list");
  if (!palette.results.length) {
    list.replaceChildren(el("li", { class: "palette-empty", text: `Aucune note ne correspond à « ${query} ».` }));
    return;
  }
  const rows = palette.results.map((result, index) => {
    const selected = index === palette.index;
    const row = result.run
      ? el(
          "li",
          { class: "palette-item", role: "option" },
          icon(result.icon),
          el("span", { class: "palette-item-title", text: result.label }),
          result.kbd ? el("span", { class: "kbd", text: result.kbd }) : null,
        )
      : el(
          "li",
          { class: "palette-item", role: "option" },
          icon("lines"),
          el("span", { class: "palette-item-title", text: result.title || UNTITLED }),
          boardName(result.board_id) ? el("span", { class: "chip", text: boardName(result.board_id) }) : null,
        );
    row.classList.toggle("is-selected", selected);
    row.setAttribute("aria-selected", selected);
    row.addEventListener("mousemove", () => {
      if (palette.index !== index) {
        palette.index = index;
        renderPalette(query);
      }
    });
    row.addEventListener("click", (event) => choosePalette(index, event.metaKey || event.ctrlKey));
    return row;
  });
  const notes = rows.slice(palette.actions);
  list.replaceChildren(
    ...(palette.actions ? [el("li", { class: "palette-label", text: "Actions" }), ...rows.slice(0, palette.actions)] : []),
    ...(notes.length ? [el("li", { class: "palette-label", text: query ? "Résultats" : "Récentes" }), ...notes] : []),
  );
  list.querySelector(".is-selected")?.scrollIntoView({ block: "nearest" });
}

function choosePalette(index, newTab = false) {
  const result = palette.results[index];
  if (!result) return;
  $("#palette").close();
  if (result.run) result.run();
  else openNote(result.id, { newTab });
}

function onPaletteKey(event) {
  const count = palette.results.length;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    if (!count) return;
    palette.index = (palette.index + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
    renderPalette($("#palette-input").value.trim());
  } else if (event.key === "Enter") {
    event.preventDefault();
    choosePalette(palette.index, event.metaKey || event.ctrlKey);
  }
}

export function bindPalette() {
  $("#palette-scope").addEventListener("click", () => {
    state.scopeAll = !state.scopeAll;
    updatePalette();
    $("#palette-input").focus();
  });

  $("#palette-input").addEventListener("input", () => {
    clearTimeout(paletteTimer);
    paletteTimer = setTimeout(updatePalette, 180);
  });
  $("#palette-input").addEventListener("keydown", onPaletteKey);
  $("#palette-close").addEventListener("click", () => $("#palette").close());
  $("#palette").addEventListener("click", (event) => {
    if (event.target === event.currentTarget) event.currentTarget.close();
  });
}
