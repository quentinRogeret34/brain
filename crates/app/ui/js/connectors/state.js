export const hub = {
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

export function getStatus(id) {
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

export function installedCount() {
  let count = 0;
  for (const status of hub.statuses.values()) {
    if (status.installed) count += 1;
  }
  return count;
}

export function connectorNameById(id) {
  const spec = hub.specs.find((s) => s.id === id);
  if (spec) return spec.name;
  if (id === "drive") return "Google Drive";
  if (id === "git") return "Git Local";
  if (id === "local") return "Fichiers locaux";
  return id;
}
