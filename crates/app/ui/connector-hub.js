(() => {
  const HUB_SVG_NS = "http://www.w3.org/2000/svg";

  const FALLBACK_ICONS = {
    "git-branch": [
      ["line", { x1: "6", x2: "6", y1: "3", y2: "15" }],
      ["circle", { cx: "18", cy: "6", r: "3" }],
      ["circle", { cx: "6", cy: "18", r: "3" }],
      ["path", { d: "M18 9a9 9 0 0 1-9 9" }],
    ],
    "git-commit": [
      ["circle", { cx: "12", cy: "12", r: "3" }],
      ["line", { x1: "3", x2: "9", y1: "12", y2: "12" }],
      ["line", { x1: "15", x2: "21", y1: "12", y2: "12" }],
    ],
    "git-pull-request": [
      ["circle", { cx: "18", cy: "18", r: "3" }],
      ["circle", { cx: "6", cy: "6", r: "3" }],
      ["path", { d: "M13 6h3a2 2 0 0 1 2 2v7" }],
      ["line", { x1: "6", x2: "6", y1: "9", y2: "21" }],
    ],
    "hard-drive": [
      ["line", { x1: "22", x2: "2", y1: "12", y2: "12" }],
      ["path", { d: "M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" }],
      ["line", { x1: "6", x2: "6.01", y1: "16", y2: "16" }],
      ["line", { x1: "10", x2: "10.01", y1: "16", y2: "16" }],
    ],
    "check-circle": [
      ["path", { d: "M22 11.08V12a10 10 0 1 1-5.93-9.14" }],
      ["polyline", { points: "22 4 12 14.01 9 11.01" }],
    ],
    "circle-dot": [
      ["circle", { cx: "12", cy: "12", r: "10" }],
      ["circle", { cx: "12", cy: "12", r: "1" }],
    ],
    ticket: [
      ["path", { d: "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2Z" }],
      ["path", { d: "M13 5v2" }],
      ["path", { d: "M13 17v2" }],
      ["path", { d: "M13 11v2" }],
    ],
    "file-text": [
      ["path", { d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" }],
      ["path", { d: "M14 2v4a2 2 0 0 0 2 2h4" }],
      ["path", { d: "M10 9H8" }],
      ["path", { d: "M16 13H8" }],
      ["path", { d: "M16 17H8" }],
    ],
    file: [
      ["path", { d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" }],
      ["path", { d: "M14 2v4a2 2 0 0 0 2 2h4" }],
    ],
    image: [
      ["rect", { width: "18", height: "18", x: "3", y: "3", rx: "2", ry: "2" }],
      ["circle", { cx: "9", cy: "9", r: "2" }],
      ["path", { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" }],
    ],
    "external-link": [
      ["path", { d: "M15 3h6v6" }],
      ["path", { d: "M10 14 21 3" }],
      ["path", { d: "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" }],
    ],
    database: [
      ["ellipse", { cx: "12", cy: "5", rx: "9", ry: "3" }],
      ["path", { d: "M3 5v14a9 3 0 0 0 18 0V5" }],
      ["path", { d: "M3 12a9 3 0 0 0 18 0" }],
    ],
    globe: [
      ["circle", { cx: "12", cy: "12", r: "10" }],
      ["path", { d: "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" }],
      ["path", { d: "M2 12h20" }],
    ],
    "alert-circle": [
      ["circle", { cx: "12", cy: "12", r: "10" }],
      ["line", { x1: "12", x2: "12", y1: "8", y2: "12" }],
      ["line", { x1: "12", x2: "12.01", y1: "16", y2: "16" }],
    ],
    terminal: [
      ["polyline", { points: "4 17 10 11 4 5" }],
      ["line", { x1: "12", x2: "20", y1: "19", y2: "19" }],
    ],
  };

  const BRAND_LOGOS = {
    github: {
      filled: true,
      paths: [
        "M12 .3a12 12 0 0 0-3.79 23.38c.6.11.82-.26.82-.58v-2.03c-3.34.72-4.04-1.61-4.04-1.61-.55-1.39-1.33-1.76-1.33-1.76-1.09-.74.08-.73.08-.73 1.2.09 1.84 1.24 1.84 1.24 1.07 1.83 2.81 1.3 3.5 1 .1-.78.42-1.3.76-1.6-2.67-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.13-.3-.54-1.52.12-3.18 0 0 1-.32 3.3 1.23a11.5 11.5 0 0 1 6 0c2.29-1.55 3.3-1.23 3.3-1.23.66 1.66.25 2.88.12 3.18.77.84 1.24 1.91 1.24 3.22 0 4.61-2.81 5.63-5.48 5.92.43.37.81 1.1.81 2.22v3.29c0 .32.22.7.83.58A12 12 0 0 0 12 .3Z",
      ],
    },
    gitlab: {
      filled: true,
      paths: [
        "M22.65 14.39 12 22.13 1.35 14.39a.84.84 0 0 1-.3-.94l1.22-3.78 2.44-7.51A.42.42 0 0 1 4.82 2a.43.43 0 0 1 .58 0 .42.42 0 0 1 .11.18l2.44 7.49h8.1l2.44-7.51A.42.42 0 0 1 18.6 2a.43.43 0 0 1 .58 0 .42.42 0 0 1 .11.18l2.44 7.51L23 13.45a.84.84 0 0 1-.35.94Z",
      ],
    },
    git_local: {
      filled: true,
      paths: [
        "M23.55 10.94 13.06.45a1.56 1.56 0 0 0-2.2 0L8.68 2.63l2.77 2.77a1.85 1.85 0 0 1 2.34 2.36l2.67 2.67a1.86 1.86 0 1 1-1.11 1.04l-2.49-2.49v6.56a1.86 1.86 0 1 1-1.53-.06V8.86a1.86 1.86 0 0 1-1.01-2.44L7.59 3.69.45 10.82a1.56 1.56 0 0 0 0 2.21l10.49 10.52a1.56 1.56 0 0 0 2.21 0l10.4-10.4a1.56 1.56 0 0 0 0-2.21Z",
      ],
    },
    google_drive: {
      filled: true,
      paths: [
        "M8.9 3h6.4l6.2 10.7h-6.4L8.9 3Z",
        "M8.6 14.9h12.9l-3.1 5.4H5.5l3.1-5.4Z",
        "M7.8 3.6 2 13.7l3.1 5.4 5.8-10.1-3.1-5.4Z",
      ],
    },
    notion: {
      filled: true,
      paths: [
        "M4.46 4.23c.65.53.9.49 2.13.41l11.58-.7c.25 0 .04-.24-.04-.28l-1.93-1.39c-.53-.41-1.23-.9-2.58-.78L2.41 2.31c-.41.04-.49.24-.33.41Zm.7 2.74v12.15c0 .65.33.9 1.07.86l12.73-.74c.74-.04.82-.49.82-1.02V6.15c0-.53-.2-.82-.66-.78l-13.3.78c-.49.04-.66.29-.66.82Zm12.61.66c.08.37 0 .74-.37.78l-.61.12v8.97c-.53.29-1.03.45-1.44.45-.66 0-.82-.2-1.31-.82l-4.01-6.3v6.1l1.27.29s0 .74-1.02.74l-2.83.16c-.08-.16 0-.57.29-.65l.74-.2V9.87l-1.03-.08c-.08-.37.12-.9.7-.94l3.03-.2 4.18 6.39v-5.65l-1.07-.12c-.08-.45.25-.78.66-.82ZM1.94 1.56 13.77.7c1.48-.12 1.85-.04 2.75.61l3.81 2.66c.61.45.82.57.82 1.07v14.66c0 .9-.33 1.43-1.48 1.52l-13.46.82c-.86.04-1.27-.08-1.72-.65l-2.75-3.56c-.49-.66-.7-1.15-.7-1.72V2.99c0-.74.33-1.35.9-1.43Z",
      ],
    },
    linear: {
      filled: true,
      paths: [
        "M3.03 13.6a9.6 9.6 0 0 0 7.37 7.37L3.03 13.6Zm-.39-2.86 10.62 10.62a9.5 9.5 0 0 0 2.09-.48L3.12 8.65a9.5 9.5 0 0 0-.48 2.09Zm1.42-3.9 13.1 13.1a9.6 9.6 0 0 0 1.48-1.18L5.24 5.36a9.6 9.6 0 0 0-1.18 1.48ZM6.57 4.21l13.22 13.22A9.6 9.6 0 1 0 6.57 4.21Z",
      ],
    },
    jira: {
      filled: true,
      paths: [
        "M11.53 2c0 2.4 1.97 4.35 4.35 4.35h1.78v1.7c0 2.4 1.94 4.34 4.34 4.35V2.84a.84.84 0 0 0-.84-.84ZM6.77 6.8a4.36 4.36 0 0 0 4.34 4.34h1.8v1.72a4.36 4.36 0 0 0 4.34 4.34V7.63a.84.84 0 0 0-.83-.83ZM2 11.6c0 2.4 1.95 4.34 4.35 4.35h1.78v1.71c.01 2.39 1.95 4.34 4.34 4.34v-9.57a.84.84 0 0 0-.84-.84Z",
      ],
    },
    local_files: {
      filled: false,
      shapes: [
        ["path", { d: "M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" }],
        ["circle", { cx: "9.5", cy: "11.5", r: "1.2" }],
        ["path", { d: "m20 17-3.8-3.8a1.5 1.5 0 0 0-2.12 0L9 18.3" }],
      ],
    },
    figma: {
      filled: false,
      shapes: [
        ["path", { d: "M8.5 2H12v7H8.5a3.5 3.5 0 0 1 0-7Z" }],
        ["path", { d: "M12 2h3.5a3.5 3.5 0 1 1 0 7H12V2Z" }],
        ["path", { d: "M8.5 9H12v7H8.5a3.5 3.5 0 0 1 0-7Z" }],
        ["circle", { cx: "15.5", cy: "12.5", r: "3.5" }],
        ["path", { d: "M8.5 16H12v3.5a3.5 3.5 0 1 1-3.5-3.5Z" }],
      ],
    },
    slack: {
      filled: true,
      paths: [
        "M5.04 15.17a2.52 2.52 0 1 1-2.52-2.52h2.52v2.52Zm1.27 0a2.52 2.52 0 0 1 5.04 0v6.31a2.52 2.52 0 1 1-5.04 0v-6.31ZM8.83 5.04a2.52 2.52 0 1 1 2.52-2.52v2.52H8.83Zm0 1.27a2.52 2.52 0 0 1 0 5.04H2.52a2.52 2.52 0 1 1 0-5.04h6.31Zm10.13 2.52a2.52 2.52 0 1 1 2.52 2.52h-2.52V8.83Zm-1.27 0a2.52 2.52 0 0 1-5.04 0V2.52a2.52 2.52 0 1 1 5.04 0v6.31Zm-2.52 10.13a2.52 2.52 0 1 1-2.52 2.52v-2.52h2.52Zm0-1.27a2.52 2.52 0 0 1 0-5.04h6.31a2.52 2.52 0 1 1 0 5.04h-6.31Z",
      ],
    },
    sentry: {
      filled: true,
      paths: [
        "M13.91 2.98a2.2 2.2 0 0 0-3.82 0L7.56 7.36a13.2 13.2 0 0 1 7.6 10.97h-2.2a11 11 0 0 0-6.5-9.07l-1.46 2.52a8.2 8.2 0 0 1 5.06 6.55H7.73a6 6 0 0 0-3.84-4.63L2.29 16.5a2.2 2.2 0 0 0 1.9 3.3h3.58a2.2 2.2 0 0 0 2.2-2.2 6.06 6.06 0 0 0-3.82-5.63l.64-1.1a7.2 7.2 0 0 1 4.42 6.73 2.2 2.2 0 0 0 2.2 2.2h6.4a2.2 2.2 0 0 0 1.9-3.3L13.91 2.98Z",
      ],
    },
    postgres: {
      filled: false,
      shapes: [
        ["path", { d: "M17.5 14c1.8-.9 3-2.9 3-5.2C20.5 5.4 17.8 3 14.5 3c-1.2 0-2.1.4-2.5.7-.4-.3-1.3-.7-2.5-.7C6.2 3 3.5 5.4 3.5 8.8c0 3.7 2.4 6.5 5.5 7.4" }],
        ["path", { d: "M11.5 14.5v4.3c0 1.3.9 2.2 2 2.2s1.8-.8 1.8-1.9v-1.6" }],
        ["path", { d: "M8.8 11.2c.6 1.5 1.8 2.3 3.2 2.3 1.5 0 2.6-.8 3.2-2.3" }],
        ["circle", { cx: "9.4", cy: "8.2", r: "0.7", fill: "currentColor", stroke: "none" }],
        ["circle", { cx: "14.6", cy: "8.2", r: "0.7", fill: "currentColor", stroke: "none" }],
      ],
    },
    playwright: {
      filled: false,
      shapes: [
        ["path", { d: "M3 6.5c2.2-.9 5.3-.9 7.5 0v5.3c0 2.4-1.7 4.4-3.75 5-2.05-.6-3.75-2.6-3.75-5V6.5Z" }],
        ["path", { d: "M13.5 7.5c2.2-.9 5.3-.9 7.5 0v5.3c0 2.4-1.7 4.4-3.75 5-2.05-.6-3.75-2.6-3.75-5V7.5Z" }],
        ["path", { d: "M5.3 12.2c.8.8 2.1.8 2.9 0" }],
        ["path", { d: "M15.8 13.8c.8-.8 2.1-.8 2.9 0" }],
      ],
    },
    brave: {
      filled: false,
      shapes: [
        ["path", { d: "M12 2.5 5.5 4.8 4 9.5l2.3 7.3L12 21.5l5.7-4.7L20 9.5l-1.5-4.7L12 2.5Z" }],
        ["path", { d: "M8.5 9.5 12 11.5l3.5-2" }],
        ["path", { d: "M9.5 15.2 12 17l2.5-1.8" }],
      ],
    },
  };

  function connectorLogo(id, fallbackIcon) {
    const def = BRAND_LOGOS[id];
    if (!def) return hubIcon(fallbackIcon);
    const svg = document.createElementNS(HUB_SVG_NS, "svg");
    svg.setAttribute("class", `icon conn-brand-logo${def.filled ? " is-filled" : ""}`);
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    if (def.paths) {
      for (const d of def.paths) {
        const p = document.createElementNS(HUB_SVG_NS, "path");
        p.setAttribute("d", d);
        svg.append(p);
      }
    }
    if (def.shapes) {
      for (const [tag, attrs] of def.shapes) {
        const node = document.createElementNS(HUB_SVG_NS, tag);
        for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
        svg.append(node);
      }
    }
    return svg;
  }

  function hubIcon(name) {
    if (name && document.getElementById(`i-${name}`) && typeof icon === "function") {
      return icon(name);
    }
    const defs = FALLBACK_ICONS[name];
    if (defs) {
      const svg = document.createElementNS(HUB_SVG_NS, "svg");
      svg.setAttribute("class", "icon");
      svg.setAttribute("viewBox", "0 0 24 24");
      svg.setAttribute("aria-hidden", "true");
      for (const [tag, attrs] of defs) {
        const node = document.createElementNS(HUB_SVG_NS, tag);
        for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
        svg.append(node);
      }
      return svg;
    }
    return typeof icon === "function" ? icon("plug") : el("span");
  }

  const CATEGORIES = [
    { id: "all", label: "Tous" },
    { id: "code", label: "Code" },
    { id: "drive_docs", label: "Drive & Docs" },
    { id: "tasks", label: "Tâches" },
    { id: "files", label: "Fichiers" },
  ];

  const CATEGORY_LABELS = {
    code: "Code",
    drive: "Drive",
    docs: "Docs",
    tasks: "Tâches",
    files: "Fichiers",
  };

  const KIND_FILTERS = [
    { id: "all", label: "Tout", kinds: null },
    { id: "commit", label: "Commits", kinds: ["commit"] },
    { id: "branch", label: "Branches", kinds: ["branch"] },
    { id: "project", label: "Projets", kinds: ["repo", "project"] },
    { id: "pr_issue", label: "PR / Issues", kinds: ["pr", "issue"] },
    { id: "doc", label: "Docs", kinds: ["doc"] },
    { id: "image", label: "Images", kinds: ["image"] },
  ];

  const KIND_LABELS = {
    repo: "dépôt",
    project: "projet",
    branch: "branche",
    commit: "commit",
    pr: "PR",
    issue: "issue",
    doc: "doc",
    image: "image",
    file: "fichier",
  };

  const KIND_ICONS = {
    repo: "folder",
    project: "folder",
    branch: "git-branch",
    commit: "git-commit",
    pr: "git-pull-request",
    issue: "circle-dot",
    doc: "file-text",
    image: "image",
    file: "file",
  };

  const MCP_PRESETS = [
    {
      id: "figma",
      name: "Figma",
      hint: "Maquettes",
      icon: "palette",
      transport: "stdio",
      command: "npx",
      args: ["-y", "figma-developer-mcp", "--stdio"],
    },
    {
      id: "slack",
      name: "Slack",
      hint: "Messages",
      icon: "message-square",
      transport: "stdio",
      command: "npx",
      args: ["-y", "@modelcontextprotocol/server-slack"],
    },
    {
      id: "sentry",
      name: "Sentry",
      hint: "Alertes",
      icon: "alert-circle",
      transport: "stdio",
      command: "npx",
      args: ["-y", "@sentry/mcp-server"],
    },
    {
      id: "postgres",
      name: "PostgreSQL",
      hint: "SQL",
      icon: "database",
      transport: "stdio",
      command: "npx",
      args: ["-y", "@modelcontextprotocol/server-postgres"],
    },
    {
      id: "playwright",
      name: "Playwright",
      hint: "Web",
      icon: "globe",
      transport: "stdio",
      command: "npx",
      args: ["-y", "@playwright/mcp@latest"],
    },
    {
      id: "brave",
      name: "Brave Search",
      hint: "Recherche",
      icon: "search",
      transport: "stdio",
      command: "npx",
      args: ["-y", "@modelcontextprotocol/server-brave-search"],
    },
  ];

  const SEARCH_CACHE_TTL_MS = 250;
  const searchCache = new Map();

  const hub = {
    host: null,
    root: null,
    mcpBodyRef: null,
    tab: "catalog", // "catalog" | "explorer" | "mcp"
    specs: [],
    statuses: new Map(),
    loadingCatalog: false,
    catalogError: null,
    category: "all",
    editingId: null,
    busyIds: new Set(),
    // Explorer state
    query: "",
    kindFilter: "all",
    connectorFilter: null,
    results: [],
    searching: false,
    searchError: null,
    searchTimer: null,
    searchSeq: 0,
    // MCP presets state
    installingPreset: null,
    refs: {},
  };

  /* Cache + Public @mention helper */

  function invalidateCache() {
    searchCache.clear();
  }

  function pruneCache() {
    if (searchCache.size <= 32) return;
    const now = Date.now();
    for (const [key, entry] of searchCache.entries()) {
      if (now - entry.at > SEARCH_CACHE_TTL_MS) searchCache.delete(key);
    }
  }

  async function searchResources(query, kind, { connector = null, limit = 12 } = {}) {
    const q = typeof query === "string" ? query.trim() : "";
    const k = kind || null;
    const conn = connector || null;
    const lim = Number.isFinite(limit) && limit > 0 ? limit : 12;
    const cacheKey = `${q}\0${k ?? ""}\0${conn ?? ""}\0${lim}`;
    const now = Date.now();
    const cached = searchCache.get(cacheKey);
    if (cached && now - cached.at < SEARCH_CACHE_TTL_MS) {
      return cached.promise;
    }
    pruneCache();
    const pending = invoke("connector_search", {
      query: q,
      kind: k,
      connector: conn,
      limit: lim,
    })
      .then((res) => (Array.isArray(res) ? res : []))
      .catch(() => {
        searchCache.delete(cacheKey);
        return [];
      });
    searchCache.set(cacheKey, { at: now, promise: pending });
    return pending;
  }

  /* Catalog helpers */

  function getStatus(id) {
    return (
      hub.statuses.get(id) ?? {
        id,
        installed: false,
        cli_detected: false,
        cli_label: null,
        has_secrets: [],
        settings: {},
      }
    );
  }

  function matchesCategory(spec, catId) {
    if (catId === "all") return true;
    if (catId === "drive_docs") return spec.category === "drive" || spec.category === "docs";
    return spec.category === catId;
  }

  function canOneClickInstall(spec, status) {
    if (status.installed) return false;
    if (spec.supports_cli_auth && status.cli_detected) return true;
    return !(spec.fields ?? []).some((f) => f.required);
  }

  function defaultSettingsFor(spec, status) {
    const settings = { ...(status?.settings ?? {}) };
    for (const field of spec.fields ?? []) {
      if (field.secret) continue;
      if (!settings[field.key] && field.default_value) {
        settings[field.key] = field.default_value;
      }
    }
    return settings;
  }

  function installedCount() {
    let count = 0;
    for (const status of hub.statuses.values()) {
      if (status.installed) count += 1;
    }
    return count;
  }

  function connectorNameById(id) {
    const spec = hub.specs.find((s) => s.id === id);
    if (spec) return spec.name;
    if (id === "drive") return "Google Drive";
    if (id === "git") return "Git Local";
    if (id === "local") return "Fichiers locaux";
    return id;
  }

  function safeHttpUrl(url) {
    if (typeof url !== "string") return null;
    const trimmed = url.trim();
    if (/^https?:\/\//i.test(trimmed)) return trimmed;
    return null;
  }

  function resolveThumbSrc(preview) {
    if (typeof preview !== "string" || !preview.trim()) return null;
    const trimmed = preview.trim();
    if (/^(https?:\/\/|data:image\/|asset:\/\/)/i.test(trimmed)) return trimmed;
    if (trimmed.startsWith("file://")) {
      const convert = window.__TAURI__?.core?.convertFileSrc;
      if (typeof convert === "function") {
        try {
          const decoded = decodeURIComponent(trimmed.replace(/^file:\/\//, ""));
          return convert(decoded);
        } catch {
          return null;
        }
      }
    }
    return null;
  }

  /* Data loading */

  async function loadCatalog() {
    hub.loadingCatalog = true;
    hub.catalogError = null;
    renderCatalogPanel();
    try {
      const data = await call("connectors_catalog");
      hub.specs = Array.isArray(data?.specs) ? data.specs : [];
      hub.statuses = new Map();
      for (const st of Array.isArray(data?.statuses) ? data.statuses : []) {
        hub.statuses.set(st.id, st);
      }
    } catch (error) {
      hub.catalogError = String(error);
    } finally {
      hub.loadingCatalog = false;
      renderHeaderMeta();
      renderCatalogPanel();
      if (hub.tab === "explorer") runExplorerSearch();
    }
  }

  async function installOneClick(spec) {
    if (hub.busyIds.has(spec.id)) return;
    hub.busyIds.add(spec.id);
    renderCatalogPanel();
    try {
      const status = getStatus(spec.id);
      const settings = defaultSettingsFor(spec, status);
      await call("connector_install", {
        id: spec.id,
        settings,
        secrets: {},
      });
      invalidateCache();
      toast(`${spec.name} installé`);
      await loadCatalog();
    } finally {
      hub.busyIds.delete(spec.id);
      renderCatalogPanel();
    }
  }

  /* Explorer search */

  function scheduleExplorerSearch() {
    clearTimeout(hub.searchTimer);
    hub.searchTimer = setTimeout(() => {
      runExplorerSearch();
    }, 180);
  }

  async function runExplorerSearch() {
    const seq = ++hub.searchSeq;
    hub.searching = true;
    hub.searchError = null;
    renderExplorerResults();

    const filter = KIND_FILTERS.find((f) => f.id === hub.kindFilter) ?? KIND_FILTERS[0];
    const query = hub.query.trim();
    const connector = hub.connectorFilter || null;

    try {
      let merged = [];
      if (!filter.kinds) {
        const res = await call("connector_search", {
          query,
          kind: null,
          connector,
          limit: 20,
        });
        merged = Array.isArray(res) ? res : [];
      } else if (filter.kinds.length === 1) {
        const res = await call("connector_search", {
          query,
          kind: filter.kinds[0],
          connector,
          limit: 20,
        });
        merged = Array.isArray(res) ? res : [];
      } else {
        const batches = await Promise.all(
          filter.kinds.map((k) =>
            invoke("connector_search", {
              query,
              kind: k,
              connector,
              limit: 12,
            }).catch(() => []),
          ),
        );
        const seen = new Set();
        for (const batch of batches) {
          for (const item of Array.isArray(batch) ? batch : []) {
            const key = `${item.connector}:${item.kind}:${item.id}`;
            if (seen.has(key)) continue;
            seen.add(key);
            merged.push(item);
            if (merged.length >= 20) break;
          }
          if (merged.length >= 20) break;
        }
      }
      if (seq !== hub.searchSeq) return;
      hub.results = merged;
    } catch (error) {
      if (seq !== hub.searchSeq) return;
      hub.searchError = String(error);
      hub.results = [];
    } finally {
      if (seq === hub.searchSeq) {
        hub.searching = false;
        renderExplorerResults();
      }
    }
  }

  /* Actions on external resources */

  function closeConnectorsDialog() {
    const dialog = document.getElementById("connectors");
    if (dialog && dialog.open) dialog.close();
  }

  async function mentionResource(resource) {
    const markdown = resource.markdown || `@${resource.connector}:${resource.kind} ${resource.title}`;
    const hasOpenNote =
      typeof state !== "undefined" &&
      state.view === "note" &&
      Boolean(state.note) &&
      typeof editor !== "undefined" &&
      Boolean(editor?.view);

    if (hasOpenNote) {
      const sel = editor.view.state.selection.main;
      const from = sel.from;
      const to = sel.to;
      const doc = editor.getDoc();
      const needsSpaceBefore = from > 0 && !/\s/.test(doc.slice(from - 1, from));
      const insert = `${needsSpaceBefore ? " " : ""}${markdown} `;
      editor.view.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from + insert.length },
      });
      closeConnectorsDialog();
      editor.view.focus();
      toast("Mention insérée dans la note");
      return;
    }

    try {
      await navigator.clipboard.writeText(markdown);
      toast("Mention copiée dans le presse-papiers");
    } catch {
      toast("Impossible de copier la mention", { error: true });
    }
  }

  async function sendResourceToChat(resource) {
    const markdown = resource.markdown || resource.title;
    closeConnectorsDialog();
    if (window.BrainChat && typeof window.BrainChat.open === "function") {
      await window.BrainChat.open({ prompt: `Analyse : ${markdown}` });
    } else {
      try {
        await navigator.clipboard.writeText(`Analyse : ${markdown}`);
        toast("Invite copiée pour le chat");
      } catch {
        toast("Chat indisponible", { error: true });
      }
    }
  }

  /* Render: Tabs & Header */

  function renderHeaderMeta() {
    if (!hub.refs.countBadge) return;
    const count = installedCount();
    hub.refs.countBadge.textContent =
      count === 0
        ? "Aucun installé"
        : `${count} installé${count > 1 ? "s" : ""}`;
    hub.refs.countBadge.className = count > 0 ? "conn-badge is-installed" : "conn-badge";
  }

  function setTab(nextTab) {
    hub.tab = nextTab;
    if (hub.refs.tabsBar) {
      hub.refs.tabsBar.querySelectorAll("button[data-tab]").forEach((btn) => {
        const active = btn.dataset.tab === hub.tab;
        btn.classList.toggle("is-active", active);
        btn.setAttribute("aria-selected", active ? "true" : "false");
      });
    }
    if (hub.refs.catalogPanel) hub.refs.catalogPanel.hidden = hub.tab !== "catalog";
    if (hub.refs.explorerPanel) hub.refs.explorerPanel.hidden = hub.tab !== "explorer";
    if (hub.refs.mcpPanel) hub.refs.mcpPanel.hidden = hub.tab !== "mcp";

    if (hub.tab === "explorer") {
      renderExplorerPanel();
      runExplorerSearch();
      requestAnimationFrame(() => hub.refs.searchInput?.focus());
    } else if (hub.tab === "mcp") {
      renderMcpPresets();
      if (typeof renderConnectors === "function") renderConnectors();
    } else {
      renderCatalogPanel();
    }
  }

  /* Render: Catalogue (1-clic) */

  function renderCatalogPanel() {
    const panel = hub.refs.catalogPanel;
    if (!panel) return;

    const filterRow = el(
      "div",
      { class: "conn-filters", role: "tablist", "aria-label": "Catégories" },
      ...CATEGORIES.filter((cat) => cat.id === "all" || hub.specs.some((spec) => matchesCategory(spec, cat.id))).map((cat) =>
        el("button", {
          type: "button",
          role: "tab",
          class: hub.category === cat.id ? "conn-pill is-active" : "conn-pill",
          "aria-selected": hub.category === cat.id ? "true" : "false",
          text: cat.label,
          onclick: () => {
            hub.category = cat.id;
            renderCatalogPanel();
          },
        }),
      ),
    );

    const nodes = [filterRow];

    if (hub.editingId) {
      const spec = hub.specs.find((s) => s.id === hub.editingId);
      if (spec) nodes.push(renderConfigDrawer(spec, getStatus(spec.id)));
    }

    if (hub.loadingCatalog && !hub.specs.length) {
      nodes.push(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Chargement du catalogue..." }),
          el("p", { class: "conn-empty-desc", text: "Recherche des connecteurs disponibles." }),
        ),
      );
      panel.replaceChildren(...nodes);
      return;
    }

    if (hub.catalogError && !hub.specs.length) {
      nodes.push(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Catalogue indisponible" }),
          el("p", { class: "conn-empty-desc", text: hub.catalogError }),
          el("button", {
            type: "button",
            class: "btn btn-secondary btn-sm",
            text: "Réessayer",
            onclick: () => loadCatalog(),
          }),
        ),
      );
      panel.replaceChildren(...nodes);
      return;
    }

    const visible = hub.specs.filter((s) => matchesCategory(s, hub.category));
    if (!visible.length) {
      nodes.push(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Aucun connecteur dans cette catégorie" }),
          el("p", { class: "conn-empty-desc", text: "Essaie une autre catégorie ou ajoute un serveur MCP." }),
        ),
      );
      panel.replaceChildren(...nodes);
      return;
    }

    const grid = el(
      "div",
      { class: "conn-grid" },
      ...visible.map((spec) => renderCatalogCard(spec, getStatus(spec.id))),
    );
    nodes.push(grid);
    panel.replaceChildren(...nodes);
  }

  function renderCatalogCard(spec, status) {
    const busy = hub.busyIds.has(spec.id);
    const oneClick = canOneClickInstall(spec, status);
    const isEditing = hub.editingId === spec.id;

    let statusPill;
    if (status.installed) {
      statusPill = el(
        "span",
        { class: "conn-badge is-installed" },
        hubIcon("check"),
        el("span", { text: "Installé" }),
      );
    } else if (status.cli_detected) {
      statusPill = el(
        "span",
        { class: "conn-badge is-cli", title: status.cli_label || "CLI détecté" },
        hubIcon("terminal"),
        el("span", { text: "CLI détecté" }),
      );
    } else {
      statusPill = el("span", { class: "conn-badge", text: "Disponible" });
    }

    const categoryBadge = el("span", {
      class: "conn-badge is-category",
      text: CATEGORY_LABELS[spec.category] ?? spec.category,
    });

    const head = el(
      "div",
      { class: "conn-card-head" },
      el("div", { class: "conn-card-icon" }, connectorLogo(spec.id, spec.icon)),
      el(
        "div",
        { class: "conn-card-title-wrap" },
        el("h3", { class: "conn-card-title", text: spec.name }),
        categoryBadge,
      ),
      statusPill,
    );

    const desc = el("p", {
      class: "conn-card-desc",
      text: spec.one_click_hint || spec.description,
    });

    const kinds = el(
      "div",
      { class: "conn-kinds" },
      ...(spec.resource_kinds ?? []).map((kind) =>
        el("span", { class: "conn-badge is-kind", text: KIND_LABELS[kind] ?? kind }),
      ),
    );

    const actionButtons = [];
    if (status.installed) {
      actionButtons.push(
        el("button", {
          type: "button",
          class: "btn btn-secondary btn-sm",
          text: "Explorer",
          onclick: () => {
            hub.connectorFilter = spec.id;
            setTab("explorer");
          },
        }),
        el("button", {
          type: "button",
          class: isEditing ? "btn btn-primary btn-sm" : "btn btn-secondary btn-sm",
          text: isEditing ? "Fermer" : "Configurer",
          onclick: () => {
            hub.editingId = isEditing ? null : spec.id;
            renderCatalogPanel();
          },
        }),
      );
    } else if (oneClick) {
      actionButtons.push(
        el("button", {
          type: "button",
          class: "btn btn-primary btn-sm",
          disabled: busy,
          text: busy ? "Installation..." : "Installer",
          onclick: () => installOneClick(spec),
        }),
      );
      if ((spec.fields ?? []).length > 0) {
        actionButtons.push(
          el("button", {
            type: "button",
            class: "btn btn-secondary btn-sm",
            text: "Configurer",
            onclick: () => {
              hub.editingId = isEditing ? null : spec.id;
              renderCatalogPanel();
            },
          }),
        );
      }
    } else {
      actionButtons.push(
        el("button", {
          type: "button",
          class: "btn btn-primary btn-sm",
          text: isEditing ? "Fermer" : "Configurer",
          onclick: () => {
            hub.editingId = isEditing ? null : spec.id;
            renderCatalogPanel();
          },
        }),
      );
    }

    const foot = el(
      "div",
      { class: "conn-card-foot" },
      status.cli_detected && status.cli_label
        ? el("span", { class: "conn-card-meta", text: status.cli_label })
        : el("span", { class: "conn-card-meta" }),
      el("div", { class: "conn-card-actions" }, ...actionButtons),
    );

    const classes = ["conn-card"];
    if (status.installed) classes.push("is-installed");
    if (isEditing) classes.push("is-editing");

    return el("article", { class: classes.join(" ") }, head, desc, kinds, foot);
  }

  function renderConfigDrawer(spec, status) {
    const fieldControls = [];
    const hasSecrets = new Set(status.has_secrets ?? []);
    const settingsMap = status.settings ?? {};

    const fieldsGrid = el("div", { class: "conn-config-fields" });

    for (const f of spec.fields ?? []) {
      const storedSecret = f.secret && hasSecrets.has(f.key);
      const isMultiline =
        !f.secret &&
        (f.key === "roots" ||
          (f.placeholder && f.placeholder.includes("\n")) ||
          (f.default_value && f.default_value.includes("\n")));

      let control;
      if (isMultiline) {
        control = el("textarea", {
          class: "input conn-textarea",
          placeholder: f.placeholder || "",
          rows: "3",
        });
        control.value = settingsMap[f.key] ?? f.default_value ?? "";
      } else if (f.secret) {
        control = el("input", {
          class: "input",
          type: "password",
          autocomplete: "off",
          placeholder: storedSecret ? "Enregistré — laisser vide pour conserver" : f.placeholder || "",
        });
      } else {
        control = el("input", {
          class: "input",
          type: "text",
          autocomplete: "off",
          value: settingsMap[f.key] ?? f.default_value ?? "",
          placeholder: f.placeholder || "",
        });
      }

      fieldControls.push({ spec: f, control, storedSecret });

      const labelRow = el(
        "span",
        { class: "conn-field-head" },
        el("span", {
          class: "field-label",
          text: `${f.label}${f.required ? " *" : ""}`,
        }),
        storedSecret ? el("span", { class: "conn-badge is-installed", text: "Enregistré" }) : null,
      );

      const isWide = isMultiline || (spec.fields ?? []).length === 1;
      fieldsGrid.append(
        el(
          "label",
          { class: isWide ? "field conn-field is-wide" : "field conn-field" },
          labelRow,
          control,
          f.hint ? el("span", { class: "field-hint", text: f.hint }) : null,
        ),
      );
    }

    const statusLine = el("p", { class: "conn-config-status", hidden: true });

    const collectPayload = ({ validateRequired }) => {
      const settings = {};
      const secrets = {};
      for (const { spec: f, control, storedSecret } of fieldControls) {
        const val = control.value.trim();
        if (f.secret) {
          if (val) secrets[f.key] = val;
          else if (validateRequired && f.required && !storedSecret && !(spec.supports_cli_auth && status.cli_detected)) {
            throw new Error(`Le champ « ${f.label} » est obligatoire.`);
          }
        } else {
          if (val) settings[f.key] = val;
          else if (validateRequired && f.required) {
            throw new Error(`Le champ « ${f.label} » est obligatoire.`);
          }
        }
      }
      return { settings, secrets };
    };

    const setStatus = (text, kind) => {
      statusLine.hidden = !text;
      statusLine.textContent = text || "";
      statusLine.className = kind ? `conn-config-status is-${kind}` : "conn-config-status";
    };

    const testBtn = el("button", {
      type: "button",
      class: "btn btn-secondary btn-sm",
      text: "Tester",
      onclick: async () => {
        let payload;
        try {
          payload = collectPayload({ validateRequired: false });
        } catch (err) {
          return setStatus(err.message, "error");
        }
        testBtn.disabled = true;
        setStatus("Test de connexion...", null);
        try {
          const result = await invoke("connector_test", {
            id: spec.id,
            settings: payload.settings,
            secrets: payload.secrets,
          });
          const msg =
            typeof result === "string"
              ? result
              : result?.message || "Connexion vérifiée";
          setStatus(msg, "ok");
        } catch (error) {
          setStatus(String(error), "error");
        } finally {
          testBtn.disabled = false;
        }
      },
    });

    const saveBtn = el("button", {
      type: "button",
      class: "btn btn-primary btn-sm",
      text: "Enregistrer",
      onclick: async () => {
        let payload;
        try {
          payload = collectPayload({ validateRequired: true });
        } catch (err) {
          setStatus(err.message, "error");
          return;
        }
        saveBtn.disabled = true;
        try {
          await call("connector_install", {
            id: spec.id,
            settings: payload.settings,
            secrets: payload.secrets,
          });
          invalidateCache();
          toast(`${spec.name} enregistré`);
          hub.editingId = null;
          await loadCatalog();
        } finally {
          saveBtn.disabled = false;
        }
      },
    });

    const actions = el("div", { class: "conn-config-actions" }, saveBtn, testBtn);

    if (status.installed) {
      const uninstallBtn = el("button", {
        type: "button",
        class: "btn btn-danger btn-sm",
        text: "Désinstaller",
      });
      if (typeof armable === "function") {
        armable(uninstallBtn, async () => {
          await call("connector_uninstall", { id: spec.id });
          invalidateCache();
          toast(`${spec.name} désinstallé`);
          hub.editingId = null;
          if (hub.connectorFilter === spec.id) hub.connectorFilter = null;
          await loadCatalog();
        });
      } else {
        uninstallBtn.addEventListener("click", async () => {
          await call("connector_uninstall", { id: spec.id });
          invalidateCache();
          toast(`${spec.name} désinstallé`);
          hub.editingId = null;
          await loadCatalog();
        });
      }
      actions.append(el("span", { class: "conn-spacer" }), uninstallBtn);
    }

    const closeBtn = el(
      "button",
      {
        type: "button",
        class: "icon-btn",
        "aria-label": "Fermer la configuration",
        title: "Fermer",
        onclick: () => {
          hub.editingId = null;
          renderCatalogPanel();
        },
      },
      hubIcon("x"),
    );

    const header = el(
      "div",
      { class: "conn-config-head" },
      el(
        "div",
        { class: "conn-config-title-group" },
        el("div", { class: "conn-card-icon" }, connectorLogo(spec.id, spec.icon)),
        el(
          "div",
          {},
          el("h3", { class: "conn-config-title", text: `Configurer ${spec.name}` }),
          el("p", {
            class: "conn-config-sub",
            text: spec.one_click_hint || spec.description,
          }),
        ),
      ),
      closeBtn,
    );

    return el(
      "section",
      { class: "conn-config", "aria-label": `Configuration de ${spec.name}` },
      header,
      status.cli_detected && status.cli_label
        ? el(
            "div",
            { class: "conn-cli-banner" },
            hubIcon("terminal"),
            el("span", { text: `${status.cli_label} — aucune clé manuelle requise.` }),
          )
        : null,
      fieldsGrid,
      actions,
      statusLine,
    );
  }

  /* Render: Explorer & Mentionner */

  function renderExplorerPanel() {
    const panel = hub.refs.explorerPanel;
    if (!panel) return;

    if (!hub.refs.explorerRoot) {
      const searchInput = el("input", {
        type: "search",
        class: "input conn-search-input",
        placeholder: "Rechercher commits, branches, projets, PR, docs, images...",
        autocomplete: "off",
        value: hub.query,
      });
      searchInput.addEventListener("input", () => {
        hub.query = searchInput.value;
        scheduleExplorerSearch();
      });
      searchInput.addEventListener("keydown", (event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          clearTimeout(hub.searchTimer);
          runExplorerSearch();
        }
      });

      const refreshBtn = el(
        "button",
        {
          type: "button",
          class: "icon-btn",
          title: "Actualiser",
          "aria-label": "Actualiser",
          onclick: () => {
            invalidateCache();
            runExplorerSearch();
          },
        },
        hubIcon("refresh-cw"),
      );

      const searchBar = el(
        "div",
        { class: "conn-search-bar" },
        el("span", { class: "conn-search-icon" }, hubIcon("search")),
        searchInput,
        refreshBtn,
      );

      const filtersBar = el("div", { class: "conn-explorer-filters" });
      const resultsHost = el("div", { class: "conn-resource-list" });
      const root = el("div", { class: "conn-explorer" }, searchBar, filtersBar, resultsHost);

      hub.refs.explorerRoot = root;
      hub.refs.searchInput = searchInput;
      hub.refs.explorerFilters = filtersBar;
      hub.refs.resultsHost = resultsHost;
      panel.replaceChildren(root);
    }

    hub.refs.searchInput.value = hub.query;

    const pills = KIND_FILTERS.map((f) =>
      el("button", {
        type: "button",
        class: hub.kindFilter === f.id ? "conn-pill is-active" : "conn-pill",
        text: f.label,
        onclick: () => {
          hub.kindFilter = f.id;
          renderExplorerPanel();
          runExplorerSearch();
        },
      }),
    );

    const filterNodes = [el("div", { class: "conn-filters" }, ...pills)];
    if (hub.connectorFilter) {
      filterNodes.push(
        el(
          "button",
          {
            type: "button",
            class: "conn-badge is-installed conn-scope-reset",
            title: "Afficher tous les connecteurs",
            onclick: () => {
              hub.connectorFilter = null;
              renderExplorerPanel();
              runExplorerSearch();
            },
          },
          connectorLogo(hub.connectorFilter),
          el("span", { text: `Source : ${connectorNameById(hub.connectorFilter)}` }),
          hubIcon("x"),
        ),
      );
    }
    hub.refs.explorerFilters.replaceChildren(...filterNodes);
    renderExplorerResults();
  }

  function renderExplorerResults() {
    const host = hub.refs.resultsHost;
    if (!host) return;

    if (hub.searching) {
      host.replaceChildren(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Recherche en cours..." }),
          el("p", { class: "conn-empty-desc", text: "Interrogation des connecteurs installés." }),
        ),
      );
      return;
    }

    if (hub.searchError) {
      host.replaceChildren(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Recherche impossible" }),
          el("p", { class: "conn-empty-desc", text: hub.searchError }),
        ),
      );
      return;
    }

    if (installedCount() === 0 && !hub.results.length) {
      host.replaceChildren(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Aucun connecteur installé" }),
          el("p", {
            class: "conn-empty-desc",
            text: state.platform?.mobile
              ? "Ajoute GitHub, Drive ou Notion pour explorer et mentionner tes ressources."
              : "Installe GitHub, Git Local, Drive ou Fichiers locaux en 1 clic pour explorer et mentionner tes ressources.",
          }),
          el("button", {
            type: "button",
            class: "btn btn-primary btn-sm",
            text: "Ouvrir le catalogue",
            onclick: () => setTab("catalog"),
          }),
        ),
      );
      return;
    }

    if (!hub.results.length) {
      host.replaceChildren(
        el(
          "div",
          { class: "conn-empty" },
          el("p", { class: "conn-empty-title", text: "Aucun résultat" }),
          el("p", {
            class: "conn-empty-desc",
            text: hub.query.trim()
              ? `Aucune ressource trouvée pour « ${hub.query.trim()} ».`
              : "Tape un mot-clé ou change de filtre pour explorer tes ressources.",
          }),
        ),
      );
      return;
    }

    host.replaceChildren(...hub.results.map(renderResourceRow));
  }

  function renderResourceRow(resource) {
    let visual;
    const thumbSrc = resource.kind === "image" ? resolveThumbSrc(resource.preview) : null;
    if (thumbSrc) {
      const thumbBox = el("div", { class: "conn-thumb" });
      const img = el("img", { src: thumbSrc, alt: "", loading: "lazy" });
      img.addEventListener("error", () => {
        thumbBox.replaceChildren(hubIcon("image"));
      });
      thumbBox.append(img);
      visual = thumbBox;
    } else {
      visual = el(
        "div",
        { class: "conn-resource-icon" },
        hubIcon(KIND_ICONS[resource.kind] ?? "file"),
      );
    }

    const main = el(
      "div",
      { class: "conn-resource-main" },
      el(
        "div",
        { class: "conn-resource-top" },
        el("span", { class: "conn-resource-title", text: resource.title || "(sans titre)" }),
        el(
          "span",
          { class: "conn-badge is-category" },
          connectorLogo(resource.connector),
          el("span", { text: connectorNameById(resource.connector) }),
        ),
        el("span", {
          class: "conn-badge is-kind",
          text: KIND_LABELS[resource.kind] ?? resource.kind,
        }),
      ),
      resource.subtitle
        ? el("p", { class: "conn-resource-sub", text: resource.subtitle })
        : null,
    );

    const openUrl = safeHttpUrl(resource.url);
    const hasOpenNote = typeof state !== "undefined" && state.view === "note" && Boolean(state.note);

    const actions = el(
      "div",
      { class: "conn-resource-actions" },
      el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm",
          title: hasOpenNote ? "Insérer dans la note active" : "Copier la mention Markdown",
          onclick: () => mentionResource(resource),
        },
        hubIcon("at-sign"),
        el("span", { text: "Mentionner" }),
      ),
      el(
        "button",
        {
          type: "button",
          class: "btn btn-secondary btn-sm",
          title: "Envoyer cette ressource au Chat IA",
          onclick: () => sendResourceToChat(resource),
        },
        hubIcon("message-square"),
        el("span", { text: "Envoyer au Chat" }),
      ),
      openUrl
        ? el(
            "button",
            {
              type: "button",
              class: "icon-btn",
              title: "Ouvrir le lien",
              "aria-label": "Ouvrir le lien",
              onclick: () => window.open(openUrl, "_blank", "noopener,noreferrer"),
            },
            hubIcon("external-link"),
          )
        : null,
    );

    return el("div", { class: "conn-resource-row" }, visual, main, actions);
  }

  /* Render: MCP 1-Click Presets Bar */

  function findExistingMcpServer(name) {
    if (typeof connectors === "undefined" || !Array.isArray(connectors.servers)) return null;
    const target = name.trim().toLowerCase();
    return connectors.servers.find((s) => (s.name || "").trim().toLowerCase() === target) ?? null;
  }

  async function installMcpPreset(preset) {
    const existing = findExistingMcpServer(preset.name);
    if (existing) {
      if (typeof connectors !== "undefined") {
        connectors.selected = existing.id;
        connectors.tools = [];
        connectors.tool = null;
        if (typeof renderConnectors === "function") renderConnectors();
      }
      toast(`${preset.name} déjà configuré`);
      return;
    }

    hub.installingPreset = preset.id;
    renderMcpPresets();
    try {
      const saved = await call("mcp_save_server", {
        config: {
          id: "",
          name: preset.name,
          transport: preset.transport,
          command: preset.command,
          args: preset.args,
          url: "",
        },
        env: null,
        token: null,
      });
      if (typeof connectors !== "undefined") {
        connectors.servers = await call("mcp_servers");
        connectors.selected = saved?.id ?? connectors.servers[0]?.id ?? null;
        connectors.tools = [];
        connectors.tool = null;
        if (typeof renderConnectors === "function") renderConnectors();
      }
      toast(`Serveur MCP ${preset.name} installé`);
    } finally {
      hub.installingPreset = null;
      renderMcpPresets();
    }
  }

  function renderMcpPresets() {
    const bar = hub.refs.mcpPresets;
    // Every preset starts a local program through npx.
    if (!bar || state.platform?.mobile) return;

    const list = el(
      "div",
      { class: "mcp-presets-list" },
      ...MCP_PRESETS.map((preset) => {
        const existing = findExistingMcpServer(preset.name);
        const busy = hub.installingPreset === preset.id;
        return el(
          "button",
          {
            type: "button",
            class: existing ? "mcp-preset-btn is-installed" : "mcp-preset-btn",
            disabled: busy,
            title: existing
              ? `Sélectionner ${preset.name}`
              : `Installer ${preset.name} (${preset.command} ${preset.args.join(" ")})`,
            onclick: () => installMcpPreset(preset),
          },
          connectorLogo(preset.id, preset.icon),
          el("span", { class: "mcp-preset-name", text: preset.name }),
          el("span", { class: "mcp-preset-hint", text: busy ? "..." : existing ? "Ajouté" : preset.hint }),
          existing ? hubIcon("check") : hubIcon("plus"),
        );
      }),
    );

    bar.replaceChildren(
      el(
        "div",
        { class: "mcp-presets-head" },
        el("span", { class: "mcp-presets-title", text: "Installer un serveur MCP en 1 clic" }),
      ),
      list,
    );
  }

  /* Mount & Public Hub Entry Point */

  function ensureMounted(container) {
    const dialog = document.getElementById("connectors");
    const host = container || dialog;
    if (!host) return false;

    if (!hub.mcpBodyRef) {
      hub.mcpBodyRef =
        dialog?.querySelector(".connectors-body") ||
        document.querySelector(".connectors-body") ||
        null;
    }

    if (hub.root && hub.host === host && host.contains(hub.root)) {
      if (hub.mcpBodyRef && hub.refs.mcpPanel && !hub.refs.mcpPanel.contains(hub.mcpBodyRef)) {
        hub.refs.mcpPanel.append(hub.mcpBodyRef);
      }
      return true;
    }

    const segmented = el(
      "div",
      { class: "segmented", role: "tablist", "aria-label": "Sections des connecteurs" },
      ...[
        ["catalog", state.platform?.mobile ? "Catalogue" : "Catalogue (1-clic)"],
        ["explorer", "Explorer & Mentionner"],
        ["mcp", "Serveurs MCP"],
      ].map(([id, label]) =>
        el("button", {
          type: "button",
          role: "tab",
          "data-tab": id,
          class: hub.tab === id ? "is-active" : "",
          "aria-selected": hub.tab === id ? "true" : "false",
          text: label,
          onclick: () => setTab(id),
        }),
      ),
    );

    const countBadge = el("span", { class: "conn-badge", text: "" });
    const tabsBar = el("div", { class: "conn-tabs" }, segmented, countBadge);

    const catalogPanel = el("section", { class: "conn-panel", "aria-label": "Catalogue de connecteurs" });
    const explorerPanel = el("section", {
      class: "conn-panel",
      "aria-label": "Explorer et mentionner",
      hidden: true,
    });
    const mcpPresets = el("div", { class: "mcp-presets" });
    const mcpPanel = el("section", {
      class: "conn-panel is-mcp",
      "aria-label": "Serveurs MCP",
      hidden: true,
    });
    mcpPanel.append(mcpPresets);
    if (hub.mcpBodyRef) {
      mcpPanel.append(hub.mcpBodyRef);
    }

    const root = el("div", { class: "conn-hub" }, tabsBar, catalogPanel, explorerPanel, mcpPanel);

    if (host === dialog) {
      const head = dialog.querySelector(".explore-head");
      if (head && head.nextSibling) {
        dialog.insertBefore(root, head.nextSibling);
      } else {
        dialog.append(root);
      }
    } else {
      host.replaceChildren(root);
    }

    hub.host = host;
    hub.root = root;
    hub.refs = {
      tabsBar,
      countBadge,
      catalogPanel,
      explorerPanel,
      mcpPanel,
      mcpPresets,
      explorerRoot: null,
      searchInput: null,
      explorerFilters: null,
      resultsHost: null,
    };
    return true;
  }

  async function renderHub(container, { tab } = {}) {
    if (!ensureMounted(container)) return;
    if (tab && ["catalog", "explorer", "mcp"].includes(tab)) {
      hub.tab = tab;
    }
    hub.editingId = null;
    setTab(hub.tab);
    renderMcpPresets();
    await loadCatalog();
  }

  const CONNECTOR_NAMES = {
    github: "GitHub",
    gitlab: "GitLab",
    git_local: "Git Local",
    google_drive: "Google Drive",
    notion: "Notion",
    linear: "Linear",
    jira: "Jira",
    local_files: "Fichiers locaux",
  };

  function createMentionChip({ connector, kind, title, url, editable = false } = {}) {
    const conn = (connector || "local_files").toLowerCase();
    const k = (kind || "file").toLowerCase();
    const rawTitle = (title || "").trim();
    const safeUrl = safeHttpUrl(url);
    const isFileUrl = typeof url === "string" && /^file:\/\//i.test(url.trim());

    const chip = document.createElement(safeUrl && !editable ? "a" : "span");
    chip.className = `mention-chip is-conn-${conn} is-kind-${k}${safeUrl ? " is-clickable" : ""}`;
    if (safeUrl) {
      chip.dataset.url = safeUrl;
      if (!editable) {
        chip.href = safeUrl;
        chip.target = "_blank";
        chip.rel = "noopener noreferrer";
      }
    }
    const connLabel = CONNECTOR_NAMES[conn] ?? conn;
    const kindLabel = KIND_LABELS[k] ?? k;
    chip.title = safeUrl
      ? `${connLabel} · ${kindLabel} — ${safeUrl}${editable ? " (clic pour ouvrir · ⌥clic pour éditer)" : ""}`
      : `${connLabel} · ${kindLabel}${rawTitle ? ` — ${rawTitle}` : ""}`;

    // Leading visual: thumbnail for image mentions, otherwise connector brand logo
    if (k === "image" && (safeUrl || isFileUrl)) {
      const thumbWrap = document.createElement("span");
      thumbWrap.className = "mention-chip-thumb";
      const img = document.createElement("img");
      img.src = safeUrl || url.trim();
      img.alt = "";
      img.loading = "lazy";
      img.addEventListener("error", () => {
        thumbWrap.replaceWith(connectorLogo(conn, "image"));
      });
      thumbWrap.append(img);
      chip.append(thumbWrap);
    } else {
      chip.append(connectorLogo(conn, KIND_ICONS[k] ?? "plug"));
    }

    // Tailored inner layout per resource kind
    if (k === "commit") {
      const m = /^([0-9a-f]{6,10})\b\s*(.*)$/i.exec(rawTitle);
      if (m) {
        const sha = document.createElement("span");
        sha.className = "mention-chip-code";
        sha.textContent = m[1];
        chip.append(sha);
        if (m[2]) {
          const lbl = document.createElement("span");
          lbl.className = "mention-chip-label";
          lbl.textContent = m[2];
          chip.append(lbl);
        }
      } else {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-code";
        lbl.textContent = rawTitle || "commit";
        chip.append(lbl);
      }
    } else if (k === "branch") {
      const branchGlyph = hubIcon("git-branch");
      branchGlyph.classList.add("mention-chip-kind-icon");
      chip.append(branchGlyph);
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-mono";
      lbl.textContent = rawTitle || "branch";
      chip.append(lbl);
    } else if (k === "pr") {
      const prGlyph = hubIcon("git-pull-request");
      prGlyph.classList.add("mention-chip-kind-icon");
      chip.append(prGlyph);
      const m = /^([#!]\d+)\b\s*(.*)$/.exec(rawTitle);
      if (m) {
        const num = document.createElement("span");
        num.className = "mention-chip-code";
        num.textContent = m[1];
        chip.append(num);
        if (m[2]) {
          const lbl = document.createElement("span");
          lbl.className = "mention-chip-label";
          lbl.textContent = m[2];
          chip.append(lbl);
        }
      } else {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-label";
        lbl.textContent = rawTitle || "PR";
        chip.append(lbl);
      }
    } else if (k === "issue") {
      const m = /^([A-Z]{2,10}-\d+|#\d+)\b\s*(.*)$/.exec(rawTitle);
      if (m) {
        const key = document.createElement("span");
        key.className = "mention-chip-code";
        key.textContent = m[1];
        chip.append(key);
        if (m[2]) {
          const lbl = document.createElement("span");
          lbl.className = "mention-chip-label";
          lbl.textContent = m[2];
          chip.append(lbl);
        }
      } else {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-label";
        lbl.textContent = rawTitle || "issue";
        chip.append(lbl);
      }
    } else if (k === "file") {
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-mono";
      lbl.textContent = rawTitle || "fichier";
      chip.append(lbl);
    } else {
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-label";
      lbl.textContent = rawTitle || connLabel;
      chip.append(lbl);
    }

    if (safeUrl) {
      const ext = hubIcon("external-link");
      ext.classList.add("mention-chip-ext");
      chip.append(ext);
    }

    return chip;
  }

  window.BrainConnectors = {
    renderHub,
    searchResources,
    setTab,
    invalidateCache,
    createMentionChip,
    connectorLogo,
  };
})();
