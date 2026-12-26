import { call, invoke } from "../core/backend.js";
import { armable, el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { onConnectorChanged, renderCatalogPanel } from "./catalog.js";
import { connectorLogo } from "./logos.js";
import { hub } from "./state.js";

const isMultiline = (field) => field.key === "roots" || Boolean(field.placeholder?.includes("\n") || field.default_value?.includes("\n"));

function fieldControl(field, value, storedSecret) {
  const placeholder = storedSecret ? "Enregistré — laisser vide pour conserver" : field.placeholder || "";
  if (isMultiline(field)) {
    const area = el("textarea", { class: "input conn-textarea", placeholder, rows: "3" });
    area.value = value;
    return area;
  }
  if (field.secret) return el("input", { class: "input", type: "password", autocomplete: "off", placeholder });
  return el("input", { class: "input", type: "text", autocomplete: "off", value, placeholder });
}

function fieldRow({ field, control, storedSecret }, isWide) {
  return el(
    "label",
    { class: isWide ? "field conn-field is-wide" : "field conn-field" },
    el(
      "span",
      { class: "conn-field-head" },
      el("span", { class: "field-label", text: `${field.label}${field.required ? " *" : ""}` }),
      storedSecret ? el("span", { class: "conn-badge is-installed", text: "Enregistré" }) : null,
    ),
    control,
    field.hint ? el("span", { class: "field-hint", text: field.hint }) : null,
  );
}

/** What the user typed. An empty field that is required throws, unless `mayMiss` accepts it. */
function readFields(controls, mayMiss) {
  const settings = {};
  const secrets = {};
  for (const entry of controls) {
    const { field, control } = entry;
    const value = control.value.trim();
    if (value) (field.secret ? secrets : settings)[field.key] = value;
    else if (field.required && !mayMiss(entry)) throw new Error(`Le champ « ${field.label} » est obligatoire.`);
  }
  return { settings, secrets };
}

function drawerButton(kind, text, run) {
  const button = el("button", {
    type: "button",
    class: `btn btn-${kind} btn-sm`,
    text,
    onclick: async () => {
      button.disabled = true;
      try {
        await run();
      } finally {
        button.disabled = false;
      }
    },
  });
  return button;
}

function uninstallButton(spec) {
  return armable(el("button", { type: "button", class: "btn btn-danger btn-sm", text: "Désinstaller" }), async () => {
    await call("connector_uninstall", { id: spec.id });
    toast(`${spec.name} désinstallé`);
    if (hub.connectorFilter === spec.id) hub.connectorFilter = null;
    await onConnectorChanged(spec);
  });
}

function drawerHead(spec) {
  return el(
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
        el("p", { class: "conn-config-sub", text: spec.one_click_hint || spec.description }),
      ),
    ),
    el(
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
      icon("x"),
    ),
  );
}

export function renderConfigDrawer(spec, status) {
  const stored = new Set(status.has_secrets ?? []);
  // A phone has no browser to come back from: there, only the address of the calendar works.
  const canSignIn = spec.id === "google_calendar" && !state.platform?.mobile;
  const signedIn = canSignIn && stored.has("refresh_token");

  const controls = (signedIn ? [] : (spec.fields ?? [])).map((field) => {
    const storedSecret = field.secret && stored.has(field.key);
    return { field, storedSecret, control: fieldControl(field, status.settings?.[field.key] ?? field.default_value ?? "", storedSecret) };
  });

  const statusLine = el("p", { class: "conn-config-status", hidden: true });
  const setStatus = (text, kind) => {
    statusLine.hidden = !text;
    statusLine.textContent = text || "";
    statusLine.className = kind ? `conn-config-status is-${kind}` : "conn-config-status";
  };

  const testButton = drawerButton("secondary", "Tester", async () => {
    setStatus("Test de connexion...", null);
    try {
      const result = await invoke("connector_test", { id: spec.id, ...readFields(controls, () => true) });
      setStatus(typeof result === "string" ? result : result?.message || "Connexion vérifiée", "ok");
    } catch (error) {
      setStatus(String(error), "error");
    }
  });

  const cliSignsIn = spec.supports_cli_auth && status.cli_detected;
  const saveButton = drawerButton("primary", "Enregistrer", async () => {
    let fields;
    try {
      fields = readFields(controls, ({ field, storedSecret }) => field.secret && (storedSecret || cliSignsIn));
    } catch (error) {
      return setStatus(error.message, "error");
    }
    await call("connector_install", { id: spec.id, ...fields });
    toast(`${spec.name} enregistré`);
    await onConnectorChanged(spec);
  });

  const signInButton = drawerButton(signedIn ? "secondary" : "primary", signedIn ? "Changer de compte" : "Se connecter avec Google", async () => {
    setStatus("Continue dans ton navigateur...", null);
    try {
      await invoke("google_calendar_connect");
      await call("connector_install", { id: spec.id, settings: {}, secrets: {} });
      toast(`${spec.name} connecté`);
      await onConnectorChanged(spec);
    } catch (error) {
      setStatus(String(error), "error");
    }
  });

  return el(
    "section",
    { class: "conn-config", "aria-label": `Configuration de ${spec.name}` },
    drawerHead(spec),
    status.cli_detected && status.cli_label
      ? el(
          "div",
          { class: "conn-cli-banner" },
          icon("terminal"),
          el("span", { text: `${status.cli_label} — aucune clé manuelle requise.` }),
        )
      : null,
    signedIn && el("p", { class: "field-hint", text: "Connecté avec ton compte Google." }),
    canSignIn && !signedIn && el("div", { class: "conn-sign-in" }, signInButton, el("p", { class: "field-hint", text: "Ou, sans te connecter, colle l'adresse secrète de ton agenda :" })),
    el("div", { class: "conn-config-fields" }, ...controls.map((entry) => fieldRow(entry, isMultiline(entry.field) || spec.fields.length === 1))),
    el(
      "div",
      { class: "conn-config-actions" },
      signedIn ? signInButton : saveButton,
      testButton,
      ...(status.installed ? [el("span", { class: "conn-spacer" }), uninstallButton(spec)] : []),
    ),
    statusLine,
  );
}
