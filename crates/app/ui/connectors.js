const connectors = { servers: [], selected: null, tools: [], tool: null, lastResult: null };
let lastDataVersion = null;

/* Brain as an MCP server: snippets for agents */

async function renderMcpServerInfo() {
  const info = await call("mcp_server_info");
  const command = `claude mcp add brain -- "${info.path}"`;
  const config = JSON.stringify({ mcpServers: { brain: { command: info.path } } }, null, 2);
  $("#mcp-command").textContent = command;
  $("#mcp-json").textContent = config;
  $("#mcp-server-hint").textContent = info.exists
    ? "Donne accès à tes notes à Claude Code (commande), Claude Desktop ou un autre agent (configuration JSON)."
    : "Le binaire brain-mcp n'est pas encore compilé : lance « cargo build -p brain-mcp » puis rouvre les réglages.";
}

async function copyText(text, message) {
  await navigator.clipboard.writeText(text);
  toast(message);
}

/* Refresh when an agent changes the database through brain-mcp */

async function pollDataVersion() {
  if (document.hidden) return;
  const version = await invoke("data_version").catch(() => null);
  if (version === null) return;
  if (lastDataVersion !== null && version !== lastDataVersion) await onExternalChange();
  lastDataVersion = version;
}

async function onExternalChange() {
  await refreshBoards();
  if (state.view === "note" && state.note) {
    if (saveTimer) return;
    const fresh = await call("get_item", { id: state.note.id });
    if (!fresh || fresh.updated_at === state.note.updated_at) return;
    if (fresh.body !== editor.getDoc()) editor.setDoc(fresh.body);
    if (document.activeElement !== $("#title")) {
      $("#title").value = fresh.title;
      autosize($("#title"));
    }
    state.note = fresh;
    state.indexedText[fresh.id] = `${fresh.title}\n\n${fresh.body}`;
    renderNoteChrome();
    refreshNoteLinks();
  } else if (!$("#canvas-view").hidden) {
    await reloadCanvas();
  } else {
    await loadFeed();
  }
}

/* Brain as an MCP client: external servers */

async function openConnectors(initialTab) {
  closeFloating();
  if ($("#settings").open) $("#settings").close();
  connectors.servers = await call("mcp_servers");
  connectors.selected = connectors.servers[0]?.id ?? null;
  connectors.tools = [];
  connectors.tool = null;
  $("#connectors").showModal();
  renderConnectors();
  window.BrainConnectors?.renderHub($("#connectors"), { tab: initialTab });
}

function renderConnectors() {
  $("#mcp-list").replaceChildren(
    ...connectors.servers.map((server) =>
      el(
        "li",
        {},
        el(
          "button",
          {
            class: server.id === connectors.selected ? "nav-item is-active" : "nav-item",
            onclick: () => {
              connectors.selected = server.id;
              connectors.tools = [];
              connectors.tool = null;
              renderConnectors();
            },
          },
          icon("plug"),
          el("span", { class: "nav-label", text: server.name }),
        ),
      ),
    ),
  );
  const server = connectors.servers.find((s) => s.id === connectors.selected);
  renderServerDetail(server ?? (connectors.selected === "new" ? newServer() : null));
}

function newServer() {
  const mobile = Boolean(state.platform?.mobile);
  return { id: "", name: "", transport: mobile ? "http" : "stdio", command: "", args: [], url: "", env_keys: [], has_token: false };
}

function field(label, control, hint) {
  return el("label", { class: "field" }, el("span", { class: "field-label", text: label }), control, hint ? el("span", { class: "field-hint", text: hint }) : null);
}

function renderServerDetail(server) {
  const detail = $("#mcp-detail");
  if (!server) {
    detail.replaceChildren(
      el("p", { class: "sidebar-hint", text: state.platform?.mobile
          ? "Ajoute l'adresse d'un serveur MCP en ligne pour utiliser ses outils depuis Brain."
          : "Ajoute un serveur MCP pour utiliser ses outils depuis Brain : par exemple un serveur GitHub, un serveur de fichiers ou un outil maison." }),
    );
    return;
  }
  const name = el("input", { class: "input", value: server.name, placeholder: "GitHub" });
  const transport = el("div", { class: "segmented", role: "tablist" });
  const command = el("input", { class: "input", value: server.command, placeholder: "npx" });
  const args = el("textarea", { class: "input", placeholder: "-y\n@modelcontextprotocol/server-github" });
  args.value = server.args.join("\n");
  const env = el("textarea", {
    class: "input",
    placeholder: server.env_keys.length ? `${server.env_keys.join(", ")} enregistrées. Laisse vide pour les garder.` : "GITHUB_TOKEN=...",
  });
  const url = el("input", { class: "input", value: server.url, placeholder: "https://exemple.com/mcp" });
  const token = el("input", { class: "input", type: "password", placeholder: server.has_token ? "Jeton enregistré. Laisse vide pour le garder." : "Facultatif" });
  const stdioFields = el(
    "div",
    { class: "connectors-detail-group" },
    field("Commande", command, "Programme à lancer (npx, uvx, docker, chemin complet...)."),
    field("Arguments", args, "Un argument par ligne."),
    field("Variables d'environnement", env, "Une par ligne, au format NOM=valeur. Stockées dans le trousseau."),
  );
  const httpFields = el(
    "div",
    { class: "connectors-detail-group" },
    field("URL", url, "Adresse Streamable HTTP du serveur."),
    field("Jeton d'accès", token, "Envoyé en en-tête Authorization: Bearer. Stocké dans le trousseau."),
  );
  const mobile = Boolean(state.platform?.mobile);
  let kind = mobile && server.transport === "stdio" ? "http" : server.transport;
  const syncTransport = () => {
    transport.querySelectorAll("button").forEach((b) => b.classList.toggle("is-active", b.dataset.value === kind));
    stdioFields.hidden = kind !== "stdio";
    httpFields.hidden = kind !== "http";
  };
  const choices = mobile
    ? [["http", "HTTP"]]
    : [
        ["stdio", "Commande locale"],
        ["http", "HTTP"],
      ];
  for (const [value, label] of choices) {
    transport.append(
      el("button", {
        type: "button",
        "data-value": value,
        text: label,
        onclick: () => {
          kind = value;
          syncTransport();
        },
      }),
    );
  }
  syncTransport();

  const status = el("p", { class: "mcp-status" });
  const save = async () => {
    const saved = await call("mcp_save_server", {
      config: {
        id: server.id,
        name: name.value.trim(),
        transport: kind,
        command: command.value.trim(),
        args: args.value.split("\n").map((a) => a.trim()).filter(Boolean),
        url: url.value.trim(),
      },
      env: env.value.trim() ? env.value : null,
      token: token.value.trim() ? token.value : null,
    });
    connectors.servers = await call("mcp_servers");
    connectors.selected = saved.id;
    return saved;
  };
  const test = async () => {
    const saved = await save();
    status.className = "mcp-status";
    status.textContent = "Connexion...";
    try {
      connectors.tools = await call("mcp_list_tools", { id: saved.id });
      connectors.tool = null;
      renderConnectors();
    } catch (error) {
      renderConnectors();
      const message = $("#mcp-detail .mcp-status");
      message.className = "mcp-status is-error";
      message.textContent = `Connexion impossible : ${error}`;
    }
  };

  const actions = el(
    "div",
    { class: "connectors-actions" },
    el("button", { class: "btn btn-primary btn-sm", text: "Enregistrer et tester", onclick: test }),
    el("button", {
      class: "btn btn-secondary btn-sm",
      text: "Enregistrer",
      onclick: async () => {
        await save();
        toast("Serveur enregistré");
        renderConnectors();
      },
    }),
  );
  if (server.id) {
    actions.append(
      armable(el("button", { class: "btn btn-danger btn-sm", text: "Supprimer" }), async () => {
        await call("mcp_delete_server", { id: server.id });
        connectors.servers = await call("mcp_servers");
        connectors.selected = connectors.servers[0]?.id ?? null;
        connectors.tools = [];
        renderConnectors();
      }),
    );
  }

  detail.replaceChildren(
    field("Nom", name),
    ...(mobile ? [] : [el("div", { class: "field" }, el("span", { class: "field-label", text: "Type" }), transport)]),
    stdioFields,
    httpFields,
    actions,
    status,
    ...renderTools(server),
  );
  if (connectors.tools.length) status.textContent = `${connectors.tools.length} outil${connectors.tools.length > 1 ? "s" : ""} disponible${connectors.tools.length > 1 ? "s" : ""}.`;
}

function renderTools(server) {
  if (!connectors.tools.length || !server.id) return [];
  return [
    el(
      "div",
      { class: "mcp-tools" },
      ...connectors.tools.map((tool) =>
        el(
          "button",
          {
            class: connectors.tool?.name === tool.name ? "mcp-tool is-active" : "mcp-tool",
            onclick: () => {
              connectors.tool = tool;
              connectors.lastResult = null;
              renderConnectors();
            },
          },
          el("span", { class: "mcp-tool-name", text: tool.name }),
          tool.description ? el("span", { class: "mcp-tool-desc", text: tool.description.split("\n")[0].slice(0, 200) }) : null,
        ),
      ),
    ),
    connectors.tool ? toolRunner(server, connectors.tool) : null,
  ].filter(Boolean);
}

function schemaInput(key, prop) {
  if (Array.isArray(prop.enum)) {
    return el("select", { class: "input", "data-key": key, "data-type": "string" }, el("option", { value: "", text: "-" }), ...prop.enum.map((v) => el("option", { value: v, text: v })));
  }
  if (prop.type === "boolean") return el("input", { type: "checkbox", "data-key": key, "data-type": "boolean" });
  if (prop.type === "number" || prop.type === "integer") return el("input", { class: "input", type: "number", "data-key": key, "data-type": prop.type });
  if (prop.type === "string") return el("input", { class: "input", "data-key": key, "data-type": "string", placeholder: prop.default ?? "" });
  return el("textarea", { class: "input", "data-key": key, "data-type": "json", placeholder: "Valeur JSON" });
}

function toolRunner(server, tool) {
  const schema = tool.inputSchema ?? {};
  const required = schema.required ?? [];
  const inputs = Object.entries(schema.properties ?? {}).map(([key, prop]) => {
    const input = schemaInput(key, prop);
    return { key, input, required: required.includes(key), control: field(`${key}${required.includes(key) ? " *" : ""}`, input, prop.description) };
  });
  const result = el("pre", { class: "mcp-result", hidden: true });
  const resultActions = el("div", { class: "connectors-actions", hidden: true });

  const collect = () => {
    const args = {};
    for (const { key, input, required: isRequired } of inputs) {
      const type = input.dataset.type;
      if (type === "boolean") {
        if (input.checked) args[key] = true;
        continue;
      }
      const raw = input.value.trim();
      if (!raw) {
        if (isRequired) throw new Error(`Le champ « ${key} » est obligatoire.`);
        continue;
      }
      if (type === "number" || type === "integer") args[key] = Number(raw);
      else if (type === "json") {
        try {
          args[key] = JSON.parse(raw);
        } catch {
          throw new Error(`Le champ « ${key} » doit être du JSON valide.`);
        }
      } else args[key] = raw;
    }
    return args;
  };

  const run = async (button) => {
    let args;
    try {
      args = collect();
    } catch (error) {
      return toast(error.message, { error: true });
    }
    button.disabled = true;
    result.hidden = false;
    result.className = "mcp-result";
    result.textContent = "Exécution...";
    try {
      const output = await call("mcp_call_tool", { id: server.id, name: tool.name, arguments: args });
      connectors.lastResult = output.markdown;
      result.textContent = output.markdown || "(réponse vide)";
      result.classList.toggle("is-error", output.is_error);
      resultActions.hidden = !output.markdown;
    } catch (error) {
      result.textContent = String(error);
      result.classList.add("is-error");
    } finally {
      button.disabled = false;
    }
  };

  resultActions.append(
    el("button", {
      class: "btn btn-secondary btn-sm",
      text: "Créer une note",
      onclick: async () => {
        const item = await call("create_note", { boardId: state.view === "board" ? state.boardId : state.note?.board_id ?? null });
        await call("save_item", { id: item.id, title: `${server.name} : ${tool.name}`, body: connectors.lastResult });
        $("#connectors").close();
        await refreshBoards();
        await openNote(item.id);
      },
    }),
  );
  if (state.view === "note" && state.note) {
    resultActions.append(
      el("button", {
        class: "btn btn-secondary btn-sm",
        text: "Insérer dans la note ouverte",
        onclick: () => {
          const doc = editor.getDoc();
          editor.view.dispatch({ changes: { from: doc.length, insert: `${doc && !doc.endsWith("\n") ? "\n\n" : ""}${connectors.lastResult}\n` } });
          $("#connectors").close();
          toast("Résultat ajouté à la note");
        },
      }),
    );
  }

  return el(
    "div",
    { class: "mcp-runner" },
    el("div", { class: "mcp-tool-name", text: tool.name }),
    ...(inputs.length ? inputs.map((i) => i.control) : [el("p", { class: "field-hint", text: "Cet outil ne prend pas de paramètre." })]),
    el("div", { class: "connectors-actions" }, el("button", { class: "btn btn-primary btn-sm", text: "Exécuter", onclick: (event) => run(event.currentTarget) })),
    result,
    resultActions,
  );
}

/* Wiring */

$("#mcp-copy-command").addEventListener("click", () => copyText($("#mcp-command").textContent, "Commande copiée"));
$("#mcp-copy-json").addEventListener("click", () => copyText($("#mcp-json").textContent, "Configuration copiée"));
$("#open-connectors").addEventListener("click", openConnectors);
$("#nav-connectors").addEventListener("click", openConnectors);
$("#connectors-close").addEventListener("click", () => $("#connectors").close());
$("#mcp-add").addEventListener("click", () => {
  connectors.selected = "new";
  connectors.tools = [];
  connectors.tool = null;
  renderConnectors();
});
ACTIONS.push({ label: "Connecteurs MCP", icon: "plug", run: () => openConnectors() });
setInterval(pollDataVersion, 3000);
