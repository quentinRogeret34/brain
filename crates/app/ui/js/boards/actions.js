import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { boardName, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { renderFeed, updateFeed } from "../feed/feed.js";
import { renderInspector } from "../note/inspector.js";
import { renderNoteChrome, revealNoteBoard } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { go } from "../shell/navigation.js";
import { refreshBoards, toggleSidebar } from "../shell/sidebar.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { boardPath, boardPathName, boardsInOrder, childBoards } from "./tree.js";

let newBoardParent = null;

export function openBoardActions(anchor, board) {
  const actions = {
    rename: () => renameBoard(board),
    add: () => showBoardForm(board),
    move: () => openBoardParentMenu(anchor, board),
    delete: () => confirmBoardDeletion(anchor, board),
  };
  openMenu(
    anchor,
    [
      { value: "rename", label: "Renommer", icon: "pencil" },
      { value: "add", label: "Nouveau sous-board", icon: "plus" },
      state.boards.length > 1 && { value: "move", label: "Ranger dans un board", icon: "folder" },
      { value: "delete", label: "Supprimer le board", icon: "trash" },
    ].filter(Boolean),
    null,
    (action) => actions[action](),
  );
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

export function showBoardForm(parent = null) {
  toggleSidebar(false);
  newBoardParent = parent?.id ?? null;
  $("#board-form").hidden = false;
  $("#board-name").placeholder = parent ? `Sous-board de ${parent.name}` : "Nom du board";
  $("#board-name").value = "";
  $("#board-name").focus();
}

async function submitBoardForm(event) {
  event.preventDefault();
  const name = $("#board-name").value.trim();
  $("#board-form").hidden = true;
  if (!name) return;
  const board = await call("create_board", { name, parentId: newBoardParent });
  await refreshBoards();
  await go("board", board.id);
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
  $("#add-board").addEventListener("click", () => showBoardForm());
  $("#board-form").addEventListener("submit", submitBoardForm);
  $("#board-name").addEventListener("blur", () => ($("#board-form").hidden = true));
  $("#board-name").addEventListener("keydown", (e) => {
    if (e.key === "Escape") $("#board-form").hidden = true;
  });
}
