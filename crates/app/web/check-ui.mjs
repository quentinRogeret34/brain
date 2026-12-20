import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, "../ui");

const checks = [
  {
    file: path.join(uiDir, "style.css"),
    rules: [
      { name: "no hardcoded hex colors", regex: /#[0-9a-fA-F]{3,8}\b/g },
      { name: "no hardcoded rgb/rgba colors", regex: /rgba?\(/g },
      { name: "no hardcoded font-size in px", regex: /font-size:\s*\d+px/g },
      { name: "no font-weight 700", regex: /font-weight:\s*700\b/g },
    ],
  },
  {
    file: path.join(uiDir, "chat-sync.css"),
    rules: [
      { name: "no hardcoded hex colors", regex: /#[0-9a-fA-F]{3,8}\b/g },
      { name: "no hardcoded rgb/rgba colors", regex: /rgba?\(/g },
      { name: "no hardcoded font-size in px", regex: /font-size:\s*\d+px/g },
      { name: "no font-weight 700", regex: /font-weight:\s*700\b/g },
    ],
  },
  {
    file: path.join(uiDir, "connector-hub.css"),
    rules: [
      { name: "no hardcoded hex colors", regex: /#[0-9a-fA-F]{3,8}\b/g },
      { name: "no hardcoded rgb/rgba colors", regex: /rgba?\(/g },
      { name: "no hardcoded font-size in px", regex: /font-size:\s*\d+px/g },
      { name: "no font-weight 700", regex: /font-weight:\s*700\b/g },
    ],
  },
  {
    file: path.join(uiDir, "capture.html"),
    rules: [
      { name: "no hardcoded hex colors", regex: /#[0-9a-fA-F]{3,8}\b/g },
      { name: "no hardcoded font-size in px", regex: /font-size:\s*\d+px/g },
      { name: "no font-weight 700", regex: /font-weight:\s*700\b/g },
    ],
  },
  {
    file: path.join(here, "editor.js"),
    rules: [
      { name: "no font-weight 700", regex: /font-?weight["']?\s*[:=]\s*["']?700/gi },
      { name: "no hardcoded font-size in px", regex: /font-?size["']?\s*[:=]\s*["']?\d+px/gi },
    ],
  },
];

let failed = 0;
for (const { file, rules } of checks) {
  const source = fs.readFileSync(file, "utf8");
  const lines = source.split("\n");
  for (const rule of rules) {
    lines.forEach((line, index) => {
      const matches = [...line.matchAll(rule.regex)];
      for (const match of matches) {
        console.error(`${path.relative(process.cwd(), file)}:${index + 1}: ${rule.name} (${match[0]})`);
        failed += 1;
      }
    });
  }
}

if (failed > 0) {
  console.error(`\nUI rules check failed (${failed} violation${failed > 1 ? "s" : ""}).`);
  process.exit(1);
}
console.log("UI rules check passed: 0 violations.");
