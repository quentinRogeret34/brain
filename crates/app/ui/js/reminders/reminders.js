import { call, invoke, listen } from "../core/backend.js";
import { addFloatingLayer } from "../core/menu.js";
import { UNTITLED, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { renderFeed } from "../feed/feed.js";
import { renderHomeDay } from "../home/day.js";
import { renderInspector } from "../note/inspector.js";
import { openDaily, openNote } from "../note/note.js";
import { onExternalChange } from "../shell/external-changes.js";
import { refreshBoards } from "../shell/sidebar.js";
import { prepareTomorrow } from "./daily.js";
import { closeReminderPopover, openReminderPicker } from "./picker.js";
import { formatReminderLabel, presetTimestamps } from "./tags.js";
import { scheduledSection, updateNoteBell } from "./views.js";

export const remState = {
  items: [],
  ritual: { enabled: true, time: "18:30", weekdays_only: false, last_fired_date: null },
  popoverCleanup: null,
  tasksHost: null,
  settingsRefs: null,
};

export async function refreshReminders() {
  try {
    const [items, ritual] = await Promise.all([
      invoke("list_reminders", { includeDone: false }),
      invoke("get_daily_ritual").catch(() => remState.ritual),
    ]);
    remState.items = Array.isArray(items) ? items : [];
    if (ritual) remState.ritual = ritual;
  } catch {
    remState.items = [];
  }
  updateSidebarBadge();
  renderHomeDay();
  if (state.view === "tasks" && remState.tasksHost) scheduledSection();
  if (state.view === "note" && state.note) {
    updateNoteBell(state.note);
    renderInspector();
  }
}

function updateSidebarBadge() {
  const now = Date.now();
  const overdueCount = remState.items.filter((r) => r.remind_at <= now).length;
  const navTasks = document.getElementById("nav-tasks");
  if (navTasks) navTasks.classList.toggle("has-overdue", overdueCount > 0);
}

export async function completeReminder(rem) {
  const updated = await call("complete_reminder", { id: rem.id });
  if (rem.recurrence && updated) {
    toast("Rappel fait", { detail: `Prochain : ${formatReminderLabel(updated.remind_at, updated.recurrence).label}` });
  } else {
    toast("Rappel marqué comme fait");
  }
  await refreshBoards();
  if (state.view === "note" && state.note?.id === rem.item_id) {
    await openNote(rem.item_id);
  } else if (state.view !== "note") {
    renderFeed();
  }
  await refreshReminders();
}

async function snoozeReminder(rem, newMs) {
  await call("snooze_reminder", { id: rem.id, remindAt: newMs });
  toast("Rappel reporté", { icon: "clock", detail: formatReminderLabel(newMs, rem.recurrence).label });
  await refreshBoards();
  if (state.view === "note" && state.note?.id === rem.item_id) {
    await openNote(rem.item_id);
  } else if (state.view !== "note") {
    renderFeed();
  }
  await refreshReminders();
}

export async function dismissReminder(rem) {
  await call("dismiss_reminder", { id: rem.id });
  toast("Rappel ignoré");
  await refreshReminders();
  if (state.view === "tasks") renderFeed();
}

export function openSnoozeMenu(anchor, rem) {
  const presets = presetTimestamps();
  openReminderPicker({
    anchor,
    title: "Reporter le rappel",
    initialMs: presets.in1h,
    initialRecurrence: rem.recurrence,
    onSave: (ms) => snoozeReminder(rem, ms),
  });
}

export async function jumpToReminder(rem) {
  await openNote(rem.item_id, { lineIndex: rem.line_index });
}

/** Shows what the user tapped in the iOS notification center. */
export async function openReminderAlert() {
  if (state.platform?.os !== "ios") return;
  const alert = await invoke("take_opened_alert").catch(() => null);
  if (!alert) return;
  if (alert.item_id) await openNote(alert.item_id, { lineIndex: alert.line_index });
  else await prepareTomorrow({ carryOver: true });
}

export function bindReminders() {
  addFloatingLayer(closeReminderPopover);

  listen("reminder-fired", async ({ payload }) => {
    await refreshReminders();
    // iOS already shows its own banner, and missed reminders are listed on the home view.
    if (!payload || state.platform?.mobile) return;
    const text = payload.source === "note" ? payload.item_title || UNTITLED : payload.line_text;
    toast(text, {
      icon: "bell",
      detail: "Rappel",
      action: "Ouvrir",
      onAction: () => jumpToReminder(payload),
      sticky: true,
    });
  });

  listen("daily-ritual-due", async ({ payload }) => {
    await refreshReminders();
    if (state.platform?.mobile) return;
    const count = payload?.open_tasks_count ?? 0;
    const msg = count > 0
      ? `${count} tâche${count > 1 ? "s" : ""} restante${count > 1 ? "s" : ""} aujourd'hui`
      : null;
    toast("Préparer demain", {
      icon: "sunrise",
      detail: msg,
      action: "Préparer",
      onAction: () => prepareTomorrow({ carryOver: true }),
      sticky: true,
    });
  });

  listen("reminders-changed", async () => {
    await onExternalChange();
    await refreshReminders();
  });

  listen("alert-opened", openReminderAlert);

  listen("tray-action", async ({ payload }) => {
    if (payload === "today") await openDaily();
    else if (payload === "prepare-tomorrow") await prepareTomorrow({ carryOver: true });
  });
}
