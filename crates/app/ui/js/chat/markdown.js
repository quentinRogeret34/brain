import { el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { editor } from "../note/editor.js";
import { renderInline } from "./inline.js";

export function insertTextIntoActiveNote(snippet) {
  if (state.view !== "note" || !state.note) {
    toast("Ouvre une note pour y insérer ce contenu");
    return false;
  }
  const doc = editor.getDoc();
  const prefix = doc && !doc.endsWith("\n") ? "\n\n" : doc ? "\n" : "";
  editor.view.dispatch({
    changes: { from: doc.length, insert: prefix + snippet.trim() + "\n" },
  });
  toast("Inséré dans la note active");
  return true;
}

/** One element per line: WebKit takes over a second to lay out a long block in the code font as a single text. */
export function codeLines(code) {
  return el("code", {}, ...code.split("\n").map((line) => el("span", { class: "code-line", text: line || "\n" })));
}

function buildCodeBlock(lang, code) {
  const cleanLang = (lang || "").trim().toLowerCase();
  const isMermaid = cleanLang === "mermaid";
  const longestFence = Math.max(2, ...(code.match(/^`{3,}/gm) ?? []).map((run) => run.length));
  const fence = "`".repeat(longestFence + 1);
  const snippetForInsert = cleanLang ? `${fence}${cleanLang}\n${code}\n${fence}` : code;

  return el(
    "div",
    { class: isMermaid ? "chat-code-block is-mermaid" : "chat-code-block" },
    el(
      "div",
      { class: "chat-code-head" },
      el("span", { class: "chat-code-lang", text: cleanLang || "code" }),
      el(
        "div",
        { class: "chat-code-actions" },
        el(
          "button",
          {
            type: "button",
            class: "chat-mini-btn",
            title: "Copier le bloc",
            onclick: async () => {
              await navigator.clipboard.writeText(code);
              toast("Code copié");
            },
          },
          icon("copy"),
          el("span", { text: "Copier" }),
        ),
        el(
          "button",
          {
            type: "button",
            class: "chat-mini-btn",
            title: isMermaid ? "Insérer le diagramme dans la note" : "Insérer dans la note active",
            onclick: () => insertTextIntoActiveNote(snippetForInsert),
          },
          icon("corner-down-left"),
          el("span", { text: "Insérer" }),
        ),
      ),
    ),
    el("pre", { class: "chat-code" }, codeLines(code)),
  );
}

export function renderMarkdownDom(markdown) {
  const root = el("div", { class: "chat-md" });
  if (!markdown) return root;

  const lines = markdown.replace(/\r\n/g, "\n").split("\n");
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Fenced code block
    const fenceMatch = line.match(/^(`{3,})\s*([^\s`]*)[^`]*$/);
    if (fenceMatch) {
      const [, fence, lang] = fenceMatch;
      const closes = (l) => /^`{3,}\s*$/.test(l) && l.trim().length >= fence.length;
      const buf = [];
      i += 1;
      while (i < lines.length && !closes(lines[i])) {
        buf.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1; // consume closing fence
      root.append(buildCodeBlock(lang, buf.join("\n")));
      continue;
    }

    // Blank line
    if (!line.trim()) {
      i += 1;
      continue;
    }

    // Horizontal rule
    if (/^([-*_])\1{2,}\s*$/.test(line.trim())) {
      root.append(el("hr", { class: "chat-hr" }));
      i += 1;
      continue;
    }

    // Headings
    const headMatch = line.match(/^(#{1,3})\s+(.+)$/);
    if (headMatch) {
      const level = headMatch[1].length;
      const h = el(`h${level + 2}`, { class: `chat-h chat-h${level}` });
      h.append(renderInline(headMatch[2].trim()));
      root.append(h);
      i += 1;
      continue;
    }

    // Blockquote
    if (/^>\s?/.test(line)) {
      const quoteLines = [];
      while (i < lines.length && /^>\s?/.test(lines[i])) {
        quoteLines.push(lines[i].replace(/^>\s?/, ""));
        i += 1;
      }
      const bq = el("blockquote", { class: "chat-quote" });
      quoteLines.forEach((ql, idx) => {
        if (idx > 0) bq.append(el("br"));
        bq.append(renderInline(ql));
      });
      root.append(bq);
      continue;
    }

    // Unordered list
    if (/^\s*[-*+]\s+/.test(line)) {
      const ul = el("ul", { class: "chat-list" });
      while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) {
        const itemText = lines[i].replace(/^\s*[-*+]\s+/, "");
        const li = el("li");
        li.append(renderInline(itemText));
        ul.append(li);
        i += 1;
      }
      root.append(ul);
      continue;
    }

    // Ordered list
    if (/^\s*\d+\.\s+/.test(line)) {
      const ol = el("ol", { class: "chat-list is-ordered" });
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        const itemText = lines[i].replace(/^\s*\d+\.\s+/, "");
        const li = el("li");
        li.append(renderInline(itemText));
        ol.append(li);
        i += 1;
      }
      root.append(ol);
      continue;
    }

    // Table
    if (isTableStart(lines, i)) {
      const cells = (row) => row.trim().replace(/^\||\|$/g, "").split("|").map((cell) => cell.trim());
      const rowOf = (tag, row) => {
        const tr = el("tr");
        for (const cell of cells(row)) {
          const node = el(tag);
          node.append(renderInline(cell));
          tr.append(node);
        }
        return tr;
      };
      const table = el("table", {}, rowOf("th", lines[i]));
      i += 2;
      while (i < lines.length && lines[i].trim() && lines[i].includes("|")) table.append(rowOf("td", lines[i++]));
      root.append(el("div", { class: "chat-table" }, table));
      continue;
    }

    // Paragraph (accumulate until blank or block starter). It always takes its first line: a line that
    // looks like a block without being one ("## ", "```a```") would otherwise loop forever.
    const para = [lines[i++]];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !lines[i].match(/^```/) &&
      !lines[i].match(/^#{1,3}\s+/) &&
      !lines[i].match(/^>\s?/) &&
      !lines[i].match(/^\s*[-*+]\s+/) &&
      !lines[i].match(/^\s*\d+\.\s+/) &&
      !isTableStart(lines, i)
    ) {
      para.push(lines[i]);
      i += 1;
    }
    const p = el("p", { class: "chat-p" });
    para.forEach((pl, idx) => {
      if (idx > 0) p.append(el("br"));
      p.append(renderInline(pl));
    });
    root.append(p);
  }

  return root;
}

function isTableStart(lines, i) {
  return lines[i].includes("|") && /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(lines[i + 1] ?? "") && lines[i + 1].includes("|");
}
