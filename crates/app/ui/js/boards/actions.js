import { call } from "../core/backend.js";
import { $, el, icon } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { boardName, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { renderFeed, updateFeed } from "../feed/feed.js";
import { renderInspector } from "../note/inspector.js";
import { indexPending } from "../note/indexing.js";
import { newNote, renderNoteChrome, revealNoteBoard } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { fillTemplate } from "../note/templates.js";
import { go } from "../shell/navigation.js";
import { refreshBoards } from "../shell/sidebar.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { BOARD_TEMPLATES } from "./templates.js";
import { boardPath, boardPathName, boardsInOrder, childBoards } from "./tree.js";

let newBoardParent = null;

export function openBoardActions(anchor, board) {
  const actions = {
    note: () => newNote(board.id),
    rename: () => renameBoard(board),
    add: () => showBoardForm(board),
    move: () => openBoardParentMenu(anchor, board),
    delete: () => confirmBoardDeletion(anchor, board),
  };
  openMenu(
    anchor,
    [
      { value: "note", label: "Nouvelle note", icon: "file-plus" },
      { value: "add", label: "Nouveau sous-board", icon: "plus" },
      { separator: true },
      { value: "rename", label: "Renommer", icon: "pencil" },
      state.boards.length > 1 && { value: "move", label: "Ranger dans un board", icon: "folder" },
      { value: "delete", label: "Supprimer le board", icon: "trash" },
    ].filter(Boolean),
    null,
    (action) => actions[action](),
  );
}

export function openLooseActions(anchor) {
  openMenu(anchor, [{ value: "note", label: "Nouvelle note", icon: "file-plus" }], null, () => newNote(null));
}

function openBoardParentMenu(anchor, board) {
  const parents = boardsInOrder().filter(({ board: other }) => !boardPath(other.id).includes(board));
  openMenu(
    anchor,
    [
      { value: null, label: "Aucun, au premier niveau" },
      { separator: true },
      ...parents.map(({ board: other }) => ({ value: other.id, label: boardPathName(other.id) })),
    ],
    board.parent_id ?? null,
    async (parentId) => {
      await call("move_board", { id: board.id, parentId });
      if (parentId) state.expanded.add(parentId);
      scheduleAutoSync();
      await refreshBoards();
    },
  );
}

function confirmBoardDeletion(anchor, board) {
  openMenu(
    anchor,
    [
      { value: true, label: "Confirmer la suppression", icon: "trash" },
      { value: false, label: "Garder le board", icon: "x" },
    ],
    null,
    (confirmed) => confirmed && deleteBoard(board),
    el("p", { class: "pop-text", text: childBoards(board.id).length ? "Ses notes restent dans l'accueil, ses sous-boards remontent d'un niveau." : "Ses notes restent dans l'accueil." }),
  );
}

async function deleteBoard(board) {
  await call("delete_board", { id: board.id });
  scheduleAutoSync();
  toast(`Board « ${board.name} » supprimé, ses notes sont dans l'accueil`);
  if (state.view === "board" && state.boardId === board.id) await go("home");
  await refreshBoards();
  if (state.view === "note") await revealNoteBoard();
  else updateFeed();
}

async function renameBoard(board) {
  await flushSave();
  const row = $(`#board-list [data-board="${board.id}"]`);
  if (!row) return;
  const input = el("input", { class: "input input-sm board-rename", "aria-label": "Nouveau nom du board", autocomplete: "off" });
  input.value = board.name;
  let closed = false;
  const close = async (save) => {
    if (closed) return;
    closed = true;
    const name = input.value.trim();
    input.remove();
    if (save && name && name !== board.name) {
      await call("rename_board", { id: board.id, name });
      scheduleAutoSync();
    }
    await refreshBoards();
    if (state.view === "note") {
      renderNoteChrome();
      renderInspector();
    } else if ($("#canvas-view").hidden) renderFeed();
    else $("#canvas-title").textContent = boardName(state.boardId);
  };
  input.addEventListener("blur", () => close(true));
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== "Escape") return;
    event.preventDefault();
    close(event.key === "Enter");
  });
  row.replaceChildren(input);
  input.focus();
  input.select();
}

const pickedTemplate = () => BOARD_TEMPLATES.find(({ id }) => id === $("#board-form").elements.template.value);

function suggestBoardName() {
  const template = pickedTemplate();
  $("#board-name").placeholder = template?.label ?? "Nom du board";
  $("#board-name").required = !template;
}

export function showBoardForm(parent = null) {
  newBoardParent = parent?.id ?? null;
  $("#board-dialog-title").textContent = parent ? `Nouveau sous-board de ${parent.name}` : "Nouveau board";
  $("#board-form").reset();
  suggestBoardName();
  $("#board-dialog").showModal();
  $("#board-templates").scrollTop = 0;
  $("#board-name").focus();
}

async function createBoard({ name, notes = [], boards = [] }, parentId) {
  const board = await call("create_board", { name, parentId });
  // Lists show the last note first.
  for (const note of [...notes].reverse()) {
    const { id } = await call("create_note", { boardId: board.id, ...fillTemplate(note) });
    if (note.status) await call("set_status", { id, status: note.status });
  }
  for (const child of boards) await createBoard(child, board.id);
  return board;
}

async function submitBoardForm(event) {
  event.preventDefault();
  const template = pickedTemplate();
  const name = $("#board-name").value.trim() || template?.label;
  if (!name) return;
  $("#board-dialog").close();
  const board = await createBoard({ ...template, name }, newBoardParent);
  if (template) {
    scheduleAutoSync();
    indexPending();
  }
  await refreshBoards();
  await go("board", board.id);
}

function templateCard({ id, label, icon: name, text }) {
  return el(
    "label",
    { class: "template-card" },
    el("input", { type: "radio", name: "template", value: id, class: "visually-hidden", checked: !id }),
    icon(name),
    el("span", { class: "template-name", text: label }),
    el("span", { class: "template-text", text }),
  );
}

export function openBoardMenu(anchor, currentId, onPick) {
  openMenu(
    anchor,
    [{ value: null, label: "Sans board" }, { separator: true }, ...boardsInOrder().map(({ board }) => ({ value: board.id, label: boardPathName(board.id) }))],
    currentId ?? null,
    onPick,
    state.boards.length ? null : el("p", { class: "pop-text", text: "Crée un board avec le + de la barre latérale." }),
  );
}

export function bindBoardForm() {
  $("#board-templates").append(...[{ id: "", label: "Board vide", icon: "folder", text: "Sans aucune note" }, ...BOARD_TEMPLATES].map(templateCard));
  $("#add-board").addEventListener("click", () => showBoardForm());
  $("#board-form").addEventListener("submit", submitBoardForm);
  $("#board-templates").addEventListener("change", suggestBoardName);
  $("#board-cancel").addEventListener("click", () => $("#board-dialog").close());
}
