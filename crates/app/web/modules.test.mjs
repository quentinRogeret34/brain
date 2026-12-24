import assert from "node:assert/strict";
import { test } from "node:test";
import { computeLineDiff } from "../ui/js/chat/diff.js";
import { changedChars, commonEnds, normalize, plainText, wordCount } from "../ui/js/core/text.js";
import { extractReminderTag, formatCanonicalTag, parseSpec, stripReminderTags } from "../ui/js/reminders/tags.js";

test("plain text keeps the words and drops the syntax", () => {
  assert.equal(plainText("## Titre\n- [ ] Appeler **Léa** @rappel(demain 9h)\n[[Plan|le plan]] et [[Notes]]"), "Titre\nAppeler Léa \nle plan et Notes");
  assert.equal(plainText("```mermaid\ngraph TD\n```"), "[Diagramme]");
  assert.equal(wordCount("  un  deux\ntrois "), 3);
  assert.equal(normalize("  Plan   Produit "), "plan produit");
});

test("only what differs between two texts counts as changed", () => {
  assert.deepEqual(commonEnds("abcdef", "abXdef"), [2, 3]);
  assert.deepEqual(commonEnds("aa", "aaa"), [2, 0]);
  assert.equal(changedChars("abcdef", "abXYdef"), 2);
  assert.equal(changedChars("même", "même"), 0);
});

test("a reminder tag is read back as it was written", () => {
  const now = new Date(2026, 11, 24, 10, 0);
  const at = new Date(2026, 11, 25, 9, 0).getTime();
  const { inner } = extractReminderTag(`- [ ] Appeler ${formatCanonicalTag(at, "daily")}`);
  const parsed = parseSpec(inner, now);
  assert.equal(parsed.remindAt, at);
  assert.equal(parsed.recurrence, "daily");
  assert.equal(stripReminderTags("Appeler @rappel(demain 9h)").trim(), "Appeler");
  assert.equal(parseSpec("demain 9h", now).remindAt, at);
  assert.equal(new Date(parseSpec("lundi 8h30", now).remindAt).getDay(), 1);
});

test("a line diff names the added, removed and unchanged lines", () => {
  const diff = computeLineDiff("a\nb\nc", "a\nB\nc\nd");
  assert.deepEqual(diff.map(({ kind, text }) => `${kind}:${text}`), ["same:a", "del:b", "add:B", "same:c", "add:d"]);
});
