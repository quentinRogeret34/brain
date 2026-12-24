import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, "../ui");

const HEX = { name: "no hardcoded hex colors", regex: /#[0-9a-fA-F]{3,8}\b/g };
const RGB = { name: "no hardcoded rgb/rgba colors", regex: /rgba?\(/g };
const FONT_SIZE = { name: "no hardcoded font-size in px", regex: /font-size:\s*\d+px/g };
const BOLD = { name: "no font-weight 700", regex: /font-weight:\s*700\b/g };

const listFiles = (dir, extension) =>
  fs
    .readdirSync(dir, { recursive: true })
    .filter((name) => name.endsWith(extension))
    .map((name) => path.join(dir, name));

const checks = [
  ...listFiles(path.join(uiDir, "css"), ".css")
    .filter((file) => path.basename(file) !== "tokens.css")
    .map((file) => ({ file, rules: [HEX, RGB, FONT_SIZE, BOLD] })),
  { file: path.join(uiDir, "capture.html"), rules: [HEX, FONT_SIZE, BOLD] },
  {
    file: path.join(here, "editor.js"),
    rules: [
      { name: "no font-weight 700", regex: /font-?weight["']?\s*[:=]\s*["']?700/gi },
      { name: "no hardcoded font-size in px", regex: /font-?size["']?\s*[:=]\s*["']?\d+px/gi },
    ],
  },
];

let failed = 0;
const report = (file, line, message) => {
  console.error(`${path.relative(process.cwd(), file)}:${line}: ${message}`);
  failed += 1;
};

for (const { file, rules } of checks) {
  const lines = fs.readFileSync(file, "utf8").split("\n");
  for (const { name, regex } of rules) {
    lines.forEach((line, index) => {
      for (const match of line.matchAll(regex)) report(file, index + 1, `${name} (${match[0]})`);
    });
  }
}

const index = fs.readFileSync(path.join(uiDir, "index.html"), "utf8");
const sprite = new Set([...index.matchAll(/<symbol id="i-([\w-]+)"/g)].map((match) => match[1]));
const connectorsDir = path.resolve(here, "../../core/src/connectors");
for (const file of [...listFiles(path.join(uiDir, "js"), ".js"), ...listFiles(connectorsDir, ".rs")]) {
  fs.readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, number) => {
      for (const [, name] of line.matchAll(/(?:\bicon\(|\bicon: )"([\w-]+)"/g)) {
        if (!sprite.has(name)) report(file, number + 1, `no icon "${name}" in the sprite of index.html`);
      }
    });
}

const linked = new Set([...index.matchAll(/href="css\/([\w-]+\.css)"/g)].map((match) => match[1]));
for (const file of listFiles(path.join(uiDir, "css"), ".css")) {
  if (!linked.has(path.basename(file))) report(file, 1, "not linked from index.html");
}

if (failed > 0) {
  console.error(`\nUI rules check failed (${failed} violation${failed > 1 ? "s" : ""}).`);
  process.exit(1);
}
console.log("UI rules check passed: 0 violations.");
