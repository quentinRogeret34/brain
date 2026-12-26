import { call } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { STATUS_ORDER, state, statusLabel } from "../core/state.js";
import { toast } from "../core/toast.js";
import { loadFeed, updateFeed } from "../feed/feed.js";
import { openNoteReminderPicker } from "../reminders/picker.js";
import { toggleFocus } from "../shell/focus-mode.js";
import { back } from "../shell/navigation.js";
import { refreshBoards } from "../shell/sidebar.js";
import { pageWidthSlider } from "../shell/theme.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { editor } from "./editor.js";
import { renderInspector } from "./inspector.js";
import { openNote, renderNoteChrome } from "./note.js";
import { cancelSave } from "./save.js";

export async function togglePin(item) {
  await call("set_pinned", { id: item.id, pinned: !item.pinned_at });
  await loadFeed();
}

/** Notes are linked by title, so one without a title, or with a character of the link syntax, has no link. */
export function linkOption(title) {
  return title.trim() && !/[[\]|]/.test(title) ? [{ value: "link", label: "Copier le lien", icon: "link" }] : [];
}

export async function copyLink(title) {
  await navigator.clipboard.writeText(`[[${title.trim()}]]`);
  toast("Lien copié", { detail: "Colle-le dans le chat ou dans une note" });
}

export async function copyMarkdown(item) {
  const text = item.title ? `# ${item.title}\n\n${item.body}` : item.body;
  await navigator.clipboard.writeText(text.trim());
  toast("Note copiée en Markdown");
}

export async function trashNote(id) {
  const wasOpen = state.note?.id === id;
  const tab = state.tabs.indexOf(id);
  if (tab >= 0) {
    state.tabs.splice(tab, 1);
    state.tabIndex = Math.max(0, Math.min(state.tabIndex, state.tabs.length - 1));
  }
  if (wasOpen) cancelSave();
  await call("trash_item", { id });
  scheduleAutoSync();
  toast("Note mise à la corbeille", {
    icon: "trash",
    action: "Annuler",
    onAction: async () => {
      await call("restore_item", { id });
      await refreshBoards();
      if (wasOpen) await openNote(id);
      else updateFeed();
    },
  });
  await refreshBoards();
  if (wasOpen) await back();
  else updateFeed();
}

export function reminderAnchor() {
  const bell = $("#remind-note");
  return bell.offsetParent ? bell : $("#note-more");
}

export function openNoteMenu(anchor) {
  const note = state.note;
  const actions = {
    remind: () => openNoteReminderPicker(anchor, note),
    status: () => openStatusMenu(anchor, note.status, setNoteStatus),
    pin: toggleNotePin,
    private: toggleNotePrivate,
    review: toggleNoteReview,
    link: () => copyLink($("#title").value),
    copy: () => copyMarkdown({ title: $("#title").value, body: editor.getDoc() }),
    focus: () => toggleFocus(true),
    trash: () => trashNote(note.id),
  };
  openMenu(
    anchor,
    [
      ...(reminderAnchor() === anchor ? [{ value: "remind", label: "Programmer un rappel", icon: "bell" }] : []),
      { value: "status", label: note.status ? `Statut : ${statusLabel(note.status)}` : "Définir un statut", icon: "circle-dot" },
      { value: "pin", label: note.pinned_at ? "Désépingler" : "Épingler", icon: "pin" },
      { value: "private", label: note.private ? "Rendre accessible à l'IA" : "Marquer comme privée", icon: "lock" },
      { value: "review", label: note.next_review_at ? "Retirer des révisions" : "Ajouter aux révisions", icon: "restore" },
      ...linkOption($("#title").value),
      { value: "copy", label: "Copier en Markdown", icon: "copy" },
      { value: "focus", label: "Mode focus", icon: "maximize" },
      { separator: true },
      { value: "trash", label: "Mettre à la corbeille", icon: "trash" },
    ],
    null,
    (action) => actions[action](),
    !state.platform?.mobile && el("label", { class: "menu-field" }, "Largeur des pages", pageWidthSlider()),
  );
}

export function openStatusMenu(anchor, current, onPick) {
  openMenu(
    anchor,
    STATUS_ORDER.map((status) => ({ value: status, label: statusLabel(status), status })),
    current ?? null,
    onPick,
  );
}

export async function setNoteStatus(status) {
  await call("set_status", { id: state.note.id, status });
  state.note.status = status;
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

export async function toggleNotePin() {
  const pinned = !state.note.pinned_at;
  await call("set_pinned", { id: state.note.id, pinned });
  state.note.pinned_at = pinned ? Date.now() : null;
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

export async function toggleNotePrivate() {
  const next = !state.note.private;
  await call("set_private", { id: state.note.id, private: next });
  state.note.private = next;
  toast(next ? "Note marquée privée : exclue de l'IA cloud" : "Note accessible aux agents IA");
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

export async function toggleNoteReview() {
  const note = state.note;
  const enabled = !note.next_review_at;
  const updated = await call("set_review", { id: note.id, enabled });
  Object.assign(note, { next_review_at: updated.next_review_at, review_count: updated.review_count });
  toast(enabled ? "Ajoutée aux révisions, première demain" : "Retirée des révisions");
  scheduleAutoSync();
  renderInspector();
  await refreshBoards();
}

export function bindNoteActions() {
  $("#note-status").addEventListener("click", (event) => openStatusMenu(event.currentTarget, state.note.status, setNoteStatus));
  $("#pin-note").addEventListener("click", toggleNotePin);
  $("#remind-note")?.addEventListener("click", (event) => openNoteReminderPicker(event.currentTarget, state.note));
  $("#private-note")?.addEventListener("click", toggleNotePrivate);
  $("#note-more").addEventListener("click", (event) => openNoteMenu(event.currentTarget));
}
