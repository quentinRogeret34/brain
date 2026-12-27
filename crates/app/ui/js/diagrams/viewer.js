import { $, el } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";

const VIEWER_PADDING = 16;
const VIEWER_MAX_ZOOM = 5;
const viewer = { content: null, width: 0, height: 0, x: 0, y: 0, zoom: 1, fit: 1, pointers: new Map(), isTap: false, lastTap: null, edit: null };

export function openDiagramViewer(svg, edit) {
  const box = el("div");
  box.innerHTML = svg;
  const content = box.querySelector("svg");
  const { width, height } = content.viewBox.baseVal;
  openViewer({ content, width, height, label: "Diagramme", edit });
}

/** Shows an SVG or an image as large as the window allows, with zoom. */
export function openViewer({ content, width, height, label, edit }) {
  closeFloating();
  Object.assign(viewer, { content, width, height, edit, lastTap: null });
  viewer.pointers.clear();
  content.setAttribute("width", width);
  content.setAttribute("height", height);
  content.style.maxWidth = "none";
  $("#viewer-stage").replaceChildren(content);
  $("#diagram-viewer").setAttribute("aria-label", label);
  $("#diagram-viewer").showModal();
  fitDiagram();
}

function fitDiagram() {
  const stage = $("#viewer-stage");
  viewer.fit = Math.min(2, (stage.clientWidth - 2 * VIEWER_PADDING) / viewer.width, (stage.clientHeight - 2 * VIEWER_PADDING) / viewer.height);
  placeDiagram(viewer.fit, 0, 0);
}

function placeDiagram(zoom, x, y) {
  const stage = $("#viewer-stage");
  const place = (offset, size, room) => (size <= room ? (room - size) / 2 : Math.min(VIEWER_PADDING, Math.max(room - size - VIEWER_PADDING, offset)));
  viewer.zoom = zoom;
  viewer.x = place(x, viewer.width * zoom, stage.clientWidth);
  viewer.y = place(y, viewer.height * zoom, stage.clientHeight);
  viewer.content.style.transform = `translate(${viewer.x}px, ${viewer.y}px) scale(${zoom})`;
  $("#viewer-zoom-fit").textContent = `${Math.round(zoom * 100)} %`;
}

function zoomDiagram(factor, at, pan = { x: 0, y: 0 }) {
  const zoom = Math.min(VIEWER_MAX_ZOOM, Math.max(viewer.fit, viewer.zoom * factor));
  const ratio = zoom / viewer.zoom;
  placeDiagram(zoom, at.x - (at.x - viewer.x) * ratio + pan.x, at.y - (at.y - viewer.y) * ratio + pan.y);
}

function zoomDiagramFromCenter(factor) {
  const stage = $("#viewer-stage");
  viewer.content.classList.add("is-animated");
  zoomDiagram(factor, { x: stage.clientWidth / 2, y: stage.clientHeight / 2 });
}

function viewerTouch() {
  const [a, b = a] = viewer.pointers.values();
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, spread: Math.max(10, Math.hypot(a.x - b.x, a.y - b.y)) };
}

function viewerPoint(event) {
  const rect = $("#viewer-stage").getBoundingClientRect();
  return { x: event.clientX - rect.left, y: event.clientY - rect.top };
}

function onViewerPointerDown(event) {
  if (viewer.pointers.size === 2) return;
  const point = viewerPoint(event);
  viewer.isTap = viewer.pointers.size === 0;
  viewer.pointers.set(event.pointerId, { ...point, start: point });
  event.currentTarget.setPointerCapture(event.pointerId);
  viewer.content.classList.remove("is-animated");
}

function onViewerPointerMove(event) {
  const pointer = viewer.pointers.get(event.pointerId);
  if (!pointer) return;
  const before = viewerTouch();
  Object.assign(pointer, viewerPoint(event));
  if (Math.hypot(pointer.x - pointer.start.x, pointer.y - pointer.start.y) > 8) viewer.isTap = false;
  const after = viewerTouch();
  zoomDiagram(after.spread / before.spread, before, { x: after.x - before.x, y: after.y - before.y });
}

function onViewerPointerUp(event) {
  const pointer = viewer.pointers.get(event.pointerId);
  viewer.pointers.delete(event.pointerId);
  if (!pointer || !viewer.isTap || event.type === "pointercancel") return;
  const last = viewer.lastTap;
  if (!last || event.timeStamp - last.time > 320 || Math.hypot(pointer.x - last.x, pointer.y - last.y) > 32) {
    viewer.lastTap = { x: pointer.x, y: pointer.y, time: event.timeStamp };
    return;
  }
  viewer.lastTap = null;
  viewer.content.classList.add("is-animated");
  const target = viewer.zoom > viewer.fit * 1.05 ? viewer.fit : Math.max(1, viewer.fit * 2);
  zoomDiagram(target / viewer.zoom, pointer);
}

/** On a trackpad, a pinch comes as a wheel with Ctrl held. */
function onViewerWheel(event) {
  event.preventDefault();
  viewer.content.classList.remove("is-animated");
  if (event.ctrlKey || event.metaKey) zoomDiagram(Math.exp(-event.deltaY * 0.01), viewerPoint(event));
  else zoomDiagram(1, viewerPoint(event), { x: -event.deltaX, y: -event.deltaY });
}

export function bindDiagramViewer() {
  const viewerStage = $("#viewer-stage");
  viewerStage.addEventListener("pointerdown", onViewerPointerDown);
  viewerStage.addEventListener("pointermove", onViewerPointerMove);
  viewerStage.addEventListener("pointerup", onViewerPointerUp);
  viewerStage.addEventListener("pointercancel", onViewerPointerUp);
  viewerStage.addEventListener("wheel", onViewerWheel, { passive: false });
  new ResizeObserver(() => {
    if (!$("#diagram-viewer").open) return;
    if (viewer.zoom === viewer.fit) fitDiagram();
    else placeDiagram(viewer.zoom, viewer.x, viewer.y);
  }).observe(viewerStage);
  $("#viewer-zoom-out").addEventListener("click", () => zoomDiagramFromCenter(1 / 1.5));
  $("#viewer-zoom-in").addEventListener("click", () => zoomDiagramFromCenter(1.5));
  $("#viewer-zoom-fit").addEventListener("click", () => zoomDiagramFromCenter(viewer.fit / viewer.zoom));
  $("#viewer-close").addEventListener("click", () => $("#diagram-viewer").close());
  $("#viewer-edit").addEventListener("click", () => {
    $("#diagram-viewer").close();
    viewer.edit();
  });
  $("#diagram-viewer").addEventListener("close", () => viewerStage.replaceChildren());
}
