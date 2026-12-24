import { $ } from "../core/dom.js";
import { state } from "../core/state.js";
import { renderFeed } from "../feed/feed.js";
import { refreshReminders } from "../reminders/reminders.js";
import { home, renderHomeDay } from "./day.js";
import { renderMemory } from "./memory.js";
import { longDate, todayKey } from "./rows.js";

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
  setInterval(() => {
    if (state.view !== "home" || document.hidden) return;
    if (home.renderedOn !== todayKey()) renderFeed();
    else if (!$("#home-day").contains(document.activeElement)) renderHomeDay();
  }, 30000);
}
