import { createMentionChip } from "../connectors/mention-chip.js";
import { searchResources } from "../connectors/resources.js";
import { $ } from "../core/dom.js";
import { findByTitle, state } from "../core/state.js";
import { onBlockClick, renderBlock } from "../diagrams/blocks.js";
import { insertNewDrawing } from "../diagrams/drawings.js";
import { openDiagramEditor } from "../diagrams/editor.js";
import { DIAGRAM_TEMPLATES } from "../diagrams/templates.js";
import { openEditorInsertPicker, openInlineTagMenu } from "../reminders/picker.js";
import { completeReminderQuery, describeReminderTag } from "../reminders/tags.js";
import { hoverLink } from "./link-preview.js";
import { openLink } from "./links.js";
import { onEdit } from "./save.js";
import { createWebLinkChip, openWebLink } from "./web-links.js";

let blockVersion = 0;

const EXTRA_SLASH = [
  { label: "Rappel", detail: "@rappel", run: (at) => openEditorInsertPicker(at) },
  { label: "Dessin à main levée", detail: "Excalidraw", run: (at) => insertNewDrawing(at) },
  { label: "Diagramme (éditeur)", detail: "Mermaid", run: (at) => openDiagramEditor({ insertAt: at }) },
  ...DIAGRAM_TEMPLATES.map((template) => ({
    label: `Diagramme : ${template.label}`,
    detail: "Mermaid",
    run: (at) => editor.insertBlock("mermaid", template.code, at),
  })),
];

export const editor = BrainEditor.create($("#body"), {
  placeholderText: "Écris tes idées... Tape / pour un bloc, [[ pour une note, @ pour mentionner (rappel, commit, branche, Drive).",
  onChange: () => onEdit(),
  onOpenLink: (title) => openLink(title),
  onHoverLink: (title, anchor) => hoverLink(title, anchor),
  onReminderClick: (ctx) => openInlineTagMenu(ctx),
  onOpenReminderPicker: (pos) => openEditorInsertPicker(pos),
  getNoteTitles: () => state.allItems.filter((item) => item.id !== state.note?.id).map((item) => item.title),
  searchResources: (query, kind) => searchResources(query, kind),
  isResolved: (title) => findByTitle(title) !== null,
  extraSlash: EXTRA_SLASH,
  renderBlock: (...args) => renderBlock(...args),
  onBlockClick: (...args) => onBlockClick(...args),
  blockVersion: () => blockVersion,
  createMentionChip: (mention) => createMentionChip(mention),
  createWebLinkChip: (link) => createWebLinkChip(link),
  onOpenWebLink: (url) => openWebLink(url),
  describeReminder: (tag, done) => describeReminderTag(tag, done),
  completeReminder: (query) => completeReminderQuery(query),
});

/** Draws the diagrams and drawings of the open note again. */
export function redrawBlocks() {
  blockVersion++;
  editor.refreshBlocks();
}
