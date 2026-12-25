import { boardPath, boardsInOrder } from "../boards/tree.js";
import { call } from "../core/backend.js";
import { $, armable, el } from "../core/dom.js";
import { openMenu } from "../core/menu.js";
import { UNTITLED, boardName, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { homeTitle, renderHome } from "../home/home.js";
import { newNote } from "../note/note.js";
import { go, setLayout } from "../shell/navigation.js";
import { refreshBoards } from "../shell/sidebar.js";
import { scheduleAutoSync } from "../sync/engine.js";
import { entryNode } from "./entry.js";
import { renderKanban } from "./kanban.js";
import { renderBulk } from "./selection.js";
import { renderTasks } from "./tasks.js";

const SORTS = [
  ["updated", "Modifiées récemment"],
  ["created", "Créées récemment"],
  ["title", "Titre A-Z"],
];

/** Rows of the open list that are not in the page yet: notes, and the titles between them. */
let feedQueue = [];
let feedShown = 0;

export async function loadFeed() {
  await refreshBoards();
  updateFeed();
}

/** Shows what `refreshBoards` last loaded. */
export function updateFeed() {
  const { view, boardId } = state;
  if (view === "trash") state.items = state.trash;
  else if (view === "tasks") state.items = [];
  else if (view === "board") state.items = state.allItems.filter((item) => item.board_id === boardId);
  else if (view === "loose") state.items = state.allItems.filter((item) => !item.board_id);
  else state.items = state.allItems;
  renderFeed();
}

export function sortedItems() {
  const items = [...state.items];
  const { sort } = state;
  if (state.view === "trash") return items;
  if (sort === "created") items.sort((a, b) => b.created_at - a.created_at);
  else if (sort === "title") items.sort((a, b) => (a.title || UNTITLED).localeCompare(b.title || UNTITLED, "fr"));
  return items;
}

const EMPTY = {
  home: ["Rien ici pour l'instant", "Capture ta première idée : une phrase suffit pour commencer.", true],
  all: ["Aucune note", "Tes notes s'affichent ici, les épinglées d'abord.", true],
  board: ["Ce board est vide", "Crée une note ici, ou déplace-en une depuis l'accueil.", true],
  loose: ["Aucune note sans board", "Toutes tes notes sont rangées dans un board.", true],
  trash: ["La corbeille est vide", "Les notes supprimées restent ici jusqu'à ce que tu vides la corbeille.", false],
  tasks: ["Aucune tâche ouverte", "Écris « - [ ] » au début d'une ligne dans n'importe quelle note pour créer une tâche.", false],
};

/** Shown on phones only, where the boards are otherwise hidden in the drawer. */
export function renderFilters() {
  const bar = $("#feed-filters");
  bar.hidden = !["all", "board", "loose"].includes(state.view);
  if (bar.hidden) return;
  const count = (test) => state.allItems.filter(test).length;
  const pill = (label, notes, active, onclick) =>
    el(
      "button",
      { type: "button", class: active ? "filter-pill is-active" : "filter-pill", "aria-pressed": String(active), onclick },
      el("span", { class: "filter-label" }, el("span", { class: "filter-name", text: label }), notes > 0 && el("span", { class: "filter-count", text: notes })),
    );
  const path = state.view === "board" ? boardPath(state.boardId).map((board) => board.id) : [];
  // Sub-boards only show inside their board, so the row stays short.
  const boards = boardsInOrder().filter(({ board }) => !board.parent_id || path.includes(board.parent_id));
  const pinned = count((item) => item.pinned_at);
  const loose = count((item) => !item.board_id);
  const scrolled = bar.scrollLeft;
  const all = state.view === "all";
  bar.replaceChildren(
    ...[
      pill("Toutes", state.allItems.length, all && !state.pinnedOnly, () => go("all")),
      pinned > 0 &&
        pill("Épinglées", pinned, all && state.pinnedOnly, () => go("all", null, { pinnedOnly: true })),
      ...boards.map(({ board }) => pill(board.name, board.item_count, state.view === "board" && state.boardId === board.id, () => go("board", board.id))),
      state.boards.length > 0 && (loose > 0 || state.view === "loose") && pill("Sans board", loose, state.view === "loose", () => go("loose")),
    ].filter(Boolean),
  );
  bar.scrollLeft = scrolled;
  const active = bar.querySelector(".is-active");
  if (active) bar.scrollTo({ left: active.offsetLeft - (bar.clientWidth - active.offsetWidth) / 2, behavior: "smooth" });
}

/** The sort, plus the layout on phones, where the segmented control is hidden. */
function openDisplayMenu(anchor) {
  const layouts = [
    ["list", "Liste", "lines"],
    ["kanban", "Kanban", "layout-grid"],
    ["canvas", "Canvas", "workflow"],
  ];
  const board = state.view === "board";
  const sorts = board && state.layout === "kanban" ? [] : SORTS;
  openMenu(
    anchor,
    [
      ...(board && window.innerWidth <= 768 ? [{ heading: "Vue" }, ...layouts.map(([value, label, name]) => ({ value, label, icon: name, current: state.layout === value }))] : []),
      ...(sorts.length ? [{ heading: "Trier" }, ...sorts.map(([sort, label]) => ({ value: { sort }, label, current: state.sort === sort }))] : []),
    ],
    null,
    (choice) => {
      if (typeof choice === "string") return setLayout(choice);
      state.sort = choice.sort;
      renderFeed();
    },
  );
}

const FEED_CHUNK = 120;

const feedObserver = new IntersectionObserver((seen) => seen.some((row) => row.isIntersecting) && growFeed(FEED_CHUNK), {
  root: $("#feed-view"),
  rootMargin: "1200px",
});

/** Back to the first rows, at the top. */
export function rewindFeed() {
  feedShown = 0;
  $("#feed-view").scrollTop = 0;
}

function growFeed(count, fromStart = false) {
  const rows = feedQueue.splice(0, count).map((row) => (typeof row === "string" ? el("li", { class: "feed-label", text: row }) : entryNode(row)));
  if (fromStart) $("#feed").replaceChildren(...rows);
  else $("#feed").append(...rows);
  feedShown = $("#feed").children.length;
  feedObserver.disconnect();
  if (feedQueue.length) feedObserver.observe($("#feed").lastElementChild);
}

export function renderFeed() {
  if (state.pinnedOnly && !state.items.some((item) => item.pinned_at)) {
    state.pinnedOnly = false;
    renderFilters();
  }
  const { view } = state;
  const home = view === "home";
  const trash = view === "trash";
  const tasks = view === "tasks";
  const board = view === "board";
  const kanban = board && state.layout === "kanban";
  const titles = { home: homeTitle(), all: "Toutes les notes", trash: "Corbeille", tasks: "Tâches", loose: "Sans board" };
  $("#feed-title").textContent = board ? boardName(state.boardId) : titles[view];
  $("#feed-new").hidden = trash || tasks;
  $("#empty-trash").hidden = !trash || state.items.length === 0;
  $("#layout-toggle").hidden = !board;
  $("#feed-display").hidden = home || trash || tasks;
  $("#feed-display").classList.toggle("is-layout-only", kanban);
  $("#show-done-label").hidden = !tasks;
  document.querySelectorAll("#layout-toggle button").forEach((b) => b.classList.toggle("is-active", b.dataset.layout === state.layout));
  $(".feed-inner").classList.toggle("is-wide", kanban);
  $(".feed-inner").classList.toggle("is-home", home);
  $("#home").hidden = !home;
  $("#feed").hidden = home || tasks || kanban;
  $("#kanban").hidden = !kanban;
  $("#tasks").hidden = !tasks;

  let count;
  if (home) {
    renderHome();
    count = state.allItems.length;
  } else if (tasks) {
    count = renderTasks();
  } else if (kanban) {
    renderKanban();
    count = state.items.length || 1;
  } else {
    const items = sortedItems().filter((item) => !state.pinnedOnly || item.pinned_at);
    const pinned = view === "all" ? items.filter((i) => i.pinned_at) : [];
    const rest = pinned.length ? items.filter((i) => !i.pinned_at) : items;
    feedQueue = pinned.length ? ["Épinglées", ...pinned, ...(rest.length ? ["Récentes"] : []), ...rest] : [...rest];
    const top = $("#feed-view").scrollTop;
    growFeed(Math.max(feedShown, FEED_CHUNK), true);
    $("#feed-view").scrollTop = top;
    count = items.length;
  }
  const [title, text, canCreate] = EMPTY[state.view];
  $("#feed-empty").hidden = count > 0;
  $("#empty-title").textContent = title;
  $("#empty-text").textContent = text;
  $("#empty-action").hidden = !canCreate;
  renderBulk();
}

export function moveFeedFocus(delta) {
  const entries = [...document.querySelectorAll("#feed .entry:not(.is-static)")];
  if (!entries.length) return;
  const current = entries.findIndex((e) => e.classList.contains("is-kb-focus"));
  const next = current < 0 ? (delta > 0 ? 0 : entries.length - 1) : (current + delta + entries.length) % entries.length;
  entries.forEach((e, i) => e.classList.toggle("is-kb-focus", i === next));
  entries[next].scrollIntoView({ block: "nearest" });
}

export function bindFeed() {
  $("#show-done").addEventListener("change", renderFeed);

  $("#feed-new").addEventListener("click", () => newNote());
  $("#empty-action").addEventListener("click", () => newNote());
  $("#feed-display").addEventListener("click", (event) => openDisplayMenu(event.currentTarget));
  armable($("#empty-trash"), async () => {
    const count = await call("empty_trash");
    scheduleAutoSync();
    toast(`${count} note${count > 1 ? "s" : ""} supprimée${count > 1 ? "s" : ""} définitivement`);
    await loadFeed();
  });
}
