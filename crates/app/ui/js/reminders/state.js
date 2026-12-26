import { invoke } from "../core/backend.js";
import { signal } from "../core/signal.js";

const changed = signal();

/** After the reminders or the daily ritual of `remState` changed. */
export const onRemindersChanged = changed.on;
export const remindersChanged = changed.emit;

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
  changed.emit();
}
