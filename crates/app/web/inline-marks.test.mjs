import assert from "node:assert/strict";
import { test } from "node:test";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { EM, STRONG } from "../ui/js/core/text.js";
import { inlineMarks } from "./inline-marks.js";

/** Each line without its markers, as the note shows it. */
function shown(text) {
  const tree = markdownLanguage.parser.parse(text);
  let start = 0;
  return text.split("\n").map((line) => {
    const from = start;
    start += line.length + 1;
    const marks = inlineMarks(tree, from, from + line.length).flatMap((passage) => passage.marks);
    return [...line].filter((_, index) => !marks.some(([a, b]) => from + index >= a && from + index < b)).join("");
  }).join("\n");
}

test("the markers of nested styles are hidden", () => {
  assert.equal(shown("- **Le traitement par lots (*batching*)** : grouper"), "- Le traitement par lots (batching) : grouper");
  assert.equal(shown("*a **b** c* et ***d***"), "a b c et d");
  assert.equal(shown("**a ~~b~~ `c`** __d__ _e_"), "a b c d e");
  assert.equal(shown("**[[Note]]**"), "[[Note]]");
});

test("the markers of a passage on two lines are hidden on both", () => {
  assert.equal(shown("un **gras\nlong** ici"), "un gras\nlong ici");
});

test("what is not a style keeps its characters", () => {
  for (const text of ["2 * 3 * 4", "un_nom_de_fichier", "** texte **", "**ouvert", "---"]) assert.equal(shown(text), text);
  assert.equal(shown("`a **b** c`"), "a **b** c");
  assert.equal(shown("```\n**a**\n```"), "```\n**a**\n```");
});

test("tables and the chat read a style inside another", () => {
  const first = (regex, text) => regex.exec(text)?.[1];
  assert.equal(first(STRONG, "**Lots (*batching*)** : **b**"), "Lots (*batching*)");
  assert.equal(first(STRONG, "**a** et *b* et **c**"), "a");
  assert.equal(first(STRONG, "***a***"), "*a*");
  assert.equal(first(EM, "*a **b** c* et *d*"), "a **b** c");
  assert.equal(first(EM, "*a* **b** *c*"), "a");
  assert.equal(first(STRONG, "**ouvert *a*"), undefined);
});

test("unclosed markers do not slow the search down", () => {
  const start = performance.now();
  STRONG.exec(`**${"*a* b ".repeat(2000)}`);
  EM.exec(`*${"**a** b ".repeat(2000)}`);
  assert.ok(performance.now() - start < 1000);
});
