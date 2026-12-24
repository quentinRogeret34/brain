import { call, invoke, listen } from "../core/backend.js";
import { dailyTitle, dateKey } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { editor } from "../note/editor.js";
import { openNote } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { refreshReminders } from "../reminders/reminders.js";
import { formatCanonicalTag, formatReminderLabel } from "../reminders/tags.js";
import { refreshBoards } from "../shell/sidebar.js";
import { createMeter } from "./meter.js";
import { splitTitle, tomorrowMorning } from "./spoken.js";

let phase = "idle";
let meter = null;
let text = "";

const dialog = () => $("#voice-dialog");

function setPhase(next) {
  phase = next;
  dialog().dataset.phase = next;
}

export async function startDictation() {
  if (state.platform?.os !== "ios" || phase === "starting" || phase === "listening") return;
  closeFloating();
  document.activeElement?.blur?.();
  text = "";
  renderListening();
  setPhase("starting");
  if (!dialog().open) dialog().showModal();
  try {
    await invoke("voice_start");
    if (phase !== "starting") return invoke("voice_cancel");
    setPhase("listening");
    meter.startClock();
    $("#voice-hint").textContent = "Je t'écoute...";
  } catch (error) {
    if (phase === "starting") renderError(String(error));
  }
}

function close() {
  const wasRecording = ["starting", "listening", "finishing"].includes(phase);
  setPhase("idle");
  if (wasRecording) invoke("voice_cancel").catch(() => {});
  if (dialog().open) dialog().close();
}

function stop() {
  if (phase !== "listening") return;
  setPhase("finishing");
  meter.stopClock();
  meter.flatten();
  $("#voice-hint").textContent = "Un instant...";
  invoke("voice_stop").catch((error) => renderError(String(error)));
}

function renderListening() {
  meter?.stopClock();
  meter = createMeter();
  dialog().replaceChildren(
    el("p", { class: "voice-hint", id: "voice-hint", role: "status", text: "Préparation du micro..." }),
    el("p", { class: "voice-text is-empty", id: "voice-text", text: "« Rappelle-moi demain à 9 h d'appeler Paul »" }),
    meter.node,
    el("button", { type: "button", class: "voice-orb", id: "voice-orb", "aria-label": "Terminer la dictée", onclick: stop }, icon("mic")),
    el(
      "div",
      { class: "voice-actions" },
      el("button", { type: "button", class: "btn btn-secondary", text: "Annuler", onclick: close }),
      el("button", { type: "button", class: "btn btn-primary", text: "Terminer", onclick: stop }),
    ),
  );
}

function renderError(message) {
  setPhase("error");
  dialog().replaceChildren(
    el("h2", { class: "dialog-title", text: "Dictée impossible" }),
    el("p", { class: "voice-message", role: "alert", text: message }),
    el(
      "div",
      { class: "voice-actions" },
      el("button", { type: "button", class: "btn btn-secondary", text: "Fermer", onclick: close }),
      el("button", { type: "button", class: "btn btn-primary", onclick: restart }, icon("mic"), "Réessayer"),
    ),
  );
}

function restart() {
  setPhase("idle");
  startDictation();
}

async function review(spoken) {
  const intent = await call("interpret_dictation", { text: spoken });
  if (phase !== "listening" && phase !== "finishing") return;
  setPhase("review");
  const inNote = state.view === "note" && Boolean(state.note);
  const when = new Date(intent.remind_at ?? tomorrowMorning());
  let isReminder = intent.is_reminder;
  let edited = false;

  const field = el("textarea", { class: "input voice-field", rows: "4", "aria-label": "Texte dicté" });
  field.addEventListener("input", () => (edited = true));
  const date = el("input", { class: "input", type: "date", value: dateKey(when) });
  const time = el("input", { class: "input", type: "time", value: when.toTimeString().slice(0, 5) });
  const repeat = el(
    "select",
    {},
    el("option", { value: "", text: "Une seule fois" }),
    el("option", { value: "daily", text: "Tous les jours" }),
    el("option", { value: "weekdays", text: "Jours ouvrés" }),
    el("option", { value: "weekly", text: "Chaque semaine" }),
    el("option", { value: "monthly", text: "Chaque mois" }),
  );
  repeat.value = intent.recurrence ?? "";
  const hint = !intent.remind_at
    ? "Aucune date entendue : demain à 9 h par défaut."
    : intent.time_guessed
      ? "Heure non précisée : vérifie-la avant d'enregistrer."
      : null;
  const schedule = el(
    "div",
    { class: "voice-schedule" },
    el("label", { class: "field-inline" }, el("span", { class: "field-label", text: "Date" }), date),
    el("label", { class: "field-inline" }, el("span", { class: "field-label", text: "Heure" }), time),
    el(
      "label",
      { class: "field-inline voice-repeat" },
      el("span", { class: "field-label", text: "Récurrence" }),
      el("span", { class: "select" }, repeat, icon("chevron-down")),
    ),
    hint && el("p", { class: "voice-message voice-repeat", text: hint }),
  );
  const save = el("button", { type: "button", class: "btn btn-primary" });
  const tabs = [
    el("button", { type: "button", role: "tab", text: "Note", onclick: () => choose(false) }),
    el("button", { type: "button", role: "tab", text: "Rappel", onclick: () => choose(true) }),
  ];

  function choose(reminder) {
    isReminder = reminder;
    if (!edited) field.value = reminder ? intent.text : spoken;
    schedule.hidden = !reminder;
    tabs.forEach((tab, i) => {
      const active = Boolean(i) === reminder;
      tab.classList.toggle("is-active", active);
      tab.setAttribute("aria-selected", String(active));
    });
    save.textContent = reminder ? "Créer le rappel" : inNote ? "Insérer dans la note" : "Créer la note";
  }

  save.addEventListener("click", async () => {
    const value = field.value.trim();
    const at = new Date(`${date.value}T${time.value || "09:00"}`);
    if (!value) return field.focus();
    if (isReminder && Number.isNaN(at.getTime())) return date.focus();
    if (isReminder && at.getTime() <= Date.now()) return toast("Cette heure est déjà passée", { icon: "clock" });
    save.disabled = true;
    try {
      if (isReminder) await saveReminder(value, at.getTime(), repeat.value || null, inNote);
      else await saveNote(value, inNote);
      close();
    } finally {
      save.disabled = false;
    }
  });

  dialog().replaceChildren(
    el("div", { class: "segmented voice-kind", role: "tablist", "aria-label": "Type" }, ...tabs),
    field,
    schedule,
    el(
      "div",
      { class: "voice-actions" },
      el("button", { type: "button", class: "btn btn-secondary", text: "Annuler", onclick: close }),
      el("button", { type: "button", class: "icon-btn voice-again", "aria-label": "Dicter à nouveau", onclick: restart }, icon("mic")),
      save,
    ),
  );
  choose(isReminder);
}

async function saveReminder(value, at, recurrence, inNote) {
  const line = `- [ ] ${value.replace(/\s+/g, " ")} ${formatCanonicalTag(at, recurrence)}`;
  if (inNote) {
    insertInNote(line, true);
    await flushSave();
    await refreshReminders();
    toast("Rappel programmé", { icon: "bell", detail: formatReminderLabel(at, recurrence).label });
  } else {
    const today = new Date();
    await call("capture_to_daily", { date: dateKey(today), title: dailyTitle(today), line });
  }
}

async function saveNote(value, inNote) {
  if (inNote) return insertInNote(value, false);
  const boardId = state.view === "board" ? state.boardId : null;
  const { title, body } = splitTitle(value);
  const item = await call("create_note", { boardId });
  await call("save_item", { id: item.id, title, body });
  await refreshBoards();
  await openNote(item.id);
}

/** Inserts without focusing the editor, which would bring the keyboard up. */
function insertInNote(value, ownLine) {
  const view = editor.view;
  // A note opened without placing the cursor has it at the very start: add at the end instead.
  const untouched = view.state.selection.main.head === 0;
  const head = untouched ? view.state.doc.length : view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  const at = ownLine ? line.to : head;
  const before = view.state.doc.sliceString(line.from, at);
  const glue = ownLine || untouched ? (before.trim() ? "\n" : "") : before && !/\s$/.test(before) ? " " : "";
  const insert = glue + value;
  view.dispatch({ changes: { from: at, insert }, selection: { anchor: at + insert.length }, scrollIntoView: true });
}

export function bindDictation() {
  if (state.platform?.os !== "ios") return;
  document.body.classList.add("has-voice");
  $("#voice-fab").addEventListener("click", startDictation);
  dialog().addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) stop();
  });
  listen("voice-text", ({ payload }) => {
    if (phase !== "listening" && phase !== "finishing" && phase !== "starting") return;
    text = payload;
    const target = $("#voice-text");
    if (!target || !text) return;
    target.textContent = text;
    target.classList.remove("is-empty");
    target.scrollTop = target.scrollHeight;
  });
  listen("voice-level", ({ payload }) => {
    if (phase !== "listening") return;
    $("#voice-orb")?.style.setProperty("--level", payload.toFixed(2));
    meter.push(payload);
  });
  listen("voice-end", ({ payload }) => {
    if (phase !== "listening" && phase !== "finishing" && phase !== "starting") return;
    const spoken = (payload.text || text).trim();
    if (spoken) review(spoken);
    else renderError(payload.error ?? "Je n'ai rien entendu. Parle un peu plus près du micro.");
  });
}
