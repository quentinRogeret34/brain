export const NOTE_LINK = /\[\[([^\[\]\n|]+)(?:\|[^\[\]\n]+)?\]\]/g;
export const TASK_LINE = /^(\s*[-*+] )\[( |x|X)\] (.*)$/;
/** Bold that can hold italics, and italics that can hold bold. */
export const STRONG = /\*\*((?:[^*\n]|\*[^*\n]+\*)+?)\*\*/;
export const EM = /\*((?:[^*\n]|\*\*[^*\n]+\*\*)+)\*/;

export const normalize = (title) => title.trim().split(/\s+/).join(" ").toLowerCase();

export function plainText(markdown) {
  return markdown
    .replace(/@(?:rappel|remind|reminder)\([^)\n]+\)/gi, "")
    .replace(/```mermaid[\s\S]*?```/g, "[Diagramme]")
    .replace(/```drawing[\s\S]*?```/g, "[Dessin]")
    .replace(/^\s*```.*$\n?/gm, "")
    .replace(/^\s*\|[\s:|-]+\|\s*$\n?/gm, "")
    .replace(/^\s*\|(.+)\|\s*$/gm, (_, cells) => cells.split("|").map((cell) => cell.trim()).join(" · "))
    .replace(/!\[[^\]\n]*\]\([^)\n]*\)/g, "")
    .replace(/\[\[([^\]|]+)\|([^\]]+)\]\]/g, "$2")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/^\s*(#{1,6}|>|[-*+]( \[[ xX]\])?|\d+\.)\s+/gm, "")
    .replace(/(\*\*|__|~~|`)/g, "")
    .trim();
}

export function wordCount(text) {
  return text.trim().split(/\s+/).filter(Boolean).length;
}

/** Lengths of what `a` and `b` have in common at the start and at the end. */
export function commonEnds(a, b) {
  let prefix = 0;
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++;
  let suffix = 0;
  while (suffix < a.length - prefix && suffix < b.length - prefix && a[a.length - 1 - suffix] === b[b.length - 1 - suffix]) suffix++;
  return [prefix, suffix];
}

export function changedChars(a, b) {
  const [prefix, suffix] = commonEnds(a, b);
  return Math.max(a.length, b.length) - prefix - suffix;
}
