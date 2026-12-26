import { UNTITLED, state } from "../core/state.js";

export function sortedItems() {
  const items = [...state.items];
  const { sort } = state;
  if (state.view === "trash") return items;
  if (sort === "created") items.sort((a, b) => b.created_at - a.created_at);
  else if (sort === "title") items.sort((a, b) => (a.title || UNTITLED).localeCompare(b.title || UNTITLED, "fr"));
  return items;
}
