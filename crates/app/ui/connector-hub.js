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
      ...CATEGORIES.map((cat) =>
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
          el("p", { class: "conn-empty-desc", text: "Détection des connecteurs et CLI disponibles." }),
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
      el("div", { class: "conn-card-icon" }, hubIcon(spec.icon)),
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
        el("div", { class: "conn-card-icon" }, hubIcon(spec.icon)),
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
            text: "Installe GitHub, Git Local, Drive ou Fichiers locaux en 1 clic pour explorer et mentionner tes ressources.",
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
        el("span", {
          class: "conn-badge is-category",
          text: connectorNameById(resource.connector),
        }),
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
    if (!bar) return;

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
          hubIcon(preset.icon),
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
        ["catalog", "Catalogue (1-clic)"],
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

  window.BrainConnectors = {
    renderHub,
    searchResources,
    setTab,
    invalidateCache,
  };
})();
