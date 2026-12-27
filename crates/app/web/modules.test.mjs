import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { BOARD_TEMPLATES } from "../ui/js/boards/templates.js";
import { findAgents, readAgent } from "../ui/js/chat/agents.js";
import { computeLineDiff } from "../ui/js/chat/diff.js";
import { TASK_LINE, changedChars, commonEnds, normalize, plainText, wordCount } from "../ui/js/core/text.js";
import { NOTE_TEMPLATES, NOTE_TEMPLATE_GROUPS, fillTemplate } from "../ui/js/note/templates.js";
import { contrast, customTokens } from "../ui/js/shell/custom-theme.js";
import { extractReminderTag, formatCanonicalTag, parseSpec, stripReminderTags } from "../ui/js/reminders/tags.js";

test("a message calls an agent by its name, for that message only", () => {
  assert.deepEqual(readAgent("@Coach Pose-moi une question"), { agent: "coach", question: "Pose-moi une question" });
  assert.deepEqual(readAgent("Range ça @classifieur merci"), { agent: "classifieur", question: "Range ça merci" });
  assert.equal(readAgent("@redacteur plus court").agent, "redacteur");
  assert.equal(readAgent("@Rédacteur\nplus court").question, "plus court");
  assert.deepEqual(readAgent("@Coach"), { agent: "coach", question: "@Coach" });
  for (const text of ["Demande au coach", "moi@coach.fr", "@coaching sportif", "[@recherche:doc Plan](https://a.fr)"]) {
    assert.deepEqual(readAgent(text), { agent: "chat", question: text });
  }
  assert.deepEqual(findAgents("red").map(({ id }) => id), ["redacteur"]);
  assert.equal(findAgents("").length, 5);
});

test("plain text drops the images and keeps the name of a file", () => {
  const id = "0".repeat(32);
  assert.equal(plainText(`Vue ![01](https://a.fr/b.jpg)\n[facture.pdf](attachment:${id})`), "Vue \nfacture.pdf");
});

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

test("the note reads a reminder as the Rust parser does", () => {
  const { now, understood, refused } = JSON.parse(readFileSync(new URL("../../core/src/reminder_examples.json", import.meta.url), "utf8"));
  const at = (stamp) => new Date(stamp.replace(" ", "T"));
  for (const [spec, stamp, recurrence] of understood) {
    assert.deepEqual(parseSpec(spec, at(now)), { remindAt: at(stamp).getTime(), recurrence }, spec);
  }
  for (const spec of refused) assert.equal(parseSpec(spec, at(now)), null, spec);
});

test("a line diff names the added, removed and unchanged lines", () => {
  const diff = computeLineDiff("a\nb\nc", "a\nB\nc\nd");
  assert.deepEqual(diff.map(({ kind, text }) => `${kind}:${text}`), ["same:a", "del:b", "add:B", "same:c", "add:d"]);
});

test("templates fill the date and add no task", () => {
  const notes = [...Object.values(NOTE_TEMPLATES), ...BOARD_TEMPLATES.flatMap((board) => [board, ...(board.boards ?? [])]).flatMap((board) => board.notes)];
  for (const note of notes) {
    const { title, body } = fillTemplate(note, new Date(2026, 11, 25));
    assert.ok(title && body.trim());
    assert.ok(!title.includes("{"));
    for (const line of body.split("\n")) assert.ok(!TASK_LINE.exec(line)?.[3].trim(), `${title}: ${line}`);
  }
  assert.deepEqual(NOTE_TEMPLATE_GROUPS.flatMap(({ ids }) => ids).sort(), Object.keys(NOTE_TEMPLATES).sort());
  assert.equal(fillTemplate(NOTE_TEMPLATES.meeting, new Date(2026, 11, 25)).title, "Réunion du 25 décembre 2026");
});

test("any pair of colours gives a theme that can be read", () => {
  const palette = (steps) => steps.flatMap((red) => steps.flatMap((green) => steps.map((blue) => `#${red}${green}${blue}`)));
  const signals = { "--ai": "#0a6478", "--danger": "#b3261e", "--warning": "#94560e" };
  const texts = ["--text", "--text-body", "--text-secondary", "--text-muted", "--ai", "--danger", "--warning"];
  const pairs = [
    ...["--canvas", "--surface", "--surface-sunken", "--surface-hover", "--surface-active"].flatMap((background) => texts.map((text) => [text, background])),
    ["--accent", "--surface"],
    ["--accent", "--surface-sunken"],
    ["--on-accent", "--accent"],
    ["--on-accent", "--accent-hover"],
    ["--accent-ink", "--accent-soft"],
    ["--chip-text", "--chip-bg"],
    ["--danger", "--danger-soft"],
    ["--warning", "--warning-soft"],
    ["--nav-text", "--nav-surface"],
    ["--nav-text", "--nav-raised"],
    ["--nav-muted", "--nav-surface"],
  ];
  for (const surface of palette(["00", "40", "80", "c0", "ff"])) {
    for (const accent of palette(["00", "80", "ff"])) {
      const tokens = customTokens({ surface, accent }, signals);
      for (const [text, background] of pairs) {
        const ratio = contrast(tokens[text], tokens[background]);
        assert.ok(ratio >= 4.5, `${surface} ${accent}: ${text} on ${background} is ${ratio.toFixed(2)}`);
      }
    }
  }
});

test("two folders of the front never import each other in a loop", () => {
  const root = new URL("../ui/js/", import.meta.url).pathname;
  const files = readdirSync(root, { recursive: true }).filter((file) => file.endsWith(".js"));
  const imports = new Map(
    files.map((file) => [file, [...readFileSync(join(root, file), "utf8").matchAll(/^import[^;]*? from "(\.[^"]+)"/gms)].map(([, path]) => join(dirname(file), path))]),
  );
  const reached = new Map(
    files.map((file) => {
      const seen = new Set();
      const queue = [...imports.get(file)];
      while (queue.length) {
        const next = queue.pop();
        if (seen.has(next)) continue;
        seen.add(next);
        queue.push(...(imports.get(next) ?? []));
      }
      return [file, seen];
    }),
  );
  const part = (file) => file.split("/")[0];
  assert.ok(reached.get("main.js").size > 100);
  for (const [file, seen] of reached) {
    for (const other of seen) {
      if (part(other) !== part(file)) assert.ok(!reached.get(other)?.has(file), `${file} <-> ${other}`);
    }
  }
});
