import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { state } from "../core/state.js";
import { openDrawing } from "../diagrams/drawings.js";
import { openNote } from "../note/note.js";
import { go } from "../shell/navigation.js";
import { CARD_W, MIN_SIZE, canvas, canvasView, renderLinks, snap } from "./canvas.js";
import { createCard, deleteSelectedNode, editCanvasDiagram, editNodeTitle } from "./nodes.js";
import { applyCanvasView, drawMinimap, toWorld } from "./view.js";

const GUIDE_TOLERANCE = 6;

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

export function bindCanvasPointer() {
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
}
