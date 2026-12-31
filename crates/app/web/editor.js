import {
  Decoration,
  EditorView,
  ViewPlugin,
  WidgetType,
  drawSelection,
  keymap,
  placeholder,
  showTooltip,
  tooltips,
} from "@codemirror/view";
import { EditorSelection, EditorState, StateEffect, StateField } from "@codemirror/state";
import { defaultKeymap, history, historyKeymap, indentLess, indentMore, redo, undo } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { autocompletion, closeBrackets, completionKeymap, startCompletion } from "@codemirror/autocomplete";
import { Tag, styleTags, tags as t } from "@lezer/highlight";
import { findWebLinks } from "../ui/js/core/web-links.js";
import { IMAGE, findGalleries } from "./gallery.js";
import { setCell, tableCells } from "./table-text.js";

const WIKI_LINK = /\[\[([^\[\]\n|]+)(\|[^\[\]\n]+)?\]\]/g;
const MENTION_LINK = /\[@([a-z0-9_]+):([a-z]+)\s+([^\]]+)\]\(([^)\s]+)\)/g;
const MENTION_CODE = /`@([a-z0-9_]+):([a-z]+)\s+([^`\n]+)`/g;
const ATTACHMENT_LINK = /(?<!!)\[([^\]\n]+)\]\(attachment:([0-9a-f]{32})\)/g;
const REMINDER_TAG = /@(?:rappel|remind|reminder)\(([^)\n]+)\)/gi;
const TASK = /^(\s*(?:[-*+]|\d+[.)])\s)\[( |x|X)\]/;
const HEADING_PREFIX = /^(#{1,6})\s+/;
const QUOTE_PREFIX = /^>\s?/;
const INLINE_SYNTAX = [
  { regex: /`([^`\n]+)`/g, open: 1, close: 1 },
  { regex: /\*\*([^*\n]+)\*\*/g, open: 2, close: 2 },
  { regex: /~~([^~\n]+)~~/g, open: 2, close: 2 },
  { regex: /(?<!\*)\*([^*\n]+)\*(?!\*)/g, open: 1, close: 1 },
];
const SVG_NS = "http://www.w3.org/2000/svg";

const refreshLinks = StateEffect.define();
const refreshBlocks = StateEffect.define();
const setFocused = StateEffect.define();
const FENCE_OPEN = /^```\s*(mermaid|drawing)\s*$/;
const FENCE_CLOSE = /^```\s*$/;
const TABLE_ROW = /^\s*\|.*\|\s*$/;
const TABLE_RULE = /^\s*\|(?:\s*:?-+:?\s*\|)+\s*$/;
const CELL_INLINE = /`([^`]+)`|\*\*([^*]+)\*\*|~~([^~]+)~~|\*([^*]+)\*|\[\[([^\[\]|]+)(?:\|([^\[\]]+))?\]\]|\[([^\]]+)\]\([^)\s]+\)/g;

function inlineNodes(text, isResolved) {
  const nodes = [];
  const wrapIn = (tag, content) => {
    const node = document.createElement(tag);
    node.textContent = content;
    nodes.push(node);
    return node;
  };
  let last = 0;
  for (const match of text.matchAll(CELL_INLINE)) {
    const [whole, code, strong, strike, emphasis, title, alias, label] = match;
    nodes.push(text.slice(last, match.index));
    last = match.index + whole.length;
    if (code) wrapIn("code", code);
    else if (strong) wrapIn("strong", strong);
    else if (strike) wrapIn("s", strike);
    else if (emphasis) wrapIn("em", emphasis);
    else if (label) nodes.push(label);
    else {
      const link = wrapIn("span", alias ?? title);
      link.className = isResolved(title.trim()) ? "cm-wikilink" : "cm-wikilink is-missing";
      link.dataset.title = title.trim();
    }
  }
  nodes.push(text.slice(last));
  return nodes;
}

function linkStates(content, isResolved) {
  return [...content.matchAll(WIKI_LINK)].map((match) => Number(isResolved(match[1].trim()))).join("");
}

function focusedCell(root) {
  const active = document.activeElement;
  return root.contains(active) ? active.closest("th, td") : null;
}

function cellText(cell) {
  return cell.textContent.replace(/[\n\u00a0]/g, " ").trim();
}

function showSource(cell) {
  if (cellText(cell) === cell.dataset.source) return;
  cell.textContent = cell.dataset.source;
  getSelection().selectAllChildren(cell);
  getSelection().collapseToEnd();
}

function showRendered(cell, isResolved) {
  cell.replaceChildren(...inlineNodes(cell.dataset.source, isResolved));
}

/** Updates the cells in place: the one being edited keeps its focus and its cursor. */
function syncTable(table, content, isResolved) {
  const [head, rule, ...rows] = content.split("\n");
  const aligns = tableCells(rule).map((cell) => (cell.endsWith(":") ? (cell.startsWith(":") ? "center" : "right") : ""));
  const active = focusedCell(table);
  const syncRow = (row, source, tag) => {
    const cells = tableCells(source);
    while (row.cells.length > aligns.length) row.deleteCell(-1);
    aligns.forEach((align, index) => {
      const cell = row.cells[index] ?? row.appendChild(document.createElement(tag));
      cell.contentEditable = "plaintext-only";
      cell.style.textAlign = align;
      cell.dataset.source = cells[index] ?? "";
      if (cell === active) showSource(cell);
      else showRendered(cell, isResolved);
    });
  };
  const body = table.tBodies[0];
  syncRow(table.tHead.rows[0], head, "th");
  while (body.rows.length > rows.length) body.deleteRow(-1);
  rows.forEach((source, index) => syncRow(body.rows[index] ?? body.insertRow(), source, "td"));
}

function tableBlock(view, table) {
  const from = view.posAtDOM(table.closest(".cm-block"));
  return findBlocks(view.state.doc).find((block) => block.from === from);
}

function cellLine(view, cell) {
  const { rowIndex } = cell.parentElement;
  const first = view.state.doc.lineAt(tableBlock(view, cell).from).number;
  return view.state.doc.line(first + (rowIndex && rowIndex + 1));
}

function saveCell(view, cell) {
  const line = cellLine(view, cell);
  const insert = setCell(line.text, cell.cellIndex, cellText(cell));
  if (insert !== line.text) view.dispatch({ changes: { from: line.from, to: line.to, insert } });
}

function focusCell(cell) {
  cell.focus();
  getSelection().selectAllChildren(cell);
}

function moveCell(view, cell, step) {
  const table = cell.closest("table");
  const cells = () => [...table.querySelectorAll("th, td")];
  const target = cells().indexOf(cell) + step;
  if (target >= cells().length) {
    const insert = `\n|${"  |".repeat(cell.parentElement.cells.length)}`;
    view.dispatch({ changes: { from: tableBlock(view, table).to, insert } });
  }
  if (target >= 0) focusCell(cells()[target]);
}

function editTableSource(view, table) {
  const line = cellLine(view, focusedCell(table) ?? table.querySelector("th"));
  view.dispatch({ selection: { anchor: line.to - 1 }, effects: setFocused.of(true) });
  view.focus();
}

function bindTable(view, table, hooks) {
  table.addEventListener("mousedown", (event) => {
    const link = event.target.closest(".cm-wikilink");
    if (link && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      return hooks.onOpenLink(link.dataset.title);
    }
    const cell = event.target.closest("th, td");
    if (!cell || cell === document.activeElement || cellText(cell) === cell.dataset.source) return;
    // The click would land in text that the focus replaces with its Markdown.
    event.preventDefault();
    cell.focus();
  });
  table.addEventListener("focusin", (event) => {
    showSource(event.target);
    view.requestMeasure();
  });
  table.addEventListener("focusout", (event) => {
    showRendered(event.target, hooks.isResolved);
    view.requestMeasure();
  });
  table.addEventListener("input", (event) => saveCell(view, event.target));
  table.addEventListener("paste", (event) => {
    event.preventDefault();
    document.execCommand("insertText", false, event.clipboardData.getData("text/plain").replace(/\s+/g, " ").trim());
  });
  table.addEventListener("keydown", (event) => {
    // WebKit sends the Enter that ends a composition with isComposing already false.
    if (event.isComposing || event.keyCode === 229) return;
    const cell = event.target;
    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      moveCell(view, cell, event.key === "Enter" ? cell.parentElement.cells.length : event.shiftKey ? -1 : 1);
    } else if (event.key === "Escape") {
      event.stopPropagation();
      cell.blur();
    } else if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "z") {
      event.preventDefault();
      const at = cellLine(view, cell).from;
      // On its own, an undo scrolls to the editor's cursor: far from the table, CodeMirror would take the table out of the page.
      const dispatch = (tr) => view.dispatch([tr, tr.state.update({ effects: EditorView.scrollIntoView(tr.changes.mapPos(at)) })]);
      (event.shiftKey ? redo : undo)({ state: view.state, dispatch });
      if (cell.isConnected) return;
      if (table.isConnected) focusCell([...table.querySelectorAll("th, td")].at(-1));
      else view.focus();
    }
  });
}

// Fenced ```mermaid and ```drawing blocks, rendered as widgets by the host app, and tables.
function findBlocks(doc) {
  const blocks = [];
  for (let n = 1; n <= doc.lines; n++) {
    const line = doc.line(n);
    const open = FENCE_OPEN.exec(line.text);
    if (!open && /^\s*```/.test(line.text)) {
      while (n < doc.lines && !FENCE_CLOSE.test(doc.line(n + 1).text)) n++;
      n++;
      continue;
    }
    if (TABLE_ROW.test(line.text) && n < doc.lines && TABLE_RULE.test(doc.line(n + 1).text)) {
      n++;
      while (n < doc.lines && TABLE_ROW.test(doc.line(n + 1).text)) n++;
      const { to } = doc.line(n);
      blocks.push({ kind: "table", from: line.from, to, content: doc.sliceString(line.from, to) });
      continue;
    }
    if (!open) continue;
    for (let m = n + 1; m <= doc.lines; m++) {
      const end = doc.line(m);
      if (!FENCE_CLOSE.test(end.text)) continue;
      const start = Math.min(line.to + 1, end.from);
      blocks.push({ kind: open[1], from: line.from, to: end.to, contentFrom: start, contentTo: end.from, content: doc.sliceString(start, end.from).replace(/\n$/, "") });
      n = m;
      break;
    }
  }
  return blocks;
}

/** CodeMirror measures a widget without its margins: the space around a block goes inside, or clicks below it land on a later line. */
function spaced(block) {
  const dom = document.createElement("div");
  dom.className = "cm-block-space";
  dom.append(block);
  return dom;
}

class BlockWidget extends WidgetType {
  constructor(block, hooks) {
    super();
    this.block = block;
    this.hooks = hooks;
    this.version = hooks.version();
  }
  eq(other) {
    return other.block.kind === this.block.kind && other.block.content === this.block.content && other.version === this.version;
  }
  toDOM(view) {
    const dom = document.createElement("div");
    dom.className = `cm-block cm-block-${this.block.kind}`;
    const body = document.createElement("div");
    body.className = "cm-block-body";
    const tools = document.createElement("div");
    tools.className = "cm-block-tools";
    dom.append(body, tools);
    const position = () => view.posAtDOM(dom);
    this.hooks.renderBlock(this.block, body, tools, position);
    dom.addEventListener("mousedown", (event) => {
      if (event.target.closest(".cm-block-tools")) return;
      event.preventDefault();
      if (this.hooks.onBlockClick?.(this.block, position())) return;
      const line = view.state.doc.lineAt(position());
      const target = line.number < view.state.doc.lines ? view.state.doc.line(line.number + 1).from : line.from;
      view.dispatch({ selection: { anchor: target } });
      view.focus();
    });
    return spaced(dom);
  }
  ignoreEvent() {
    return true;
  }
}

class TableWidget extends WidgetType {
  constructor(content, hooks) {
    super();
    this.content = content;
    this.hooks = hooks;
    this.links = linkStates(content, hooks.isResolved);
  }
  eq(other) {
    return other.content === this.content && other.links === this.links;
  }
  toDOM(view) {
    const dom = document.createElement("div");
    dom.className = "cm-block cm-block-table";
    const body = document.createElement("div");
    body.className = "cm-block-body";
    const table = document.createElement("table");
    table.createTHead().insertRow();
    table.createTBody();
    syncTable(table, this.content, this.hooks.isResolved);
    bindTable(view, table, this.hooks);
    body.append(table);
    const tools = document.createElement("div");
    tools.className = "cm-block-tools";
    const source = document.createElement("button");
    source.type = "button";
    source.className = "btn btn-secondary btn-sm";
    source.textContent = "Modifier en Markdown";
    source.addEventListener("mousedown", (event) => event.preventDefault());
    source.addEventListener("click", () => editTableSource(view, table));
    tools.append(source);
    dom.append(body, tools);
    return spaced(dom);
  }
  updateDOM(dom) {
    syncTable(dom.querySelector("table"), this.content, this.hooks.isResolved);
    return true;
  }
  ignoreEvent() {
    return true;
  }
}

/** Whether the cursor is where the user put it. A note opened by a link keeps the focus, but its cursor is only at the start. */
const editorFocused = StateField.define({
  create: () => false,
  update: (value, tr) =>
    tr.effects.reduce(
      (focused, effect) => (effect.is(setFocused) ? effect.value : focused),
      value || ["select", "input", "delete"].some((event) => tr.isUserEvent(event)),
    ),
  provide: () => EditorView.focusChangeEffect.of((_state, focused) => setFocused.of(focused)),
});

function blockField(hooks) {
  const build = (state) => {
    const head = state.selection.main.head;
    const marks = [];
    for (const block of findBlocks(state.doc)) {
      const table = block.kind === "table";
      const inside = head >= block.from && head <= block.to && (!table || state.field(editorFocused));
      const widget = table ? new TableWidget(block.content, hooks) : new BlockWidget(block, hooks);
      if (!inside) marks.push(Decoration.replace({ widget, block: true }).range(block.from, block.to));
      else if (block.kind === "mermaid") marks.push(Decoration.widget({ widget, block: true, side: 1 }).range(block.to));
    }
    for (const { from, to } of findGalleries(state.doc, hooks.showsImage)) {
      const widget = new GalleryWidget(state.sliceDoc(from, to), hooks);
      // While its Markdown is edited, the gallery stays under it.
      if (state.field(editorFocused) && cursorTouches(state, from, to)) marks.push(Decoration.widget({ widget, block: true, side: 1 }).range(to));
      else marks.push(Decoration.replace({ widget, block: true }).range(from, to));
    }
    return Decoration.set(marks, true);
  };
  return StateField.define({
    create: build,
    update: (value, tr) => (tr.docChanged || tr.selection || tr.effects.some((e) => e.is(refreshBlocks) || e.is(refreshLinks) || e.is(setFocused)) ? build(tr.state) : value),
    provide: (field) => EditorView.decorations.from(field),
  });
}

function spriteIcon(name) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  return svg;
}

// Code blocks only: the font guesses badly on the lone words of inline code.
const blockCode = Tag.define(t.monospace);

const highlight = HighlightStyle.define([
  { tag: t.heading1, fontFamily: "var(--font-serif)", fontSize: "1.65em", fontWeight: "500", letterSpacing: "-0.015em" },
  { tag: t.heading2, fontFamily: "var(--font-serif)", fontSize: "1.35em", fontWeight: "500", letterSpacing: "-0.01em" },
  { tag: t.heading3, fontSize: "1.12em", fontWeight: "600" },
  { tag: [t.heading4, t.heading5, t.heading6], fontWeight: "600" },
  { tag: t.processingInstruction, color: "var(--text-muted)" },
  { tag: t.strong, fontWeight: "600", color: "var(--text)" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through", color: "var(--text-muted)" },
  { tag: [t.link, t.url], color: "var(--accent)" },
  {
    tag: t.monospace,
    fontFamily: "var(--font-mono)",
    fontSize: "0.9em",
    backgroundColor: "var(--surface-sunken)",
    borderRadius: "var(--radius-xs)",
    padding: "1px 4px",
  },
  { tag: blockCode, class: "cm-code-text" },
  { tag: t.quote, color: "var(--text-secondary)" },
  { tag: t.contentSeparator, color: "var(--text-muted)" },
]);

const theme = EditorView.theme({
  "&": { color: "var(--text-body)", backgroundColor: "transparent", fontSize: "var(--text-note)", letterSpacing: "-0.011em" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--font-sans)", lineHeight: "1.7", overflow: "visible" },
  ".cm-content": { padding: "0", minHeight: "50vh", caretColor: "var(--accent)" },
  ".cm-line": { padding: "0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--accent)", borderLeftWidth: "2px" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--accent-soft) !important",
  },
  ".cm-placeholder": { color: "var(--text-muted)" },
});

class TaskWidget extends WidgetType {
  constructor(checked) {
    super();
    this.checked = checked;
  }
  eq(other) {
    return other.checked === this.checked;
  }
  toDOM() {
    const box = document.createElement("span");
    box.className = this.checked ? "cm-task is-checked" : "cm-task";
    box.setAttribute("role", "checkbox");
    box.setAttribute("aria-checked", String(this.checked));
    return box;
  }
  ignoreEvent() {
    return false;
  }
}

class MentionChipWidget extends WidgetType {
  constructor({ connector, kind, title, url, from, to, createChip }) {
    super();
    this.connector = connector;
    this.kind = kind;
    this.title = title;
    this.url = url || null;
    this.from = from;
    this.to = to;
    this.createChip = createChip;
  }
  eq(other) {
    return (
      other.connector === this.connector &&
      other.kind === this.kind &&
      other.title === this.title &&
      other.url === this.url
    );
  }
  toDOM(view) {
    const chip = this.createChip({ connector: this.connector, kind: this.kind, title: this.title, url: this.url, editable: true });
    chip.addEventListener("mousedown", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const safeUrl = this.url && /^https?:\/\//i.test(this.url) ? this.url : null;
      if (safeUrl && !event.altKey) {
        window.open(safeUrl, "_blank", "noopener,noreferrer");
        return;
      }
      const pos = view.posAtDOM(chip);
      view.dispatch({ selection: { anchor: Math.min(pos + 1, view.state.doc.length) } });
      view.focus();
    });
    return chip;
  }
  ignoreEvent() {
    return true;
  }
}

class WebLinkWidget extends WidgetType {
  constructor({ url, label }, hooks) {
    super();
    this.url = url;
    this.label = label;
    this.hooks = hooks;
  }
  eq(other) {
    return other.url === this.url && other.label === this.label;
  }
  toDOM(view) {
    const chip = this.hooks.createWebLinkChip({ url: this.url, label: this.label, onResize: () => view.requestMeasure() });
    chip.addEventListener("mousedown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      if (!event.altKey) return this.hooks.onOpenWebLink(this.url);
      view.dispatch({ selection: { anchor: view.posAtDOM(chip) + 1 } });
      view.focus();
    });
    return chip;
  }
  ignoreEvent() {
    return true;
  }
}

/** An image that opens larger. `rangeAt` gives the part of the note where its Markdown is. */
function imageBox(view, { source, label, url }, hooks, rangeAt) {
  const dom = hooks.createImage({ url, label, onResize: () => view.requestMeasure() });
  const edit = () => {
    const { from, to } = rangeAt(view.posAtDOM(dom));
    const start = from + Math.max(0, view.state.sliceDoc(from, to).indexOf(source));
    view.dispatch({ selection: { anchor: start, head: start + source.length }, effects: setFocused.of(true) });
    view.focus();
  };
  dom.addEventListener("mousedown", (event) => event.button === 0 && event.preventDefault());
  dom.addEventListener("click", (event) => {
    const image = dom.querySelector("img");
    if (event.altKey || !image) edit();
    else if (image.naturalWidth) hooks.onOpenImage({ image, label, edit });
  });
  return dom;
}

class ImageWidget extends WidgetType {
  constructor(source, label, url, hooks) {
    super();
    this.source = source;
    this.label = label;
    this.url = url;
    this.hooks = hooks;
  }
  eq(other) {
    return other.source === this.source;
  }
  toDOM(view) {
    return imageBox(view, this, this.hooks, (pos) => view.state.doc.lineAt(pos));
  }
  ignoreEvent() {
    return true;
  }
}

class GalleryWidget extends WidgetType {
  constructor(content, hooks) {
    super();
    this.content = content;
    this.hooks = hooks;
  }
  eq(other) {
    return other.content === this.content;
  }
  toDOM(view) {
    const dom = document.createElement("div");
    dom.className = "cm-gallery";
    this.updateDOM(dom, view);
    return dom;
  }
  // The images already shown are kept: loading them all again at each key typed would be slow.
  updateDOM(dom, view) {
    const { showsImage } = this.hooks;
    const shown = [...dom.children];
    const range = (pos) => findGalleries(view.state.doc, showsImage).find(({ from, to }) => pos >= from && pos <= to);
    const boxes = [...this.content.matchAll(IMAGE)].map(([source, label, url]) => {
      const at = shown.findIndex((box) => box.dataset.source === source);
      if (at >= 0) return shown.splice(at, 1)[0];
      const box = imageBox(view, { source, label: label.trim(), url }, this.hooks, range);
      box.dataset.source = source;
      return box;
    });
    dom.replaceChildren(...boxes);
    return true;
  }
  ignoreEvent() {
    return true;
  }
}

class FileWidget extends WidgetType {
  constructor(name, id, hooks) {
    super();
    this.name = name;
    this.id = id;
    this.hooks = hooks;
  }
  eq(other) {
    return other.name === this.name && other.id === this.id;
  }
  toDOM(view) {
    const chip = this.hooks.createMentionChip({ connector: "local_files", kind: "file", title: this.name, editable: true });
    chip.classList.add("is-clickable");
    chip.title = `Enregistrer ${this.name} (⌥clic pour éditer)`;
    chip.addEventListener("mousedown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      if (!event.altKey) return this.hooks.onSaveFile(this.id, this.name);
      view.dispatch({ selection: { anchor: view.posAtDOM(chip) + 1 } });
      view.focus();
    });
    return chip;
  }
  ignoreEvent() {
    return true;
  }
}

class ReminderChipWidget extends WidgetType {
  constructor({ raw, inner, done, onClick, describe }) {
    super();
    this.raw = raw;
    this.inner = inner;
    this.done = done;
    this.onClick = onClick;
    this.describe = describe;
  }
  eq(other) {
    return other.raw === this.raw && other.done === this.done;
  }
  toDOM(view) {
    const info = this.describe(this.inner, this.done);
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = `cm-reminder is-${info.state}`;
    chip.title = info.tooltip || this.raw;
    chip.append(spriteIcon(info.recurrence ? "repeat" : "bell"));
    const span = document.createElement("span");
    span.textContent = info.label;
    chip.append(span);

    chip.addEventListener("mousedown", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const pos = view.posAtDOM(chip);
      const line = view.state.doc.lineAt(pos);
      const idx = line.text.indexOf(this.raw);
      const from = idx >= 0 ? line.from + idx : pos;
      const to = idx >= 0 ? from + this.raw.length : pos;
      if (event.altKey || !this.onClick) {
        view.dispatch({ selection: { anchor: Math.min(from + 1, view.state.doc.length) } });
        view.focus();
        return;
      }
      this.onClick({
        raw: this.raw,
        inner: this.inner,
        anchor: chip,
        replace: (nextTag) => {
          view.dispatch({
            changes: { from, to, insert: nextTag },
            selection: { anchor: from + nextTag.length },
          });
          view.focus();
        },
        remove: () => {
          const trimBefore = from > line.from && view.state.sliceDoc(from - 1, from) === " " ? from - 1 : from;
          view.dispatch({ changes: { from: trimBefore, to, insert: "" } });
          view.focus();
        },
        editRaw: () => {
          view.dispatch({ selection: { anchor: Math.min(from + 8, to) } });
          view.focus();
        },
      });
    });
    return chip;
  }
  ignoreEvent() {
    return true;
  }
}

function cursorTouches(state, from, to) {
  for (const range of state.selection.ranges) {
    if (range.from <= to && range.to >= from) return true;
  }
  return false;
}

/** Pop-ups stay between the note's header and the bar above the iPhone keyboard, which would cover them. */
function tooltipSpace() {
  const bar = document.querySelector("#mobile-editor-bar")?.getBoundingClientRect();
  if (!bar?.height) return { top: 0, left: 0, bottom: window.visualViewport.height, right: window.innerWidth };
  return { top: document.querySelector(".note-bar").getBoundingClientRect().bottom, left: 0, bottom: bar.top, right: window.innerWidth };
}

function fenceStateBefore(doc, pos) {
  let inFence = false;
  const targetLine = doc.lineAt(pos).number;
  for (let n = 1; n < targetLine; n++) {
    if (/^\s*```/.test(doc.line(n).text)) inFence = !inFence;
  }
  return inFence;
}

function buildDecorations(view, hooks) {
  const { isResolved, onReminderClick, describeReminder, createMentionChip } = hooks;
  const marks = [];
  const doc = view.state.doc;
  const hidden = Decoration.replace({});
  const editing = (from, to) => view.hasFocus && cursorTouches(view.state, from, to);
  const galleries = findGalleries(doc, hooks.showsImage);
  for (const { from, to } of view.visibleRanges) {
    let pos = from;
    let inFence = fenceStateBefore(doc, from);
    while (pos <= to) {
      const line = doc.lineAt(pos);
      const lineActive = editing(line.from, line.to);
      if (cursorTouches(view.state, line.from, line.to)) marks.push(Decoration.line({ class: "cm-active-line" }).range(line.from));
      if (/^\s*```/.test(line.text)) {
        inFence = !inFence;
        pos = line.to + 1;
        continue;
      }
      if (!inFence) {
        const occupied = [];
        const isFree = (a, b) => !occupied.some(([x, y]) => a < y && b > x);
        const claim = (a, b) => {
          if (!isFree(a, b)) return false;
          occupied.push([a, b]);
          return true;
        };

        const heading = HEADING_PREFIX.exec(line.text);
        if (heading) {
          const level = heading[1].length;
          if (level <= 3) marks.push(Decoration.line({ class: `cm-h${level}` }).range(line.from));
          if (!lineActive && claim(line.from, line.from + heading[0].length)) {
            marks.push(hidden.range(line.from, line.from + heading[0].length));
          }
        } else {
          const quote = QUOTE_PREFIX.exec(line.text);
          if (quote) {
            marks.push(Decoration.line({ class: "cm-quote-line" }).range(line.from));
            if (!lineActive && claim(line.from, line.from + quote[0].length)) {
              marks.push(hidden.range(line.from, line.from + quote[0].length));
            }
          }
        }

        const task = TASK.exec(line.text);
        const lineDone = Boolean(task && task[2] !== " ");
        if (task) {
          const start = line.from + task[1].length;
          if (claim(start, start + 3)) {
            marks.push(Decoration.replace({ widget: new TaskWidget(lineDone) }).range(start, start + 3));
          }
          if (lineDone) marks.push(Decoration.line({ class: "cm-task-done" }).range(line.from));
        }

        // Collect inline code spans so @rappel(...) inside `code` stays literal.
        const codeSpans = [];
        for (const cm of line.text.matchAll(/`[^`\n]+`/g)) {
          codeSpans.push([line.from + cm.index, line.from + cm.index + cm[0].length]);
        }
        const insideCode = (a, b) => codeSpans.some(([x, y]) => a >= x && b <= y);

        for (const match of line.text.matchAll(REMINDER_TAG)) {
          const start = line.from + match.index;
          const end = start + match[0].length;
          if (insideCode(start, end)) continue;
          if (editing(start, end)) continue;
          if (!claim(start, end)) continue;
          marks.push(
            Decoration.replace({
              widget: new ReminderChipWidget({
                raw: match[0],
                inner: match[1].trim(),
                done: lineDone,
                onClick: onReminderClick,
                describe: describeReminder,
              }),
            }).range(start, end),
          );
        }

        for (const match of line.text.matchAll(WIKI_LINK)) {
          const title = match[1].trim();
          const start = line.from + match.index;
          const end = start + match[0].length;
          marks.push(
            Decoration.mark({
              class: isResolved(title) ? "cm-wikilink" : "cm-wikilink is-missing",
              attributes: { "data-title": title },
            }).range(start, end),
          );
          if (claim(start, end) && !editing(start, end)) {
            const prefixLen = match[2] ? 2 + match[1].length + 1 : 2;
            marks.push(hidden.range(start, start + prefixLen));
            marks.push(hidden.range(end - 2, end));
          }
        }

        for (const match of line.text.matchAll(MENTION_LINK)) {
          const start = line.from + match.index;
          const end = start + match[0].length;
          if (editing(start, end)) continue;
          if (!claim(start, end)) continue;
          marks.push(
            Decoration.replace({
              widget: new MentionChipWidget({
                connector: match[1],
                kind: match[2],
                title: match[3].trim(),
                url: match[4],
                from: start,
                to: end,
                createChip: createMentionChip,
              }),
            }).range(start, end),
          );
        }

        for (const match of line.text.matchAll(MENTION_CODE)) {
          const start = line.from + match.index;
          const end = start + match[0].length;
          if (editing(start, end)) continue;
          if (!claim(start, end)) continue;
          marks.push(
            Decoration.replace({
              widget: new MentionChipWidget({
                connector: match[1],
                kind: match[2],
                title: match[3].trim(),
                url: null,
                from: start,
                to: end,
                createChip: createMentionChip,
              }),
            }).range(start, end),
          );
        }

        for (const match of line.text.matchAll(IMAGE)) {
          const start = line.from + match.index;
          const end = start + match[0].length;
          const imgUrl = match[2];
          if (hooks.showsImage(imgUrl)) {
            if (insideCode(start, end)) continue;
            if (galleries.some((gallery) => start >= gallery.from && end <= gallery.to)) {
              claim(start, end);
              continue;
            }
            const widget = new ImageWidget(match[0], match[1].trim(), imgUrl, hooks);
            // While its Markdown is edited, the image stays under it.
            if (editing(start, end)) marks.push(Decoration.widget({ widget, side: 1 }).range(end));
            else if (claim(start, end)) marks.push(Decoration.replace({ widget }).range(start, end));
            continue;
          }
          if (editing(start, end)) continue;
          if (!claim(start, end)) continue;
          const drive = /drive\.google\.com|googleusercontent\.com/i.test(imgUrl);
          if (!drive && /^https:/i.test(imgUrl)) {
            marks.push(Decoration.replace({ widget: new WebLinkWidget({ url: imgUrl, label: match[1].trim() }, hooks) }).range(start, end));
            continue;
          }
          const connector = drive ? "google_drive" : "local_files";
          marks.push(
            Decoration.replace({
              widget: new MentionChipWidget({
                connector,
                kind: "image",
                title: match[1].trim(),
                url: imgUrl,
                from: start,
                to: end,
                createChip: createMentionChip,
              }),
            }).range(start, end),
          );
        }

        for (const match of line.text.matchAll(ATTACHMENT_LINK)) {
          const start = line.from + match.index;
          const end = start + match[0].length;
          if (insideCode(start, end) || editing(start, end) || !claim(start, end)) continue;
          marks.push(Decoration.replace({ widget: new FileWidget(match[1].trim(), match[2], hooks) }).range(start, end));
        }

        const webLinks = [];
        for (const link of findWebLinks(line.text)) {
          const start = line.from + link.from;
          const end = line.from + link.to;
          if (insideCode(start, end) || editing(start, end) || !isFree(start, end)) continue;
          webLinks.push([start, end]);
          marks.push(Decoration.replace({ widget: new WebLinkWidget(link, hooks) }).range(start, end));
        }
        const cutsWebLink = (a, b) => webLinks.some(([x, y]) => a < y && b > x);

        for (const { regex, open, close } of INLINE_SYNTAX) {
          for (const match of line.text.matchAll(regex)) {
            const start = line.from + match.index;
            const end = start + match[0].length;
            if (editing(start, end)) continue;
            if (cutsWebLink(start, start + open) || cutsWebLink(end - close, end)) continue;
            if (!claim(start, end)) continue;
            marks.push(hidden.range(start, start + open));
            marks.push(hidden.range(end - close, end));
          }
        }
      }
      pos = line.to + 1;
    }
  }
  return Decoration.set(marks, true);
}

function decorations(hooks) {
  return ViewPlugin.fromClass(
    class {
      constructor(view) {
        this.decorations = buildDecorations(view, hooks);
      }
      update(update) {
        const forced = update.transactions.some((tr) => tr.effects.some((e) => e.is(refreshLinks)));
        if (update.docChanged || update.viewportChanged || update.selectionSet || update.focusChanged || forced) {
          this.decorations = buildDecorations(update.view, hooks);
        }
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );
}

function toggleTask(view, pos) {
  const line = view.state.doc.lineAt(pos);
  const task = TASK.exec(line.text);
  if (!task) return false;
  const at = line.from + task[1].length + 1;
  view.dispatch({ changes: { from: at, to: at + 1, insert: task[2] === " " ? "x" : " " } });
  return true;
}

function wrap(view, marker) {
  view.dispatch(
    view.state.changeByRange((range) => {
      const text = view.state.sliceDoc(range.from, range.to);
      const wrapped = text.startsWith(marker) && text.endsWith(marker) && text.length >= marker.length * 2;
      const insert = wrapped ? text.slice(marker.length, text.length - marker.length) : marker + text + marker;
      const from = range.from;
      const offset = wrapped ? 0 : marker.length;
      return {
        changes: { from, to: range.to, insert },
        range: range.empty
          ? EditorSelection.cursor(from + offset)
          : EditorSelection.range(from, from + insert.length),
      };
    }),
  );
  view.focus();
  return true;
}

function insertLink(view) {
  const range = view.state.selection.main;
  const text = view.state.sliceDoc(range.from, range.to) || "texte";
  const insert = `[${text}](https://)`;
  const urlStart = range.from + text.length + 3;
  view.dispatch({
    changes: { from: range.from, to: range.to, insert },
    selection: EditorSelection.range(urlStart, urlStart + 8),
  });
  view.focus();
  return true;
}

function prefixLines(view, prefix) {
  const { state } = view;
  const changes = [];
  const seen = new Set();
  for (const range of state.selection.ranges) {
    for (let pos = range.from; pos <= range.to; ) {
      const line = state.doc.lineAt(pos);
      if (!seen.has(line.number)) {
        seen.add(line.number);
        const existing = /^(#{1,6} |> |[-*+] \[[ xX]\] |[-*+] |\d+\. )/.exec(line.text);
        const current = existing ? existing[1] : "";
        const insert = current === prefix ? "" : prefix;
        changes.push({ from: line.from, to: line.from + current.length, insert });
      }
      pos = line.to + 1;
    }
  }
  view.dispatch({ changes });
  view.focus();
  return true;
}

const SLASH = [
  { label: "Titre 1", detail: "#", insert: "# " },
  { label: "Titre 2", detail: "##", insert: "## " },
  { label: "Titre 3", detail: "###", insert: "### " },
  { label: "Liste", detail: "-", insert: "- " },
  { label: "Liste numérotée", detail: "1.", insert: "1. " },
  { label: "Liste à cocher", detail: "- [ ]", insert: "- [ ] " },
  { label: "Citation", detail: ">", insert: "> " },
  { label: "Bloc de code", detail: "```", insert: "```\n\n```", cursor: 4 },
  { label: "Séparateur", detail: "---", insert: "---\n" },
  { label: "Tableau", detail: "| |", insert: "| Colonne | Colonne |\n| --- | --- |\n|  |  |\n", then: enterTable },
];

function enterTable(view, pos) {
  const { from } = view.state.doc.lineAt(pos);
  const table = [...view.contentDOM.querySelectorAll(".cm-block-table")].find((dom) => view.posAtDOM(dom) === from);
  if (table) focusCell(table.querySelector("th"));
}

function slashSource(extra) {
  return (context) => slashCompletions(context, extra);
}

function slashCompletions(context, extra) {
  const match = context.matchBefore(/^\s*\/[A-Za-zÀ-ÿ0-9 ]*$/);
  if (!match) return null;
  const slash = match.from + match.text.indexOf("/");
  const query = match.text.slice(match.text.indexOf("/") + 1).toLowerCase();
  if (query.includes("  ")) return null;
  return {
    from: slash,
    filter: false,
    options: [...SLASH, ...extra].filter((item) => item.label.toLowerCase().includes(query.trim())).map((item) => ({
      label: item.label,
      detail: item.detail,
      type: "keyword",
      apply: (view, _completion, from, to) => {
        if (item.run) {
          view.dispatch({ changes: { from, to, insert: "" } });
          return item.run(from);
        }
        const cursor = from + (item.cursor ?? item.insert.length);
        view.dispatch({ changes: { from, to, insert: item.insert }, selection: { anchor: cursor } });
        item.then?.(view, from);
      },
    })),
  };
}

function wikiSource(getNoteTitles) {
  return (context) => {
    const match = context.matchBefore(/\[\[[^\[\]\n]*$/);
    if (!match) return null;
    const query = match.text.slice(2);
    const from = match.from + 2;
    const titles = getNoteTitles().filter(Boolean);
    const lower = query.trim().toLowerCase();
    const options = titles
      .filter((title) => title.toLowerCase().includes(lower))
      .slice(0, 30)
      .map((title) => ({ label: title, type: "text" }));
    if (lower && !titles.some((title) => title.toLowerCase() === lower)) {
      options.push({ label: query.trim(), detail: "Nouvelle note", type: "keyword" });
    }
    return {
      from,
      filter: false,
      options: options.map((option) => ({
        ...option,
        apply: (view, _completion, start, end) => {
          const closing = view.state.sliceDoc(end, end + 2) === "]]" ? "" : "]]";
          const insert = option.label + closing;
          view.dispatch({ changes: { from: start, to: end, insert }, selection: { anchor: start + option.label.length + 2 } });
        },
      })),
    };
  };
}

/** Text copied from an office app comes with a picture of itself: the text wins. */
function takeFiles(data, pos, onFiles) {
  const files = [...(data?.files ?? [])];
  if (!files.length || (data.types.includes("text/html") && data.getData("text/plain").trim())) return false;
  onFiles(files, pos);
  return true;
}

function selectionToolbar(buttons) {
  return StateField.define({
    create: () => null,
    update(value, tr) {
      const range = tr.state.selection.main;
      if (range.empty || tr.state.selection.ranges.length > 1) return null;
      return {
        pos: range.from,
        end: range.to,
        above: true,
        arrow: false,
        create: (view) => {
          const dom = document.createElement("div");
          dom.className = "cm-format-bar";
          for (const button of buttons) {
            const el = document.createElement("button");
            el.type = "button";
            el.className = "cm-format-btn";
            el.title = button.title;
            el.setAttribute("aria-label", button.title);
            el.append(spriteIcon(button.icon));
            el.addEventListener("mousedown", (event) => {
              event.preventDefault();
              button.run(view);
            });
            dom.append(el);
          }
          return { dom };
        },
      };
    },
    provide: (field) => showTooltip.from(field),
  });
}

function wrapWiki(view) {
  view.dispatch(
    view.state.changeByRange((range) => {
      const text = view.state.sliceDoc(range.from, range.to);
      const insert = `[[${text}]]`;
      return {
        changes: { from: range.from, to: range.to, insert },
        range: EditorSelection.cursor(range.from + insert.length),
      };
    }),
  );
  view.focus();
  return true;
}

const FORMAT_BUTTONS = [
  { icon: "bold", title: "Gras (⌘B)", run: (view) => wrap(view, "**") },
  { icon: "italic", title: "Italique (⌘I)", run: (view) => wrap(view, "*") },
  { icon: "strikethrough", title: "Barré", run: (view) => wrap(view, "~~") },
  { icon: "code", title: "Code", run: (view) => wrap(view, "`") },
  { icon: "link", title: "Lien (⌘⇧K)", run: insertLink },
  { icon: "brackets", title: "Lien vers une note", run: wrapWiki },
  { icon: "quote", title: "Citation", run: (view) => prefixLines(view, "> ") },
  { icon: "heading", title: "Titre", run: (view) => prefixLines(view, "## ") },
];


const MENTION_CONN_LABELS = {
  github: "GitHub",
  gitlab: "GitLab",
  git_local: "Git Local",
  google_drive: "Google Drive",
  notion: "Notion",
  linear: "Linear",
  jira: "Jira",
  local_files: "Fichiers locaux",
};

const MENTION_KIND_LABELS = {
  repo: "dépôt",
  project: "projet",
  branch: "branche",
  commit: "commit",
  pr: "PR",
  issue: "issue",
  doc: "doc",
  image: "image",
  file: "fichier",
};

function mentionSource(searchResources, completeReminder, onOpenReminderPicker) {
  return async (context) => {
    const match = context.matchBefore(/(?:^|\s)@(?:(?:rappel|remind|reminder)(?:\s+[^\n@]*)?|[^\s@]*)$/);
    if (!match) return null;
    const atOffset = match.text.lastIndexOf("@");
    const from = match.from + atOffset;
    const raw = match.text.slice(atOffset + 1);

    const reminderOptions = [];
    for (const item of completeReminder(raw)) {
      reminderOptions.push({
        label: item.label,
        detail: item.detail,
        type: "keyword",
        apply: (view, _completion, start, end) => {
          if (item.pick) {
            view.dispatch({ changes: { from: start, to: end, insert: "" } });
            onOpenReminderPicker?.(start);
            return;
          }
          const insert = `${item.insert} `;
          view.dispatch({
            changes: { from: start, to: end, insert },
            selection: { anchor: start + insert.length },
          });
        },
      });
    }

    const isExplicitReminder = /^(?:rappel|remind|reminder)(?:\s|$)/i.test(raw);
    let resources = [];
    if (!isExplicitReminder) {
      let kind = null;
      let query = raw;
      const colon = raw.indexOf(":");
      if (colon > 0) {
        const k = raw.slice(0, colon).toLowerCase();
        if (["commit", "branch", "repo", "project", "pr", "issue", "doc", "image", "file"].includes(k)) {
          kind = k;
          query = raw.slice(colon + 1);
        }
      }
      try {
        resources = (await searchResources(query, kind)) || [];
      } catch {
        resources = [];
      }
    }

    const resourceOptions = resources.slice(0, 12).map((res) => ({
      label: res.title,
      detail: `${MENTION_CONN_LABELS[res.connector] ?? res.connector} · ${MENTION_KIND_LABELS[res.kind] ?? res.kind}`,
      type: "variable",
      apply: (view, _completion, start, end) => {
        const insert = `${res.markdown} `;
        view.dispatch({ changes: { from: start, to: end, insert }, selection: { anchor: start + insert.length } });
      },
    }));

    const options = [...reminderOptions, ...resourceOptions];
    if (!options.length) return null;
    return {
      from,
      filter: false,
      options,
    };
  };
}

export function create(parent, options = {}) {
  const {
    doc = "",
    onChange = () => {},
    onOpenLink = () => {},
    onHoverLink = () => {},
    onReminderClick = null,
    onOpenReminderPicker = null,
    getNoteTitles = () => [],
    searchResources = async () => [],
    isResolved = () => true,
    placeholderText = "",
    extraSlash = [],
    renderBlock = () => {},
    onBlockClick = () => false,
    blockVersion = () => 0,
    createMentionChip,
    createWebLinkChip,
    onOpenWebLink,
    showsImage = () => false,
    createImage,
    onOpenImage,
    onSaveFile,
    onFiles = () => {},
    describeReminder,
    completeReminder,
  } = options;
  const hooks = { renderBlock, onBlockClick, onOpenLink, isResolved, onReminderClick, describeReminder, createMentionChip, createWebLinkChip, onOpenWebLink, showsImage, createImage, onOpenImage, onSaveFile, version: blockVersion };

  const extensions = () => [
    history(),
    drawSelection(),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({ spellcheck: "true", autocorrect: "on", autocapitalize: "sentences" }),
    closeBrackets(),
    markdown({ base: markdownLanguage, extensions: { props: [styleTags({ CodeText: blockCode })] } }),
    syntaxHighlighting(highlight),
    theme,
    placeholder(placeholderText),
    decorations(hooks),
    editorFocused,
    blockField(hooks),
    // An edit in a table cell leaves the editor's own cursor elsewhere in the note: do not scroll to it.
    EditorView.scrollHandler.of((view) => Boolean(focusedCell(view.contentDOM))),
    selectionToolbar(FORMAT_BUTTONS),
    tooltips({ tooltipSpace }),
    autocompletion({
      override: [
        slashSource(extraSlash),
        wikiSource(getNoteTitles),
        mentionSource(searchResources, completeReminder, onOpenReminderPicker),
      ],
      icons: false,
      closeOnBlur: true,
    }),
    keymap.of([
      { key: "Mod-b", run: (view) => wrap(view, "**") },
      { key: "Mod-i", run: (view) => wrap(view, "*") },
      { key: "Mod-Shift-k", run: insertLink },
      { key: "Mod-Shift-7", run: (view) => prefixLines(view, "1. ") },
      { key: "Mod-Shift-8", run: (view) => prefixLines(view, "- ") },
      { key: "Mod-Shift-9", run: (view) => prefixLines(view, "- [ ] ") },
      { key: "Mod-Enter", run: (view) => toggleTask(view, view.state.selection.main.head) },
      { key: "Tab", run: indentMore, shift: indentLess },
      ...completionKeymap,
      ...historyKeymap,
      ...defaultKeymap,
    ]),
    EditorView.updateListener.of((update) => {
      if (update.docChanged) onChange(update.state.doc.toString());
      if (focusedCell(update.view.contentDOM)) return;
      if ((update.selectionSet || update.docChanged) && document.body.classList.contains("focus-mode")) {
        const scroller = update.view.dom.closest(".note-scroll");
        if (scroller) {
          requestAnimationFrame(() => {
            const coords = update.view.coordsAtPos(update.state.selection.main.head);
            if (!coords) return;
            const rect = scroller.getBoundingClientRect();
            const delta = coords.top - (rect.top + rect.height * 0.45);
            if (Math.abs(delta) > 24) {
              const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
              scroller.scrollBy({ top: delta, behavior: reduced ? "auto" : "smooth" });
            }
          });
        }
      }
      if (!update.docChanged) return;
      const head = update.state.selection.main.head;
      const line = update.state.doc.lineAt(head);
      const before = line.text.slice(0, head - line.from);
      // Dispatching from inside an update listener is not allowed, so defer it.
      if (before.endsWith("[[") || /^\s*\/$/.test(before) || /(?:^|\s)@$/.test(before)) {
        setTimeout(() => startCompletion(update.view));
      }
    }),
    EditorView.domEventHandlers({
      paste: (event, view) => takeFiles(event.clipboardData, view.state.selection.main.head, onFiles),
      drop: (event, view) =>
        takeFiles(event.dataTransfer, view.posAtCoords({ x: event.clientX, y: event.clientY }) ?? view.state.doc.length, onFiles),
      mousedown(event, view) {
        const task = event.target.closest(".cm-task");
        if (task) {
          event.preventDefault();
          return toggleTask(view, view.posAtDOM(task));
        }
        const link = event.target.closest(".cm-wikilink");
        if (link && (event.metaKey || event.ctrlKey)) {
          event.preventDefault();
          onOpenLink(link.dataset.title);
          return true;
        }
        return false;
      },
      mouseover(event) {
        const link = event.target.closest(".cm-wikilink");
        onHoverLink(link ? link.dataset.title : null, link);
        return false;
      },
    }),
  ];

  const view = new EditorView({ parent, state: EditorState.create({ doc, extensions: extensions() }) });

  return {
    view,
    getDoc: () => view.state.doc.toString(),
    setDoc(text) {
      view.setState(EditorState.create({ doc: text, extensions: extensions() }));
    },
    focus(atStart = false) {
      view.focus();
      if (atStart) view.dispatch({ selection: { anchor: 0 } });
    },
    refreshLinks() {
      view.dispatch({ effects: refreshLinks.of(null) });
    },
    refreshBlocks() {
      view.dispatch({ effects: refreshBlocks.of(null) });
    },
    blockAt(pos) {
      return findBlocks(view.state.doc).find((b) => pos >= b.from && pos <= b.to) ?? null;
    },
    replaceBlock(pos, content) {
      const block = findBlocks(view.state.doc).find((b) => pos >= b.from && pos <= b.to);
      if (!block) return false;
      view.dispatch({ changes: { from: block.contentFrom, to: block.contentTo, insert: `${content}\n` } });
      return true;
    },
    insertBlock(kind, content, at = view.state.selection.main.head) {
      const line = view.state.doc.lineAt(at);
      const before = line.text.trim() ? "\n" : "";
      const insertAt = line.text.trim() ? line.to : line.from;
      const text = `${before}\`\`\`${kind}\n${content}\n\`\`\`\n`;
      view.dispatch({ changes: { from: insertAt, to: insertAt, insert: text }, selection: { anchor: insertAt + text.length } });
      view.focus();
    },
    replaceAll(text) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    },
    insertText(text, at = view.state.selection.main.head) {
      const pos = Math.max(0, Math.min(at, view.state.doc.length));
      view.dispatch({ changes: { from: pos, to: pos, insert: text }, selection: { anchor: pos + text.length } });
      view.focus();
    },
    scrollToLine(lineIndex) {
      const n = Math.max(1, Math.min(Number(lineIndex) + 1, view.state.doc.lines));
      const line = view.state.doc.line(n);
      view.dispatch({
        selection: { anchor: line.from },
        effects: EditorView.scrollIntoView(line.from, { y: "center" }),
      });
      view.focus();
    },
  };
}
