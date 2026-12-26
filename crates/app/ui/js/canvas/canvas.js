import { call } from "../core/backend.js";
import { $, SVG_NS, el, icon } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { UNTITLED, boardName, state } from "../core/state.js";
import { normalize, plainText } from "../core/text.js";
import { drawingSvg, getDrawing, onDrawingClosed } from "../diagrams/drawings.js";
import { onDiagramTheme, renderMermaid } from "../diagrams/mermaid.js";
import { applyCanvasView, drawMinimap, fitCanvas } from "./view.js";

export const CARD_W = 240;
export const CARD_H = 150;
export const SECTION_W = 520;
export const SECTION_H = 340;
const SNAP = 8;
export const MIN_SIZE = { note: [160, 96], board: [160, 80], section: [220, 140], drawing: [160, 120] };
const drawingTitles = new Map();

export const canvas = {
  boardId: null,
  nodes: [],
  items: new Map(),
  edges: [],
  suggestions: [],
  showAi: true,
  views: {},
  selected: null,
};

export const snap = (v) => Math.round(v / SNAP) * SNAP;
export const canvasView = () => (canvas.views[canvas.boardId] ??= { x: 40, y: 40, zoom: 1, fitted: false });

export async function openCanvas(boardId) {
  canvas.boardId = boardId;
  canvas.selected = null;
  $("#canvas-title").textContent = boardName(boardId) ?? "";
  document
    .querySelectorAll("#canvas-layout-toggle button")
    .forEach((b) => b.classList.toggle("is-active", b.dataset.layout === "canvas"));
  $("#canvas-ai").classList.toggle("is-active", canvas.showAi);
  await reloadCanvas();
  const view = canvasView();
  if (!view.fitted) {
    view.fitted = true;
    fitCanvas();
  }
}

export async function reloadCanvas() {
  const boardId = canvas.boardId;
  const [items, nodes, edges, suggestions] = await Promise.all([
    call("list_items", { boardId }),
    call("list_board_nodes", { boardId }),
    call("board_edges", { boardId }),
    canvas.showAi ? call("board_suggestions", { boardId }) : Promise.resolve([]),
  ]);
  if (canvas.boardId !== boardId) return;
  canvas.items = new Map(items.map((item) => [item.id, item]));
  canvas.edges = edges;
  canvas.suggestions = suggestions;

  const stale = nodes.filter((n) => n.kind === "note" && !canvas.items.has(n.ref_id));
  for (const node of stale) await call("delete_board_node", { id: node.id });
  canvas.nodes = nodes.filter((n) => !stale.includes(n));

  const placed = new Set(canvas.nodes.filter((n) => n.kind === "note").map((n) => n.ref_id));
  const missing = items.filter((item) => !placed.has(item.id));
  const bottom = canvas.nodes.reduce((max, n) => Math.max(max, n.y + n.h), 0);
  for (const [index, item] of missing.entries()) {
    const node = {
      id: crypto.randomUUID(),
      board_id: boardId,
      kind: "note",
      ref_id: item.id,
      title: null,
      x: (index % 4) * (CARD_W + 32),
      y: (bottom ? bottom + 48 : 0) + Math.floor(index / 4) * (CARD_H + 32),
      w: CARD_W,
      h: CARD_H,
    };
    await call("save_board_node", { node });
    canvas.nodes.push(node);
  }
  renderCanvas();
}

export function nodeTitle(node) {
  if (node.kind === "note") return canvas.items.get(node.ref_id)?.title || UNTITLED;
  if (node.kind === "board") return boardName(node.ref_id) ?? "Board supprimé";
  if (node.kind === "drawing") return drawingTitles.get(node.ref_id) || "Dessin";
  return node.title || "Section";
}

export function renderCanvas() {
  const world = $("#canvas-world");
  const links = $("#canvas-links");
  world.replaceChildren(links);
  const order = { section: 0, board: 1, note: 2 };
  for (const node of [...canvas.nodes].sort((a, b) => order[a.kind] - order[b.kind])) {
    world.append(nodeElement(node));
  }
  renderLinks();
  applyCanvasView();
}

function nodeElement(node) {
  const classes = ["canvas-node", `is-${node.kind}`, canvas.selected === node.id && "is-selected"];
  const element = el("div", {
    class: classes.filter(Boolean).join(" "),
    "data-id": node.id,
    style: `left:${node.x}px;top:${node.y}px;width:${node.w}px;height:${node.h}px`,
  });
  if (node.kind === "section") {
    element.append(el("div", { class: "canvas-section-title", text: nodeTitle(node) }));
  } else if (node.kind === "board") {
    const board = state.boards.find((b) => b.id === node.ref_id);
    element.append(
      el("div", { class: "canvas-node-kind" }, icon("layers"), "Sous-board"),
      el("div", { class: "canvas-node-title", text: nodeTitle(node) }),
      el("div", { class: "canvas-node-body", text: board ? `${board.item_count} note${board.item_count > 1 ? "s" : ""}` : "" }),
    );
  } else if (node.kind === "drawing") {
    const visual = el("div", { class: "canvas-node-visual drawing-svg" });
    const title = el("div", { class: "canvas-node-title", text: nodeTitle(node) });
    element.append(el("div", { class: "canvas-node-kind" }, icon("pen-tool"), "Dessin"), title, visual);
    getDrawing(node.ref_id).then((drawing) => {
      if (!drawing) return;
      drawingTitles.set(node.ref_id, drawing.title);
      title.textContent = drawing.title;
      if (drawing.svg) visual.replaceChildren(drawingSvg(drawing.svg));
      else visual.replaceChildren(el("span", { class: "cm-block-placeholder", text: state.platform?.mobile ? "Touche deux fois pour dessiner" : "Double-clic pour dessiner" }));
    });
  } else {
    const item = canvas.items.get(node.ref_id);
    const diagram = /```mermaid\n([\s\S]*?)\n?```/.exec(item?.body ?? "");
    element.append(el("div", { class: "canvas-node-title", text: nodeTitle(node) }));
    if (diagram) {
      const visual = el("div", { class: "canvas-node-visual" });
      element.append(visual);
      renderMermaid(diagram[1]).then(
        (svg) => (visual.innerHTML = svg),
        () => visual.replaceChildren(el("span", { class: "cm-block-placeholder", text: "Diagramme invalide" })),
      );
    } else {
      element.append(el("div", { class: "canvas-node-body", text: plainText(item?.body ?? "").slice(0, 400) }));
    }
  }
  if (node.kind !== "section") {
    for (const side of ["top", "right", "bottom", "left"]) {
      element.append(el("span", { class: `canvas-anchor is-${side}`, "aria-hidden": "true" }));
    }
  }
  element.append(el("div", { class: "canvas-resize", "data-resize": "1" }));
  return element;
}

function noteNodeFor(itemId) {
  return canvas.nodes.find((n) => n.kind === "note" && n.ref_id === itemId);
}

export function canvasLinks() {
  const lines = [];
  const seen = new Set();
  const add = (a, b, kind, extra = {}) => {
    const key = [a.id, b.id].sort().join(":");
    if (a === b || seen.has(key)) return;
    seen.add(key);
    lines.push({ a, b, kind, ...extra });
  };
  for (const node of canvas.nodes.filter((n) => n.kind === "note")) {
    const body = canvas.items.get(node.ref_id)?.body ?? "";
    for (const match of body.matchAll(/\[\[([^\[\]\n|]+)(\|[^\[\]\n]+)?\]\]/g)) {
      const target = [...canvas.items.values()].find((i) => normalize(i.title) === normalize(match[1]));
      const other = target && noteNodeFor(target.id);
      if (other) add(node, other, "wiki");
    }
  }
  for (const [source, target] of canvas.edges) {
    const a = noteNodeFor(source);
    const b = noteNodeFor(target);
    if (a && b) add(a, b, "manual");
  }
  if (canvas.showAi) {
    for (const suggestion of canvas.suggestions) {
      const a = noteNodeFor(suggestion.a);
      const b = noteNodeFor(suggestion.b);
      if (a && b) add(a, b, "ai", { suggestion });
    }
  }
  return lines;
}

export function edgeCurve(a, b) {
  const ax = a.x + a.w / 2;
  const ay = a.y + a.h / 2;
  const bx = b.x + b.w / 2;
  const by = b.y + b.h / 2;
  const dx = bx - ax;
  const dy = by - ay;
  if (Math.abs(dx) >= Math.abs(dy)) {
    const dir = dx >= 0 ? 1 : -1;
    const x1 = dir > 0 ? a.x + a.w : a.x;
    const y1 = ay;
    const x2 = dir > 0 ? b.x : b.x + b.w;
    const y2 = by;
    const curve = Math.max(36, Math.min(140, Math.abs(x2 - x1) * 0.45));
    return { x1, y1, cx1: x1 + dir * curve, cy1: y1, cx2: x2 - dir * curve, cy2: y2, x2, y2 };
  }
  const dir = dy >= 0 ? 1 : -1;
  const x1 = ax;
  const y1 = dir > 0 ? a.y + a.h : a.y;
  const x2 = bx;
  const y2 = dir > 0 ? b.y : b.y + b.h;
  const curve = Math.max(36, Math.min(140, Math.abs(y2 - y1) * 0.45));
  return { x1, y1, cx1: x1, cy1: y1 + dir * curve, cx2: x2, cy2: y2 - dir * curve, x2, y2 };
}

export function renderLinks() {
  const svg = $("#canvas-links");
  svg.replaceChildren(
    ...canvasLinks().map(({ a, b, kind, suggestion }) => {
      const c = edgeCurve(a, b);
      const path = document.createElementNS(SVG_NS, "path");
      path.setAttribute("d", `M ${c.x1} ${c.y1} C ${c.cx1} ${c.cy1}, ${c.cx2} ${c.cy2}, ${c.x2} ${c.y2}`);
      path.setAttribute("class", kind === "wiki" ? "is-wiki" : kind === "ai" ? "is-ai" : "");
      if (suggestion) {
        const title = document.createElementNS(SVG_NS, "title");
        title.textContent = `Lien proposé par l'IA (${Math.round(suggestion.score * 100)} %)`;
        path.append(title);
        path.addEventListener("click", (event) => {
          event.stopPropagation();
          openMenu(
            path,
            [
              { value: "link", label: "Lier ces deux notes" },
              { value: "dismiss", label: "Ignorer la suggestion" },
            ],
            null,
            async (choice) => {
              if (choice === "link") await call("link", { a: suggestion.a, b: suggestion.b });
              else await call("dismiss_suggestion", { a: suggestion.a, b: suggestion.b });
              await reloadCanvas();
            },
          );
        });
      }
      return path;
    }),
  );
}

export function bindCanvas() {
  onDrawingClosed(() => $("#canvas-view").hidden || reloadCanvas());
  onDiagramTheme(() => $("#canvas-view").hidden || renderCanvas());
  $("#canvas-ai").addEventListener("click", async () => {
    canvas.showAi = !canvas.showAi;
    $("#canvas-ai").classList.toggle("is-active", canvas.showAi);
    await reloadCanvas();
  });
  window.addEventListener("resize", () => {
    if (!$("#canvas-view").hidden) drawMinimap();
  });
}
