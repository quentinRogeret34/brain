import { openChat } from "../chat/panel.js";
import { call, invoke } from "../core/backend.js";
import { dailyTitle } from "../core/dates.js";
import { el, icon } from "../core/dom.js";
import { toast } from "../core/toast.js";
import { openNote } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { refreshBoards } from "../shell/sidebar.js";
import { refreshReminders } from "./reminders.js";
import { localDateKey } from "./tags.js";

export async function prepareTomorrow({ carryOver = true } = {}) {
  await flushSave();
  const today = new Date();
  const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  const res = await call("prepare_tomorrow", {
    fromDate: localDateKey(today),
    toDate: localDateKey(tomorrow),
    toTitle: dailyTitle(tomorrow),
    carryOver,
  });
  await refreshBoards();
  await openNote(res.item.id);
  if (res.carried_count > 0) {
    toast(
      `${res.carried_count} tâche${res.carried_count > 1 ? "s" : ""} reportée${res.carried_count > 1 ? "s" : ""} sur demain`,
    );
  } else {
    toast("Note de demain prête");
  }
  await refreshReminders();
}

export async function renderDailyBanner(container, note) {
  if (!container) return;
  if (!note || !note.daily_date) {
    container.hidden = true;
    container.replaceChildren();
    return;
  }
  const today = new Date();
  const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  const todayKey = localDateKey(today);
  const tomorrowKey = localDateKey(tomorrow);

  if (note.daily_date === tomorrowKey) {
    const openToday = await invoke("daily_carry_over_preview", { fromDate: todayKey }).catch(() => []);
    const missing = (openToday || []).filter((line) => !note.body.includes(line));
    if (!missing.length) {
      container.hidden = true;
      container.replaceChildren();
      return;
    }
    container.hidden = false;
    container.replaceChildren(
      el("div", { class: "daily-carry-text" }, icon("sunrise"), el("span", { text: `${missing.length} tâche${missing.length > 1 ? "s" : ""} non terminée${missing.length > 1 ? "s" : ""} aujourd'hui` })),
      el(
        "div",
        { class: "daily-carry-actions" },
        el("button", {
          type: "button",
          class: "btn btn-secondary btn-sm",
          text: "Reporter sur demain",
          onclick: () => prepareTomorrow({ carryOver: true }),
        }),
        el("button", {
          type: "button",
          class: "btn btn-secondary btn-sm",
          onclick: () => {
            openChat({
              agent: "coach",
              prompt: "Aide-moi à prioriser mes tâches restantes d'aujourd'hui pour préparer ma journée de demain.",
            });
          },
        }, icon("sparkles"), el("span", { text: "Prioriser" })),
      ),
    );
    return;
  }

  container.hidden = true;
  container.replaceChildren();
}
