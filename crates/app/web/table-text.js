// A `|`, except inside a [[title|alias]] link.
const PIPE = /\|(?!(?<=\[\[[^\[\]]*\|)[^\[\]]*\]\])/g;
const CELL_BREAK = new RegExp(`(?<!\\\\)${PIPE.source}`);

const splitRow = (row) => row.trim().slice(1, -1).split(CELL_BREAK);

export function tableCells(row) {
  return splitRow(row).map((cell) => cell.trim().replaceAll("\\|", "|"));
}

/** The row with one cell rewritten, the others left as they were typed. */
export function setCell(row, index, text) {
  const cells = splitRow(row);
  while (cells.length <= index) cells.push("  ");
  cells[index] = ` ${text.replace(PIPE, "\\|")} `;
  return `${/^\s*/.exec(row)[0]}|${cells.join("|")}|`;
}
