import assert from "node:assert/strict";
import { test } from "node:test";
import { Text } from "@codemirror/state";
import { findGalleries } from "./gallery.js";

const galleries = (text, showsImage = () => true) =>
  findGalleries(Text.of(text.split("\n")), showsImage).map(({ from, to }) => text.slice(from, to));

test("images that follow each other make a gallery, blank lines included", () => {
  assert.deepEqual(galleries("Vue\n\n![a](attachment:1)\n\n![b](attachment:2)\n![c](attachment:3)\n\nFin"), [
    "![a](attachment:1)\n\n![b](attachment:2)\n![c](attachment:3)",
  ]);
  assert.deepEqual(galleries("![a](attachment:1) ![b](attachment:2)"), ["![a](attachment:1) ![b](attachment:2)"]);
});

test("a text between two images keeps them apart", () => {
  assert.deepEqual(galleries("![a](attachment:1)\nAvant\n![b](attachment:2)"), []);
  assert.deepEqual(galleries("![a](attachment:1)\n- ![b](attachment:2)"), []);
});

test("code and images that are not shown stay out", () => {
  assert.deepEqual(galleries("```\n![a](attachment:1)\n![b](attachment:2)\n```"), []);
  assert.deepEqual(galleries("![a](attachment:1)\n![b](https://a.fr/b.png)", (url) => url.startsWith("attachment:")), []);
});
