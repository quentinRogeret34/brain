import { $ } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { toast } from "../core/toast.js";
import { editor } from "../note/editor.js";
import { copySvg, exportSvgMenu } from "./export.js";
import { mermaidMessage, renderMermaid } from "./mermaid.js";
import { DIAGRAM_TEMPLATES, fillTemplates } from "./templates.js";

export let diagramSession = null;
let diagramPreviewTimer = null;

export async function openDiagramEditor({ code = "", position = null, insertAt = null } = {}) {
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

export function bindDiagramEditor() {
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
}
