import assert from "node:assert/strict";
import { test } from "node:test";
import { setCell, tableCells } from "./table-text.js";

test("only the edited cell changes", () => {
  assert.equal(setCell("| Pyjamas   |  | à laver |", 1, "4"), "| Pyjamas   | 4 | à laver |");
  assert.equal(setCell("  |a|b|", 0, ""), "  |  |b|");
});

test("a short row grows up to the edited cell", () => {
  assert.equal(setCell("| Pyjamas |", 2, "coton"), "| Pyjamas |  | coton |");
});

test("a typed pipe stays in its cell", () => {
  const row = setCell("| a | b |", 0, "x | y");
  assert.equal(row, "| x \\| y | b |");
  assert.deepEqual(tableCells(row), ["x | y", "b"]);
});

test("the pipe of a link is not a cell border", () => {
  const row = setCell("| a | b |", 1, "[[Note|alias]]");
  assert.equal(row, "| a | [[Note|alias]] |");
  assert.deepEqual(tableCells(row), ["a", "[[Note|alias]]"]);
});

test("a link being unwrapped does not merge cells", () => {
  assert.deepEqual(tableCells("| a | Note]] | c |"), ["a", "Note]]", "c"]);
  assert.deepEqual(tableCells("| [[a]] | Note]] |"), ["[[a]]", "Note]]"]);
});
