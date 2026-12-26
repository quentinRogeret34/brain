import { call } from "../core/backend.js";
import { $, autosize } from "../core/dom.js";
import { refreshNotes } from "../core/notes.js";
import { UNTITLED } from "../core/state.js";
import { normalize } from "../core/text.js";
import { toast } from "../core/toast.js";
import { editor } from "./editor.js";
import { refreshNoteLinks } from "./links.js";
import { onEdit } from "./note.js";
import { flushSave } from "./save.js";

let titleAtFocus = "";
let titleWidth = 0;

async function onTitleCommit() {
  const before = titleAtFocus.trim();
  const after = $("#title").value.trim();
  titleAtFocus = $("#title").value;
  if (!before || normalize(before) === normalize(after)) return;
  await flushSave();
  const sources = await call("backlinks_for_title", { title: before });
  if (!sources.length) return;
  const count = sources.length;
  toast(`${count} note${count > 1 ? "s" : ""} pointe${count > 1 ? "nt" : ""} encore vers « ${before} »`, {
    action: "Mettre à jour les liens",
    onAction: async () => {
      const changed = await call("retarget_links", { oldTitle: before, newTitle: after || UNTITLED });
      toast(`${changed} lien${changed > 1 ? "s" : ""} mis à jour`);
      await refreshNotes();
      await refreshNoteLinks();
    },
  });
}

export function bindTitle() {
  new ResizeObserver(([{ contentRect }]) => {
    if (contentRect.width === titleWidth) return;
    titleWidth = contentRect.width;
    autosize($("#title"));
  }).observe($("#title"));

  $("#title").addEventListener("input", onEdit);
  $("#title").addEventListener("focus", () => (titleAtFocus = $("#title").value));
  $("#title").addEventListener("blur", onTitleCommit);
  $("#title").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      editor.focus(true);
    }
  });
}
