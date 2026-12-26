import { state } from "../core/state.js";

/** The notes without a board, shown as a board. */
export const LOOSE = "loose";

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
