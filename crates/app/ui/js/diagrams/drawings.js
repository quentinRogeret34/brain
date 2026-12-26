import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { closeFloating, openMenu } from "../core/menu.js";
import { signal } from "../core/signal.js";
import { toast } from "../core/toast.js";
import { editor, redrawBlocks } from "../note/editor.js";
import { flushSave } from "../note/save.js";
import { saveBytes, svgToPng } from "./export.js";
import { isDark } from "./mermaid.js";
import { loadScript } from "./vendor.js";

const drawingCache = new Map();
const closed = signal();

/** After the drawing that was open is saved and closed. */
export const onDrawingClosed = closed.on;
let drawingSession = null;

/** A drawing can come from another device: its SVG is shown without anything that could run. */
export function drawingSvg(markup) {
  const svg = new DOMParser().parseFromString(markup, "image/svg+xml").documentElement;
  if (svg.localName !== "svg") return "";
  for (const node of [svg, ...svg.querySelectorAll("*")]) {
    if (["script", "foreignobject", "iframe"].includes(node.localName.toLowerCase())) {
      node.remove();
      continue;
    }
    for (const { name, value } of [...node.attributes]) {
      if (/^on/i.test(name) || (/href$/i.test(name) && !/^(#|https?:|data:image\/)/i.test(value.trim()))) node.removeAttribute(name);
    }
  }
  return document.importNode(svg, true);
}

export async function getDrawing(id) {
  if (!drawingCache.has(id)) drawingCache.set(id, call("get_drawing", { id }));
  return drawingCache.get(id);
}

function loadExcalidraw() {
  if (window.BrainExcalidraw) return Promise.resolve();
  if (!window.EXCALIDRAW_ASSET_PATH) {
    window.EXCALIDRAW_ASSET_PATH = new URL("vendor/excalidraw/", location.href).href;
    document.head.append(el("link", { rel: "stylesheet", href: "vendor/excalidraw/excalidraw.css" }));
  }
  return loadScript("vendor/excalidraw/excalidraw.js", "Excalidraw");
}

export async function createDrawing(title = "Dessin") {
  return call("create_drawing", { title });
}

export async function insertNewDrawing(at) {
  const drawing = await createDrawing();
  editor.insertBlock("drawing", drawing.id, at);
  await openDrawing(drawing.id);
}

export async function openDrawing(id) {
  await flushSave();
  closeFloating();
  const drawing = await call("get_drawing", { id });
  if (!drawing) return toast("Dessin introuvable.", { error: true });
  $("#drawing-title").value = drawing.title;
  $("#drawing-state").textContent = "Chargement...";
  $("#drawing-dialog").showModal();
  try {
    await loadExcalidraw();
  } catch (error) {
    $("#drawing-dialog").close();
    return toast(String(error.message ?? error), { error: true });
  }
  const scene = JSON.parse(drawing.scene || "{}");
  drawingSession = {
    id,
    title: drawing.title,
    savedJson: JSON.stringify({ elements: scene.elements ?? [], files: scene.files ?? {} }),
    latest: null,
    timer: null,
    mounted: BrainExcalidraw.mount($("#drawing-host"), {
      initialData: { elements: scene.elements ?? [], files: scene.files ?? {}, appState: { viewBackgroundColor: isDark() ? "#121212" : "#ffffff" } },
      theme: isDark() ? "dark" : "light",
      onChange: ({ elements, files }) => {
        if (!drawingSession) return;
        drawingSession.latest = { elements, files };
        clearTimeout(drawingSession.timer);
        drawingSession.timer = setTimeout(saveDrawing, 800);
      },
    }),
  };
  $("#drawing-state").textContent = "";
}

async function saveDrawing() {
  const session = drawingSession;
  if (!session) return;
  clearTimeout(session.timer);
  const title = $("#drawing-title").value.trim() || "Dessin";
  const api = session.mounted.api();
  const elements = session.latest?.elements ?? api?.getSceneElements() ?? [];
  const files = session.latest?.files ?? api?.getFiles() ?? {};
  const json = JSON.stringify({ elements, files });
  if (json === session.savedJson && title === session.title) return;
  const visible = elements.filter((e) => !e.isDeleted);
  const svg = visible.length
    ? (await BrainExcalidraw.exportToSvg({ elements: visible, files, appState: { exportBackground: false, exportWithDarkMode: false } })).outerHTML
    : "";
  await call("save_drawing", { id: session.id, title, scene: json, svg });
  session.savedJson = json;
  session.title = title;
  drawingCache.delete(session.id);
  $("#drawing-state").textContent = "Enregistré";
}

async function closeDrawing() {
  if (!drawingSession) return $("#drawing-dialog").close();
  await saveDrawing();
  drawingSession.mounted.unmount();
  drawingSession = null;
  $("#drawing-dialog").close();
  redrawBlocks();
  await closed.emit();
}

export function exportDrawingMenu(anchor, id) {
  openMenu(
    anchor,
    [
      { value: "svg", label: "Enregistrer en SVG" },
      { value: "png", label: "Enregistrer en PNG" },
    ],
    null,
    async (format) => {
      const drawing = await call("get_drawing", { id });
      if (!drawing?.svg) return toast("Ce dessin est vide.", { error: true });
      const name = `${drawing.title || "dessin"}.${format}`;
      await saveBytes(name, format === "svg" ? new TextEncoder().encode(drawing.svg) : await svgToPng(drawing.svg));
    },
  );
}

export function bindDrawings() {
  $("#drawing-close").addEventListener("click", closeDrawing);
  $("#drawing-title").addEventListener("change", saveDrawing);
  $("#drawing-export").addEventListener("click", async (event) => {
    await saveDrawing();
    if (drawingSession) exportDrawingMenu(event.currentTarget, drawingSession.id);
  });
  // Escape belongs to Excalidraw (deselect, close menus); the drawing closes with "Terminer".
  $("#drawing-dialog").addEventListener("cancel", (event) => event.preventDefault());
}
