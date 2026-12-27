import { createMentionChip } from "../connectors/mention-chip.js";
import { searchResources } from "../connectors/resources.js";
import { onNotesChanged } from "../core/notes.js";
import { openLink } from "../core/routes.js";
import { findByTitle, state } from "../core/state.js";
import { onBlockClick, renderBlock } from "../diagrams/blocks.js";
import { insertNewDrawing } from "../diagrams/drawings.js";
import { openDiagramEditor } from "../diagrams/editor.js";
import { DIAGRAM_TEMPLATES } from "../diagrams/templates.js";
import { openEditorInsertPicker, openInlineTagMenu } from "../reminders/picker.js";
import { completeReminderQuery, describeReminderTag } from "../reminders/tags.js";
import { createImage, insertFiles, openImage, saveAttachment, showsImage } from "./attachments.js";
import { createEditor, editor } from "./editor.js";
import { hoverLink } from "./link-preview.js";
import { onEdit } from "./note.js";
import { createWebLinkChip, openWebLink } from "./web-links.js";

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

export function bindEditor() {
  createEditor({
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
    createMentionChip: (mention) => createMentionChip(mention),
    createWebLinkChip: (link) => createWebLinkChip(link),
    onOpenWebLink: (url) => openWebLink(url),
    showsImage: (url) => showsImage(url),
    createImage: (image) => createImage(image),
    onOpenImage: (image) => openImage(image),
    onSaveFile: (id, name) => saveAttachment(id, name),
    onFiles: (files, pos) => insertFiles(files, pos),
    describeReminder: (tag, done) => describeReminderTag(tag, done),
    completeReminder: (query) => completeReminderQuery(query),
  });
  onNotesChanged(() => editor.refreshLinks());
}
