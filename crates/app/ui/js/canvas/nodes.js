import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { createDrawing, openDrawing } from "../diagrams/drawings.js";
import { diagramSession, openDiagramEditor } from "../diagrams/editor.js";
import { DIAGRAM_TEMPLATES } from "../diagrams/templates.js";
import { trashNote } from "../note/actions.js";
import { refreshBoards } from "../shell/sidebar.js";
import { CARD_H, CARD_W, SECTION_H, SECTION_W, canvas, reloadCanvas, renderCanvas, snap } from "./canvas.js";
import { viewportCenter } from "./view.js";

export async function createCard(x, y) {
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

export async function editCanvasDiagram(item, code, defaultTitle) {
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

export function editNodeTitle(node) {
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

export async function deleteSelectedNode() {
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

export function bindCanvasNodes() {
  $("#canvas-add-note").addEventListener("click", () => {
    const center = viewportCenter();
    createCard(center.x - CARD_W / 2, center.y - CARD_H / 2);
  });
  $("#canvas-add-section").addEventListener("click", addSection);
  $("#canvas-add-drawing").addEventListener("click", addCanvasDrawing);
  $("#canvas-add-diagram").addEventListener("click", addCanvasDiagram);
  $("#canvas-add-board").addEventListener("click", (event) => addSubBoard(event.currentTarget));
}
