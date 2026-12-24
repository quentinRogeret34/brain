import { call } from "../core/backend.js";
import { $, el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { openNote } from "../note/note.js";
import { go } from "../shell/navigation.js";
import { renderSidebar } from "../shell/sidebar.js";
import { openBoardActions } from "./actions.js";

const LOOSE = "loose";
const TREE_NOTES = 40;

export function childBoards(parentId) {
  return state.boards.filter((board) => (board.parent_id ?? null) === parentId);
}

/** Every board in the order of the tree, with its depth. */
export function boardsInOrder(parentId = null, depth = 0) {
  return childBoards(parentId).flatMap((board) => [{ board, depth }, ...boardsInOrder(board.id, depth + 1)]);
}

/** The board, then the boards that hold it. */
export function boardPath(id) {
  const path = [];
  for (let board = state.boards.find((b) => b.id === id); board; board = state.boards.find((b) => b.id === board.parent_id)) path.push(board);
  return path;
}

export function boardPathName(id) {
  return boardPath(id)
    .map((board) => board.name)
    .reverse()
    .join(" / ");
}

/** Unfolded for as long as it is on screen, unlike the boards the user unfolds, which are remembered. */
export function revealBoard(id) {
  state.revealed = new Set(id ? boardPath(id).map((board) => board.id) : [LOOSE]);
}

function toggleBoard(id, open) {
  if (open) state.expanded.add(id);
  else {
    state.expanded.delete(id);
    state.revealed.delete(id);
  }
  call("set_pref", { key: "expanded_boards", value: JSON.stringify([...state.expanded]) });
  renderSidebar();
  $(`#board-list [data-board="${id}"] .tree-toggle`)?.focus();
}

function treeRow(depth, props, ...children) {
  const row = el("li", props, ...children);
  row.style.setProperty("--depth", depth);
  return row;
}

export function boardTree() {
  const loose = state.allItems.filter((item) => !item.board_id);
  const viewed = state.view === "board" ? state.boardId : state.view === "loose" ? LOOSE : null;
  const holder = state.view === "note" ? (state.note?.board_id ?? LOOSE) : viewed;
  const path = holder === LOOSE ? [LOOSE] : boardPath(holder).map((board) => board.id);
  const rows = [];
  if (state.boards.length || state.view === "loose") {
    boardBranch({ id: LOOSE, name: "Sans board" }, 0, loose);
  }
  const walk = (parentId, depth) => {
    for (const board of childBoards(parentId)) {
      const notes = state.allItems.filter((item) => item.board_id === board.id);
      boardBranch(board, depth, notes, () => walk(board.id, depth + 1));
    }
  };
  walk(null, 0);
  return rows;

  function boardBranch(board, depth, notes, addChildren) {
    const isLoose = board.id === LOOSE;
    const foldable = notes.length > 0 || (!isLoose && childBoards(board.id).length > 0);
    const open = foldable && (state.expanded.has(board.id) || state.revealed.has(board.id));
    const onPath = path.includes(board.id);
    // One highlight at a time: the open page, or the folded board that hides it.
    const active = board.id === viewed || (onPath && !open);
    const show = () => (isLoose ? go("loose") : go("board", board.id));
    const label = open ? `Replier ${board.name}` : `Déplier ${board.name}`;
    rows.push(
      treeRow(
        depth,
        { class: ["board-row", isLoose && "is-loose", onPath && "is-on-path"].filter(Boolean).join(" "), "data-board": board.id },
        foldable &&
          el(
            "button",
            { type: "button", class: "tree-toggle", "aria-expanded": String(open), "aria-label": label, title: label, onclick: () => toggleBoard(board.id, !open) },
            icon("chevron-right"),
          ),
        el(
          "button",
          { class: active ? "nav-item is-active" : "nav-item", title: board.name, onclick: show },
          icon(isLoose ? "inbox" : open ? "folder-open" : "folder"),
          el("span", { class: "nav-label", text: board.name }),
          el("span", { class: "nav-count", text: notes.length || "" }),
        ),
        !isLoose &&
          el(
            "button",
            {
              class: "icon-btn icon-btn-sm board-more",
              "aria-label": `Actions du board ${board.name}`,
              title: "Renommer, ranger ou supprimer",
              onclick: (event) => openBoardActions(event.currentTarget, board),
            },
            icon("more"),
          ),
      ),
    );
    if (!open) return;
    addChildren?.();
    rows.push(
      ...notes.slice(0, TREE_NOTES).map((item) =>
        treeRow(
          depth + 1,
          { class: "tree-note", "data-id": item.id },
          el(
            "button",
            {
              class: item.id === state.note?.id ? "nav-item is-active" : "nav-item",
              title: item.title || UNTITLED,
              onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }),
            },
            icon("file-text"),
            el("span", { class: "nav-label", text: item.title || UNTITLED }),
          ),
        ),
      ),
    );
    if (notes.length > TREE_NOTES) {
      rows.push(
        treeRow(
          depth + 1,
          { class: "tree-note" },
          el("button", { class: "nav-item", onclick: show }, el("span", { class: "nav-label", text: `Voir les ${notes.length} notes` })),
        ),
      );
    }
  }
}
