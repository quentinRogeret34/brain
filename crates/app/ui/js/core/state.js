import { normalize } from "./text.js";

export const UNTITLED = "Sans titre";

export const state = {
  sort: "updated",
  view: "home",
  boardId: null,
  note: null,
  origin: { view: "home", boardId: null },
  boards: [],
  items: [],
  expanded: new Set(),
  revealed: new Set(),
  ai: { linked: [], related: [] },
  backlinks: [],
  allItems: [],
  trash: [],
  layout: "list",
  selected: new Set(),
  lastSelected: null,
  tabs: [],
  tabIndex: 0,
  inspector: false,
  indexedText: {},
  seenHeads: {},
  explore: null,
  scopeAll: true,
  theme: "system",
  themeColors: null,
  pageWidth: 0,
  settings: { has_key: false, model: "" },
};

export const STATUS_ORDER = [null, "active", "on_hold", "done", "dropped"];
const STATUS_LABELS = { active: "Actif", on_hold: "En pause", done: "Terminé", dropped: "Abandonné" };
export const statusLabel = (status) => STATUS_LABELS[status] ?? "Sans statut";

/** The first note of each title. Every link on screen looks its note up here, on each change of the text. */
export let notesByTitle = { items: null, titles: null };

export function findByTitle(title) {
  if (notesByTitle.items !== state.allItems) {
    const titles = new Map();
    for (const item of state.allItems) {
      const key = normalize(item.title);
      if (!titles.has(key)) titles.set(key, item);
    }
    notesByTitle = { items: state.allItems, titles };
  }
  return notesByTitle.titles.get(normalize(title)) ?? null;
}

export function boardName(id) {
  return state.boards.find((b) => b.id === id)?.name ?? null;
}
