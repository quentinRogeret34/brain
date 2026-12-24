import { el } from "../core/dom.js";
import { state } from "../core/state.js";
import { loadCatalog, renderCatalogPanel } from "./catalog.js";
import { renderExplorerPanel, runExplorerSearch } from "./explorer.js";
import { renderMcpPresets } from "./mcp-presets.js";
import { renderConnectors } from "./mcp-servers.js";
import { hub, installedCount } from "./state.js";

export function renderHeaderMeta() {
  if (!hub.refs.countBadge) return;
  const count = installedCount();
  hub.refs.countBadge.textContent =
    count === 0
      ? "Aucun installé"
      : `${count} installé${count > 1 ? "s" : ""}`;
  hub.refs.countBadge.className = count > 0 ? "conn-badge is-installed" : "conn-badge";
}

export function setHubTab(nextTab) {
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
    if (!document.body.classList.contains("is-mobile")) requestAnimationFrame(() => hub.refs.searchInput?.focus());
  } else if (hub.tab === "mcp") {
    renderMcpPresets();
    renderConnectors();
  } else {
    renderCatalogPanel();
  }
}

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
        onclick: () => setHubTab(id),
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

export async function renderHub(container, { tab } = {}) {
  if (!ensureMounted(container)) return;
  if (tab && ["catalog", "explorer", "mcp"].includes(tab)) {
    hub.tab = tab;
  }
  hub.editingId = null;
  setHubTab(hub.tab);
  renderMcpPresets();
  await loadCatalog();
}
