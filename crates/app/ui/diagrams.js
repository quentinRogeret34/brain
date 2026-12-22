const DIAGRAM_TEMPLATES = [
  { label: "Organigramme", code: "flowchart TD\n  A[Idée] --> B{Décision}\n  B -->|Oui| C[Action]\n  B -->|Non| D[Plus tard]" },
  { label: "Séquence", code: "sequenceDiagram\n  participant Moi\n  participant Brain\n  Moi->>Brain: Note une idée\n  Brain-->>Moi: Propose des liens" },
  { label: "Carte mentale", code: "mindmap\n  root((Projet))\n    Objectifs\n      Court terme\n      Long terme\n    Risques\n    Idées" },
  { label: "Gantt", code: "gantt\n  title Planning\n  dateFormat YYYY-MM-DD\n  section Phase 1\n  Conception :a1, 2027-01-04, 10d\n  Prototype :after a1, 15d" },
  { label: "Classes", code: "classDiagram\n  class Note {\n    +String titre\n    +lier(Note)\n  }\n  class Board\n  Board \"1\" --> \"*\" Note" },
  { label: "États", code: "stateDiagram-v2\n  [*] --> Brouillon\n  Brouillon --> Actif\n  Actif --> Terminé\n  Terminé --> [*]" },
  { label: "Entités-relations", code: "erDiagram\n  BOARD ||--o{ NOTE : contient\n  NOTE }o--o{ NOTE : lie" },
  { label: "Chronologie", code: "timeline\n  title Projet\n  2026 : Idée : Étude\n  2027 : Prototype : Lancement" },
  { label: "Camembert", code: "pie title Temps passé\n  \"Écriture\" : 45\n  \"Recherche\" : 30\n  \"Réunions\" : 25" },
  {
    label: "Quadrant",
    code: "quadrantChart\n  title Priorités\n  x-axis Faible effort --> Fort effort\n  y-axis Faible impact --> Fort impact\n  quadrant-1 À planifier\n  quadrant-2 À faire\n  quadrant-3 À ignorer\n  quadrant-4 À déléguer\n  Idée A: [0.3, 0.8]\n  Idée B: [0.7, 0.4]",
  },
  { label: "Parcours utilisateur", code: "journey\n  title Capturer une idée\n  section Capture\n    Ouvrir Brain: 5: Moi\n    Écrire: 4: Moi\n  section Relier\n    Voir les suggestions: 5: Moi" },
];

const mermaidCache = new Map();
const drawingCache = new Map();
let mermaidSequence = 0;
let diagramSession = null;
let drawingSession = null;
let excalidrawLoading = null;
let diagramPreviewTimer = null;

const cssVar = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const isDark = () => getComputedStyle(document.documentElement).colorScheme.includes("dark");

function initMermaid() {
  BrainMermaid.mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: "base",
    htmlLabels: false,
    fontFamily: "Inter, -apple-system, sans-serif",
    flowchart: { htmlLabels: false, curve: "basis" },
    themeVariables: {
      darkMode: isDark(),
      fontFamily: "Inter, -apple-system, sans-serif",
      fontSize: "14px",
      background: cssVar("--surface"),
      primaryColor: cssVar("--accent-soft"),
      primaryTextColor: cssVar("--text"),
      primaryBorderColor: cssVar("--accent"),
      secondaryColor: cssVar("--surface-sunken"),
      tertiaryColor: cssVar("--chip-bg"),
      lineColor: cssVar("--text-secondary"),
      textColor: cssVar("--text"),
      mainBkg: cssVar("--accent-soft"),
      nodeBorder: cssVar("--accent"),
      clusterBkg: cssVar("--surface-sunken"),
      clusterBorder: cssVar("--border-strong"),
      noteBkgColor: cssVar("--warning-soft"),
      noteBorderColor: cssVar("--warning"),
      noteTextColor: cssVar("--text"),
      edgeLabelBackground: cssVar("--surface"),
      actorBkg: cssVar("--accent-soft"),
      actorBorder: cssVar("--accent"),
      actorTextColor: cssVar("--text"),
      signalColor: cssVar("--text-secondary"),
      signalTextColor: cssVar("--text"),
    },
  });
  mermaidCache.clear();
}

function onThemeChanged() {
  initMermaid();
  blockVersion++;
  editor.refreshBlocks();
  if (!$("#canvas-view").hidden && typeof renderCanvas === "function") renderCanvas();
}

async function renderMermaid(code) {
  if (!mermaidCache.has(code)) {
    const id = `mmd-${++mermaidSequence}`;
    const promise = BrainMermaid.mermaid.render(id, code).then(
      (result) => result.svg,
      (error) => {
        document.getElementById(`d${id}`)?.remove();
        mermaidCache.delete(code);
        throw error;
      },
    );
    mermaidCache.set(code, promise);
  }
  return mermaidCache.get(code);
}

const mermaidMessage = (error) => String(error?.message ?? error).split("\n").slice(0, 6).join("\n");

async function getDrawing(id) {
  if (!drawingCache.has(id)) drawingCache.set(id, call("get_drawing", { id }));
  return drawingCache.get(id);
}

function toolButton(label, run) {
  return el("button", {
    class: "btn btn-secondary btn-sm",
    text: label,
    onclick: (event) => {
      event.stopPropagation();
      run(event.currentTarget);
    },
  });
}

function renderBlock(block, body, tools, position) {
  if (block.kind === "mermaid") {
    body.replaceChildren(el("div", { class: "cm-block-loading", text: "Rendu du diagramme..." }));
    renderMermaid(block.content).then(
      (svg) => (body.innerHTML = svg),
      (error) => body.replaceChildren(el("div", { class: "cm-block-error", text: `Diagramme invalide\n${mermaidMessage(error)}` })),
    );
    tools.append(
      toolButton("Modifier", () => openDiagramEditor({ code: block.content, position: position() })),
      toolButton("Copier le SVG", async () => copySvg(await renderMermaid(block.content))),
      toolButton("Exporter", (anchor) => exportSvgMenu(anchor, () => renderMermaid(block.content), "diagramme")),
    );
    return;
  }
  const id = block.content.trim();
  body.classList.add("drawing-svg");
  body.replaceChildren(el("div", { class: "cm-block-loading", text: "Chargement du dessin..." }));
  getDrawing(id).then((drawing) => {
    if (!drawing) return body.replaceChildren(el("div", { class: "cm-block-error", text: "Dessin introuvable." }));
    if (drawing.svg) body.innerHTML = drawing.svg;
    else body.replaceChildren(el("div", { class: "cm-block-placeholder", text: state.platform?.mobile ? "Dessin vide : touche pour dessiner." : "Dessin vide : clique pour dessiner." }));
    body.append(el("div", { class: "cm-block-caption", text: drawing.title }));
  });
  tools.append(
    toolButton("Ouvrir", () => openDrawing(id)),
    toolButton("Exporter", (anchor) => exportDrawingMenu(anchor, id)),
  );
}

function onBlockClick(block, position) {
  if (block.kind === "mermaid" && state.platform?.mobile) {
    const edit = () => openDiagramEditor({ code: block.content, position });
    renderMermaid(block.content).then((svg) => openDiagramViewer(svg, edit), edit);
    return true;
  }
  if (block.kind !== "drawing") return false;
  openDrawing(block.content.trim());
  return true;
}

async function copySvg(svg) {
  await navigator.clipboard.writeText(svg);
  toast("SVG copié");
}

async function svgToPng(svg) {
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  const box = doc.viewBox?.baseVal;
  const width = box?.width || parseFloat(doc.getAttribute("width")) || 800;
  const height = box?.height || parseFloat(doc.getAttribute("height")) || 600;
  doc.setAttribute("width", width);
  doc.setAttribute("height", height);
  const url = URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(doc)], { type: "image/svg+xml" }));
  try {
    const image = new Image();
    await new Promise((resolve, reject) => {
      image.onload = resolve;
      image.onerror = reject;
      image.src = url;
    });
    const scale = 2;
    const surface = document.createElement("canvas");
    surface.width = width * scale;
    surface.height = height * scale;
    const ctx = surface.getContext("2d");
    ctx.fillStyle = cssVar("--surface");
    ctx.fillRect(0, 0, surface.width, surface.height);
    ctx.drawImage(image, 0, 0, surface.width, surface.height);
    const blob = await new Promise((resolve) => surface.toBlob(resolve, "image/png"));
    return new Uint8Array(await blob.arrayBuffer());
  } finally {
    URL.revokeObjectURL(url);
  }
}

async function saveBytes(name, bytes) {
  const path = await call("save_export", { name, bytes: Array.from(bytes) });
  toast(`Exporté dans ${path}`);
}

function exportName() {
  return (state.note?.title || "diagramme").slice(0, 60);
}

function exportSvgMenu(anchor, getSvg, fallback) {
  openMenu(
    anchor,
    [
      { value: "svg", label: "Enregistrer en SVG" },
      { value: "png", label: "Enregistrer en PNG" },
    ],
    null,
    async (format) => {
      try {
        const svg = await getSvg();
        const name = `${exportName() || fallback}.${format}`;
        await saveBytes(name, format === "svg" ? new TextEncoder().encode(svg) : await svgToPng(svg));
      } catch (error) {
        toast(`Export impossible : ${mermaidMessage(error)}`, { error: true });
      }
    },
  );
}

/* Diagram viewer (phones) */

const VIEWER_PADDING = 16;
const VIEWER_MAX_ZOOM = 5;
const viewer = { svg: null, width: 0, height: 0, x: 0, y: 0, zoom: 1, fit: 1, pointers: new Map(), isTap: false, lastTap: null, edit: null };

function openDiagramViewer(svg, edit) {
  closeFloating();
  const stage = $("#viewer-stage");
  stage.innerHTML = svg;
  viewer.svg = stage.querySelector("svg");
  viewer.edit = edit;
  viewer.lastTap = null;
  viewer.pointers.clear();
  const { width, height } = viewer.svg.viewBox.baseVal;
  Object.assign(viewer, { width, height });
  viewer.svg.setAttribute("width", width);
  viewer.svg.setAttribute("height", height);
  viewer.svg.style.maxWidth = "none";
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
  viewer.svg.style.transform = `translate(${viewer.x}px, ${viewer.y}px) scale(${zoom})`;
  $("#viewer-zoom-fit").textContent = `${Math.round(zoom * 100)} %`;
}

function zoomDiagram(factor, at, pan = { x: 0, y: 0 }) {
  const zoom = Math.min(VIEWER_MAX_ZOOM, Math.max(viewer.fit, viewer.zoom * factor));
  const ratio = zoom / viewer.zoom;
  placeDiagram(zoom, at.x - (at.x - viewer.x) * ratio + pan.x, at.y - (at.y - viewer.y) * ratio + pan.y);
}

function zoomDiagramFromCenter(factor) {
  const stage = $("#viewer-stage");
  viewer.svg.classList.add("is-animated");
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
  viewer.svg.classList.remove("is-animated");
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
  viewer.svg.classList.add("is-animated");
  const target = viewer.zoom > viewer.fit * 1.05 ? viewer.fit : Math.max(1, viewer.fit * 2);
  zoomDiagram(target / viewer.zoom, pointer);
}

/* Diagram editor */

function fillTemplates() {
  $("#diagram-template").replaceChildren(
    el("option", { value: "", text: "Partir d'un modèle..." }),
    ...DIAGRAM_TEMPLATES.map((template, index) => el("option", { value: String(index), text: template.label })),
  );
}

async function openDiagramEditor({ code = "", position = null, insertAt = null } = {}) {
  closeFloating();
  diagramSession = { position, insertAt };
  fillTemplates();
  $("#diagram-code").value = code || DIAGRAM_TEMPLATES[0].code;
  $("#diagram-dialog").showModal();
  $("#diagram-code").focus();
  await updateDiagramPreview();
}

async function updateDiagramPreview() {
  const code = $("#diagram-code").value;
  try {
    const svg = await renderMermaid(code);
    if ($("#diagram-code").value !== code) return;
    $("#diagram-preview").innerHTML = svg;
    $("#diagram-error").hidden = true;
  } catch (error) {
    if ($("#diagram-code").value !== code) return;
    $("#diagram-error").textContent = mermaidMessage(error);
    $("#diagram-error").hidden = false;
  }
}

async function saveDiagram() {
  const code = $("#diagram-code").value.trim();
  const session = diagramSession;
  $("#diagram-dialog").close();
  if (!code || !session) return;
  if (session.canvasNode) {
    await session.canvasNode(code);
    return;
  }
  if (session.position !== null && editor.replaceBlock(session.position, code)) return;
  editor.insertBlock("mermaid", code, session.insertAt ?? undefined);
}

/* Drawings (Excalidraw) */

function loadExcalidraw() {
  if (window.BrainExcalidraw) return Promise.resolve();
  excalidrawLoading ??= new Promise((resolve, reject) => {
    window.EXCALIDRAW_ASSET_PATH = new URL("vendor/excalidraw/", location.href).href;
    document.head.append(el("link", { rel: "stylesheet", href: "vendor/excalidraw/excalidraw.css" }));
    const script = el("script", { src: "vendor/excalidraw/excalidraw.js" });
    script.onload = resolve;
    script.onerror = () => {
      excalidrawLoading = null;
      reject(new Error("Excalidraw n'a pas pu être chargé."));
    };
    document.head.append(script);
  });
  return excalidrawLoading;
}

async function createDrawing(title = "Dessin") {
  return call("create_drawing", { title });
}

async function insertNewDrawing(at) {
  const drawing = await createDrawing();
  editor.insertBlock("drawing", drawing.id, at);
  await openDrawing(drawing.id);
}

async function openDrawing(id) {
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
  blockVersion++;
  editor.refreshBlocks();
  if (!$("#canvas-view").hidden && typeof reloadCanvas === "function") await reloadCanvas();
}

function exportDrawingMenu(anchor, id) {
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

/* Wiring */

EXTRA_SLASH.push(
  { label: "Dessin à main levée", detail: "Excalidraw", run: (at) => insertNewDrawing(at) },
  { label: "Diagramme (éditeur)", detail: "Mermaid", run: (at) => openDiagramEditor({ insertAt: at }) },
  ...DIAGRAM_TEMPLATES.map((template) => ({
    label: `Diagramme : ${template.label}`,
    detail: "Mermaid",
    run: (at) => editor.insertBlock("mermaid", template.code, at),
  })),
);

$("#diagram-code").addEventListener("input", () => {
  clearTimeout(diagramPreviewTimer);
  diagramPreviewTimer = setTimeout(updateDiagramPreview, 250);
});
$("#diagram-code").addEventListener("keydown", (event) => {
  if (event.key === "Tab") {
    event.preventDefault();
    const area = event.currentTarget;
    const at = area.selectionStart;
    area.setRangeText("  ", at, area.selectionEnd, "end");
    area.dispatchEvent(new Event("input"));
  } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
    event.preventDefault();
    saveDiagram();
  }
});
$("#diagram-template").addEventListener("change", (event) => {
  const template = DIAGRAM_TEMPLATES[Number(event.target.value)];
  if (!template) return;
  $("#diagram-code").value = template.code;
  event.target.value = "";
  updateDiagramPreview();
});
$("#diagram-save").addEventListener("click", saveDiagram);
$("#diagram-cancel").addEventListener("click", () => $("#diagram-dialog").close());
$("#diagram-copy").addEventListener("click", async () => {
  try {
    await copySvg(await renderMermaid($("#diagram-code").value));
  } catch (error) {
    toast(`Diagramme invalide : ${mermaidMessage(error)}`, { error: true });
  }
});
$("#diagram-export").addEventListener("click", (event) => exportSvgMenu(event.currentTarget, () => renderMermaid($("#diagram-code").value), "diagramme"));

const viewerStage = $("#viewer-stage");
viewerStage.addEventListener("pointerdown", onViewerPointerDown);
viewerStage.addEventListener("pointermove", onViewerPointerMove);
viewerStage.addEventListener("pointerup", onViewerPointerUp);
viewerStage.addEventListener("pointercancel", onViewerPointerUp);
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

$("#drawing-close").addEventListener("click", closeDrawing);
$("#drawing-title").addEventListener("change", saveDrawing);
$("#drawing-export").addEventListener("click", async (event) => {
  await saveDrawing();
  if (drawingSession) exportDrawingMenu(event.currentTarget, drawingSession.id);
});
// Escape belongs to Excalidraw (deselect, close menus); the drawing closes with "Terminer".
$("#drawing-dialog").addEventListener("cancel", (event) => event.preventDefault());

matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
  if (state.theme === "system") onThemeChanged();
});

initMermaid();
