import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { connectorLogo } from "./logos.js";
import { connectors, renderConnectors } from "./mcp-servers.js";
import { hub } from "./state.js";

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

function findExistingMcpServer(name) {
  const target = name.trim().toLowerCase();
  return connectors.servers.find((s) => (s.name || "").trim().toLowerCase() === target) ?? null;
}

async function installMcpPreset(preset) {
  const existing = findExistingMcpServer(preset.name);
  if (existing) {
    connectors.selected = existing.id;
    connectors.tools = [];
    connectors.tool = null;
    renderConnectors();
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
    connectors.servers = await call("mcp_servers");
    connectors.selected = saved?.id ?? connectors.servers[0]?.id ?? null;
    connectors.tools = [];
    connectors.tool = null;
    renderConnectors();
    toast(`Serveur MCP ${preset.name} installé`);
  } finally {
    hub.installingPreset = null;
    renderMcpPresets();
  }
}

export function renderMcpPresets() {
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
        existing ? icon("check") : icon("plus"),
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
