const MARKED = new Set(["StrongEmphasis", "Emphasis", "Strikethrough", "InlineCode"]);
const MARK = new Set(["EmphasisMark", "StrikethroughMark", "CodeMark"]);

/** The styled passages that touch a line, outermost first, with those of their markers that are on it. */
export function inlineMarks(tree, from, to) {
  const passages = [];
  tree.iterate({
    from,
    to,
    enter({ name, node }) {
      if (!MARKED.has(name)) return;
      const marks = [];
      for (let child = node.firstChild; child; child = child.nextSibling) {
        if (MARK.has(child.name) && child.from >= from && child.to <= to) marks.push([child.from, child.to]);
      }
      passages.push({ from: node.from, to: node.to, marks });
    },
  });
  return passages;
}
