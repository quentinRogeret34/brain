import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const source = readFileSync(new URL("../ui/js/chat/markdown.js", import.meta.url), "utf8");
const start = source.indexOf("function renderMarkdownDom(");
assert.ok(start > 0, "renderMarkdownDom not found in chat/markdown.js");

const stubs = `
  const el = (tag, props = {}, ...children) => ({
    tag, text: props.text ?? "", children: [...children],
    append(...nodes) { this.children.push(...nodes); },
  });
  const renderInline = (text) => ({ tag: "#text", text });
  const buildCodeBlock = (lang, code) => ({ tag: "code-block", lang, text: code });
`;

/** The timeout stops an endless loop, which froze the app and filled its memory. */
function blocks(markdown) {
  const script = `${stubs}${source.slice(start)}
    JSON.stringify(renderMarkdownDom(markdown).children.map(({ tag, lang, text, children }) =>
      ({ tag, lang, text: text || (children ?? []).map((child) => child.text).join("\\n") })));`;
  return JSON.parse(vm.runInNewContext(script, { markdown }, { timeout: 1000 }));
}

test("a line that only looks like a block does not loop", () => {
  for (const line of ["## ", "```code```", "```a b `c`", "### \t", "> ", "- ", "1. ", "````", "```c++", '```js title="x"']) {
    assert.ok(blocks(line).length <= 1, line);
    assert.ok(blocks(`avant\n${line}\naprès`).length >= 1, line);
  }
});

test("a longer fence keeps the fences it contains", () => {
  assert.deepEqual(blocks("````markdown\n# Log\n```js\nlet a;\n```\n````\nFin"), [
    { tag: "code-block", lang: "markdown", text: "# Log\n```js\nlet a;\n```" },
    { tag: "p", text: "Fin" },
  ]);
});

test("the language of a fence can hold any character", () => {
  for (const lang of ["c++", "c#", "a.b", "js"]) {
    assert.deepEqual(blocks(`\`\`\`${lang}\ncode\n\`\`\``), [{ tag: "code-block", lang, text: "code" }]);
  }
});

test("a table becomes a table, and a line with a bar stays a line", () => {
  assert.deepEqual(blocks("Voici :\n| A | B |\n|---|:-:|\n| 1 | 2 |\nFin").map(({ tag }) => tag), ["p", "div", "p"]);
  assert.deepEqual(blocks("a | b\nc | d").map(({ tag }) => tag), ["p"]);
  assert.deepEqual(blocks("a | b\n---").map(({ tag }) => tag), ["p"]);
});
