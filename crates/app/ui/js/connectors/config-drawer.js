import { call, invoke } from "../core/backend.js";
import { armable, el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { onConnectorChanged, renderCatalogPanel } from "./catalog.js";
import { connectorLogo } from "./logos.js";
import { hub } from "./state.js";

export function renderConfigDrawer(spec, status) {
  const fieldControls = [];
  const hasSecrets = new Set(status.has_secrets ?? []);
  const settingsMap = status.settings ?? {};
  // A phone has no browser to come back from: there, only the address of the calendar works.
  const canSignIn = spec.id === "google_calendar" && !state.platform?.mobile;
  const signedIn = canSignIn && hasSecrets.has("refresh_token");

  const fieldsGrid = el("div", { class: "conn-config-fields" });

  for (const f of signedIn ? [] : (spec.fields ?? [])) {
    const storedSecret = f.secret && hasSecrets.has(f.key);
    const isMultiline =
      f.key === "roots" ||
      (f.placeholder && f.placeholder.includes("\n")) ||
      (f.default_value && f.default_value.includes("\n"));
    const kept = "Enregistré — laisser vide pour conserver";

    let control;
    if (isMultiline) {
      control = el("textarea", {
        class: "input conn-textarea",
        placeholder: storedSecret ? kept : f.placeholder || "",
        rows: "3",
      });
      control.value = settingsMap[f.key] ?? f.default_value ?? "";
    } else if (f.secret) {
      control = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: storedSecret ? kept : f.placeholder || "",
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
        toast(`${spec.name} enregistré`);
        await onConnectorChanged(spec);
      } finally {
        saveBtn.disabled = false;
      }
    },
  });

  const signInBtn =
    canSignIn &&
    el("button", {
      type: "button",
      class: signedIn ? "btn btn-secondary btn-sm" : "btn btn-primary btn-sm",
      text: signedIn ? "Changer de compte" : "Se connecter avec Google",
      onclick: async () => {
        signInBtn.disabled = true;
        setStatus("Continue dans ton navigateur...", null);
        try {
          await invoke("google_calendar_connect");
          await call("connector_install", { id: spec.id, settings: {}, secrets: {} });
          toast(`${spec.name} connecté`);
          await onConnectorChanged(spec);
        } catch (error) {
          setStatus(String(error), "error");
        } finally {
          signInBtn.disabled = false;
        }
      },
    });

  const actions = el("div", { class: "conn-config-actions" }, signedIn ? signInBtn : saveBtn, testBtn);

  if (status.installed) {
    const uninstallBtn = el("button", {
      type: "button",
      class: "btn btn-danger btn-sm",
      text: "Désinstaller",
    });
    armable(uninstallBtn, async () => {
      await call("connector_uninstall", { id: spec.id });
      toast(`${spec.name} désinstallé`);
      if (hub.connectorFilter === spec.id) hub.connectorFilter = null;
      await onConnectorChanged(spec);
    });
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
    icon("x"),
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
          icon("terminal"),
          el("span", { text: `${status.cli_label} — aucune clé manuelle requise.` }),
        )
      : null,
    signedIn && el("p", { class: "field-hint", text: "Connecté avec ton compte Google." }),
    canSignIn && !signedIn && el("div", { class: "conn-sign-in" }, signInBtn, el("p", { class: "field-hint", text: "Ou, sans te connecter, colle l'adresse secrète de ton agenda :" })),
    fieldsGrid,
    actions,
    statusLine,
  );
}
