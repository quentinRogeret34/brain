const CARD_W = 240;
const CARD_H = 150;
const SECTION_W = 520;
const SECTION_H = 340;
const SNAP = 8;
const GUIDE_TOLERANCE = 6;
const MIN_SIZE = { note: [160, 96], board: [160, 80], section: [220, 140], drawing: [160, 120] };
const drawingTitles = new Map();

const canvas = {
  boardId: null,
  nodes: [],
  items: new Map(),
  edges: [],
  suggestions: [],
  showAi: true,
  views: {},
  selected: null,
};

const snap = (v) => Math.round(v / SNAP) * SNAP;
const canvasView = () => (canvas.views[canvas.boardId] ??= { x: 40, y: 40, zoom: 1, fitted: false });

async function openCanvas(boardId) {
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

async function reloadCanvas() {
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

function nodeTitle(node) {
  if (node.kind === "note") return canvas.items.get(node.ref_id)?.title || UNTITLED;
  if (node.kind === "board") return boardName(node.ref_id) ?? "Board supprimé";
  if (node.kind === "drawing") return drawingTitles.get(node.ref_id) || "Dessin";
  return node.title || "Section";
}

function renderCanvas() {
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
      if (drawing.svg) visual.innerHTML = drawing.svg;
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

function canvasLinks() {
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

function edgeCurve(a, b) {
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

function renderLinks() {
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

function applyCanvasView() {
  const { x, y, zoom } = canvasView();
  $("#canvas-world").style.transform = `translate(${x}px, ${y}px) scale(${zoom})`;
  const viewport = $("#canvas-viewport");
  const gridAlpha = Math.round(Math.max(0, Math.min(1, (zoom - 0.32) / 0.45)) * 100);
  viewport.style.setProperty("--grid", `${24 * zoom}px`);
  viewport.style.setProperty("--grid-x", `${x}px`);
  viewport.style.setProperty("--grid-y", `${y}px`);
  viewport.style.setProperty("--grid-alpha", `${gridAlpha}%`);
  viewport.classList.toggle("is-zoom-far", zoom < 0.55);
  viewport.classList.toggle("is-zoom-micro", zoom < 0.3);
  const label = $("#canvas-zoom-reset");
  if (label) label.textContent = `${Math.round(zoom * 100)} %`;
  drawMinimap();
}

function zoomBy(factor) {
  const view = canvasView();
  const rect = $("#canvas-viewport").getBoundingClientRect();
  const px = rect.width / 2;
  const py = rect.height / 2;
  const next = Math.min(2, Math.max(0.2, factor === 1 ? 1 : view.zoom * factor));
  view.x = px - ((px - view.x) * next) / view.zoom;
  view.y = py - ((py - view.y) * next) / view.zoom;
  view.zoom = next;
  applyCanvasView();
}

async function tidyCanvas() {
  const sections = canvas.nodes.filter((n) => n.kind === "section");
  const inSection = (node) =>
    sections.some((s) => node.x >= s.x && node.y >= s.y && node.x + node.w <= s.x + s.w && node.y + node.h <= s.y + s.h);
  const cards = canvas.nodes
    .filter((n) => n.kind !== "section" && !inSection(n))
    .sort((a, b) => a.y - b.y || a.x - b.x);
  if (!cards.length) return;
  const originX = snap(Math.min(...cards.map((n) => n.x)));
  const originY = snap(Math.min(...cards.map((n) => n.y)));
  const cols = Math.min(4, Math.max(1, Math.ceil(Math.sqrt(cards.length))));
  const gap = 32;
  for (const [index, node] of cards.entries()) {
    node.x = snap(originX + (index % cols) * (CARD_W + gap));
    node.y = snap(originY + Math.floor(index / cols) * (CARD_H + gap));
    await call("save_board_node", { node });
  }
  renderCanvas();
  fitCanvas();
  toast("Cartes rangées");
}

function canvasBounds(nodes = canvas.nodes) {
  if (!nodes.length) return { x: 0, y: 0, w: 800, h: 500 };
  const left = Math.min(...nodes.map((n) => n.x));
  const top = Math.min(...nodes.map((n) => n.y - (n.kind === "section" ? 28 : 0)));
  const right = Math.max(...nodes.map((n) => n.x + n.w));
  const bottom = Math.max(...nodes.map((n) => n.y + n.h));
  return { x: left, y: top, w: right - left, h: bottom - top };
}

function fitCanvas() {
  const viewport = $("#canvas-viewport").getBoundingClientRect();
  const bounds = canvasBounds();
  const padding = 64;
  const zoom = Math.min(1.2, Math.max(0.2, Math.min((viewport.width - padding * 2) / bounds.w, (viewport.height - padding * 2) / bounds.h)));
  Object.assign(canvasView(), {
    zoom,
    x: (viewport.width - bounds.w * zoom) / 2 - bounds.x * zoom,
    y: (viewport.height - bounds.h * zoom) / 2 - bounds.y * zoom,
  });
  applyCanvasView();
}

function toWorld(clientX, clientY) {
  const rect = $("#canvas-viewport").getBoundingClientRect();
  const { x, y, zoom } = canvasView();
  return { x: (clientX - rect.left - x) / zoom, y: (clientY - rect.top - y) / zoom };
}

function drawMinimap() {
  const map = $("#canvas-minimap");
  const ctx = map.getContext("2d");
  const ratio = window.devicePixelRatio || 1;
  map.width = 200 * ratio;
  map.height = 140 * ratio;
  ctx.scale(ratio, ratio);
  const styles = getComputedStyle(document.documentElement);
  const bounds = canvasBounds();
  const viewport = $("#canvas-viewport").getBoundingClientRect();
  const { x, y, zoom } = canvasView();
  const visible = { x: -x / zoom, y: -y / zoom, w: viewport.width / zoom, h: viewport.height / zoom };
  const all = {
    x: Math.min(bounds.x, visible.x),
    y: Math.min(bounds.y, visible.y),
    w: Math.max(bounds.x + bounds.w, visible.x + visible.w) - Math.min(bounds.x, visible.x),
    h: Math.max(bounds.y + bounds.h, visible.y + visible.h) - Math.min(bounds.y, visible.y),
  };
  const scale = Math.min(184 / all.w, 124 / all.h);
  const map2 = (px, py) => [8 + (px - all.x) * scale, 8 + (py - all.y) * scale];
  canvas.minimap = { all, scale };
  ctx.clearRect(0, 0, 200, 140);
  for (const node of canvas.nodes) {
    const [mx, my] = map2(node.x, node.y);
    ctx.fillStyle = node.kind === "section" ? styles.getPropertyValue("--surface-active") : styles.getPropertyValue("--border-strong");
    ctx.fillRect(mx, my, Math.max(2, node.w * scale), Math.max(2, node.h * scale));
  }
  const [vx, vy] = map2(visible.x, visible.y);
  ctx.strokeStyle = styles.getPropertyValue("--accent");
  ctx.lineWidth = 1.5;
  ctx.strokeRect(vx, vy, visible.w * scale, visible.h * scale);
}

/* Interactions */

let drag = null;
const activePointers = new Map();
let pinch = null;
let lastTap = { time: 0, id: null };

function pointerDist(a, b) {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

function pointerMid(a, b) {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}

function onCanvasPointerDown(event) {
  if (event.pointerType === "mouse" && event.button !== 0) return;
  const viewport = $("#canvas-viewport");
  if (event.target.closest("input")) return;
  activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
  viewport.setPointerCapture(event.pointerId);

  if (activePointers.size === 2) {
    drag = null;
    viewport.classList.add("is-panning");
    const [p1, p2] = [...activePointers.values()];
    pinch = {
      dist: Math.max(10, pointerDist(p1, p2)),
      mid: pointerMid(p1, p2),
      view: { ...canvasView() },
    };
    return;
  }
  if (activePointers.size > 2) return;

  const target = event.target.closest(".canvas-node");
  closeFloating();
  viewport.focus();
  if (!target) {
    canvas.selected = null;
    document.querySelectorAll(".canvas-node.is-selected").forEach((n) => n.classList.remove("is-selected"));
    drag = { mode: "pan", startX: event.clientX, startY: event.clientY, view: { ...canvasView() }, pointerId: event.pointerId };
    viewport.classList.add("is-panning");
  } else {
    const node = canvas.nodes.find((n) => n.id === target.dataset.id);
    canvas.selected = node.id;
    document.querySelectorAll(".canvas-node").forEach((n) => n.classList.toggle("is-selected", n.dataset.id === node.id));
    const resize = Boolean(event.target.dataset.resize);
    const inside =
      node.kind === "section" && !resize
        ? canvas.nodes.filter(
            (n) => n !== node && n.x >= node.x && n.y >= node.y && n.x + n.w <= node.x + node.w && n.y + n.h <= node.y + node.h,
          )
        : [];
    drag = {
      mode: resize ? "resize" : "move",
      node,
      startX: event.clientX,
      startY: event.clientY,
      origin: { x: node.x, y: node.y, w: node.w, h: node.h },
      inside: inside.map((n) => ({ node: n, x: n.x, y: n.y })),
      moved: false,
      pointerId: event.pointerId,
    };
  }
}

function guideSnap(node, x, y, others) {
  const guides = [];
  let bestX = null;
  let bestY = null;
  const xs = [x, x + node.w / 2, x + node.w];
  const ys = [y, y + node.h / 2, y + node.h];
  const tolerance = GUIDE_TOLERANCE / canvasView().zoom;
  for (const other of others) {
    for (const candidate of [other.x, other.x + other.w / 2, other.x + other.w]) {
      for (const edge of xs) {
        const diff = candidate - edge;
        if (Math.abs(diff) < tolerance && (bestX === null || Math.abs(diff) < Math.abs(bestX.diff))) {
          bestX = { diff, at: candidate, other };
        }
      }
    }
    for (const candidate of [other.y, other.y + other.h / 2, other.y + other.h]) {
      for (const edge of ys) {
        const diff = candidate - edge;
        if (Math.abs(diff) < tolerance && (bestY === null || Math.abs(diff) < Math.abs(bestY.diff))) {
          bestY = { diff, at: candidate, other };
        }
      }
    }
  }
  if (bestX) {
    x += bestX.diff;
    guides.push({ vertical: true, at: bestX.at, from: Math.min(y, bestX.other.y), to: Math.max(y + node.h, bestX.other.y + bestX.other.h) });
  }
  if (bestY) {
    y += bestY.diff;
    guides.push({ vertical: false, at: bestY.at, from: Math.min(x, bestY.other.x), to: Math.max(x + node.w, bestY.other.x + bestY.other.w) });
  }
  return { x, y, guides };
}

function renderGuides(guides) {
  const { x, y, zoom } = canvasView();
  $("#canvas-guides").replaceChildren(
    ...guides.map((g) =>
      el("div", {
        class: "canvas-guide",
        style: g.vertical
          ? `left:${x + g.at * zoom}px;top:${y + g.from * zoom}px;width:1px;height:${(g.to - g.from) * zoom}px`
          : `left:${x + g.from * zoom}px;top:${y + g.at * zoom}px;height:1px;width:${(g.to - g.from) * zoom}px`,
      }),
    ),
  );
}

function onCanvasPointerMove(event) {
  if (activePointers.has(event.pointerId)) {
    activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
  }
  if (pinch && activePointers.size === 2) {
    const [p1, p2] = [...activePointers.values()];
    const dist = Math.max(10, pointerDist(p1, p2));
    const mid = pointerMid(p1, p2);
    const rect = $("#canvas-viewport").getBoundingClientRect();
    const px = pinch.mid.x - rect.left;
    const py = pinch.mid.y - rect.top;
    const nextZoom = Math.min(2, Math.max(0.2, pinch.view.zoom * (dist / pinch.dist)));
    const view = canvasView();
    view.x = px - ((px - pinch.view.x) * nextZoom) / pinch.view.zoom + (mid.x - pinch.mid.x);
    view.y = py - ((py - pinch.view.y) * nextZoom) / pinch.view.zoom + (mid.y - pinch.mid.y);
    view.zoom = nextZoom;
    applyCanvasView();
    return;
  }
  if (!drag || (drag.pointerId !== undefined && drag.pointerId !== event.pointerId)) return;
  const dx = event.clientX - drag.startX;
  const dy = event.clientY - drag.startY;
  if (drag.mode === "pan") {
    Object.assign(canvasView(), { x: drag.view.x + dx, y: drag.view.y + dy });
    applyCanvasView();
    return;
  }
  if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
  if (!drag.moved) return;
  const { node, origin } = drag;
  const zoom = canvasView().zoom;
  if (drag.mode === "resize") {
    const [minW, minH] = MIN_SIZE[node.kind];
    node.w = Math.max(minW, snap(origin.w + dx / zoom));
    node.h = Math.max(minH, snap(origin.h + dy / zoom));
    renderGuides([]);
  } else {
    const others = canvas.nodes.filter((n) => n !== node && !drag.inside.some((i) => i.node === n));
    const snapped = guideSnap(node, snap(origin.x + dx / zoom), snap(origin.y + dy / zoom), others);
    node.x = snapped.x;
    node.y = snapped.y;
    for (const child of drag.inside) {
      child.node.x = child.x + (node.x - origin.x);
      child.node.y = child.y + (node.y - origin.y);
      positionNode(child.node);
    }
    renderGuides(snapped.guides);
  }
  positionNode(node);
  renderLinks();
}

function positionNode(node) {
  const element = $(`.canvas-node[data-id="${node.id}"]`);
  if (element) element.style.cssText = `left:${node.x}px;top:${node.y}px;width:${node.w}px;height:${node.h}px`;
}

async function onCanvasPointerUp(event) {
  if (event) activePointers.delete(event.pointerId);
  if (pinch && activePointers.size < 2) {
    pinch = null;
    $("#canvas-viewport").classList.remove("is-panning");
    return drawMinimap();
  }
  if (!drag) return;
  const finished = drag;
  drag = null;
  $("#canvas-viewport").classList.remove("is-panning");
  renderGuides([]);
  if (finished.mode === "pan") return drawMinimap();
  if (!finished.moved) {
    if (event?.pointerType === "touch") {
      const now = Date.now();
      if (lastTap.id === finished.node.id && now - lastTap.time < 340) {
        lastTap = { time: 0, id: null };
        const node = finished.node;
        if (node.kind === "note") {
          const item = canvas.items.get(node.ref_id);
          const diagram = /```mermaid\n([\s\S]*?)\n?```/.exec(item?.body ?? "");
          if (diagram && item.body.trim().startsWith("```mermaid")) editCanvasDiagram(item, diagram[1]);
          else openNote(node.ref_id);
        } else if (node.kind === "drawing") openDrawing(node.ref_id);
        else if (node.kind === "board" && state.boards.some((b) => b.id === node.ref_id)) go("board", node.ref_id);
        else if (node.kind === "section") editNodeTitle(node);
      } else {
        lastTap = { time: now, id: finished.node.id };
      }
    }
    return;
  }
  await call("save_board_node", { node: finished.node });
  for (const child of finished.inside) await call("save_board_node", { node: child.node });
  drawMinimap();
}

function onCanvasWheel(event) {
  event.preventDefault();
  const view = canvasView();
  if (event.ctrlKey || event.metaKey) {
    const rect = $("#canvas-viewport").getBoundingClientRect();
    const px = event.clientX - rect.left;
    const py = event.clientY - rect.top;
    const zoom = Math.min(2, Math.max(0.2, view.zoom * Math.exp(-event.deltaY * 0.01)));
    view.x = px - ((px - view.x) * zoom) / view.zoom;
    view.y = py - ((py - view.y) * zoom) / view.zoom;
    view.zoom = zoom;
  } else {
    view.x -= event.deltaX;
    view.y -= event.deltaY;
  }
  applyCanvasView();
}

async function onCanvasDoubleClick(event) {
  const target = event.target.closest(".canvas-node");
  if (!target) {
    const point = toWorld(event.clientX, event.clientY);
    return createCard(point.x - CARD_W / 2, point.y - 24);
  }
  const node = canvas.nodes.find((n) => n.id === target.dataset.id);
  if (event.target.closest(".canvas-node-title, .canvas-section-title")) return editNodeTitle(node);
  if (node.kind === "note") {
    const item = canvas.items.get(node.ref_id);
    const diagram = /```mermaid\n([\s\S]*?)\n?```/.exec(item?.body ?? "");
    if (diagram && item.body.trim().startsWith("```mermaid")) editCanvasDiagram(item, diagram[1]);
    else openNote(node.ref_id);
  } else if (node.kind === "drawing") openDrawing(node.ref_id);
  else if (node.kind === "board" && state.boards.some((b) => b.id === node.ref_id)) go("board", node.ref_id);
  else if (node.kind === "section") editNodeTitle(node);
}

async function createCard(x, y) {
  const item = await call("create_note", { boardId: canvas.boardId });
  const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "note", ref_id: item.id, title: null, x: snap(x), y: snap(y), w: CARD_W, h: CARD_H };
  await call("save_board_node", { node });
  canvas.items.set(item.id, item);
  canvas.nodes.push(node);
  canvas.selected = node.id;
  renderCanvas();
  editNodeTitle(node);
  refreshBoards();
}

function viewportCenter() {
  const rect = $("#canvas-viewport").getBoundingClientRect();
  return toWorld(rect.left + rect.width / 2, rect.top + rect.height / 2);
}

async function addCanvasDrawing() {
  const drawing = await createDrawing();
  const center = viewportCenter();
  const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "drawing", ref_id: drawing.id, title: null, x: snap(center.x - 180), y: snap(center.y - 130), w: 360, h: 260 };
  await call("save_board_node", { node });
  canvas.nodes.push(node);
  renderCanvas();
  await openDrawing(drawing.id);
}

async function addCanvasDiagram() {
  const item = await call("create_note", { boardId: canvas.boardId });
  const center = viewportCenter();
  const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "note", ref_id: item.id, title: null, x: snap(center.x - 200), y: snap(center.y - 140), w: 400, h: 280 };
  await call("save_board_node", { node });
  canvas.nodes.push(node);
  canvas.items.set(item.id, item);
  await editCanvasDiagram(item, DIAGRAM_TEMPLATES[0].code, "Diagramme");
  refreshBoards();
}

async function editCanvasDiagram(item, code, defaultTitle) {
  await openDiagramEditor({ code });
  diagramSession.canvasNode = async (next) => {
    const title = item.title || defaultTitle || "Diagramme";
    const updated = await call("save_item", { id: item.id, title, body: `\`\`\`mermaid\n${next}\n\`\`\`` });
    canvas.items.set(item.id, updated);
    renderCanvas();
    refreshBoards();
  };
}

async function addSection() {
  const center = viewportCenter();
  const node = {
    id: crypto.randomUUID(),
    board_id: canvas.boardId,
    kind: "section",
    ref_id: null,
    title: "Section",
    x: snap(center.x - SECTION_W / 2),
    y: snap(center.y - SECTION_H / 2),
    w: SECTION_W,
    h: SECTION_H,
  };
  await call("save_board_node", { node });
  canvas.nodes.push(node);
  canvas.selected = node.id;
  renderCanvas();
  editNodeTitle(node);
}

function addSubBoard(anchor) {
  const others = state.boards.filter((b) => b.id !== canvas.boardId);
  openMenu(
    anchor,
    others.map((b) => ({ value: b.id, label: b.name })),
    null,
    async (boardId) => {
      const center = viewportCenter();
      const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "board", ref_id: boardId, title: null, x: snap(center.x - 100), y: snap(center.y - 50), w: 200, h: 100 };
      await call("save_board_node", { node });
      canvas.nodes.push(node);
      renderCanvas();
    },
    others.length ? null : el("p", { class: "pop-text", text: "Crée d'abord un autre board." }),
  );
}

function editNodeTitle(node) {
  const element = $(`.canvas-node[data-id="${node.id}"]`);
  const label = element?.querySelector(".canvas-node-title, .canvas-section-title");
  if (!label || node.kind === "board") return;
  const item = node.kind === "note" ? canvas.items.get(node.ref_id) : null;
  const input = el("input", { class: "input input-sm", value: item ? item.title : node.title ?? "", placeholder: node.kind === "note" ? "Titre de la carte" : "Nom de la section" });
  label.replaceWith(input);
  input.focus();
  input.select();
  let done = false;
  const finish = async (commit) => {
    if (done) return;
    done = true;
    const value = input.value.trim();
    if (commit && item && value !== item.title) {
      const updated = await call("save_item", { id: item.id, title: value, body: item.body });
      canvas.items.set(item.id, updated);
      refreshBoards();
    } else if (commit && !item && value !== node.title) {
      node.title = value || "Section";
      await call("save_board_node", { node });
    }
    renderCanvas();
  };
  input.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key === "Enter") finish(true);
    if (event.key === "Escape") finish(false);
  });
  input.addEventListener("blur", () => finish(true));
  input.addEventListener("pointerdown", (event) => event.stopPropagation());
}

async function deleteSelectedNode() {
  const node = canvas.nodes.find((n) => n.id === canvas.selected);
  if (!node) return;
  canvas.selected = null;
  if (node.kind === "note") {
    await trashNote(node.ref_id);
  } else {
    await call("delete_board_node", { id: node.id });
    const messages = { section: "Section supprimée, ses cartes restent", board: "Sous-board retiré du canvas", drawing: "Dessin retiré du canvas" };
    toast(messages[node.kind]);
  }
  await reloadCanvas();
}

/* Export and import */

function exportCanvas(anchor) {
  openMenu(
    anchor,
    [
      { value: "png", label: "Image PNG" },
      { value: "json", label: "Fichier JSON Canvas (.canvas)" },
    ],
    null,
    async (format) => {
      const name = boardName(canvas.boardId) ?? "board";
      const bytes = format === "png" ? await canvasPng() : new TextEncoder().encode(JSON.stringify(toJsonCanvas(), null, 2));
      const path = await call("save_export", { name: `${name}.${format === "png" ? "png" : "canvas"}`, bytes: Array.from(bytes) });
      toast(`Exporté dans ${path}`);
    },
  );
}

function toJsonCanvas() {
  const nodes = canvas.nodes.map((node) => {
    const base = { id: node.id, x: Math.round(node.x), y: Math.round(node.y), width: Math.round(node.w), height: Math.round(node.h) };
    if (node.kind === "section") return { ...base, type: "group", label: nodeTitle(node) };
    if (node.kind === "board") return { ...base, type: "text", text: `Board : ${nodeTitle(node)}` };
    if (node.kind === "drawing") return { ...base, type: "text", text: `Dessin : ${nodeTitle(node)}` };
    const item = canvas.items.get(node.ref_id);
    return { ...base, type: "text", text: item?.title ? `# ${item.title}\n\n${item.body}` : item?.body ?? "" };
  });
  const edges = canvasLinks()
    .filter((link) => link.kind !== "ai")
    .map((link, index) => ({ id: `e${index}`, fromNode: link.a.id, toNode: link.b.id }));
  return { nodes, edges };
}

async function importJsonCanvas(file) {
  let data;
  try {
    data = JSON.parse(await file.text());
  } catch {
    return toast("Ce fichier n'est pas un JSON Canvas valide.", { error: true });
  }
  const created = new Map();
  for (const source of data.nodes ?? []) {
    const box = { x: source.x ?? 0, y: source.y ?? 0, w: source.width ?? CARD_W, h: source.height ?? CARD_H };
    if (source.type === "group") {
      const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "section", ref_id: null, title: source.label ?? "Section", ...box };
      await call("save_board_node", { node });
      continue;
    }
    const text = source.type === "text" ? source.text ?? "" : source.type === "link" ? source.url ?? "" : source.file ?? "";
    const lines = text.split("\n");
    const heading = /^#\s+(.+)/.exec(lines[0] ?? "");
    const title = heading ? heading[1].trim() : (lines[0] ?? "").slice(0, 80);
    const body = heading ? lines.slice(1).join("\n").trim() : lines.slice(1).join("\n").trim();
    const item = await call("create_note", { boardId: canvas.boardId });
    await call("save_item", { id: item.id, title, body });
    const node = { id: crypto.randomUUID(), board_id: canvas.boardId, kind: "note", ref_id: item.id, title: null, ...box };
    await call("save_board_node", { node });
    created.set(source.id, item.id);
  }
  for (const edge of data.edges ?? []) {
    const a = created.get(edge.fromNode);
    const b = created.get(edge.toNode);
    if (a && b && a !== b) await call("link", { a, b });
  }
  toast(`${created.size} carte${created.size > 1 ? "s" : ""} importée${created.size > 1 ? "s" : ""}`);
  await refreshBoards();
  canvasView().fitted = false;
  await openCanvas(canvas.boardId);
}

async function canvasPng() {
  const styles = getComputedStyle(document.documentElement);
  const color = (name) => styles.getPropertyValue(name).trim();
  const bounds = canvasBounds();
  const padding = 48;
  const scale = 2;
  const surface = document.createElement("canvas");
  surface.width = (bounds.w + padding * 2) * scale;
  surface.height = (bounds.h + padding * 2) * scale;
  const ctx = surface.getContext("2d");
  ctx.scale(scale, scale);
  ctx.translate(padding - bounds.x, padding - bounds.y);
  ctx.fillStyle = color("--surface");
  ctx.fillRect(bounds.x - padding, bounds.y - padding, bounds.w + padding * 2, bounds.h + padding * 2);

  const font = (size, weight = 400) => `${weight} ${size}px Inter, -apple-system, sans-serif`;
  const roundRect = (x, y, w, h, r) => {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, r);
  };
  for (const link of canvasLinks().filter((l) => l.kind !== "ai")) {
    const c = edgeCurve(link.a, link.b);
    ctx.strokeStyle = link.kind === "wiki" ? color("--accent") : color("--border-strong");
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(c.x1, c.y1);
    ctx.bezierCurveTo(c.cx1, c.cy1, c.cx2, c.cy2, c.x2, c.y2);
    ctx.stroke();
  }
  const order = { section: 0, board: 1, note: 2 };
  for (const node of [...canvas.nodes].sort((a, b) => order[a.kind] - order[b.kind])) {
    if (node.kind === "section") {
      ctx.setLineDash([6, 4]);
      ctx.strokeStyle = color("--border-strong");
      roundRect(node.x, node.y, node.w, node.h, 12);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = color("--text-secondary");
      ctx.font = font(13, 500);
      ctx.fillText(nodeTitle(node), node.x + 12, node.y - 10);
      continue;
    }
    ctx.fillStyle = node.kind === "board" ? color("--surface-sunken") : color("--surface");
    ctx.strokeStyle = color("--border");
    roundRect(node.x, node.y, node.w, node.h, 12);
    ctx.fill();
    ctx.stroke();
    ctx.save();
    roundRect(node.x, node.y, node.w, node.h, 12);
    ctx.clip();
    ctx.fillStyle = color("--text");
    ctx.font = font(13, 600);
    ctx.fillText(nodeTitle(node), node.x + 12, node.y + 24);
    ctx.fillStyle = color("--text-secondary");
    ctx.font = font(11);
    const body = node.kind === "note" ? plainText(canvas.items.get(node.ref_id)?.body ?? "") : node.kind === "drawing" ? "Dessin" : "Sous-board";
    const words = body.split(/\s+/);
    let line = "";
    let y = node.y + 44;
    for (const word of words) {
      const next = line ? `${line} ${word}` : word;
      if (ctx.measureText(next).width > node.w - 24) {
        ctx.fillText(line, node.x + 12, y);
        line = word;
        y += 16;
        if (y > node.y + node.h - 8) break;
      } else line = next;
    }
    if (y <= node.y + node.h - 8) ctx.fillText(line, node.x + 12, y);
    ctx.restore();
  }
  const blob = await new Promise((resolve) => surface.toBlob(resolve, "image/png"));
  return new Uint8Array(await blob.arrayBuffer());
}

/* Wiring */

$("#canvas-viewport").addEventListener("pointerdown", onCanvasPointerDown);
$("#canvas-viewport").addEventListener("pointermove", onCanvasPointerMove);
$("#canvas-viewport").addEventListener("pointerup", onCanvasPointerUp);
$("#canvas-viewport").addEventListener("pointercancel", onCanvasPointerUp);
$("#canvas-viewport").addEventListener("wheel", onCanvasWheel, { passive: false });
$("#canvas-viewport").addEventListener("dblclick", onCanvasDoubleClick);
$("#canvas-viewport").addEventListener("keydown", (event) => {
  if ((event.key === "Backspace" || event.key === "Delete") && canvas.selected) {
    event.preventDefault();
    deleteSelectedNode();
  }
});
$("#canvas-add-note").addEventListener("click", () => {
  const center = viewportCenter();
  createCard(center.x - CARD_W / 2, center.y - CARD_H / 2);
});
$("#canvas-add-section").addEventListener("click", addSection);
$("#canvas-add-drawing").addEventListener("click", addCanvasDrawing);
$("#canvas-add-diagram").addEventListener("click", addCanvasDiagram);
$("#canvas-add-board").addEventListener("click", (event) => addSubBoard(event.currentTarget));
$("#canvas-ai").addEventListener("click", async () => {
  canvas.showAi = !canvas.showAi;
  $("#canvas-ai").classList.toggle("is-active", canvas.showAi);
  await reloadCanvas();
});
$("#canvas-fit").addEventListener("click", fitCanvas);
$("#canvas-tidy").addEventListener("click", tidyCanvas);
$("#canvas-zoom-out").addEventListener("click", () => zoomBy(0.8));
$("#canvas-zoom-reset").addEventListener("click", () => zoomBy(1));
$("#canvas-zoom-in").addEventListener("click", () => zoomBy(1.25));
$("#canvas-export").addEventListener("click", (event) => exportCanvas(event.currentTarget));
$("#canvas-import").addEventListener("click", () => $("#canvas-file").click());
$("#canvas-file").addEventListener("change", async (event) => {
  const [file] = event.target.files;
  event.target.value = "";
  if (file) await importJsonCanvas(file);
});
$("#canvas-minimap").addEventListener("click", (event) => {
  if (!canvas.minimap) return;
  const rect = event.currentTarget.getBoundingClientRect();
  const { all, scale } = canvas.minimap;
  const worldX = all.x + (event.clientX - rect.left - 8) / scale;
  const worldY = all.y + (event.clientY - rect.top - 8) / scale;
  const viewport = $("#canvas-viewport").getBoundingClientRect();
  const view = canvasView();
  view.x = viewport.width / 2 - worldX * view.zoom;
  view.y = viewport.height / 2 - worldY * view.zoom;
  applyCanvasView();
});
window.addEventListener("resize", () => {
  if (!$("#canvas-view").hidden) drawMinimap();
});
