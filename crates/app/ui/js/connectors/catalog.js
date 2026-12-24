import { refreshCalendars } from "../calendar/calendar.js";
import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { toast } from "../core/toast.js";
import { renderConfigDrawer } from "./config-drawer.js";
import { runExplorerSearch } from "./explorer.js";
import { renderHeaderMeta, setHubTab } from "./hub.js";
import { KIND_LABELS, connectorLogo } from "./logos.js";
import { invalidateCache } from "./resources.js";
import { getStatus, hub } from "./state.js";

const CATEGORIES = [
  { id: "all", label: "Tous" },
  { id: "calendar", label: "Agendas" },
  { id: "code", label: "Code" },
  { id: "drive_docs", label: "Drive & Docs" },
  { id: "tasks", label: "Tâches" },
  { id: "files", label: "Fichiers" },
];

const CATEGORY_LABELS = {
  calendar: "Agenda",
  code: "Code",
  drive: "Drive",
  docs: "Docs",
  tasks: "Tâches",
  files: "Fichiers",
};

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

export async function loadCatalog() {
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

/** To call once a connector is installed, changed or removed. */
export async function onConnectorChanged(spec) {
  invalidateCache();
  hub.editingId = null;
  await loadCatalog();
  if (spec.category === "calendar") refreshCalendars().catch(() => {});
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
    toast(`${spec.name} installé`);
    await onConnectorChanged(spec);
  } finally {
    hub.busyIds.delete(spec.id);
    renderCatalogPanel();
  }
}

export function renderCatalogPanel() {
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
      icon("check"),
      el("span", { text: "Installé" }),
    );
  } else if (status.cli_detected) {
    statusPill = el(
      "span",
      { class: "conn-badge is-cli", title: status.cli_label || "CLI détecté" },
      icon("terminal"),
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
          setHubTab("explorer");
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
