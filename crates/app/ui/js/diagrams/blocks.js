import { el } from "../core/dom.js";
import { state } from "../core/state.js";
import { drawingSvg, exportDrawingMenu, getDrawing, openDrawing } from "./drawings.js";
import { openDiagramEditor } from "./editor.js";
import { copySvg, exportSvgMenu } from "./export.js";
import { mermaidMessage, renderMermaid } from "./mermaid.js";
import { openDiagramViewer } from "./viewer.js";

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

export function renderBlock(block, body, tools, position) {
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
    if (drawing.svg) body.replaceChildren(drawingSvg(drawing.svg));
    else body.replaceChildren(el("div", { class: "cm-block-placeholder", text: state.platform?.mobile ? "Dessin vide : touche pour dessiner." : "Dessin vide : clique pour dessiner." }));
    body.append(el("div", { class: "cm-block-caption", text: drawing.title }));
  });
  tools.append(
    toolButton("Ouvrir", () => openDrawing(id)),
    toolButton("Exporter", (anchor) => exportDrawingMenu(anchor, id)),
  );
}

export function onBlockClick(block, position) {
  if (block.kind === "mermaid" && state.platform?.mobile) {
    const edit = () => openDiagramEditor({ code: block.content, position });
    renderMermaid(block.content).then((svg) => openDiagramViewer(svg, edit), edit);
    return true;
  }
  if (block.kind !== "drawing") return false;
  openDrawing(block.content.trim());
  return true;
}
