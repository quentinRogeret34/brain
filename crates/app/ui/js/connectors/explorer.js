import { call, invoke } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { setHubTab } from "./hub.js";
import { KIND_ICONS, KIND_LABELS, connectorLogo } from "./logos.js";
import { invalidateCache, mentionResource, resolveThumbSrc, safeHttpUrl, sendResourceToChat } from "./resources.js";
import { connectorNameById, hub, installedCount } from "./state.js";

const KIND_FILTERS = [
  { id: "all", label: "Tout", kinds: null },
  { id: "event", label: "Événements", kinds: ["event"] },
  { id: "commit", label: "Commits", kinds: ["commit"] },
  { id: "branch", label: "Branches", kinds: ["branch"] },
  { id: "project", label: "Projets", kinds: ["repo", "project"] },
  { id: "pr_issue", label: "PR / Issues", kinds: ["pr", "issue"] },
  { id: "doc", label: "Docs", kinds: ["doc"] },
  { id: "image", label: "Images", kinds: ["image"] },
];

function scheduleExplorerSearch() {
  clearTimeout(hub.searchTimer);
  hub.searchTimer = setTimeout(() => {
    runExplorerSearch();
  }, 180);
}

export async function runExplorerSearch() {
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

export function renderExplorerPanel() {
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
      icon("refresh-cw"),
    );

    const searchBar = el(
      "div",
      { class: "conn-search-bar" },
      el("span", { class: "conn-search-icon" }, icon("search")),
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
        icon("x"),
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
          onclick: () => setHubTab("catalog"),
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
      thumbBox.replaceChildren(icon("image"));
    });
    thumbBox.append(img);
    visual = thumbBox;
  } else {
    visual = el(
      "div",
      { class: "conn-resource-icon" },
      icon(KIND_ICONS[resource.kind] ?? "file"),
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
  const hasOpenNote = state.view === "note" && Boolean(state.note);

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
      icon("at-sign"),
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
      icon("message-square"),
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
            onclick: () => call("open_link", { url: openUrl }),
          },
          icon("external-link"),
        )
      : null,
  );

  return el("div", { class: "conn-resource-row" }, visual, main, actions);
}
