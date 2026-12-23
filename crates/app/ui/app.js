const { invoke } = window.__TAURI__.core;
const $ = (selector) => document.querySelector(selector);
const SVG_NS = "http://www.w3.org/2000/svg";
const UNTITLED = "Sans titre";
const TOUR_KEY = "brain.tour.done";
const DRAFT_KEY = "brain.draft";

const SORTS = [
  ["updated", "Modifiées récemment"],
  ["created", "Créées récemment"],
  ["title", "Titre A-Z"],
];

const state = {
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
  pageWidth: 0,
  settings: { has_key: false, model: "" },
};

let saveTimer = null;
let indexTimer = null;
let paletteTimer = null;
let palette = { results: [], index: 0 };
let tourStep = -1;
let previewTimer = null;
let titleAtFocus = "";
let blockVersion = 0;
const EXTRA_SLASH = [
  {
    label: "Rappel",
    detail: "@rappel",
    run: (pos) => window.BrainReminders?.openEditorInsertPicker?.(pos),
  },
];
let focusTimer = null;
let headsTimer = null;
let shownLinks = "";
let savedTheme = "system";

const STATUS_ORDER = [null, "active", "on_hold", "done", "dropped"];
const STATUS_LABELS = { active: "Actif", on_hold: "En pause", done: "Terminé", dropped: "Abandonné" };
const statusLabel = (status) => STATUS_LABELS[status] ?? "Sans statut";
const NOTE_LINK = /\[\[([^\[\]\n|]+)(?:\|[^\[\]\n]+)?\]\]/g;
const TASK_LINE = /^(\s*[-*+] )\[( |x|X)\] (.*)$/;
const INDEX_MIN_CHANGE = 40;
const HEADS_MIN_SCORE = 0.6;
const THEMES = [
  { id: "system", label: "Système", colors: ["#efede9", "#fffefc", "#2c6a61"] },
  { id: "papier", label: "Papier", colors: ["#ebe4d6", "#fbf7ee", "#8a4b2a"] },
  { id: "graphite", label: "Graphite", colors: ["#e9ebee", "#ffffff", "#2f4a6d"] },
  { id: "nuit", label: "Nuit", colors: ["#131416", "#1b1c1f", "#8fb3e3"] },
];

const pad2 = (n) => String(n).padStart(2, "0");
const dateKey = (d) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
const dailyTitle = (d) =>
  new Intl.DateTimeFormat("fr", { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(d);
const parseKey = (key) => {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y, m - 1, d);
};
const addDays = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);

const normalize = (title) => title.trim().split(/\s+/).join(" ").toLowerCase();

function findByTitle(title) {
  const wanted = normalize(title);
  return state.allItems.find((item) => normalize(item.title) === wanted) ?? null;
}

function plainText(markdown) {
  return markdown
    .replace(/@(?:rappel|remind|reminder)\([^)\n]+\)/gi, "")
    .replace(/```mermaid[\s\S]*?```/g, "[Diagramme]")
    .replace(/```drawing[\s\S]*?```/g, "[Dessin]")
    .replace(/^\s*```.*$\n?/gm, "")
    .replace(/^\s*\|[\s:|-]+\|\s*$\n?/gm, "")
    .replace(/^\s*\|(.+)\|\s*$/gm, (_, cells) => cells.split("|").map((cell) => cell.trim()).join(" · "))
    .replace(/\[\[([^\]|]+)\|([^\]]+)\]\]/g, "$2")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/^\s*(#{1,6}|>|[-*+]( \[[ xX]\])?|\d+\.)\s+/gm, "")
    .replace(/(\*\*|__|~~|`)/g, "")
    .trim();
}

const editor = BrainEditor.create($("#body"), {
  placeholderText: "Écris tes idées... Tape / pour un bloc, [[ pour une note, @ pour mentionner (rappel, commit, branche, Drive).",
  onChange: () => onEdit(),
  onOpenLink: (title) => openLink(title),
  onHoverLink: (title, anchor) => hoverLink(title, anchor),
  onReminderClick: (ctx) => window.BrainReminders?.openInlineTagMenu?.(ctx),
  onOpenReminderPicker: (pos) => window.BrainReminders?.openEditorInsertPicker?.(pos),
  getNoteTitles: () => state.allItems.filter((item) => item.id !== state.note?.id).map((item) => item.title),
  searchResources: (query, kind) => window.BrainConnectors?.searchResources(query, kind) ?? [],
  isResolved: (title) => findByTitle(title) !== null,
  extraSlash: EXTRA_SLASH,
  renderBlock: (...args) => renderBlock(...args),
  onBlockClick: (...args) => onBlockClick(...args),
  blockVersion: () => blockVersion,
});

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value === true ? "" : value);
  }
  node.append(...children.filter(Boolean));
  return node;
}

function icon(name) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  return svg;
}

async function call(command, args) {
  try {
    return await invoke(command, args);
  } catch (error) {
    toast(String(error), { error: true });
    throw error;
  }
}

/** One line on what just happened, with an optional second line (`detail`) and a way to undo or open it. */
function toast(message, { error = false, icon: iconName, detail, action, onAction, sticky = false } = {}) {
  // Failures read "Export impossible : <reason>", and the reason can be long.
  const failure = error && !detail && /^(.{1,40}? impossible) : (.+)$/s.exec(message);
  if (failure) [, message, detail] = failure;

  const stack = $("#toasts");
  // A new message replaces the previous one, unless that one still offers something to do.
  const limit = state.platform?.mobile ? 1 : 3;
  const previous = [...stack.children].filter((node) => !node.classList.contains("is-leaving"));
  previous.forEach((node, index) => {
    if (node.dataset.keep === undefined || index <= previous.length - limit) node.remove();
  });

  let timer = null;
  const close = () => {
    clearTimeout(timer);
    node.classList.add("is-leaving");
    setTimeout(() => node.remove(), 150);
  };
  const closeIn = (ms) => {
    if (!sticky) timer = setTimeout(close, ms);
  };
  const node = el(
    "div",
    { class: error ? "toast is-error" : "toast", role: error ? "alert" : "status", "data-keep": Boolean(action || sticky) },
    el("span", { class: "toast-icon" }, icon(iconName ?? (error ? "alert" : "check"))),
    el("div", { class: "toast-text" }, el("p", { text: message }), detail && el("p", { class: "toast-detail", text: detail })),
    action &&
      el("button", {
        type: "button",
        class: "toast-action",
        text: action,
        onclick: () => {
          close();
          onAction();
        },
      }),
    (sticky || error) && el("button", { type: "button", class: "icon-btn icon-btn-sm toast-close", "aria-label": "Fermer", title: "Fermer", onclick: close }, icon("x")),
  );
  node.addEventListener("mouseenter", () => clearTimeout(timer));
  node.addEventListener("mouseleave", () => closeIn(2000));
  let startY = 0;
  node.addEventListener("touchstart", (event) => (startY = event.touches[0].clientY), { passive: true });
  node.addEventListener("touchend", (event) => event.changedTouches[0].clientY - startY > 24 && close(), { passive: true });
  stack.append(node);
  closeIn(error ? 8000 : action ? 6000 : 3000);
}

const relative = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });
const UNITS = [
  ["year", 31536000],
  ["month", 2592000],
  ["week", 604800],
  ["day", 86400],
  ["hour", 3600],
  ["minute", 60],
];

function ago(ms) {
  const seconds = (ms - Date.now()) / 1000;
  for (const [unit, size] of UNITS) {
    if (Math.abs(seconds) >= size) return relative.format(Math.round(seconds / size), unit);
  }
  return "à l'instant";
}

function boardName(id) {
  return state.boards.find((b) => b.id === id)?.name ?? null;
}

function wordCount(text) {
  return text.trim().split(/\s+/).filter(Boolean).length;
}

function autosize(textarea) {
  textarea.style.height = "auto";
  textarea.style.height = `${textarea.scrollHeight}px`;
}

// Icon buttons that destroy something need a second click; native confirm() would block the webview.
function armable(button, onConfirm) {
  let original = null;
  let timer = null;
  const disarm = () => {
    clearTimeout(timer);
    button.classList.remove("is-armed");
    if (original) button.replaceChildren(...original);
    original = null;
  };
  button.addEventListener("click", async (event) => {
    event.stopPropagation();
    if (original) {
      disarm();
      await onConfirm();
      return;
    }
    original = [...button.childNodes];
    button.classList.add("is-armed");
    button.textContent = "Confirmer";
    timer = setTimeout(disarm, 3000);
  });
  return button;
}

/* Sidebar */

async function refreshBoards() {
  const [boards, trash, allItems] = await Promise.all([
    call("list_boards"),
    call("list_trash"),
    call("list_items", { boardId: null }),
  ]);
  state.boards = boards;
  state.allItems = allItems;
  $("#trash-count").textContent = trash.length || "";
  renderSidebar();
  editor.refreshLinks();
}

function renderSidebar() {
  renderFilters();
  $("#nav-today").classList.toggle("is-active", state.view === "note" && state.note?.daily_date === dateKey(new Date()));
  $("#nav-home").classList.toggle("is-active", ["home", "all"].includes(state.view));
  $("#nav-trash").classList.toggle("is-active", state.view === "trash");
  $("#nav-tasks").classList.toggle("is-active", state.view === "tasks");
  const openTasks = collectTasks(false).reduce((sum, group) => sum + group.tasks.length, 0);
  $("#tasks-count").textContent = openTasks || "";

  const pinned = state.allItems.filter((item) => item.pinned_at).sort((a, b) => b.pinned_at - a.pinned_at);
  $("#pinned-section").hidden = pinned.length === 0;
  $("#pinned-list").replaceChildren(
    ...pinned.map((item) =>
      el(
        "li",
        { "data-id": item.id },
        el(
          "button",
          {
            class: item.id === state.note?.id ? "nav-item is-active" : "nav-item",
            onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }),
          },
          icon("pin"),
          el("span", { class: "nav-label", text: item.title || UNTITLED }),
        ),
      ),
    ),
  );

  if (!$("#board-list .board-rename")) $("#board-list").replaceChildren(...boardTree());
  $("#boards-empty").hidden = state.boards.length > 0;
}

/* Board tree */

const LOOSE = "loose";
const TREE_NOTES = 40;

function childBoards(parentId) {
  return state.boards.filter((board) => (board.parent_id ?? null) === parentId);
}

/** Every board in the order of the tree, with its depth. */
function boardsInOrder(parentId = null, depth = 0) {
  return childBoards(parentId).flatMap((board) => [{ board, depth }, ...boardsInOrder(board.id, depth + 1)]);
}

/** The board, then the boards that hold it. */
function boardPath(id) {
  const path = [];
  for (let board = state.boards.find((b) => b.id === id); board; board = state.boards.find((b) => b.id === board.parent_id)) path.push(board);
  return path;
}

function boardPathName(id) {
  return boardPath(id)
    .map((board) => board.name)
    .reverse()
    .join(" / ");
}

/** Unfolded for as long as it is on screen, unlike the boards the user unfolds, which are remembered. */
function revealBoard(id) {
  state.revealed = new Set(id ? boardPath(id).map((board) => board.id) : [LOOSE]);
}

function toggleBoard(id, open) {
  if (open) state.expanded.add(id);
  else {
    state.expanded.delete(id);
    state.revealed.delete(id);
  }
  call("set_pref", { key: "expanded_boards", value: JSON.stringify([...state.expanded]) });
  renderSidebar();
  $(`#board-list [data-board="${id}"] .tree-toggle`)?.focus();
}

function treeRow(depth, props, ...children) {
  const row = el("li", props, ...children);
  row.style.setProperty("--depth", depth);
  return row;
}

function boardTree() {
  const loose = state.allItems.filter((item) => !item.board_id);
  const viewed = state.view === "board" ? state.boardId : state.view === "loose" ? LOOSE : null;
  const holder = state.view === "note" ? (state.note?.board_id ?? LOOSE) : viewed;
  const path = holder === LOOSE ? [LOOSE] : boardPath(holder).map((board) => board.id);
  const rows = [];
  if (state.boards.length || state.view === "loose") {
    boardBranch({ id: LOOSE, name: "Sans board" }, 0, loose);
  }
  const walk = (parentId, depth) => {
    for (const board of childBoards(parentId)) {
      const notes = state.allItems.filter((item) => item.board_id === board.id);
      boardBranch(board, depth, notes, () => walk(board.id, depth + 1));
    }
  };
  walk(null, 0);
  return rows;

  function boardBranch(board, depth, notes, addChildren) {
    const isLoose = board.id === LOOSE;
    const foldable = notes.length > 0 || (!isLoose && childBoards(board.id).length > 0);
    const open = foldable && (state.expanded.has(board.id) || state.revealed.has(board.id));
    const onPath = path.includes(board.id);
    // One highlight at a time: the open page, or the folded board that hides it.
    const active = board.id === viewed || (onPath && !open);
    const show = () => (isLoose ? go("loose") : go("board", board.id));
    const label = open ? `Replier ${board.name}` : `Déplier ${board.name}`;
    rows.push(
      treeRow(
        depth,
        { class: ["board-row", isLoose && "is-loose", onPath && "is-on-path"].filter(Boolean).join(" "), "data-board": board.id },
        foldable &&
          el(
            "button",
            { type: "button", class: "tree-toggle", "aria-expanded": String(open), "aria-label": label, title: label, onclick: () => toggleBoard(board.id, !open) },
            icon("chevron-right"),
          ),
        el(
          "button",
          { class: active ? "nav-item is-active" : "nav-item", title: board.name, onclick: show },
          icon(isLoose ? "inbox" : open ? "folder-open" : "folder"),
          el("span", { class: "nav-label", text: board.name }),
          el("span", { class: "nav-count", text: notes.length || "" }),
        ),
        !isLoose &&
          el(
            "button",
            {
              class: "icon-btn icon-btn-sm board-more",
              "aria-label": `Actions du board ${board.name}`,
              title: "Renommer, ranger ou supprimer",
              onclick: (event) => openBoardActions(event.currentTarget, board),
            },
            icon("more"),
          ),
      ),
    );
    if (!open) return;
    addChildren?.();
    rows.push(
      ...notes.slice(0, TREE_NOTES).map((item) =>
        treeRow(
          depth + 1,
          { class: "tree-note", "data-id": item.id },
          el(
            "button",
            {
              class: item.id === state.note?.id ? "nav-item is-active" : "nav-item",
              title: item.title || UNTITLED,
              onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }),
            },
            icon("file-text"),
            el("span", { class: "nav-label", text: item.title || UNTITLED }),
          ),
        ),
      ),
    );
    if (notes.length > TREE_NOTES) {
      rows.push(
        treeRow(
          depth + 1,
          { class: "tree-note" },
          el("button", { class: "nav-item", onclick: show }, el("span", { class: "nav-label", text: `Voir les ${notes.length} notes` })),
        ),
      );
    }
  }
}

function openBoardActions(anchor, board) {
  const actions = {
    rename: () => renameBoard(board),
    add: () => showBoardForm(board),
    move: () => openBoardParentMenu(anchor, board),
    delete: () => confirmBoardDeletion(anchor, board),
  };
  openMenu(
    anchor,
    [
      { value: "rename", label: "Renommer", icon: "pencil" },
      { value: "add", label: "Nouveau sous-board", icon: "plus" },
      state.boards.length > 1 && { value: "move", label: "Ranger dans un board", icon: "folder" },
      { value: "delete", label: "Supprimer le board", icon: "trash" },
    ].filter(Boolean),
    null,
    (action) => actions[action](),
  );
}

function openBoardParentMenu(anchor, board) {
  const parents = boardsInOrder().filter(({ board: other }) => !boardPath(other.id).includes(board));
  openMenu(
    anchor,
    [
      { value: null, label: "Aucun, au premier niveau" },
      { separator: true },
      ...parents.map(({ board: other }) => ({ value: other.id, label: boardPathName(other.id) })),
    ],
    board.parent_id ?? null,
    async (parentId) => {
      await call("move_board", { id: board.id, parentId });
      if (parentId) state.expanded.add(parentId);
      window.BrainSync?.scheduleAutoSync?.();
      await refreshBoards();
    },
  );
}

function confirmBoardDeletion(anchor, board) {
  openMenu(
    anchor,
    [
      { value: true, label: "Confirmer la suppression", icon: "trash" },
      { value: false, label: "Garder le board", icon: "x" },
    ],
    null,
    (confirmed) => confirmed && deleteBoard(board),
    el("p", { class: "pop-text", text: childBoards(board.id).length ? "Ses notes restent dans l'accueil, ses sous-boards remontent d'un niveau." : "Ses notes restent dans l'accueil." }),
  );
}

async function deleteBoard(board) {
  await call("delete_board", { id: board.id });
  window.BrainSync?.scheduleAutoSync?.();
  toast(`Board « ${board.name} » supprimé, ses notes sont dans l'accueil`);
  if (state.view === "board" && state.boardId === board.id) await go("home");
  await refreshBoards();
  if (state.view === "note") await revealNoteBoard();
  else await loadFeed();
}

async function renameBoard(board) {
  await flushSave();
  const row = $(`#board-list [data-board="${board.id}"]`);
  if (!row) return;
  const input = el("input", { class: "input input-sm board-rename", "aria-label": "Nouveau nom du board", autocomplete: "off" });
  input.value = board.name;
  let closed = false;
  const close = async (save) => {
    if (closed) return;
    closed = true;
    const name = input.value.trim();
    input.remove();
    if (save && name && name !== board.name) {
      await call("rename_board", { id: board.id, name });
      window.BrainSync?.scheduleAutoSync?.();
    }
    await refreshBoards();
    if (state.view === "note") {
      renderNoteChrome();
      renderInspector();
    } else if ($("#canvas-view").hidden) renderFeed();
    else $("#canvas-title").textContent = boardName(state.boardId);
  };
  input.addEventListener("blur", () => close(true));
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== "Escape") return;
    event.preventDefault();
    close(event.key === "Enter");
  });
  row.replaceChildren(input);
  input.focus();
  input.select();
}

let newBoardParent = null;

function showBoardForm(parent = null) {
  toggleSidebar(false);
  newBoardParent = parent?.id ?? null;
  $("#board-form").hidden = false;
  $("#board-name").placeholder = parent ? `Sous-board de ${parent.name}` : "Nom du board";
  $("#board-name").value = "";
  $("#board-name").focus();
}

async function submitBoardForm(event) {
  event.preventDefault();
  const name = $("#board-name").value.trim();
  $("#board-form").hidden = true;
  if (!name) return;
  const board = await call("create_board", { name, parentId: newBoardParent });
  await refreshBoards();
  await go("board", board.id);
}

/* Navigation */

function showView(name) {
  $("#note-view").hidden = name !== "note";
  $("#feed-view").hidden = name !== "feed";
  $("#canvas-view").hidden = name !== "canvas";
  syncMobileViewClasses();
}

function showFeed() {
  showView("feed");
}

async function go(view, boardId = null, { pinnedOnly = false, isBack = false } = {}) {
  await flushSave();
  closeFloating();
  toggleFocus(false);
  clearSelection();
  state.view = view;
  state.boardId = boardId;
  state.pinnedOnly = pinnedOnly;
  if (view === "board" || view === "loose") revealBoard(boardId);
  if (view === "home" && !isBack) window.BrainHome.reset();
  state.note = null;
  state.origin = { view, boardId, pinnedOnly };
  await discardDraft();
  renderSidebar();
  window.BrainChat?.onContextChange();
  if (view === "board" && state.layout === "canvas") {
    showView("canvas");
    await openCanvas(boardId);
    return;
  }
  showFeed();
  await loadFeed();
}

async function setLayout(layout) {
  state.layout = layout;
  call("set_pref", { key: "layout", value: layout });
  if (state.view === "board") await go("board", state.boardId);
}

function back() {
  return go(state.origin.view, state.origin.boardId, { pinnedOnly: state.origin.pinnedOnly, isBack: true });
}

/* Feed */

async function loadFeed() {
  if (state.view === "tasks") {
    await refreshBoards();
    state.items = [];
  } else {
    state.items =
      state.view === "trash"
        ? await call("list_trash")
        : await call("list_items", { boardId: state.view === "board" ? state.boardId : null });
    if (state.view === "loose") state.items = state.items.filter((item) => !item.board_id);
    if (state.view === "home") state.allItems = state.items;
  }
  renderFeed();
}

function sortedItems() {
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
function renderFilters() {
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

/** On one line, without the heading that repeats the title. */
function entryPreview(item) {
  const lines = plainText(item.body)
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  if (lines[0] && normalize(lines[0]) === normalize(item.title)) lines.shift();
  return lines.join(" ").slice(0, 300);
}

function renderFeed() {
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
  const titles = { home: window.BrainHome.title(), all: "Toutes les notes", trash: "Corbeille", tasks: "Tâches", loose: "Sans board" };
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
    window.BrainHome.render();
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
    $("#feed").replaceChildren(
      ...(pinned.length ? [el("li", { class: "feed-label", text: "Épinglées" }), ...pinned.map(entryNode)] : []),
      ...(pinned.length && rest.length ? [el("li", { class: "feed-label", text: "Récentes" })] : []),
      ...rest.map(entryNode),
    );
    count = items.length;
  }
  const [title, text, canCreate] = EMPTY[state.view];
  $("#feed-empty").hidden = count > 0;
  $("#empty-title").textContent = title;
  $("#empty-text").textContent = text;
  $("#empty-action").hidden = !canCreate;
  renderBulk();
}

function statusChip(status) {
  return el("span", { class: "status-chip", "data-status": status }, el("span", { class: "status-dot" }), statusLabel(status));
}

function renderKanban() {
  $("#kanban").replaceChildren(
    ...STATUS_ORDER.map((status) => {
      const items = state.items.filter((i) => (i.status ?? null) === status);
      const column = el(
        "div",
        { class: "kanban-col", "data-status": status ?? "" },
        el(
          "div",
          { class: "kanban-head", "data-status": status },
          el("span", { class: "status-dot" }),
          statusLabel(status),
          el("span", { class: "links-count", text: items.length }),
        ),
        ...items.map((item) => {
          const statusBtn = el(
            "button",
            {
              type: "button",
              tabindex: "0",
              class: "kanban-status-btn",
              "data-status": status ?? "",
              onclick: (event) => {
                event.stopPropagation();
                openStatusMenu(statusBtn, item.status, async (nextStatus) => {
                  await call("set_status", { id: item.id, status: nextStatus });
                  await Promise.all([loadFeed(), refreshBoards()]);
                });
              },
            },
            el("span", { class: "status-dot" }),
            el("span", { text: "Déplacer" }),
          );
          const card = el(
            "div",
            {
              class: "kanban-card",
              draggable: "true",
              onclick: () => openNote(item.id),
              ondragstart: (event) => {
                event.dataTransfer.setData("text/plain", item.id);
                card.classList.add("is-dragging");
              },
              ondragend: () => card.classList.remove("is-dragging"),
            },
            el("button", { type: "button", tabindex: "0", class: "kanban-card-title", text: item.title || UNTITLED }),
            plainText(item.body) ? el("div", { class: "kanban-card-body", text: plainText(item.body) }) : null,
            el("div", { class: "kanban-card-foot" }, statusBtn),
          );
          return card;
        }),
      );
      column.addEventListener("dragover", (event) => {
        event.preventDefault();
        column.classList.add("is-over");
      });
      column.addEventListener("dragleave", () => column.classList.remove("is-over"));
      column.addEventListener("drop", async (event) => {
        event.preventDefault();
        column.classList.remove("is-over");
        const id = event.dataTransfer.getData("text/plain");
        await call("set_status", { id, status });
        await Promise.all([loadFeed(), refreshBoards()]);
      });
      return column;
    }),
  );
}

function collectTasks(includeDone) {
  return state.allItems
    .map((item) => ({
      item,
      tasks: item.body
        .split("\n")
        .map((line, index) => ({ match: TASK_LINE.exec(line), index }))
        .filter(({ match }) => match && (includeDone || match[2] === " "))
        .map(({ match, index }) => ({ index, done: match[2] !== " ", text: plainText(match[3]) || match[3] })),
    }))
    .filter((group) => group.tasks.length)
    .sort((a, b) => b.item.updated_at - a.item.updated_at);
}

function renderTasks() {
  const scheduledCount = window.BrainReminders?.renderTasksSection?.($("#tasks-reminders")) ?? 0;
  const groups = collectTasks($("#show-done").checked);
  const host = $("#tasks-groups") ?? $("#tasks");
  host.replaceChildren(
    ...groups.map(({ item, tasks }) =>
      el(
        "section",
        {},
        el("button", { class: "task-group-title", text: item.title || UNTITLED, onclick: () => openNote(item.id) }),
        ...tasks.map((task) => {
          const box = el("input", { type: "checkbox", "aria-label": task.text });
          box.checked = task.done;
          box.addEventListener("change", () => toggleTaskLine(item, task.index));
          const rawLine = item.body.split("\n")[task.index] || "";
          const tag = window.BrainReminders?.extractFirstTag?.(rawLine);
          const cleanText = tag ? window.BrainReminders.stripTags(task.text) || task.text : task.text;
          const badge = tag
            ? (() => {
                const info = window.BrainReminders.describeTag(tag.inner, task.done);
                return el(
                  "span",
                  { class: `task-reminder-pill is-${info.state}`, title: info.tooltip },
                  icon(info.recurrence ? "repeat" : "bell"),
                  el("span", { text: info.label }),
                );
              })()
            : null;
          return el("label", { class: task.done ? "task-row is-done" : "task-row" }, box, el("span", { class: "task-row-text", text: cleanText }), badge);
        }),
      ),
    ),
  );
  return groups.length + scheduledCount;
}

async function toggleTaskLine(item, index) {
  const lines = item.body.split("\n");
  const match = TASK_LINE.exec(lines[index]);
  if (!match) return;
  lines[index] = `${match[1]}[${match[2] === " " ? "x" : " "}] ${match[3]}`;
  await call("save_item", { id: item.id, title: item.title, body: lines.join("\n") });
  await refreshBoards();
  await window.BrainReminders?.refresh?.();
  renderFeed();
}

/* Selection and bulk actions */

function clearSelection() {
  state.selected.clear();
  state.lastSelected = null;
  document.querySelectorAll(".entry.is-selected").forEach((n) => n.classList.remove("is-selected"));
  renderBulk();
}

function selectEntry(id, range) {
  if (range && state.lastSelected) {
    const ids = sortedItems().map((i) => i.id);
    const [from, to] = [ids.indexOf(state.lastSelected), ids.indexOf(id)].sort((a, b) => a - b);
    ids.slice(from, to + 1).forEach((i) => state.selected.add(i));
  } else if (state.selected.has(id)) {
    state.selected.delete(id);
  } else {
    state.selected.add(id);
  }
  state.lastSelected = id;
  document.querySelectorAll(".entry[data-id]").forEach((n) => n.classList.toggle("is-selected", state.selected.has(n.dataset.id)));
  renderBulk();
}

function renderBulk() {
  const count = state.selected.size;
  $("#bulkbar").hidden = count === 0;
  $("#bulk-count").textContent = `${count} sélectionnée${count > 1 ? "s" : ""}`;
}

async function bulkApply(run, message) {
  const ids = [...state.selected];
  for (const id of ids) await run(id);
  toast(message(ids.length));
  clearSelection();
  await Promise.all([loadFeed(), refreshBoards()]);
}

function entryNode(item) {
  const trash = state.view === "trash";
  const meta = el("div", { class: "entry-meta" }, el("span", { text: ago(trash ? item.deleted_at : item.updated_at) }));
  if (item.kind === "daily") meta.append(el("span", { class: "dot" }), el("span", { class: "chip", text: "Journal" }));
  const board = boardName(item.board_id);
  if (board && state.view !== "board") meta.append(el("span", { class: "dot" }), el("span", { class: "chip", text: board }));
  if (item.status) meta.append(el("span", { class: "dot" }), statusChip(item.status));

  const title = el("button", {
    class: item.title ? "entry-title" : "entry-title is-untitled",
    text: item.title || UNTITLED,
    disabled: trash,
  });
  const main = el("div", { class: "entry-main" }, title, meta);
  const preview = entryPreview(item);
  if (preview) main.append(el("p", { class: "entry-body", text: preview }));

  const actions = el("div", { class: "entry-actions" });
  if (trash) {
    actions.append(
      el(
        "button",
        {
          class: "icon-btn",
          title: "Restaurer",
          "aria-label": "Restaurer",
          onclick: async (event) => {
            event.stopPropagation();
            await call("restore_item", { id: item.id });
            toast("Note restaurée");
            await Promise.all([loadFeed(), refreshBoards()]);
          },
        },
        icon("restore"),
      ),
      armable(
        el("button", { class: "icon-btn", title: "Supprimer définitivement", "aria-label": "Supprimer définitivement" }, icon("x")),
        async () => {
          await call("delete_item", { id: item.id });
          window.BrainSync?.scheduleAutoSync?.();
          await Promise.all([loadFeed(), refreshBoards()]);
        },
      ),
    );
  } else {
    actions.append(
      el(
        "button",
        {
          class: "icon-btn",
          title: item.pinned_at ? "Désépingler" : "Épingler",
          "aria-label": item.pinned_at ? "Désépingler" : "Épingler",
          onclick: async (event) => {
            event.stopPropagation();
            await call("set_pinned", { id: item.id, pinned: !item.pinned_at });
            await Promise.all([loadFeed(), refreshBoards()]);
          },
        },
        icon("pin"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Copier en Markdown",
          "aria-label": "Copier en Markdown",
          onclick: (event) => {
            event.stopPropagation();
            copyMarkdown(item);
          },
        },
        icon("copy"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Déplacer vers un board",
          "aria-label": "Déplacer vers un board",
          onclick: (event) => {
            event.stopPropagation();
            openBoardMenu(event.currentTarget, item.board_id, async (boardId) => {
              await call("move_item", { id: item.id, boardId });
              await Promise.all([loadFeed(), refreshBoards()]);
            });
          },
        },
        icon("folder"),
      ),
      el(
        "button",
        {
          class: "icon-btn",
          title: "Mettre à la corbeille",
          "aria-label": "Mettre à la corbeille",
          onclick: (event) => {
            event.stopPropagation();
            trashNote(item.id);
          },
        },
        icon("trash"),
      ),
      el(
        "button",
        {
          class: "icon-btn entry-more",
          title: "Actions",
          "aria-label": "Actions",
          onclick: (event) => {
            event.stopPropagation();
            openEntryMenu(event.currentTarget, item);
          },
        },
        icon("more"),
      ),
    );
  }

  const classes = ["entry", trash && "is-static", item.pinned_at && "is-pinned", state.selected.has(item.id) && "is-selected"];
  const entry = el("li", { class: classes.filter(Boolean).join(" "), "data-id": item.id }, main, actions);
  if (!trash) {
    entry.addEventListener("click", (event) => {
      if (event.metaKey || event.ctrlKey) openNote(item.id, { newTab: true });
      else if (event.shiftKey || event.altKey || state.selected.size) selectEntry(item.id, event.shiftKey);
      else openNote(item.id);
    });
    entry.addEventListener("auxclick", (event) => {
      if (event.button === 1) openNote(item.id, { newTab: true });
    });
  }
  return entry;
}

async function togglePin(item) {
  await call("set_pinned", { id: item.id, pinned: !item.pinned_at });
  await Promise.all([loadFeed(), refreshBoards()]);
}

function openEntryMenu(anchor, item) {
  const actions = {
    pin: () => togglePin(item),
    link: () => copyLink(item.title),
    copy: () => copyMarkdown(item),
    move: () =>
      openBoardMenu(anchor, item.board_id, async (boardId) => {
        await call("move_item", { id: item.id, boardId });
        await Promise.all([loadFeed(), refreshBoards()]);
      }),
    trash: () => trashNote(item.id),
  };
  openMenu(
    anchor,
    [
      { value: "pin", label: item.pinned_at ? "Désépingler" : "Épingler", icon: "pin" },
      ...linkOption(item.title),
      { value: "copy", label: "Copier en Markdown", icon: "copy" },
      { value: "move", label: "Déplacer vers un board", icon: "folder" },
      { value: "trash", label: "Mettre à la corbeille", icon: "trash" },
    ],
    null,
    (action) => actions[action](),
  );
}

/** Notes are linked by title, so one without a title, or with a character of the link syntax, has no link. */
function linkOption(title) {
  return title.trim() && !/[[\]|]/.test(title) ? [{ value: "link", label: "Copier le lien", icon: "link" }] : [];
}

async function copyLink(title) {
  await navigator.clipboard.writeText(`[[${title.trim()}]]`);
  toast("Lien copié", { detail: "Colle-le dans le chat ou dans une note" });
}

async function copyMarkdown(item) {
  const text = item.title ? `# ${item.title}\n\n${item.body}` : item.body;
  await navigator.clipboard.writeText(text.trim());
  toast("Note copiée en Markdown");
}

async function trashNote(id) {
  const wasOpen = state.note?.id === id;
  const tab = state.tabs.indexOf(id);
  if (tab >= 0) {
    state.tabs.splice(tab, 1);
    state.tabIndex = Math.max(0, Math.min(state.tabIndex, state.tabs.length - 1));
  }
  if (wasOpen) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  await call("trash_item", { id });
  window.BrainSync?.scheduleAutoSync?.();
  toast("Note mise à la corbeille", {
    icon: "trash",
    action: "Annuler",
    onAction: async () => {
      await call("restore_item", { id });
      await refreshBoards();
      if (wasOpen) await openNote(id);
      else await loadFeed();
    },
  });
  await refreshBoards();
  if (wasOpen) await back();
  else await loadFeed();
}

async function newNote() {
  await flushSave();
  const boardId = state.view === "board" ? state.boardId : state.view === "note" ? state.note?.board_id : null;
  const item = await call("create_note", { boardId: boardId ?? null });
  await openNote(item.id);
  refreshBoards();
  $("#title").focus();
}

/* Note */

let draftId = null;

function setDraft(id) {
  draftId = id;
  if (id) localStorage.setItem(DRAFT_KEY, id);
  else localStorage.removeItem(DRAFT_KEY);
}

async function discardDraft() {
  if (!draftId || draftId === state.note?.id) return;
  const id = draftId;
  setDraft(null);
  if (!(await call("discard_blank_note", { id }))) return;
  const tab = state.tabs.indexOf(id);
  if (tab >= 0) {
    state.tabs.splice(tab, 1);
    if (tab < state.tabIndex || state.tabIndex >= state.tabs.length) state.tabIndex = Math.max(0, state.tabIndex - 1);
  }
  await refreshBoards();
}

async function openNote(id, { newTab = false, lineIndex = null } = {}) {
  await flushSave();
  closeFloating();
  clearSelection();
  const note = await call("get_item", { id });
  if (!note) return;
  if (state.view !== "note") state.origin = { view: state.view, boardId: state.boardId, pinnedOnly: state.pinnedOnly };
  const existing = state.tabs.indexOf(id);
  if (existing >= 0) state.tabIndex = existing;
  else if (newTab || !state.tabs.length) {
    state.tabs.push(id);
    state.tabIndex = state.tabs.length - 1;
  } else state.tabs[state.tabIndex] = id;
  state.view = "note";
  state.note = note;
  state.ai = { linked: [], related: [] };
  state.backlinks = [];
  state.indexedText[id] ??= `${note.title}\n\n${note.body}`;
  $("#ai-heads").hidden = true;

  $("#title").value = note.title;
  editor.setDoc(note.body);
  $("#saved-state").textContent = "";
  showView("note");
  $(".note-scroll").scrollTop = 0;
  autosize($("#title"));
  renderNoteChrome();
  hidePreview();
  $("#ai-dots").hidden = true;
  $("#ai-toggle").classList.remove("has-signal");

  await discardDraft();
  if (!note.body.trim() && note.created_at === note.updated_at && (note.daily_date || !note.title.trim())) setDraft(id);
  renderTabs();
  $("#inspector").hidden = !state.inspector;
  renderInspector();
  window.BrainReminders?.renderDailyBanner?.($("#daily-ritual-banner"), note);
  if (lineIndex !== null && lineIndex !== undefined) {
    requestAnimationFrame(() => editor.scrollToLine(lineIndex));
  }
  await Promise.all([revealNoteBoard(), refreshAi(), refreshNoteLinks()]);
}

function renderTabs() {
  $("#tabs").hidden = state.tabs.length < 2;
  $("#tabs").replaceChildren(
    ...state.tabs.map((id, index) => {
      const item = state.allItems.find((i) => i.id === id) ?? (state.note?.id === id ? state.note : null);
      return el(
        "div",
        {
          class: index === state.tabIndex ? "tab is-active" : "tab",
          role: "tab",
          "aria-selected": index === state.tabIndex,
          onclick: () => {
            state.tabIndex = index;
            openNote(id);
          },
        },
        el("span", { class: "tab-title", text: item?.title || UNTITLED }),
        el(
          "button",
          {
            class: "icon-btn",
            "aria-label": "Fermer l'onglet",
            title: "Fermer l'onglet (⌘W)",
            onclick: (event) => {
              event.stopPropagation();
              closeTab(index);
            },
          },
          icon("x"),
        ),
      );
    }),
  );
}

async function closeTab(index) {
  await flushSave();
  state.tabs.splice(index, 1);
  if (!state.tabs.length) return back();
  state.tabIndex = Math.min(index, state.tabs.length - 1);
  await openNote(state.tabs[state.tabIndex]);
}

async function openDaily(date = new Date()) {
  await flushSave();
  const item = await call("open_daily", { date: dateKey(date), title: dailyTitle(date) });
  if (!state.allItems.some((i) => i.id === item.id)) await refreshBoards();
  await openNote(item.id);
}

function renderNoteChrome() {
  const note = state.note;
  $("#day-nav").hidden = !note.daily_date;
  $("#note-board-name").textContent = boardName(note.board_id) ?? "Sans board";
  const parents = boardPath(note.board_id).slice(1).reverse();
  $("#note-path").hidden = !parents.length;
  $("#note-path").replaceChildren(
    ...parents.flatMap((board) => [
      el("button", { type: "button", class: "crumb-link", title: `Ouvrir ${board.name}`, onclick: () => go("board", board.id) }, board.name),
      icon("chevron-right"),
    ]),
  );
  $("#crumb-title").textContent = $("#title").value || UNTITLED;
  const words = wordCount(`${$("#title").value} ${editor.getDoc()}`);
  $("#word-count").textContent = `${words} mot${words > 1 ? "s" : ""}`;
  $("#note-status").dataset.status = note.status ?? "";
  $("#note-status-name").textContent = statusLabel(note.status);
  $("#pin-note").hidden = !note.pinned_at;
  $("#private-note").hidden = !note.private;
  window.BrainReminders?.updateNoteBell?.(note);
  window.BrainChat?.onContextChange();
}

function reminderAnchor() {
  const bell = $("#remind-note");
  return bell.offsetParent ? bell : $("#note-more");
}

function openNoteMenu(anchor) {
  const note = state.note;
  const actions = {
    remind: () => window.BrainReminders?.openNoteReminderPicker(anchor, note),
    pin: toggleNotePin,
    private: toggleNotePrivate,
    review: toggleNoteReview,
    link: () => copyLink($("#title").value),
    copy: () => copyMarkdown({ title: $("#title").value, body: editor.getDoc() }),
    focus: () => toggleFocus(true),
    trash: () => trashNote(note.id),
  };
  openMenu(
    anchor,
    [
      ...(reminderAnchor() === anchor ? [{ value: "remind", label: "Programmer un rappel", icon: "bell" }] : []),
      { value: "pin", label: note.pinned_at ? "Désépingler" : "Épingler", icon: "pin" },
      { value: "private", label: note.private ? "Rendre accessible à l'IA" : "Marquer comme privée", icon: "lock" },
      { value: "review", label: note.next_review_at ? "Retirer des révisions" : "Ajouter aux révisions", icon: "restore" },
      ...linkOption($("#title").value),
      { value: "copy", label: "Copier en Markdown", icon: "copy" },
      { value: "focus", label: "Mode focus", icon: "maximize" },
      { separator: true },
      { value: "trash", label: "Mettre à la corbeille", icon: "trash" },
    ],
    null,
    (action) => actions[action](),
    !state.platform?.mobile && el("label", { class: "menu-field" }, "Largeur des pages", pageWidthSlider()),
  );
}

function openStatusMenu(anchor, current, onPick) {
  openMenu(
    anchor,
    STATUS_ORDER.map((status) => ({ value: status, label: statusLabel(status), status })),
    current ?? null,
    onPick,
  );
}

async function setNoteStatus(status) {
  await call("set_status", { id: state.note.id, status });
  state.note.status = status;
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

async function toggleNotePin() {
  const pinned = !state.note.pinned_at;
  await call("set_pinned", { id: state.note.id, pinned });
  state.note.pinned_at = pinned ? Date.now() : null;
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

async function toggleNotePrivate() {
  const next = !state.note.private;
  await call("set_private", { id: state.note.id, private: next });
  state.note.private = next;
  toast(next ? "Note marquée privée : exclue de l'IA cloud" : "Note accessible aux agents IA");
  renderNoteChrome();
  renderInspector();
  await refreshBoards();
}

async function toggleNoteReview() {
  const note = state.note;
  const enabled = !note.next_review_at;
  const updated = await call("set_review", { id: note.id, enabled });
  Object.assign(note, { next_review_at: updated.next_review_at, review_count: updated.review_count });
  toast(enabled ? "Ajoutée aux révisions, première demain" : "Retirée des révisions");
  window.BrainSync?.scheduleAutoSync?.();
  renderInspector();
  await refreshBoards();
}

function revealNoteBoard() {
  if (!state.note) return;
  revealBoard(state.note.board_id);
  renderSidebar();
}

function onEdit(event) {
  if (event?.target === $("#title")) autosize(event.target);
  renderNoteChrome();
  $("#saved-state").textContent = "Modifié";
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 600);
}

async function save() {
  saveTimer = null;
  const note = state.note;
  if (!note) return;
  const updated = await call("save_item", { id: note.id, title: $("#title").value, body: editor.getDoc() });
  const cached = state.allItems.find((i) => i.id === updated.id);
  if (cached) Object.assign(cached, updated);
  if (state.note?.id === note.id) {
    state.note = updated;
    $("#saved-state").textContent = "Enregistré";
    renderSidebar();
    editor.refreshLinks();
    refreshNoteLinks();
    window.BrainReminders?.refresh?.();
    window.BrainSync?.scheduleAutoSync?.();
  }
  const text = `${updated.title}\n\n${updated.body}`;
  if (changedChars(state.indexedText[note.id] ?? "", text) >= INDEX_MIN_CHANGE) {
    clearTimeout(indexTimer);
    indexTimer = setTimeout(() => {
      state.indexedText[note.id] = text;
      indexNote(note.id);
    }, 1500);
  }
}

function changedChars(a, b) {
  let prefix = 0;
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++;
  let suffix = 0;
  while (suffix < a.length - prefix && suffix < b.length - prefix && a[a.length - 1 - suffix] === b[b.length - 1 - suffix]) suffix++;
  return Math.max(a.length, b.length) - prefix - suffix;
}

async function flushSave() {
  if (!saveTimer) return;
  clearTimeout(saveTimer);
  await save();
}

async function indexNote(id) {
  try {
    if ((await invoke("index_item", { id })) && state.note?.id === id) await refreshAi({ afterIndex: true });
  } catch (error) {
    toast(`Indexation impossible : ${error}`, { error: true });
  }
}

/* Links between notes */

async function openLink(title) {
  await flushSave();
  hidePreview();
  const item = await call("resolve_or_create", { title, boardId: state.note?.board_id ?? null });
  if (!findByTitle(title)) await refreshBoards();
  await openNote(item.id);
}

function lineMentioning(body, needle) {
  const lower = needle.toLowerCase();
  const line = body.split("\n").find((l) => l.toLowerCase().includes(lower)) ?? "";
  return plainText(line).slice(0, 160);
}

function snippetNode(text, needle) {
  const node = el("p", { class: "links-snippet" });
  const index = text.toLowerCase().indexOf(needle.toLowerCase());
  if (index < 0 || !needle) {
    node.textContent = text;
    return node;
  }
  node.append(
    text.slice(0, index),
    el("mark", { text: text.slice(index, index + needle.length) }),
    text.slice(index + needle.length),
  );
  return node;
}

function linkRow(item, needle, action) {
  const snippet = lineMentioning(item.body, needle);
  const row = el(
    "li",
    { class: "links-row", onclick: () => openNote(item.id) },
    el(
      "div",
      { class: "links-main" },
      el("button", { class: "links-row-title", text: item.title || UNTITLED }),
      snippet ? snippetNode(snippet, needle) : null,
    ),
  );
  if (action) row.append(action);
  return row;
}

async function refreshNoteLinks() {
  const note = state.note;
  if (!note) return;
  const [backlinks, mentions] = await Promise.all([
    call("backlinks", { id: note.id }),
    call("unlinked_mentions", { id: note.id }),
  ]);
  if (state.note?.id !== note.id) return;
  const title = note.title.trim();
  state.backlinks = backlinks;
  if (linksKey() !== shownLinks) renderInspector();

  $("#backlinks").replaceChildren(...backlinks.map((item) => linkRow(item, title)));
  $("#backlinks-count").textContent = backlinks.length;
  $("#backlinks-block").hidden = backlinks.length === 0;

  $("#mentions").replaceChildren(
    ...mentions.map((item) =>
      linkRow(
        item,
        title,
        el("button", {
          class: "btn btn-secondary btn-sm",
          text: "Lier",
          onclick: async (event) => {
            event.stopPropagation();
            await call("link_mention", { sourceId: item.id, targetId: note.id });
            toast(`Lien ajouté dans « ${item.title || UNTITLED} »`);
            await refreshBoards();
            await refreshNoteLinks();
          },
        }),
      ),
    ),
  );
  $("#mentions-count").textContent = mentions.length;
  $("#mentions-block").hidden = mentions.length === 0;
  $("#note-links").hidden = backlinks.length === 0 && mentions.length === 0;
}

async function onTitleCommit() {
  const before = titleAtFocus.trim();
  const after = $("#title").value.trim();
  titleAtFocus = $("#title").value;
  if (!before || normalize(before) === normalize(after)) return;
  await flushSave();
  const sources = await call("backlinks_for_title", { title: before });
  if (!sources.length) return;
  const count = sources.length;
  toast(`${count} note${count > 1 ? "s" : ""} pointe${count > 1 ? "nt" : ""} encore vers « ${before} »`, {
    action: "Mettre à jour les liens",
    onAction: async () => {
      const changed = await call("retarget_links", { oldTitle: before, newTitle: after || UNTITLED });
      toast(`${changed} lien${changed > 1 ? "s" : ""} mis à jour`);
      await refreshBoards();
      await refreshNoteLinks();
    },
  });
}

/** Notes linked by a `[[link]]`, in either direction, without the ones linked by hand. */
function textLinks() {
  const manual = state.ai.linked.map((item) => item.id);
  const cited = [...editor.getDoc().matchAll(NOTE_LINK)].map((match) => findByTitle(match[1]));
  const found = new Map([...cited, ...state.backlinks].filter(Boolean).map((item) => [item.id, item]));
  return [...found.values()].filter((item) => item.id !== state.note.id && !manual.includes(item.id));
}

function linksKey() {
  return [...state.ai.linked, ...textLinks()].map((item) => `${item.id}:${item.title}`).join();
}

function hidePreview() {
  clearTimeout(previewTimer);
  const preview = $("#link-preview");
  preview.hidden = true;
  preview.classList.remove("is-mobile-pill");
}

function hoverLink(title, anchor) {
  if (window.matchMedia("(pointer: coarse)").matches || state.platform?.mobile) return;
  clearTimeout(previewTimer);
  if (!title) {
    previewTimer = setTimeout(() => ($("#link-preview").hidden = true), 120);
    return;
  }
  previewTimer = setTimeout(() => {
    const item = findByTitle(title);
    const preview = $("#link-preview");
    preview.classList.remove("is-mobile-pill");
    const body = item ? plainText(item.body) : "";
    preview.replaceChildren(
      el("div", { class: "link-preview-title", text: item ? item.title : title }),
      body ? el("p", { class: "link-preview-body", text: body }) : null,
      el("p", {
        class: "link-preview-hint",
        text: item ? "⌘ clic pour ouvrir" : "Cette note n'existe pas encore. ⌘ clic pour la créer.",
      }),
    );
    preview.hidden = false;
    const rect = anchor.getBoundingClientRect();
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - preview.offsetWidth - 8));
    const below = rect.bottom + 8 + preview.offsetHeight < window.innerHeight;
    preview.style.left = `${left}px`;
    preview.style.top = `${below ? rect.bottom + 8 : rect.top - preview.offsetHeight - 8}px`;
  }, 350);
}

/* AI context popover */

async function refreshAi({ afterIndex = false } = {}) {
  const note = state.note;
  if (!note) return;
  const [linked, related] = await Promise.all([call("linked", { id: note.id }), call("related", { id: note.id })]);
  if (state.note?.id !== note.id) return;
  state.ai = { linked, related };
  const signal = related.length > 0;
  $("#ai-toggle").classList.toggle("has-signal", signal);
  $("#ai-dots").hidden = !signal || !$("#ai-pop").hidden || state.inspector;
  if (!$("#ai-pop").hidden) renderAiPop();
  renderInspector();
  if (afterIndex) showHeadsUp(note.id, related[0]);
}

function showHeadsUp(noteId, top) {
  const seen = (state.seenHeads[noteId] ??= new Set());
  if (!top || top.score < HEADS_MIN_SCORE || seen.has(top.item.id)) return;
  seen.add(top.item.id);
  const heads = $("#ai-heads");
  heads.replaceChildren("Note proche détectée", el("strong", { text: top.item.title || UNTITLED }));
  heads.hidden = false;
  clearTimeout(headsTimer);
  headsTimer = setTimeout(() => (heads.hidden = true), 8000);
}

const suggestionTerms = (terms) => (terms?.length ? `En commun : ${terms.join(", ")}` : "");

async function linkSuggestion(item) {
  await call("link", { a: state.note.id, b: item.id });
  await refreshAi();
}

async function dismissSuggestion(item) {
  await call("dismiss_suggestion", { a: state.note.id, b: item.id });
  toast(`« ${item.title || UNTITLED} » ne sera plus proposée ici`);
  await refreshAi();
}

function popRow(item, label, action, score, terms) {
  return el(
    "div",
    { class: "pop-row" },
    el(
      "div",
      { class: "pop-row-main" },
      el("button", { class: "pop-row-title", text: item.title || UNTITLED, onclick: () => openNote(item.id) }),
      terms?.length ? el("span", { class: "pop-row-terms", text: suggestionTerms(terms) }) : null,
    ),
    score === undefined ? null : el("span", { class: "pop-row-score", text: `${Math.round(score * 100)} %` }),
    label
      ? el("button", {
          class: "pop-row-btn",
          text: label,
          onclick: async () => {
            await action();
            await refreshAi();
          },
        })
      : null,
    score === undefined
      ? null
      : el(
          "button",
          {
            class: "icon-btn icon-btn-sm pop-row-ignore",
            title: "Ignorer cette suggestion",
            "aria-label": "Ignorer cette suggestion",
            onclick: () => dismissSuggestion(item),
          },
          icon("x"),
        ),
  );
}

function renderAiPop() {
  const body = $("#ai-pop-body");
  const id = state.note.id;
  if (!state.settings.has_key) {
    body.replaceChildren(
      el("p", { class: "pop-text", text: "Ajoute une clé OpenRouter pour que Brain détecte les notes proches de celle-ci." }),
      el("button", { class: "pop-action", onclick: () => openSettings("ai") }, "Ouvrir les réglages", icon("arrow-right")),
    );
    return;
  }
  const { related, linked } = state.ai;
  const cited = textLinks();
  body.replaceChildren(
    el("div", { class: "pop-label", text: "Notes proches" }),
    ...(related.length
      ? related.map(({ item, score, terms }) => popRow(item, "Lier", () => call("link", { a: id, b: item.id }), score, terms))
      : [el("p", { class: "pop-text", text: "Rien de proche pour l'instant. Écris un peu plus ou ajoute d'autres notes." })]),
    el("div", { class: "pop-label", text: "Liées" }),
    ...(linked.length || cited.length
      ? [...linked.map((item) => popRow(item, "Retirer", () => call("unlink", { a: id, b: item.id }))), ...cited.map((item) => popRow(item))]
      : [el("p", { class: "pop-text", text: "Aucun lien pour l'instant." })]),
    el("button", { class: "pop-action", onclick: () => openExplore(id) }, icon("compass"), "Explorer à partir de cette note"),
  );
}

function placeBelow(layer, anchor, align) {
  layer.hidden = false;
  const rect = anchor.getBoundingClientRect();
  const width = layer.offsetWidth;
  const height = layer.offsetHeight;
  let left = align === "end" ? rect.right - width : rect.left;
  left = Math.max(8, Math.min(left, window.innerWidth - width - 8));
  const fitsBelow = rect.bottom + 8 + height <= window.innerHeight - 8;
  const top = fitsBelow ? rect.bottom + 8 : Math.max(8, rect.top - height - 8);
  layer.style.left = `${left}px`;
  layer.style.top = `${top}px`;
  layer.style.setProperty("--arrow-x", `${rect.left + rect.width / 2 - left}px`);
}

function toggleAi() {
  if (state.inspector) {
    $("#inspector").scrollTop = 0;
    return;
  }
  if (!$("#ai-pop").hidden) return closeFloating();
  closeFloating();
  renderAiPop();
  placeBelow($("#ai-pop"), $("#ai-toggle"), "end");
  $("#ai-toggle").classList.add("is-active");
  $("#ai-dots").hidden = true;
}

let menuAnchor = null;

function openMenu(anchor, options, currentValue, onPick, footer) {
  closeFloating();
  menuAnchor = anchor;
  const menu = $("#board-menu");
  menu.replaceChildren(
    ...options.map((option) => {
      if (option.separator) return el("div", { class: "menu-sep" });
      if (option.heading) return el("p", { class: "menu-heading", text: option.heading });
      const current = option.current ?? option.value === currentValue;
      const check = current ? icon("check") : null;
      check?.classList.add("check");
      return el(
        "button",
        {
          class: "menu-item",
          role: "menuitem",
          "data-status": option.status === undefined ? null : option.status ?? "",
          onclick: async () => {
            closeFloating();
            if (!current) await onPick(option.value);
          },
        },
        option.status === undefined ? null : el("span", { class: "status-dot" }),
        option.icon ? (typeof option.icon === "string" ? icon(option.icon) : option.icon) : null,
        el("span", { text: option.label }),
        check,
      );
    }),
  );
  if (footer) menu.append(footer);
  placeBelow(menu, anchor, "start");
}

function moveMenuFocus(step) {
  const items = [...document.querySelectorAll("#board-menu .menu-item")];
  const index = items.indexOf(document.activeElement);
  items[index < 0 && step < 0 ? items.length - 1 : (index + step + items.length) % items.length]?.focus();
}

function openBoardMenu(anchor, currentId, onPick) {
  openMenu(
    anchor,
    [{ value: null, label: "Sans board" }, { separator: true }, ...boardsInOrder().map(({ board }) => ({ value: board.id, label: boardPathName(board.id) }))],
    currentId ?? null,
    onPick,
    state.boards.length ? null : el("p", { class: "pop-text", text: "Crée un board avec le + de la barre latérale." }),
  );
}

function closeFloating() {
  $("#ai-pop").hidden = true;
  $("#board-menu").hidden = true;
  window.BrainReminders?.closePopover?.();
  $("#ai-toggle").classList.remove("is-active");
  if (state.view === "note") $("#ai-dots").hidden = state.ai.related.length === 0 || state.inspector;
}

/* Inspector */

async function setInspector(open) {
  state.inspector = open;
  call("set_pref", { key: "inspector", value: open ? "1" : "0" });
  $("#inspector-toggle").classList.toggle("is-active", open);
  if (state.view !== "note") return;
  closeFloating();
  $("#inspector").hidden = !open;
  renderInspector();
}

function suggestionNode(item, score, terms, actions) {
  return el(
    "div",
    { class: "suggestion" },
    el(
      "div",
      { class: "suggestion-top" },
      el("button", { class: "suggestion-title", text: item.title || UNTITLED, onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) }),
      score === undefined ? null : el("span", { class: "suggestion-score", text: `${Math.round(score * 100)} %` }),
    ),
    terms?.length ? el("div", { class: "suggestion-terms", text: suggestionTerms(terms) }) : null,
    actions.length ? el("div", { class: "suggestion-actions" }, ...actions) : null,
  );
}

function renderInspector() {
  const panel = $("#inspector");
  if (!state.inspector || !state.note || panel.hidden) return;
  const note = state.note;
  const prop = (label, value) => el("div", { class: "prop-row" }, el("span", { class: "prop-label", text: label }), value);
  const boardButton = el("button", { class: "prop-value", text: boardName(note.board_id) ?? "Sans board" });
  boardButton.addEventListener("click", () =>
    openBoardMenu(boardButton, note.board_id, async (boardId) => {
      await call("move_item", { id: note.id, boardId });
      note.board_id = boardId;
      renderNoteChrome();
      renderInspector();
      await Promise.all([refreshBoards(), revealNoteBoard()]);
    }),
  );
  const statusButton = el("button", { class: "prop-value", "data-status": note.status ?? "" }, el("span", { class: "status-dot" }), statusLabel(note.status));
  statusButton.addEventListener("click", () => openStatusMenu(statusButton, note.status, setNoteStatus));
  const day = new Intl.DateTimeFormat("fr", { day: "numeric", month: "long", year: "numeric" });

  const { related, linked } = state.ai;
  const cited = textLinks();
  shownLinks = linksKey();
  const btn = (label, run) => el("button", { class: "btn btn-secondary btn-sm", text: label, onclick: run });
  const aiBody = !state.settings.has_key
    ? [
        el("p", { class: "sidebar-hint", text: "Ajoute une clé OpenRouter pour que Brain détecte les notes proches." }),
        btn("Ouvrir les réglages", () => openSettings("ai")),
      ]
    : related.length
      ? related.map(({ item, score, terms }) =>
          suggestionNode(item, score, terms, [btn("Lier", () => linkSuggestion(item)), btn("Ignorer", () => dismissSuggestion(item))]),
        )
      : [el("p", { class: "sidebar-hint", text: "Rien de proche pour l'instant. Écris un peu plus ou ajoute d'autres notes." })];

  const revisionsHost = el("section", { class: "inspector-revisions", hidden: true });
  call("list_revisions", { itemId: note.id })
    .then((revs) => {
      if (!revs?.length || state.note?.id !== note.id) return;
      revisionsHost.hidden = false;
      revisionsHost.replaceChildren(
        el("h2", { class: "inspector-title" }, icon("restore"), "Révisions"),
        ...revs.slice(0, 5).map((rev) =>
          el(
            "div",
            { class: "prop-row" },
            el("span", { class: "prop-label", text: `${rev.reason} · ${ago(rev.created_at)}` }),
            btn("Restaurer", async () => {
              const restored = await call("restore_revision", { revisionId: rev.id });
              toast("Révision restaurée");
              await openNote(restored.id);
            }),
          ),
        ),
      );
    })
    .catch(() => {});

  panel.replaceChildren(
    el(
      "div",
      { class: "inspector-mobile-head" },
      el("span", { class: "inspector-mobile-title", text: "Propriétés & Liens" }),
      el(
        "button",
        {
          type: "button",
          class: "icon-btn",
          "aria-label": "Fermer le panneau",
          onclick: () => setInspector(false),
        },
        icon("x"),
      ),
    ),
    el(
      "section",
      {},
      el("h2", { class: "inspector-title", text: "Propriétés" }),
      prop("Board", boardButton),
      prop("Statut", statusButton),
      prop("Épinglée", el("button", { class: "prop-value", text: note.pinned_at ? "Oui" : "Non", onclick: toggleNotePin })),
      prop("Privée (hors IA)", el("button", { class: "prop-value", text: note.private ? "Oui" : "Non", onclick: toggleNotePrivate })),
      prop("À réviser", el("button", { class: "prop-value", text: note.next_review_at ? "Oui" : "Non", onclick: toggleNoteReview })),
      prop("Créée", el("span", { class: "prop-value", text: day.format(new Date(note.created_at)) })),
      prop("Modifiée", el("span", { class: "prop-value", text: ago(note.updated_at) })),
    ),
    window.BrainReminders?.buildInspectorSection?.(note),
    el("section", {}, el("h2", { class: "inspector-title is-ai" }, icon("sparkles"), "Notes proches"), ...aiBody),
    el(
      "section",
      {},
      el("h2", { class: "inspector-title" }, icon("link"), "Liées"),
      ...(linked.length || cited.length
        ? [
            ...linked.map((item) =>
              suggestionNode(item, undefined, null, [
                btn("Retirer", async () => {
                  await call("unlink", { a: note.id, b: item.id });
                  await refreshAi();
                }),
              ]),
            ),
            ...cited.map((item) => suggestionNode(item, undefined, null, [])),
          ]
        : [el("p", { class: "sidebar-hint", text: "Aucun lien pour l'instant." })]),
    ),
    revisionsHost,
    el("button", { class: "btn btn-secondary", onclick: () => openExplore(note.id) }, icon("compass"), "Explorer à partir de cette note"),
  );
}

/* Explore */

async function openExplore(startId) {
  closeFloating();
  state.explore = { trail: [startId], boardId: state.note?.board_id ?? null };
  $("#explore").showModal();
  await renderExplore();
}

function titleOf(id) {
  return (state.allItems.find((i) => i.id === id) ?? (state.note?.id === id ? state.note : null))?.title || UNTITLED;
}

async function renderExplore() {
  const { trail, boardId } = state.explore;
  const current = trail.at(-1);
  $("#explore-trail").replaceChildren(
    ...trail.flatMap((id, index) => [
      index ? el("span", { text: "›" }) : null,
      el("button", {
        class: index === trail.length - 1 ? "is-current" : "",
        text: titleOf(id),
        onclick: () => {
          state.explore.trail = trail.slice(0, index + 1);
          renderExplore();
        },
      }),
    ]).filter(Boolean),
  );
  const related = await call("related", { id: current });
  const btn = (label, run) => el("button", { class: "btn btn-secondary btn-sm", text: label, onclick: run });
  $("#explore-list").replaceChildren(
    ...(related.length
      ? related.map(({ item, score, terms }) =>
          suggestionNode(item, score, terms, [
            btn("Explorer", () => {
              state.explore.trail.push(item.id);
              renderExplore();
            }),
            btn("Ouvrir", () => {
              $("#explore").close();
              openNote(item.id);
            }),
            boardId && item.board_id !== boardId
              ? btn(`Ajouter à « ${boardName(boardId)} »`, async () => {
                  await call("move_item", { id: item.id, boardId });
                  toast(`« ${item.title || UNTITLED} » ajoutée au board`);
                  await refreshBoards();
                  await renderExplore();
                })
              : null,
          ].filter(Boolean)),
        )
      : [el("li", { class: "palette-empty", text: "Aucune note proche : cette note n'est peut-être pas encore indexée." })]),
  );
}

/* Themes and focus mode */

function applyTheme(id) {
  state.theme = id;
  if (id === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = id;
  renderThemePicker();
  if (typeof onThemeChanged === "function") onThemeChanged();
}

async function saveTheme(id) {
  savedTheme = id;
  await call("set_pref", { key: "theme", value: id });
}

function cycleTheme() {
  const index = THEMES.findIndex((t) => t.id === state.theme);
  const next = THEMES[(index + 1) % THEMES.length];
  applyTheme(next.id);
  saveTheme(next.id);
  toast(`Thème : ${next.label}`);
}

function renderThemePicker() {
  $("#theme-picker").replaceChildren(
    ...THEMES.map((theme) =>
      el(
        "button",
        {
          type: "button",
          role: "radio",
          "aria-checked": String(theme.id === state.theme),
          class: theme.id === state.theme ? "theme-option is-active" : "theme-option",
          onclick: () => applyTheme(theme.id),
        },
        el("span", { class: "theme-swatch" }, ...theme.colors.map((c) => el("span", { style: `background:${c}` }))),
        theme.label,
      ),
    ),
  );
}

/** From 0, the reading width, to 100, the whole panel. */
function applyPageWidth(percent) {
  state.pageWidth = percent;
  document.documentElement.style.setProperty("--page-stretch", percent / 100);
  if (state.view === "note") autosize($("#title"));
}

function pageWidthSlider() {
  const slider = el("input", { type: "range", class: "range", min: 0, max: 100, step: 5, value: state.pageWidth, "aria-label": "Largeur des pages" });
  slider.addEventListener("input", () => applyPageWidth(Number(slider.value)));
  slider.addEventListener("change", () => call("set_pref", { key: "page_width", value: slider.value }));
  return slider;
}

function applyCodeFont(id) {
  document.documentElement.dataset.codeFont = id;
  $("#code-font").value = id;
}

function toggleFocus(force) {
  const on = force ?? !document.body.classList.contains("focus-mode");
  if (on && state.view !== "note") return;
  document.body.classList.toggle("focus-mode", on);
  $("#focus-chip").hidden = !on;
  clearInterval(focusTimer);
  if (!on) return;
  const start = Date.now();
  const tick = () => {
    const seconds = Math.floor((Date.now() - start) / 1000);
    $("#focus-timer").textContent = `${pad2(Math.floor(seconds / 60))}:${pad2(seconds % 60)}`;
  };
  tick();
  focusTimer = setInterval(tick, 1000);
  editor.focus();
}

function toggleSidebar(force) {
  const collapsed = force ?? !document.body.classList.contains("sidebar-collapsed");
  if (collapsed !== document.body.classList.contains("sidebar-collapsed")) call("set_pref", { key: "sidebar", value: collapsed ? "collapsed" : "open" });
  applySidebar(collapsed);
}

function applySidebar(collapsed) {
  document.body.classList.toggle("sidebar-collapsed", collapsed);
  const label = collapsed ? "Déplier le menu" : "Réduire le menu";
  $("#sidebar-toggle").setAttribute("aria-label", label);
  $("#sidebar-toggle").title = `${label} (⌘ \\)`;
  document.querySelectorAll(".sidebar .nav > .nav-item").forEach((item) => {
    if (collapsed) item.title = item.querySelector(".nav-label").textContent;
    else item.removeAttribute("title");
  });
}

function moveFeedFocus(delta) {
  const entries = [...document.querySelectorAll("#feed .entry:not(.is-static)")];
  if (!entries.length) return;
  const current = entries.findIndex((e) => e.classList.contains("is-kb-focus"));
  const next = current < 0 ? (delta > 0 ? 0 : entries.length - 1) : (current + delta + entries.length) % entries.length;
  entries.forEach((e, i) => e.classList.toggle("is-kb-focus", i === next));
  entries[next].scrollIntoView({ block: "nearest" });
}

/* Command palette */

async function openPalette() {
  await flushSave();
  closeFloating();
  state.scopeAll = true;
  $("#palette-input").value = "";
  $("#palette").showModal();
  await updatePalette();
}

const ACTIONS = [
  { label: "Chat & Agents IA", icon: "message-square", kbd: "⌘ J", run: () => window.BrainChat?.toggle() },
  { label: "Mode vocal", icon: "mic", kbd: "⌘ ⇧ J", when: () => !state.platform?.mobile, run: () => window.BrainVoiceMode?.open() },
  { label: "Nouvelle note", icon: "plus", kbd: "⌘ N", run: () => newNote() },
  { label: "Note du jour", icon: "calendar", kbd: "⌘ D", run: () => openDaily() },
  { label: "Préparer demain", icon: "sunrise", run: () => window.BrainReminders?.prepareTomorrow({ carryOver: true }) },
  { label: "Rappel sur cette note", icon: "bell", when: () => state.view === "note", run: () => window.BrainReminders?.openNoteReminderPicker(reminderAnchor(), state.note) },
  { label: "Nouveau board", icon: "folder", run: () => showBoardForm() },
  { label: "Déplacer vers...", icon: "folder", when: () => state.view === "note", run: () => $("#note-board").click() },
  { label: "Basculer note privée", icon: "lock", when: () => state.view === "note", run: () => toggleNotePrivate() },
  { label: "Ajouter ou retirer des révisions", icon: "restore", when: () => state.view === "note", run: () => toggleNoteReview() },
  { label: "Toutes les notes", icon: "lines", run: () => go("all") },
  { label: "Tâches", icon: "square-check", kbd: "⌘ 3", run: () => go("tasks") },
  { label: "Synchroniser maintenant", icon: "cloud", run: () => window.BrainSync?.syncNow() },
  { label: "Basculer la barre latérale", icon: "panel-left", kbd: "⌘ \\", when: () => !state.platform?.mobile, run: () => toggleSidebar() },
  { label: "Basculer le thème", icon: "palette", run: () => cycleTheme() },
  { label: "Mode focus", icon: "maximize", kbd: "⌘ ⇧ F", when: () => state.view === "note" && !state.platform?.mobile, run: () => toggleFocus(true) },
  { label: "Panneau latéral", icon: "panel-right", kbd: "⌘ ⇧ I", when: () => state.view === "note", run: () => setInspector(!state.inspector) },
  { label: "Réglages", icon: "settings", kbd: "⌘ ,", run: () => openSettings() },
];

function paletteScope() {
  if (state.scopeAll) return null;
  if (state.view === "board") return state.boardId;
  if (state.view === "note") return state.note?.board_id ?? null;
  return null;
}

async function updatePalette() {
  const query = $("#palette-input").value.trim();
  const scope = paletteScope();
  const scopeName = boardName(scope ?? (state.view === "board" ? state.boardId : state.note?.board_id));
  $("#palette-scope").hidden = !scopeName;
  $("#palette-scope").textContent = scope ? `Dans « ${scopeName} »` : "Partout";
  let items = query ? await call("search", { query }) : await call("list_items", { boardId: null });
  if ($("#palette-input").value.trim() !== query) return;
  if (scope) items = items.filter((i) => i.board_id === scope);
  if (!query) items = items.slice(0, 8);
  const wanted = normalize(query);
  const actions = ACTIONS.filter((a) => (!a.when || a.when()) && (!wanted || normalize(a.label).includes(wanted)));
  palette = { results: [...actions, ...items], actions: actions.length, index: 0 };
  renderPalette(query);
}

function renderPalette(query) {
  const list = $("#palette-list");
  if (!palette.results.length) {
    list.replaceChildren(el("li", { class: "palette-empty", text: `Aucune note ne correspond à « ${query} ».` }));
    return;
  }
  const rows = palette.results.map((result, index) => {
    const selected = index === palette.index;
    const row = result.run
      ? el(
          "li",
          { class: "palette-item", role: "option" },
          icon(result.icon),
          el("span", { class: "palette-item-title", text: result.label }),
          result.kbd ? el("span", { class: "kbd", text: result.kbd }) : null,
        )
      : el(
          "li",
          { class: "palette-item", role: "option" },
          icon("lines"),
          el("span", { class: "palette-item-title", text: result.title || UNTITLED }),
          boardName(result.board_id) ? el("span", { class: "chip", text: boardName(result.board_id) }) : null,
        );
    row.classList.toggle("is-selected", selected);
    row.setAttribute("aria-selected", selected);
    row.addEventListener("mousemove", () => {
      if (palette.index !== index) {
        palette.index = index;
        renderPalette(query);
      }
    });
    row.addEventListener("click", (event) => choosePalette(index, event.metaKey || event.ctrlKey));
    return row;
  });
  const notes = rows.slice(palette.actions);
  list.replaceChildren(
    ...(palette.actions ? [el("li", { class: "palette-label", text: "Actions" }), ...rows.slice(0, palette.actions)] : []),
    ...(notes.length ? [el("li", { class: "palette-label", text: query ? "Résultats" : "Récentes" }), ...notes] : []),
  );
  list.querySelector(".is-selected")?.scrollIntoView({ block: "nearest" });
}

function choosePalette(index, newTab = false) {
  const result = palette.results[index];
  if (!result) return;
  $("#palette").close();
  if (result.run) result.run();
  else openNote(result.id, { newTab });
}

function onPaletteKey(event) {
  const count = palette.results.length;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    if (!count) return;
    palette.index = (palette.index + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
    renderPalette($("#palette-input").value.trim());
  } else if (event.key === "Enter") {
    event.preventDefault();
    choosePalette(palette.index, event.metaKey || event.ctrlKey);
  }
}

/* Settings and indexing */

const SETTINGS_SECTIONS = {
  general: {
    title: "Apparence",
    sub: "Thème, largeur des pages, police du code et raccourcis.",
  },
  reminders: {
    title: "Rappels",
    sub: "Notifications, tags @rappel(...) et rituel « Préparer demain ».",
  },
  ai: {
    title: "IA & Modèles",
    sub: "Moteur de chat, CLIs locaux, embeddings et clé OpenRouter.",
  },
  sync: {
    title: "Synchronisation",
    sub: "Synchronise tes notes et rappels entre tes appareils sans serveur Brain.",
  },
  integrations: {
    title: "Intégrations & MCP",
    sub: "Expose Brain aux agents IA et connecte tes outils externes.",
  },
  app: {
    title: "Application",
    sub: "Mises à jour, visite guidée, stockage local et confidentialité.",
  },
};

let activeSettingsTab = "general";

function setSettingsTab(tab) {
  const next = SETTINGS_SECTIONS[tab] ? tab : "general";
  activeSettingsTab = next;
  const meta = SETTINGS_SECTIONS[next];
  if ($("#settings-section-title")) $("#settings-section-title").textContent = meta.title;
  if ($("#settings-section-sub")) $("#settings-section-sub").textContent = meta.sub;
  document.querySelectorAll(".settings-tab").forEach((btn) => {
    const active = btn.dataset.settingsTab === next;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-selected", String(active));
    if (active) btn.scrollIntoView({ inline: "center", block: "nearest" });
  });
  document.querySelectorAll(".settings-panel").forEach((panel) => {
    panel.hidden = panel.dataset.settingsPanel !== next;
  });
  const body = $(".settings-body");
  if (body) body.scrollTop = 0;
}

function updateChatBackendFields() {
  const mobile = Boolean(state.platform?.mobile);
  const mode = mobile ? "api" : $("#chat-backend")?.value ?? "auto";
  const isApi = mode === "api";
  const cliGroup = $("#settings-cli-group");
  const apiGroup = $("#settings-api-group");
  if (cliGroup) cliGroup.hidden = isApi || mobile;
  if (apiGroup) apiGroup.hidden = !mobile && !isApi && mode !== "auto";
}

async function openSettings(section) {
  closeFloating();
  state.settings = await call("get_settings");
  const mobile = Boolean(state.platform?.mobile);
  $("#api-key").value = "";
  $("#api-key").placeholder = state.settings.has_key ? "Clé enregistrée (laisser vide pour conserver)" : "sk-or-...";
  const keyBadge = $("#api-key-status");
  if (keyBadge) {
    keyBadge.textContent = state.settings.has_key ? "Enregistrée" : "Non configurée";
    keyBadge.classList.toggle("is-configured", Boolean(state.settings.has_key));
  }
  $("#model").value = state.settings.model;
  const backendSel = $("#chat-backend");
  if (backendSel) {
    backendSel.value = mobile ? "api" : state.settings.chat_backend ?? "auto";
  }
  if ($("#chat-cli-model")) $("#chat-cli-model").value = state.settings.chat_cli_model ?? "";
  if ($("#chat-model")) $("#chat-model").value = state.settings.chat_model ?? "";
  if ($("#chat-base-url")) $("#chat-base-url").value = state.settings.chat_base_url ?? "";
  updateChatBackendFields();

  if ($("#chat-backend-hint")) {
    if (!mobile) {
      invoke("detect_chat_backends")
        .then((info) => {
          const clis = info?.clis ?? [];
          const pillsHost = $("#chat-cli-pills");
          if (pillsHost) {
            pillsHost.replaceChildren(
              ...clis.map((c) =>
                el(
                  "span",
                  { class: c.installed ? "cli-pill is-installed" : "cli-pill" },
                  el("span", { class: "cli-pill-dot" }),
                  c.label.replace(" (local)", ""),
                ),
              ),
            );
          }
          const found = clis.filter((c) => c.installed).map((c) => c.label.replace(" (local)", ""));
          $("#chat-backend-hint").textContent = found.length
            ? `Prêt en local sans clé API (${found.join(", ")}).`
            : "Aucun CLI local détecté : sélectionne API HTTP (OpenRouter ou Ollama).";
        })
        .catch(() => {});
    }
  }
  renderThemePicker();
  if (typeof renderMcpServerInfo === "function") renderMcpServerInfo();
  if ($("#ritual-settings")) window.BrainReminders?.renderSettings($("#ritual-settings"));
  if ($("#sync-settings")) window.BrainSync?.renderSettings($("#sync-settings"));
  setSettingsTab(typeof section === "string" ? section : activeSettingsTab);
  $("#page-width").replaceChildren(pageWidthSlider());
  $("#settings").returnValue = "";
  $("#settings").showModal();
  const activeTab = document.querySelector(".settings-tab.is-active");
  activeTab?.focus({ preventScroll: true });
  activeTab?.scrollIntoView({ block: "nearest", inline: "center" });
}

async function onSettingsClose() {
  if ($("#settings").returnValue !== "save") {
    if (state.theme !== savedTheme) applyTheme(savedTheme);
    return;
  }
  if (state.theme !== savedTheme) await saveTheme(state.theme);
  const key = $("#api-key").value.trim();
  await call("save_settings", {
    apiKey: key || null,
    model: $("#model").value,
    chatBackend: $("#chat-backend")?.value ?? null,
    chatCliModel: $("#chat-cli-model")?.value ?? null,
    chatModel: $("#chat-model")?.value ?? null,
    chatBaseUrl: $("#chat-base-url")?.value ?? null,
  });
  await window.BrainReminders?.saveSettings?.();
  await window.BrainSync?.saveSettings();
  state.settings = await call("get_settings");
  window.BrainChat?.refreshBackend?.();
  toast("Réglages enregistrés");
  await indexPending();
}

async function indexPending() {
  try {
    const count = await invoke("index_pending");
    if (count) toast(`${count} note${count > 1 ? "s" : ""} indexée${count > 1 ? "s" : ""}`);
    if (state.view === "note") await refreshAi();
  } catch (error) {
    toast(`Indexation impossible : ${error}`, { error: true });
  }
}

async function installUpdate(version) {
  toast(`Téléchargement de Brain ${version}...`, { icon: "download", sticky: true });
  try {
    await invoke("install_update");
  } catch (error) {
    toast(`Mise à jour impossible : ${error}`, { error: true });
  }
}

async function checkUpdate({ manual = false } = {}) {
  const hint = $("#update-hint");
  try {
    const update = await invoke("check_update");
    if (update) {
      if (hint) hint.textContent = `Brain ${update.version} disponible (installée : ${update.current}).`;
      toast(`Brain ${update.version} est disponible`, {
        icon: "download",
        action: "Mettre à jour",
        onAction: () => installUpdate(update.version),
        sticky: true,
      });
    } else if (manual) {
      if (hint) hint.textContent = "Brain est à jour.";
      toast("Brain est à jour");
    }
  } catch (error) {
    if (manual) toast(`Vérification impossible : ${error}`, { error: true });
  }
}

/* Guided tour */

const TOUR = [
  {
    target: "#feed-new",
    title: "Capture une idée",
    text: "Une note par idée. Elle s'enregistre toute seule pendant que tu écris.",
  },
  {
    target: "#add-board",
    title: "Range par boards",
    text: "Crée un board par projet ou par thème, puis déplace tes notes dedans.",
  },
  {
    target: "#nav-search",
    title: "Retrouve tout",
    text: "⌘K ouvre la recherche. Elle combine les mots-clés et le sens de tes notes.",
  },
  {
    target: "#open-settings",
    title: "Active l'IA",
    text: "Ajoute ta clé OpenRouter : Brain repérera les notes proches et te proposera de les lier.",
  },
];

async function startTour() {
  toggleSidebar(false);
  if (state.view !== "home") await go("home");
  tourStep = 0;
  showTourStep();
}

function showTourStep() {
  document.querySelectorAll(".tour-target").forEach((n) => n.classList.remove("tour-target"));
  const step = TOUR[tourStep];
  const target = $(step.target);
  target.classList.add("tour-target");

  const card = $("#tour");
  $("#tour-progress").replaceChildren(...TOUR.map((_, i) => el("span", { class: i <= tourStep ? "is-done" : "" })));
  $("#tour-title").textContent = step.title;
  $("#tour-text").textContent = step.text;
  $("#tour-next").textContent = tourStep === TOUR.length - 1 ? "Terminer" : "Suivant";
  card.hidden = false;

  const rect = target.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = card;
  card.classList.remove("arrow-left", "arrow-up");
  if (target.closest(".sidebar")) {
    const top = Math.max(12, Math.min(rect.top + rect.height / 2 - 28, window.innerHeight - height - 12));
    card.style.left = `${rect.right + 16}px`;
    card.style.top = `${top}px`;
    card.style.setProperty("--arrow-y", `${rect.top + rect.height / 2 - top}px`);
    card.classList.add("arrow-left");
  } else {
    const left = Math.max(12, Math.min(rect.left + rect.width / 2 - width / 2, window.innerWidth - width - 12));
    card.style.left = `${left}px`;
    card.style.top = `${rect.bottom + 16}px`;
    card.style.setProperty("--arrow-x", `${rect.left + rect.width / 2 - left}px`);
    card.classList.add("arrow-up");
  }
  $("#tour-next").focus();
}

function endTour() {
  tourStep = -1;
  $("#tour").hidden = true;
  document.querySelectorAll(".tour-target").forEach((n) => n.classList.remove("tour-target"));
  localStorage.setItem(TOUR_KEY, "1");
}

/* Wiring */

$("#nav-today").addEventListener("click", () => openDaily());
$("#day-prev").addEventListener("click", () => openDaily(addDays(parseKey(state.note.daily_date), -1)));
$("#day-next").addEventListener("click", () => openDaily(addDays(parseKey(state.note.daily_date), 1)));
$("#nav-home").addEventListener("click", () => go("home"));
$("#nav-tasks").addEventListener("click", () => go("tasks"));
$("#show-done").addEventListener("change", renderFeed);
document.querySelectorAll("#layout-toggle button, #canvas-layout-toggle button").forEach((button) =>
  button.addEventListener("click", () => setLayout(button.dataset.layout)),
);
$("#note-status").addEventListener("click", (event) => openStatusMenu(event.currentTarget, state.note.status, setNoteStatus));
$("#pin-note").addEventListener("click", toggleNotePin);
$("#remind-note")?.addEventListener("click", (event) => window.BrainReminders?.openNoteReminderPicker(event.currentTarget, state.note));
$("#prepare-tomorrow-btn")?.addEventListener("click", () => window.BrainReminders?.prepareTomorrow({ carryOver: true }));
$("#private-note")?.addEventListener("click", toggleNotePrivate);
$("#chat-note")?.addEventListener("click", () => window.BrainChat?.toggle());
$("#nav-chat")?.addEventListener("click", () => window.BrainChat?.toggle());
let titleWidth = 0;
new ResizeObserver(([{ contentRect }]) => {
  if (contentRect.width === titleWidth) return;
  titleWidth = contentRect.width;
  autosize($("#title"));
}).observe($("#title"));
$("#note-more").addEventListener("click", (event) => openNoteMenu(event.currentTarget));
$("#focus-exit").addEventListener("click", () => toggleFocus(false));
$("#inspector-toggle").addEventListener("click", () => setInspector(!state.inspector));
$("#ai-heads").addEventListener("click", () => {
  $("#ai-heads").hidden = true;
  toggleAi();
});
$("#explore-close").addEventListener("click", () => $("#explore").close());
$("#palette-scope").addEventListener("click", () => {
  state.scopeAll = !state.scopeAll;
  updatePalette();
  $("#palette-input").focus();
});
$("#bulk-clear").addEventListener("click", clearSelection);
$("#bulk-move").addEventListener("click", (event) =>
  openBoardMenu(event.currentTarget, undefined, (boardId) =>
    bulkApply((id) => call("move_item", { id, boardId }), (n) => `${n} note${n > 1 ? "s" : ""} déplacée${n > 1 ? "s" : ""}`),
  ),
);
$("#bulk-status").addEventListener("click", (event) =>
  openStatusMenu(event.currentTarget, undefined, (status) =>
    bulkApply((id) => call("set_status", { id, status }), (n) => `Statut changé pour ${n} note${n > 1 ? "s" : ""}`),
  ),
);
$("#bulk-pin").addEventListener("click", () =>
  bulkApply((id) => call("set_pinned", { id, pinned: true }), (n) => `${n} note${n > 1 ? "s" : ""} épinglée${n > 1 ? "s" : ""}`),
);
$("#bulk-trash").addEventListener("click", async () => {
  const ids = [...state.selected];
  await bulkApply((id) => call("trash_item", { id }), (n) => `${n} note${n > 1 ? "s" : ""} à la corbeille`);
  toast("Mises à la corbeille", {
    icon: "trash",
    action: "Annuler",
    onAction: async () => {
      for (const id of ids) await call("restore_item", { id });
      await Promise.all([loadFeed(), refreshBoards()]);
    },
  });
});
$("#nav-trash").addEventListener("click", () => go("trash"));
$("#nav-search").addEventListener("click", openPalette);
$("#add-board").addEventListener("click", () => showBoardForm());
$("#sidebar-toggle").addEventListener("click", () => toggleSidebar());
$("#code-font").addEventListener("change", (event) => {
  applyCodeFont(event.target.value);
  call("set_pref", { key: "code_font", value: event.target.value });
});
$("#board-form").addEventListener("submit", submitBoardForm);
$("#board-name").addEventListener("blur", () => ($("#board-form").hidden = true));
$("#board-name").addEventListener("keydown", (e) => {
  if (e.key === "Escape") $("#board-form").hidden = true;
});
$("#open-settings").addEventListener("click", () => openSettings());
$("#settings-close")?.addEventListener("click", () => $("#settings").close("cancel"));
$("#chat-backend")?.addEventListener("change", updateChatBackendFields);
document.querySelectorAll(".settings-tab").forEach((btn) =>
  btn.addEventListener("click", () => setSettingsTab(btn.dataset.settingsTab)),
);
$("#settings").addEventListener("close", onSettingsClose);
$("#check-update").addEventListener("click", () => checkUpdate({ manual: true }));
$("#start-tour").addEventListener("click", () => {
  $("#settings").close("cancel");
  startTour();
});
$("#tour-skip").addEventListener("click", endTour);
$("#tour-next").addEventListener("click", () => {
  if (tourStep >= TOUR.length - 1) return endTour();
  tourStep += 1;
  showTourStep();
});

$("#feed-new").addEventListener("click", newNote);
$("#empty-action").addEventListener("click", newNote);
$("#feed-display").addEventListener("click", (event) => openDisplayMenu(event.currentTarget));
new ResizeObserver(([entry]) => document.body.style.setProperty("--toasts-height", `${entry.contentRect.height}px`)).observe($("#toasts"));
armable($("#empty-trash"), async () => {
  const count = await call("empty_trash");
  window.BrainSync?.scheduleAutoSync?.();
  toast(`${count} note${count > 1 ? "s" : ""} supprimée${count > 1 ? "s" : ""} définitivement`);
  await Promise.all([loadFeed(), refreshBoards()]);
});

$("#title").addEventListener("input", onEdit);
$("#title").addEventListener("focus", () => (titleAtFocus = $("#title").value));
$("#title").addEventListener("blur", onTitleCommit);
$("#title").addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    editor.focus(true);
  }
});
$("#note-back").addEventListener("click", back);
$("#note-board").addEventListener("click", (event) => {
  openBoardMenu(event.currentTarget, state.note.board_id, async (boardId) => {
    await call("move_item", { id: state.note.id, boardId });
    state.note.board_id = boardId;
    renderNoteChrome();
    await Promise.all([refreshBoards(), revealNoteBoard()]);
  });
});
$("#ai-toggle").addEventListener("click", toggleAi);
$("#ai-dots").addEventListener("click", toggleAi);

$("#palette-input").addEventListener("input", () => {
  clearTimeout(paletteTimer);
  paletteTimer = setTimeout(updatePalette, 180);
});
$("#palette-input").addEventListener("keydown", onPaletteKey);
$("#palette-close").addEventListener("click", () => $("#palette").close());
$("#palette").addEventListener("click", (event) => {
  if (event.target === event.currentTarget) event.currentTarget.close();
});

// Pressing the button of an open menu closes it. The press is noted before the listener below
// closes the menu, otherwise the click that follows would open it again.
const isMenuButton = (target) => !$("#board-menu").hidden && Boolean(menuAnchor?.contains(target));
let pressedMenuButton = false;
document.addEventListener("pointerdown", (event) => (pressedMenuButton = isMenuButton(event.target)), true);
document.addEventListener(
  "click",
  (event) => {
    const closes = event.detail === 0 ? isMenuButton(event.target) : pressedMenuButton && menuAnchor?.contains(event.target);
    pressedMenuButton = false;
    if (!closes) return;
    event.stopPropagation();
    event.preventDefault();
    closeFloating();
  },
  true,
);

document.addEventListener("pointerdown", (event) => {
  if (event.target.closest("#link-preview")) return;
  if ($("#link-preview")?.classList.contains("is-mobile-pill")) hidePreview();
  if (event.target.closest("#reminder-popover, #ai-pop, #board-menu, #ai-toggle, #ai-dots, #note-board, #note-status, .entry-actions, #bulkbar, .inspector, .canvas-node, .kanban-status-btn")) return;
  closeFloating();
});

document.addEventListener("contextmenu", (event) => {
  const row = event.target.closest("li[data-id]");
  const item = row && state.allItems.find((note) => note.id === row.dataset.id);
  if (!item) return;
  event.preventDefault();
  const anchor = row.querySelector(".entry-title") ?? row;
  if (item.id === state.note?.id) openNoteMenu(anchor);
  else openEntryMenu(anchor, item);
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Meta" || event.key === "Control") document.body.classList.add("mod-down");
  if (event.defaultPrevented) return;
  const mod = event.metaKey || event.ctrlKey;
  // On AZERTY the digits need Shift, so the key pressed reads "&" or "é" instead of "1" or "2".
  const digit = /^(?:Digit|Numpad)([1-4])$/.exec(event.code)?.[1];
  if (mod && event.shiftKey && event.key.toLowerCase() === "f") {
    event.preventDefault();
    toggleFocus();
  } else if (mod && event.shiftKey && event.key.toLowerCase() === "i") {
    event.preventDefault();
    setInspector(!state.inspector);
  } else if (mod && event.key.toLowerCase() === "w" && state.view === "note") {
    event.preventDefault();
    closeTab(state.tabIndex);
  } else if (mod && event.key.toLowerCase() === "k") {
    event.preventDefault();
    openPalette();
  } else if (mod && event.key.toLowerCase() === "j") {
    event.preventDefault();
    if ($("#palette").open) $("#palette").close();
    window.BrainChat?.toggle();
  } else if (mod && event.key.toLowerCase() === "d") {
    event.preventDefault();
    if ($("#palette").open) $("#palette").close();
    openDaily();
  } else if (mod && event.key.toLowerCase() === "n") {
    event.preventDefault();
    if ($("#palette").open) $("#palette").close();
    newNote();
  } else if (mod && event.key === ",") {
    event.preventDefault();
    if ($("#palette").open) $("#palette").close();
    openSettings();
  } else if (mod && event.key === "\\") {
    event.preventDefault();
    toggleSidebar();
  } else if (mod && !event.shiftKey && digit) {
    event.preventDefault();
    if ($("#palette").open) $("#palette").close();
    if (digit === "1") openDaily();
    else if (digit === "2") go("home");
    else if (digit === "3") go("tasks");
    else if (digit === "4") go("trash");
  } else if (!mod && !$("#board-menu").hidden && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
    event.preventDefault();
    moveMenuFocus(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Escape" && !document.querySelector("dialog[open]")) {
    if (tourStep >= 0) endTour();
    else if (!$("#ai-pop").hidden || !$("#board-menu").hidden) closeFloating();
    else if (window.BrainChat?.isOpen()) window.BrainChat.close();
    else if (document.body.classList.contains("focus-mode")) toggleFocus(false);
    else if (state.selected.size) clearSelection();
    else if (state.view === "note") back();
  } else if (
    !mod &&
    $("#board-menu").hidden &&
    !document.querySelector("dialog[open]") &&
    !event.target.closest("input, textarea, select, [contenteditable], .cm-editor") &&
    !$("#feed-view").hidden &&
    !$("#feed").hidden
  ) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveFeedFocus(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveFeedFocus(-1);
    } else if (event.key === "Enter") {
      const focused = $("#feed .entry.is-kb-focus");
      if (focused) {
        event.preventDefault();
        focused.click();
      }
    }
  }
});

document.addEventListener("keyup", (event) => {
  if (event.key === "Meta" || event.key === "Control") document.body.classList.remove("mod-down");
});
window.addEventListener("blur", () => document.body.classList.remove("mod-down"));

window.addEventListener("resize", () => {
  closeFloating();
  if (tourStep >= 0) showTourStep();
});
window.addEventListener("beforeunload", () => flushSave());
document.addEventListener("visibilitychange", () => {
  if (document.hidden) flushSave();
  else window.BrainReminders?.refresh?.();
});

const MENU_ACTIONS = {
  settings: () => openSettings(),
  "new-note": () => newNote(),
  today: () => openDaily(),
  "close-tab": () => state.view === "note" && closeTab(state.tabIndex),
  search: () => openPalette(),
  home: () => go("home"),
  tasks: () => go("tasks"),
  trash: () => go("trash"),
  sidebar: () => toggleSidebar(),
  inspector: () => setInspector(!state.inspector),
  chat: () => window.BrainChat?.toggle(),
  voice: () => window.BrainVoiceMode?.open(),
  focus: () => toggleFocus(),
  tour: () => startTour(),
};

window.__TAURI__.event?.listen("menu-action", ({ payload }) => {
  if ($("#palette").open) $("#palette").close();
  if (!document.querySelector("dialog[open]")) MENU_ACTIONS[payload]?.();
});

window.__TAURI__.event?.listen("capture-saved", async ({ payload: [item, line] }) => {
  if (state.note?.id === item.id) {
    const doc = editor.getDoc();
    editor.view.dispatch({ changes: { from: doc.length, insert: (doc && !doc.endsWith("\n") ? "\n" : "") + line } });
  }
  await refreshBoards();
  await window.BrainReminders?.refresh?.();
  if (state.view !== "note") await loadFeed();
  const tag = window.BrainReminders?.extractFirstTag(line);
  const due = tag && window.BrainReminders.describeTag(tag.inner)?.label;
  toast(due ? "Rappel programmé" : "Ajouté à la note du jour", { icon: due && "bell", detail: due, action: "Ouvrir", onAction: () => openNote(item.id) });
});

function setMobileDrawer(open) {
  document.body.classList.toggle("mobile-drawer-open", Boolean(open));
  const backdrop = $("#mobile-backdrop");
  if (backdrop) backdrop.hidden = !open;
}

function syncMobileViewClasses() {
  document.body.classList.toggle("in-note-view", state.view === "note");
  $("#mnav-home")?.classList.toggle("is-active", ["home", "all"].includes(state.view));
  $("#mnav-today")?.classList.toggle("is-active", Boolean(state.view === "note" && state.note?.daily_date));
  $("#mnav-chat")?.classList.toggle("is-active", Boolean(window.BrainChat?.isOpen?.()));
  document.querySelectorAll(".mobile-nav-item").forEach((item) => item.setAttribute("aria-current", item.classList.contains("is-active") ? "page" : "false"));
}

function applyMobilePlatformCopy(mobile) {
  if (!mobile) return;
  if ($("#ritual-platform-hint")) {
    $("#ritual-platform-hint").textContent = "Reçois une notification pour préparer la note et le todo du lendemain, même app fermée.";
  }
  if ($("#keychain-hint")) $("#keychain-hint").textContent = "Stockée dans le trousseau iOS.";
  if ($("#about-keychain")) $("#about-keychain").textContent = "Trousseau iOS";
  if ($("#about-reminders")) $("#about-reminders").textContent = "Programmés, même app fermée";
  $("#chat-engine-hint").textContent = "Le chat passe par OpenRouter, ou par un serveur Ollama de ton réseau.";
  $("#chat-url-hint").textContent = "Par défaut OpenRouter. Pour Ollama, l'adresse de l'ordinateur sur ton réseau, par exemple http://192.168.1.20:11434/v1.";
  $("#connectors-hint").textContent = "GitHub, GitLab, Google Drive, Notion, Linear, Jira et serveurs MCP en ligne.";
  SETTINGS_SECTIONS.general.sub = "Thème visuel de l'espace de travail.";
  SETTINGS_SECTIONS.ai.sub = "Modèle de chat, embeddings et clé OpenRouter.";
  SETTINGS_SECTIONS.integrations.title = "Intégrations";
  SETTINGS_SECTIONS.integrations.sub = "Connecte tes outils externes.";
  SETTINGS_SECTIONS.app.sub = "Stockage local et confidentialité.";
}

function runMobileEditorAction(action) {
  if (action === "dismiss-kbd") {
    document.activeElement?.blur?.();
    return;
  }
  if (action === "voice") {
    window.BrainVoice?.start();
    return;
  }
  const view = editor.view;
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  if (action === "heading" || action === "task" || action === "bullet") {
    const prefix = action === "heading" ? "## " : action === "task" ? "- [ ] " : "- ";
    const insertAt = line.from;
    const exists = line.text.startsWith(prefix);
    view.dispatch({
      changes: exists ? { from: insertAt, to: insertAt + prefix.length, insert: "" } : { from: insertAt, to: insertAt, insert: prefix },
      selection: { anchor: exists ? Math.max(insertAt, head - prefix.length) : head + prefix.length },
    });
    view.focus();
    return;
  }
  if (action === "wikilink") {
    editor.insertText("[[");
    return;
  }
  if (action === "slash") {
    const prefix = line.text.trim() ? "\n/" : "/";
    const at = line.text.trim() ? line.to : line.from;
    editor.insertText(prefix, at);
    return;
  }
  if (action === "mention") {
    const before = line.text.slice(0, head - line.from);
    const needsSpace = before.length > 0 && !/\s$/.test(before);
    editor.insertText(needsSpace ? " @" : "@");
  }
}

$("#mobile-editor-bar")?.addEventListener("pointerdown", (event) => {
  const btn = event.target.closest("[data-ed-action]");
  if (!btn) return;
  event.preventDefault();
  runMobileEditorAction(btn.dataset.edAction);
});

$("#body")?.addEventListener("click", (event) => {
  const coarse = window.matchMedia("(pointer: coarse)").matches || Boolean(state.platform?.mobile);
  if (!coarse) return;
  const link = event.target.closest(".cm-wikilink");
  if (!link) return;
  const title = link.dataset.title;
  if (!title) return;
  const preview = $("#link-preview");
  if (!preview) return;
  preview.classList.add("is-mobile-pill");
  preview.replaceChildren(
    el("span", { class: "link-preview-title", text: title }),
    el(
      "button",
      {
        type: "button",
        class: "btn btn-primary btn-sm",
        onclick: () => {
          hidePreview();
          openLink(title);
        },
      },
      "Ouvrir",
      icon("arrow-right"),
    ),
  );
  placeBelow(preview, link, "start");
});

$("#mobile-menu-btn")?.addEventListener("click", () => setMobileDrawer(!document.body.classList.contains("mobile-drawer-open")));
$("#mobile-menu-canvas")?.addEventListener("click", () => setMobileDrawer(!document.body.classList.contains("mobile-drawer-open")));
$("#mobile-drawer-close")?.addEventListener("click", () => setMobileDrawer(false));
$("#mobile-backdrop")?.addEventListener("click", () => setMobileDrawer(false));
$("#palette-close")?.addEventListener("click", () => $("#palette").close());

for (const dlgId of ["palette", "explore", "settings", "connectors", "diagram-dialog"]) {
  const dlg = document.getElementById(dlgId);
  dlg?.addEventListener("click", (event) => {
    if (event.target === dlg) dlg.close("cancel");
  });
}

let swipeStart = null;
document.addEventListener(
  "touchstart",
  (event) => {
    if (event.touches.length !== 1 || document.querySelector("dialog[open]")) return;
    const t = event.touches[0];
    const drawerOpen = document.body.classList.contains("mobile-drawer-open");
    if ((drawerOpen && t.clientX < 340) || (!drawerOpen && t.clientX < 24 && !window.BrainChat?.isOpen?.())) {
      swipeStart = { x: t.clientX, y: t.clientY, drawerOpen };
    }
  },
  { passive: true },
);
document.addEventListener(
  "touchend",
  (event) => {
    if (!swipeStart || !event.changedTouches.length) return;
    const t = event.changedTouches[0];
    const dx = t.clientX - swipeStart.x;
    const dy = Math.abs(t.clientY - swipeStart.y);
    if (dy < 60) {
      if (!swipeStart.drawerOpen && dx > 56) {
        if (state.view === "note") back();
        else setMobileDrawer(true);
      }
      else if (swipeStart.drawerOpen && dx < -56) setMobileDrawer(false);
    }
    swipeStart = null;
  },
  { passive: true },
);

$(".sidebar")?.addEventListener("click", (event) => {
  if (window.innerWidth <= 768 && event.target.closest(".nav-item")) {
    setMobileDrawer(false);
  }
});
$("#mnav-today")?.addEventListener("click", () => {
  setMobileDrawer(false);
  openDaily();
});
$("#mnav-home")?.addEventListener("click", () => {
  setMobileDrawer(false);
  go("home");
});
$("#mnav-new")?.addEventListener("click", () => {
  setMobileDrawer(false);
  newNote();
});
$("#mnav-search")?.addEventListener("click", () => {
  setMobileDrawer(false);
  openPalette();
});
$("#mnav-chat")?.addEventListener("click", () => {
  setMobileDrawer(false);
  window.BrainChat?.toggle();
  syncMobileViewClasses();
});
window.addEventListener("brain:chat-toggle", syncMobileViewClasses);

function revealFocusedField() {
  if (editor?.view?.hasFocus) editor.view.dispatch({ scrollIntoView: true });
  else document.activeElement?.scrollIntoView?.({ block: "nearest" });
}

if (window.visualViewport) {
  const onViewportResize = () => {
    const mobile = Boolean(state.platform?.mobile);
    const panned = mobile ? 0 : window.visualViewport.offsetTop;
    // innerHeight briefly reports the reduced height while the iOS keyboard slides in.
    const offset = Math.max(0, Math.round(document.documentElement.clientHeight - window.visualViewport.height - panned));
    const keyboardLikely = offset > 120;
    const opening = keyboardLikely && !document.body.classList.contains("mobile-keyboard-open");
    document.documentElement.style.setProperty("--keyboard-offset", keyboardLikely ? `${offset}px` : "0px");
    document.body.classList.toggle("mobile-keyboard-open", keyboardLikely);
    if (!mobile) return;
    // iOS slides the whole page up to reveal the focused field, which pushes the header off screen.
    if (window.visualViewport.offsetTop > 0 || window.scrollY > 0) window.scrollTo(0, 0);
    if (opening) requestAnimationFrame(revealFocusedField);
  };
  window.visualViewport.addEventListener("resize", onViewportResize);
  window.visualViewport.addEventListener("scroll", onViewportResize);
}

window.addEventListener("DOMContentLoaded", async () => {
  const [platform, settings, theme, layout, inspector, sidebar, expanded, pageWidth, codeFont] = await Promise.all([
    invoke("platform_info").catch(() => ({ mobile: false, os: "unknown" })),
    call("get_settings"),
    call("get_pref", { key: "theme" }),
    call("get_pref", { key: "layout" }),
    call("get_pref", { key: "inspector" }),
    call("get_pref", { key: "sidebar" }),
    call("get_pref", { key: "expanded_boards" }),
    call("get_pref", { key: "page_width" }),
    call("get_pref", { key: "code_font" }),
  ]);
  state.platform = platform;
  document.body.classList.toggle("is-mobile", Boolean(platform?.mobile));
  applyMobilePlatformCopy(Boolean(platform?.mobile));
  state.settings = settings;
  savedTheme = theme ?? "system";
  applyTheme(savedTheme);
  applyCodeFont(codeFont ?? "geist");
  // The app can be killed while an empty note is open, which happens often on iOS.
  const staleDraft = localStorage.getItem(DRAFT_KEY);
  if (staleDraft) {
    setDraft(null);
    await invoke("discard_blank_note", { id: staleDraft }).catch(() => {});
  }
  state.layout = layout ?? "list";
  state.expanded = new Set(JSON.parse(expanded ?? "[]"));
  if (!platform?.mobile) {
    applySidebar(sidebar === "collapsed");
    applyPageWidth(Number(pageWidth ?? 0));
  }
  state.inspector = Boolean(!platform?.mobile && inspector === "1");
  $("#inspector-toggle").classList.toggle("is-active", state.inspector);
  await refreshBoards();
  window.BrainReminders?.bindEvents();
  window.BrainVoice?.bind();
  window.BrainVoiceMode?.bind();
  await window.BrainReminders?.refresh();
  await go("home");
  syncMobileViewClasses();
  window.BrainChat?.init($("#chat-panel"));
  window.BrainSync?.refreshStatus();
  await window.BrainReminders?.openAlert();
  if (!platform?.mobile && !localStorage.getItem(TOUR_KEY)) startTour();
  indexPending();
  if (!platform?.mobile) setTimeout(checkUpdate, 3000);
});
