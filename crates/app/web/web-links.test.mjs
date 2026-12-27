import assert from "node:assert/strict";
import { test } from "node:test";
import { findWebLinks } from "../ui/js/core/web-links.js";

const found = (text) => findWebLinks(text).map(({ from, to, url, label }) => [text.slice(from, to), url, label]);

test("an address stops before the punctuation of the sentence", () => {
  const url = "https://www.ikea.com/fr/designs/965c71f0";
  assert.deepEqual(found(`IKEA PAX : ${url} '`), [[url, url, ""]]);
  assert.deepEqual(found(`Voir (${url}).`), [[url, url, ""]]);
  assert.deepEqual(found(`**${url}**, puis <${url}>`), [[url, url, ""], [`<${url}>`, url, ""]]);
  assert.equal(found("https://fr.wikipedia.org/wiki/Pax_(IKEA)")[0][1], "https://fr.wikipedia.org/wiki/Pax_(IKEA)");
});

test("a Markdown link keeps its label", () => {
  assert.deepEqual(found("[Pax](https://a.fr/x_(y))"), [["[Pax](https://a.fr/x_(y))", "https://a.fr/x_(y)", "Pax"]]);
});

test("images, mentions and unfinished addresses are left alone", () => {
  assert.deepEqual(found("![photo](https://a.fr/p.png) [@github:pr #1](https://github.com/a/b/pull/1) https:// [texte](https://)"), []);
});
