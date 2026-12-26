import { onCalendarChanged } from "../calendar/calendar.js";
import { $ } from "../core/dom.js";
import { state } from "../core/state.js";
import { onRemindersChanged, refreshReminders } from "../reminders/state.js";
import { renderHomeDay } from "./day.js";
import { renderMemory } from "./memory.js";
import { home, longDate, todayKey } from "./rows.js";

export function renderHome() {
  $("#home-columns").hidden = !state.allItems.length;
  renderHomeDay();
  if (state.allItems.length) renderMemory();
  refreshReminders();
}

export function resetHome() {
  home.day = null;
  home.unfolded = false;
}

export const homeTitle = () => longDate(new Date());

export function bindHome() {
  onRemindersChanged(renderHomeDay);
  onCalendarChanged(renderHomeDay);
  setInterval(() => {
    if (state.view !== "home" || document.hidden) return;
    if (home.renderedOn !== todayKey()) {
      $("#feed-title").textContent = homeTitle();
      renderHome();
    } else if (!$("#home-day").contains(document.activeElement)) renderHomeDay();
  }, 30000);
}
