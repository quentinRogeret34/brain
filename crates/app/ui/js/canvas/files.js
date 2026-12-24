import { call } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { boardName } from "../core/state.js";
import { plainText } from "../core/text.js";
import { toast } from "../core/toast.js";
import { refreshBoards } from "../shell/sidebar.js";
import { CARD_H, CARD_W, canvas, canvasLinks, canvasView, edgeCurve, nodeTitle, openCanvas } from "./canvas.js";
import { canvasBounds } from "./view.js";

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

export function bindCanvasFiles() {
  $("#canvas-export").addEventListener("click", (event) => exportCanvas(event.currentTarget));
  $("#canvas-import").addEventListener("click", () => $("#canvas-file").click());
  $("#canvas-file").addEventListener("change", async (event) => {
    const [file] = event.target.files;
    event.target.value = "";
    if (file) await importJsonCanvas(file);
  });
}
