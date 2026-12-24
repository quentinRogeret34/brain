import { reloadCanvas } from "../canvas/canvas.js";
import { call, invoke } from "../core/backend.js";
import { $, autosize } from "../core/dom.js";
import { state } from "../core/state.js";
import { commonEnds } from "../core/text.js";
import { updateFeed } from "../feed/feed.js";
import { editor } from "../note/editor.js";
import { refreshNoteLinks } from "../note/links.js";
import { renderNoteChrome } from "../note/note.js";
import { cancelSave, hasUnsavedEdits } from "../note/save.js";
import { refreshBoards } from "./sidebar.js";

let lastDataVersion = null;

async function pollDataVersion() {
  if (document.hidden) return;
  const version = await invoke("data_version").catch(() => null);
  if (version === null) return;
  if (lastDataVersion !== null && version !== lastDataVersion) await onExternalChange();
  lastDataVersion = version;
}

export async function onExternalChange() {
  await refreshBoards();
  if (state.view === "note" && state.note) {
    if (hasUnsavedEdits()) return;
    const fresh = await call("get_item", { id: state.note.id });
    if (!fresh || fresh.updated_at === state.note.updated_at) return;
    const doc = editor.getDoc();
    if (fresh.body !== doc) {
      // Only what differs, to leave the cursor and the scroll where they are.
      const [prefix, suffix] = commonEnds(doc, fresh.body);
      editor.view.dispatch({
        changes: { from: prefix, to: doc.length - suffix, insert: fresh.body.slice(prefix, fresh.body.length - suffix) },
      });
      cancelSave();
      $("#saved-state").textContent = "";
    }
    if (document.activeElement !== $("#title")) {
      $("#title").value = fresh.title;
      autosize($("#title"));
    }
    state.note = fresh;
    state.indexedText[fresh.id] = `${fresh.title}\n\n${fresh.body}`;
    renderNoteChrome();
    refreshNoteLinks();
  } else if (!$("#canvas-view").hidden) {
    await reloadCanvas();
  } else {
    updateFeed();
  }
}

export function bindExternalChanges() {
  setInterval(pollDataVersion, 3000);
}
