import { addDays, dateKey } from "../core/dates.js";
import { el } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { remState } from "../reminders/state.js";

export const home = {
  day: null,
  renderedOn: null,
  unfolded: false,
  memoryRun: 0,
};
export const reminders = () => remState.items;

export const PHONE_ROWS = 2;

export const todayKey = () => dateKey(new Date());
export const timeOf = (ms) => new Date(ms).toTimeString().slice(0, 5);
export const plural = (count, word) => `${count} ${word}${count > 1 ? "s" : ""}`;
const capitalize = (text) => text.charAt(0).toUpperCase() + text.slice(1);
export const longDate = (date) => capitalize(new Intl.DateTimeFormat("fr", { weekday: "long", day: "numeric", month: "long" }).format(date));
export const isPhone = () => window.innerWidth <= 768;
export const dailyOf = (key) => state.allItems.find((item) => item.daily_date === key) ?? null;
export const byEdit = (a, b) => b.updated_at - a.updated_at;

export function shortDate(ms) {
  const date = new Date(ms);
  const year = date.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
  return new Intl.DateTimeFormat("fr", { day: "numeric", month: "short", year }).format(date);
}

export const isYesterday = (ms) => dateKey(new Date(ms)) === dateKey(addDays(new Date(), -1));

export function shortAgo(ms) {
  if (dateKey(new Date(ms)) !== todayKey()) return isYesterday(ms) ? "hier" : shortDate(ms);
  const minutes = Math.floor((Date.now() - ms) / 60000);
  if (minutes < 1) return "à l'instant";
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h`;
}

export function sourceName(item) {
  if (item?.daily_date === todayKey()) return "Note du jour";
  return item?.title || UNTITLED;
}

export const homeLink = (text, onclick) => el("button", { type: "button", class: "home-link", text, onclick });

export function dayRow({ time, title, late, mark, text, source, onOpen, action }) {
  return el(
    "li",
    { class: late ? "day-row is-late" : "day-row" },
    time && el("span", { class: "day-time", text: time, title }),
    mark,
    el("button", { type: "button", class: "day-main", onclick: onOpen }, el("span", { class: "day-text", text }), el("span", { class: "day-source", text: source })),
    action,
  );
}

export function doneBox(text, onDone) {
  const box = el("input", { type: "checkbox", "aria-label": `Fait : ${text}` });
  box.addEventListener("change", async () => {
    box.disabled = true;
    try {
      await onDone();
    } catch {
      box.disabled = false;
      box.checked = false;
    }
  });
  return el("label", { class: "day-mark" }, box);
}
