import { el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { editor } from "../note/editor.js";
import { prepareTomorrow } from "./daily.js";
import { openNoteReminderPicker } from "./picker.js";
import { completeReminder, dismissReminder, jumpToReminder, openSnoozeMenu } from "./reminders.js";
import { onRemindersChanged, remState } from "./state.js";
import { formatReminderLabel, localDateKey } from "./tags.js";

function reminderRowNode(rem) {
  const info = formatReminderLabel(rem.remind_at, rem.recurrence, false);
  return el(
    "li",
    { class: `reminder-row is-${info.state}` },
    el(
      "button",
      {
        type: "button",
        class: "reminder-main",
        onclick: () => jumpToReminder(rem),
      },
      el("span", { class: `reminder-dot is-${info.state}` }),
      el("span", { class: "reminder-text", text: rem.source === "note" ? rem.item_title || UNTITLED : rem.line_text }),
      rem.source === "inline" && rem.item_title
        ? el("span", { class: "chip chip-quiet", text: rem.item_title })
        : null,
    ),
    el("span", { class: `reminder-time is-${info.state}`, title: info.tooltip }, icon(rem.recurrence ? "repeat" : "bell"), el("span", { text: info.label })),
    el(
      "div",
      { class: "reminder-actions" },
      el("button", {
        type: "button",
        class: "btn btn-secondary btn-sm",
        title: "Marquer comme fait",
        onclick: () => completeReminder(rem),
      }, icon("check"), el("span", { text: "Fait" })),
      el("button", {
        type: "button",
        class: "icon-btn icon-btn-sm",
        title: "Reporter",
        "aria-label": "Reporter",
        onclick: (e) => openSnoozeMenu(e.currentTarget, rem),
      }, icon("clock")),
      el("button", {
        type: "button",
        class: "icon-btn icon-btn-sm",
        title: "Ignorer",
        "aria-label": "Ignorer",
        onclick: () => dismissReminder(rem),
      }, icon("x")),
    ),
  );
}

function scheduledSection() {
  const host = remState.tasksHost;
  if (!host) return;
  if (!remState.items.length) {
    host.hidden = true;
    host.replaceChildren();
    return;
  }

  const now = Date.now();
  const endOfToday = new Date();
  endOfToday.setHours(23, 59, 59, 999);
  const todayEnd = endOfToday.getTime();

  const overdue = remState.items.filter((r) => r.remind_at <= now);
  const today = remState.items.filter((r) => r.remind_at > now && r.remind_at <= todayEnd);
  const upcoming = remState.items.filter((r) => r.remind_at > todayEnd);

  const groups = [
    { label: "En retard", items: overdue, cls: "is-overdue" },
    { label: "Aujourd'hui", items: today, cls: "is-today" },
    { label: "À venir", items: upcoming, cls: "is-upcoming" },
  ].filter((g) => g.items.length);

  host.hidden = false;
  host.replaceChildren(
    el(
      "div",
      { class: "tasks-scheduled-head" },
      el("h2", { class: "tasks-scheduled-title" }, icon("bell"), "Rappels planifiés"),
      el("button", {
        type: "button",
        class: "btn btn-secondary btn-sm",
        onclick: () => prepareTomorrow({ carryOver: true }),
      }, icon("sunrise"), el("span", { text: "Préparer demain" })),
    ),
    ...groups.map((g) =>
      el(
        "div",
        { class: "tasks-scheduled-group" },
        el("div", { class: `tasks-scheduled-label ${g.cls}`, text: `${g.label} (${g.items.length})` }),
        el("ul", { class: "reminder-list" }, ...g.items.map(reminderRowNode)),
      ),
    ),
  );
}

export function renderScheduledSection(container) {
  remState.tasksHost = container;
  scheduledSection();
  return remState.items.length;
}

export function updateNoteBell(note) {
  const btn = document.getElementById("remind-note");
  if (!btn || !note) return;
  const noteRem = remState.items.find((r) => r.item_id === note.id && r.source === "note");
  btn.classList.toggle("is-active", Boolean(noteRem));
  btn.title = noteRem
    ? `Rappel · ${formatReminderLabel(noteRem.remind_at, noteRem.recurrence).label}`
    : "Programmer un rappel sur cette note";

  const prepBtn = document.getElementById("prepare-tomorrow-btn");
  if (prepBtn) {
    prepBtn.hidden = note.daily_date !== localDateKey(new Date());
  }
}

export function buildReminderSection(note) {
  const noteRems = remState.items.filter((r) => r.item_id === note.id);
  const noteRem = noteRems.find((r) => r.source === "note");
  const inlineRems = noteRems.filter((r) => r.source === "inline");

  const propBtn = el("button", {
    type: "button",
    class: "prop-value",
    text: noteRem ? formatReminderLabel(noteRem.remind_at, noteRem.recurrence).label : "Aucun",
    onclick: (e) => openNoteReminderPicker(e.currentTarget, note),
  });

  const section = el(
    "section",
    {},
    el("h2", { class: "inspector-title" }, icon("bell"), "Rappels"),
    el("div", { class: "prop-row" }, el("span", { class: "prop-label", text: "Sur la note" }), propBtn),
    ...(inlineRems.length
      ? inlineRems.map((r) => {
          const info = formatReminderLabel(r.remind_at, r.recurrence);
          return el(
            "div",
            { class: "inspector-reminder-row" },
            el(
              "button",
              {
                type: "button",
                class: "inspector-reminder-link",
                onclick: () => editor?.scrollToLine?.(r.line_index ?? 0),
              },
              el("span", { class: "inspector-reminder-text", text: r.line_text }),
              el("span", { class: `reminder-time is-${info.state}`, text: info.label }),
            ),
          );
        })
      : [el("p", { class: "sidebar-hint", text: "Tape @rappel ou /rappel dans la note pour poser un rappel sur une tâche." })]),
  );
  return section;
}

export function bindReminderViews() {
  onRemindersChanged(() => {
    if (state.view === "tasks") scheduledSection();
    if (state.view === "note") updateNoteBell(state.note);
  });
}
