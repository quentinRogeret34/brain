import { call } from "../core/backend.js";
import { openMenu } from "../core/menu.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { cssVar, mermaidMessage } from "./mermaid.js";

export async function copySvg(svg) {
  await navigator.clipboard.writeText(svg);
  toast("SVG copié");
}

export async function svgToPng(svg) {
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

export async function saveBytes(name, bytes) {
  const path = await call("save_export", { name, bytes: Array.from(bytes) });
  toast(`Exporté dans ${path}`);
}

function exportName() {
  return (state.note?.title || "diagramme").slice(0, 60);
}

export function exportSvgMenu(anchor, getSvg, fallback) {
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
