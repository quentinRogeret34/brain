import { call } from "../core/backend.js";
import { el } from "../core/dom.js";
import { onOutsideChange } from "../core/notes.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { openViewer } from "../diagrams/viewer.js";
import { editor } from "./editor.js";

const REFERENCE = "attachment:";
const DRIVE = /drive\.google\.com|googleusercontent\.com/i;

/** A private note asks nothing to the web, and Drive only shows its images to a signed-in browser. */
export function showsImage(url) {
  if (url.startsWith(REFERENCE)) return true;
  return url.startsWith("https://") && !DRIVE.test(url) && !state.note?.private;
}

/** How to show an image whose file was not on this device, by box. */
const retries = new WeakMap();

const load = (id) => call("get_attachment", { id });

export function createImage({ url, label, onResize }) {
  const image = el("img", { alt: label, title: `Agrandir ${label} (⌥clic pour éditer)`, draggable: "false", referrerpolicy: "no-referrer", onload: onResize });
  const box = el("span", { class: "cm-image" }, image);
  const fail = () => {
    box.replaceChildren(el("span", { class: "cm-image-missing", text: `Image indisponible : ${label}` }));
    onResize();
  };
  image.addEventListener("error", fail);
  if (!url.startsWith(REFERENCE)) {
    image.src = url;
    return box;
  }
  const show = async () => {
    const file = await load(url.slice(REFERENCE.length)).catch(() => null);
    if (!file) return fail();
    box.replaceChildren(image);
    image.src = `data:${file.mime};base64,${file.data}`;
  };
  retries.set(box, show);
  show();
  return box;
}

/** The files of a note can come after its text, while it is open. */
export function bindAttachments() {
  onOutsideChange(() => {
    for (const missing of document.querySelectorAll(".cm-image-missing")) retries.get(missing.parentElement)?.();
  });
}

export function openImage({ image, label, edit }) {
  const content = el("img", { src: image.src, alt: label, draggable: "false", referrerpolicy: "no-referrer" });
  openViewer({ content, width: image.naturalWidth, height: image.naturalHeight, label, edit });
}

/** Saved rather than opened: the file can come from an agent. */
export async function saveAttachment(id, name) {
  const file = await load(id);
  if (!file) return toast("Fichier absent de cet appareil : il arrivera avec la synchronisation.", { error: true });
  const bytes = Uint8Array.from(atob(file.data), (char) => char.charCodeAt(0));
  const path = await call("save_export", { name, bytes: Array.from(bytes) });
  toast("Fichier enregistré", { detail: path });
}

function base64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.slice(reader.result.indexOf(",") + 1));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

export async function insertFiles(files, at) {
  const note = state.note?.id;
  const added = [];
  for (const file of files) added.push(await call("add_attachment", { name: file.name, data: await base64(file) }));
  if (state.note?.id === note) editor.insertText(added.join("\n"), at);
}
