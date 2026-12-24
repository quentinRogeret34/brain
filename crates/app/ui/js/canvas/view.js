import { call } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { toast } from "../core/toast.js";
import { CARD_H, CARD_W, canvas, canvasView, renderCanvas, snap } from "./canvas.js";

export function applyCanvasView() {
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

export function canvasBounds(nodes = canvas.nodes) {
  if (!nodes.length) return { x: 0, y: 0, w: 800, h: 500 };
  const left = Math.min(...nodes.map((n) => n.x));
  const top = Math.min(...nodes.map((n) => n.y - (n.kind === "section" ? 28 : 0)));
  const right = Math.max(...nodes.map((n) => n.x + n.w));
  const bottom = Math.max(...nodes.map((n) => n.y + n.h));
  return { x: left, y: top, w: right - left, h: bottom - top };
}

export function fitCanvas() {
  const viewport = $("#canvas-viewport").getBoundingClientRect();
  const bounds = canvasBounds();
  const padding = viewport.width < 600 ? 16 : 64;
  const zoom = Math.min(1.2, Math.max(0.2, Math.min((viewport.width - padding * 2) / bounds.w, (viewport.height - padding * 2) / bounds.h)));
  Object.assign(canvasView(), {
    zoom,
    x: (viewport.width - bounds.w * zoom) / 2 - bounds.x * zoom,
    y: (viewport.height - bounds.h * zoom) / 2 - bounds.y * zoom,
  });
  applyCanvasView();
}

export function toWorld(clientX, clientY) {
  const rect = $("#canvas-viewport").getBoundingClientRect();
  const { x, y, zoom } = canvasView();
  return { x: (clientX - rect.left - x) / zoom, y: (clientY - rect.top - y) / zoom };
}

export function drawMinimap() {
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

export function viewportCenter() {
  const rect = $("#canvas-viewport").getBoundingClientRect();
  return toWorld(rect.left + rect.width / 2, rect.top + rect.height / 2);
}

export function bindCanvasView() {
  $("#canvas-fit").addEventListener("click", fitCanvas);
  $("#canvas-tidy").addEventListener("click", tidyCanvas);
  $("#canvas-zoom-out").addEventListener("click", () => zoomBy(0.8));
  $("#canvas-zoom-reset").addEventListener("click", () => zoomBy(1));
  $("#canvas-zoom-in").addEventListener("click", () => zoomBy(1.25));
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
}
