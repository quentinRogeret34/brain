import { call, invoke } from "../core/backend.js";
import { dateKey } from "../core/dates.js";
import { openMenu } from "../core/menu.js";
import { refreshNotes } from "../core/notes.js";
import { openNote } from "../core/routes.js";
import { signal } from "../core/signal.js";
import { findByTitle } from "../core/state.js";
import { flushSave } from "../note/save.js";

const REFRESH_EVERY = 15 * 60_000;
const REFRESH_ON_RETURN = 60_000;

const changed = signal();

/** After the events or the problems of `calendar` changed. */
export const onCalendarChanged = changed.on;

export const calendar = { events: [], problems: [] };
let refreshedAt = 0;

async function loadEvents() {
  calendar.events = await invoke("list_events").catch(() => calendar.events);
  changed.emit();
}

/** Shows what is already known, then what the calendars answer. */
export async function refreshCalendars() {
  refreshedAt = Date.now();
  await loadEvents();
  const { changed, problems } = await invoke("refresh_calendars");
  calendar.problems = problems;
  if (changed) await loadEvents();
  else changed.emit();
}

const refreshQuietly = () => refreshCalendars().catch(() => {});

export function bindCalendar() {
  setInterval(refreshQuietly, REFRESH_EVERY);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && Date.now() - refreshedAt > REFRESH_ON_RETURN) refreshQuietly();
  });
  refreshQuietly();
}

export const eventsOfDay = (key) =>
  calendar.events.filter(({ starts_at, ends_at }) => dateKey(new Date(starts_at)) <= key && dateKey(new Date(Math.max(starts_at, ends_at - 1))) >= key);

const fullDate = new Intl.DateTimeFormat("fr", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
const hour = new Intl.DateTimeFormat("fr", { hour: "2-digit", minute: "2-digit" });

/** Many invitations give the video link as the place. */
export const eventPlace = ({ location, join_url }) => (location === join_url ? "" : location.replaceAll("\n", " "));

export function eventHours({ starts_at, ends_at, all_day }) {
  if (all_day) return "Toute la journée";
  return ends_at > starts_at ? `${hour.format(starts_at)} à ${hour.format(ends_at)}` : hour.format(starts_at);
}

const noteTitle = (event) => `${event.title}, ${new Intl.DateTimeFormat("fr", { dateStyle: "long" }).format(event.starts_at)}`;

async function writeNotes(event) {
  const title = noteTitle(event);
  const known = findByTitle(title);
  if (known) return openNote(known.id);
  const facts = [
    ["Quand", `${fullDate.format(event.starts_at)}, ${eventHours(event).toLowerCase()}`],
    ["Où", eventPlace(event)],
    ["Avec", event.attendees.join(", ")],
    ["Visio", event.join_url],
  ];
  await flushSave();
  const { id } = await call("create_note", { boardId: null });
  const lines = facts.filter(([, value]) => value).map(([name, value]) => `- ${name} : ${value}`);
  await call("save_item", { id, title, body: `${lines.join("\n")}\n\n` });
  await refreshNotes();
  await openNote(id);
}

export function openEventMenu(anchor, event) {
  const options = [{ label: findByTitle(noteTitle(event)) ? "Ouvrir mes notes" : "Prendre des notes", value: writeNotes, icon: "file-text" }];
  if (event.join_url) options.push({ label: "Rejoindre la visio", value: () => call("open_link", { url: event.join_url }), icon: "external-link" });
  openMenu(anchor, options, null, (run) => run(event));
}
