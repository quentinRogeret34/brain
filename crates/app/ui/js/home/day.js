import { calendar, eventHours, eventPlace, eventsOfDay, openEventMenu } from "../calendar/calendar.js";
import { CONNECTOR_NAMES } from "../connectors/logos.js";
import { addDays, dateKey, parseKey } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { TASK_LINE } from "../core/text.js";
import { collectTasks, toggleTaskLine } from "../feed/tasks.js";
import { openDaily, openNote } from "../note/note.js";
import { prepareTomorrow } from "../reminders/daily.js";
import { completeReminder, jumpToReminder, openSnoozeMenu, remState } from "../reminders/reminders.js";
import { extractReminderTag, formatReminderLabel } from "../reminders/tags.js";
import { go } from "../shell/navigation.js";
import { memoryRow } from "./memory.js";
import {
  PHONE_ROWS,
  dailyOf,
  dayRow,
  doneBox,
  homeLink,
  isPhone,
  isYesterday,
  longDate,
  plural,
  shortDate,
  sourceName,
  timeOf,
  todayKey,
} from "./rows.js";

const MAX_LATE = 3;
const MAX_ENDED = 3;
const MAX_TASKS = 5;

export const home = {
  day: null,
  renderedOn: null,
  unfolded: false,
  memoryRun: 0,
};
export const reminders = () => remState.items;

function reminderRow(rem) {
  const late = rem.remind_at <= Date.now();
  const onNote = rem.source === "note";
  const text = (onNote ? rem.item_title : rem.line_text) || UNTITLED;
  const today = dateKey(new Date(rem.remind_at)) === todayKey();
  let time = timeOf(rem.remind_at);
  if (late && !today && !home.day) time = isYesterday(rem.remind_at) ? `Hier ${time}` : shortDate(rem.remind_at);
  return dayRow({
    time,
    title: formatReminderLabel(rem.remind_at, rem.recurrence).tooltip,
    late,
    mark: doneBox(text, () => completeReminder(rem)),
    text,
    source: onNote ? "Rappel sur la note" : sourceName(state.allItems.find((item) => item.id === rem.item_id)),
    onOpen: () => jumpToReminder(rem),
    action: el(
      "button",
      { type: "button", class: "icon-btn day-snooze", title: "Reporter", "aria-label": `Reporter : ${text}`, onclick: (event) => openSnoozeMenu(event.currentTarget, rem) },
      icon("clock"),
    ),
  });
}

function eventRow(event) {
  const ended = event.ends_at <= Date.now();
  return dayRow({
    time: event.all_day ? "Journée" : timeOf(event.starts_at),
    mark: el("span", { class: "day-mark" }, icon("calendar")),
    text: event.title,
    source: [!event.all_day && eventHours(event), eventPlace(event), event.calendar].filter(Boolean).join(" · "),
    onOpen: ({ currentTarget }) => openEventMenu(currentTarget, event),
    action:
      event.join_url &&
      !ended &&
      el("a", { class: "btn btn-secondary btn-sm", href: event.join_url, target: "_blank", rel: "noopener noreferrer", text: "Rejoindre", "aria-label": `Rejoindre ${event.title}` }),
  });
}

/** Whole days come first, before what has an hour. */
const byHour = (a, b) => b.all_day - a.all_day || a.starts_at - b.starts_at;

const calendarProblems = () =>
  calendar.problems.map(({ connector, message }) => el("p", { class: "home-hint", text: `${CONNECTOR_NAMES[connector]} : ${message}` }));

/** The evening ritual, at its time of the day. */
function ritual() {
  const { ritual: config } = remState;
  const now = new Date();
  if (!config?.enabled || (config.weekdays_only && [0, 6].includes(now.getDay()))) return null;
  const [hours, minutes] = config.time.split(":").map(Number);
  const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), hours, minutes).getTime();
  const tomorrow = addDays(now, 1);
  const next = dailyOf(dateKey(tomorrow));
  const open = (dailyOf(todayKey())?.body ?? "").split("\n").filter((line) => TASK_LINE.exec(line)?.[2] === " ");
  const left = open.filter((line) => !next?.body.includes(line.trim())).length;
  const ready = Boolean(next) && !left;
  const onOpen = () => (ready ? openDaily(tomorrow) : prepareTomorrow({ carryOver: true }));
  const node = dayRow({
    time: config.time,
    mark: el("span", { class: "day-mark" }, icon("sunrise")),
    text: "Préparer demain",
    source: left ? `${plural(left, "tâche")} à reporter` : ready ? "Note de demain prête" : "Rien à reporter",
    onOpen,
    action: el("button", { type: "button", class: "btn btn-secondary btn-sm", text: ready ? "Ouvrir" : "Préparer", "aria-label": ready ? "Ouvrir la note de demain" : "Préparer demain", onclick: onOpen }),
  });
  return { at, node };
}

/** Open tasks without a date, today's note first. */
function openTasks() {
  const today = todayKey();
  const seen = new Set();
  return collectTasks(false)
    .filter(({ item }) => !["done", "dropped"].includes(item.status) && !(item.daily_date > today))
    .sort((a, b) => (b.item.daily_date === today) - (a.item.daily_date === today))
    .flatMap(({ item, tasks }) => {
      const lines = item.body.split("\n");
      return tasks.filter(({ index }) => !extractReminderTag(lines[index])).map((task) => ({ item, task }));
    })
    // "Préparer demain" copies the open tasks of a day into the next one.
    .filter(({ task }) => !seen.has(task.text) && seen.add(task.text));
}

function todayRows() {
  const now = Date.now();
  const midnight = addDays(new Date(), 1).getTime();
  const due = reminders()
    .filter((rem) => rem.remind_at < midnight)
    .sort((a, b) => a.remind_at - b.remind_at);
  const late = due.filter((rem) => rem.remind_at <= now);
  const row = (rem) => ({ at: rem.remind_at, node: reminderRow(rem) });
  const before = late.slice(-MAX_LATE).map(row);
  const after = due.filter((rem) => rem.remind_at > now).map(row);
  const events = eventsOfDay(todayKey());
  const eventAt = (event) => ({ at: event.all_day ? 0 : event.starts_at, node: eventRow(event) });
  const ended = events.filter((event) => event.ends_at <= now).sort(byHour);
  before.push(...ended.slice(-MAX_ENDED).map(eventAt), ...events.filter((event) => event.starts_at <= now && event.ends_at > now).map(eventAt));
  after.push(...events.filter((event) => event.starts_at > now).map(eventAt));
  const evening = ritual();
  if (evening) (evening.at <= now ? before : after).push(evening);
  const nodes = (rows) => rows.sort((a, b) => a.at - b.at).map(({ node }) => node);

  const tasks = openTasks();
  let undated = tasks.slice(0, MAX_TASKS).map(({ item, task }) =>
    dayRow({
      mark: doneBox(task.text, () => toggleTaskLine(item, task.index)),
      text: task.text,
      source: sourceName(item),
      onOpen: () => openNote(item.id, { lineIndex: task.index }),
    }),
  );

  let next = nodes(after);
  const total = next.length + undated.length;
  const folded = isPhone() && !home.unfolded && total > PHONE_ROWS + 1 ? total - PHONE_ROWS : 0;
  if (folded) {
    next = next.slice(0, PHONE_ROWS);
    undated = undated.slice(0, PHONE_ROWS - next.length);
  }

  const time = timeOf(now);
  const list = el(
    "ul",
    { class: "day-list" },
    ...nodes(before),
    el("li", { class: "day-now", "aria-label": `Maintenant, ${time}` }, el("span", { class: "day-time", text: time }), el("span", { class: "day-line" })),
    ...next,
  );
  const hiddenLate = late.length - MAX_LATE;
  const hiddenTasks = tasks.length - undated.length;
  return [
    hiddenLate > 0 && homeLink(`${plural(hiddenLate, "autre")} en retard`, () => go("tasks")),
    list,
    undated.length > 0 && el("h2", { class: "home-label day-tasks-title", text: "Tâches" }),
    undated.length > 0 && el("ul", { class: "day-list day-tasks" }, ...undated),
    ...calendarProblems(),
    !due.length &&
      !tasks.length &&
      !events.length &&
      el("p", { class: "home-hint", text: `Rien de prévu. ${state.platform?.mobile ? "Touche" : "Clique sur"} le micro pour dicter un rappel.` }),
    folded > 0 &&
      el(
        "button",
        {
          type: "button",
          class: "home-link day-unfold",
          onclick: () => {
            home.unfolded = true;
            renderHomeDay();
          },
        },
        el("span", { text: `${plural(folded, "autre")} aujourd'hui` }),
        icon("chevron-down"),
      ),
    !folded && hiddenTasks > 0 && homeLink(`${plural(hiddenTasks, "autre")} ${hiddenTasks > 1 ? "tâches" : "tâche"}`, () => go("tasks")),
  ];
}

const dayOfNote = (item) => item.daily_date ?? dateKey(new Date(item.created_at));

function otherDayRows(key) {
  const date = parseKey(key);
  const due = reminders()
    .filter((rem) => dateKey(new Date(rem.remind_at)) === key)
    .sort((a, b) => a.remind_at - b.remind_at);
  const events = eventsOfDay(key).sort(byHour);
  const notes = state.allItems.filter((item) => dayOfNote(item) === key).sort((a, b) => Boolean(b.daily_date) - Boolean(a.daily_date));
  return [
    el("div", { class: "home-label-row" }, el("h2", { class: "home-label", text: longDate(date) }), homeLink("Aujourd'hui", () => selectDay(null))),
    events.length > 0 && el("ul", { class: "day-list" }, ...events.map(eventRow)),
    due.length > 0 && el("ul", { class: "day-list" }, ...due.map(reminderRow)),
    notes.length > 0 && el("ul", { class: "memory-list" }, ...notes.map(memoryRow)),
    !due.length && !notes.length && !events.length && el("p", { class: "home-hint", text: key < todayKey() ? "Rien d'écrit ce jour-là." : "Rien de prévu ce jour-là." }),
    !dailyOf(key) && el("button", { type: "button", class: "btn btn-secondary btn-sm", text: "Créer la note de ce jour", onclick: () => openDaily(date) }),
  ];
}

function selectDay(key) {
  home.day = key === todayKey() ? null : key;
  renderHomeDay();
  $("#home-day [aria-pressed='true']")?.focus();
}

function weekStrip(key) {
  const selected = parseKey(key);
  const monday = addDays(selected, -((selected.getDay() + 6) % 7));
  const today = todayKey();
  const now = Date.now();
  const noteDays = new Set(state.allItems.map(dayOfNote));
  const count = (day, late) => reminders().filter((rem) => rem.remind_at <= now === late && dateKey(new Date(rem.remind_at)) === day).length;
  const weekday = new Intl.DateTimeFormat("fr", { weekday: "short" });
  const move = (days, label, name) =>
    el("button", { type: "button", class: "icon-btn", title: label, "aria-label": label, onclick: () => selectDay(dateKey(addDays(selected, days))) }, icon(name));
  return el(
    "div",
    { class: "week", role: "group", "aria-label": "Semaine" },
    move(-7, "Semaine précédente", "chevron-left"),
    ...Array.from({ length: 7 }, (_, index) => {
      const date = addDays(monday, index);
      const day = dateKey(date);
      const late = count(day, true);
      const ahead = count(day, false);
      const events = eventsOfDay(day).length;
      const marks = [noteDays.has(day) && ["note", "note écrite"], events > 0 && ["event", plural(events, "événement")], ahead > 0 && ["ahead", plural(ahead, "rappel")], late > 0 && ["late", `${plural(late, "rappel")} en retard`]].filter(Boolean);
      return el(
        "button",
        {
          type: "button",
          class: "week-day",
          "aria-label": [longDate(date), ...marks.map(([, label]) => label)].join(", "),
          "aria-pressed": String(day === key),
          "aria-current": day === today && "date",
          onclick: () => selectDay(day),
        },
        el("span", { class: "week-name", text: weekday.format(date) }),
        el("span", { class: "week-number", text: date.getDate() }),
        el("span", { class: "week-marks" }, ...marks.map(([name]) => el("span", { class: `week-mark is-${name}` }))),
      );
    }),
    move(7, "Semaine suivante", "chevron-right"),
  );
}

export function renderHomeDay() {
  if (state.view !== "home" || !state.allItems.length) return;
  home.renderedOn = todayKey();
  const key = home.day ?? home.renderedOn;
  $("#home-day").replaceChildren(...[weekStrip(key), ...(home.day ? otherDayRows(key) : todayRows())].filter(Boolean));
}
