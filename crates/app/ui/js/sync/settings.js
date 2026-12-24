import { call, invoke } from "../core/backend.js";
import { ago } from "../core/dates.js";
import { el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { exportBackup, importBackup } from "./backup.js";
import { activateDetectedTarget, connectGoogle, googleReady, isTargetActive } from "./connect.js";
import { refreshSyncStatus, startAutoSyncLoops, stopAutoSyncLoops, syncNow } from "./engine.js";
import { collectForm, currentProvider, providerLabel, providers } from "./providers/index.js";
import { applyConfigPayload, hasSecret, syncState } from "./state.js";

function renderHeroCard() {
  const provider = syncState.config.provider || "none";
  const configured = provider !== "none";
  const when = syncState.lastSync?.synced_at ? ago(syncState.lastSync.synced_at) : null;
  const stats = syncState.stats || { notes: 0, boards: 0, reminders: 0 };
  const statsText = `${stats.notes} note${stats.notes > 1 ? "s" : ""} · ${stats.boards} board${stats.boards > 1 ? "s" : ""} · ${stats.reminders} rappel${stats.reminders > 1 ? "s" : ""}`;

  const actions = [];
  if (configured) {
    actions.push(
      el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm",
          disabled: syncState.syncing,
          onclick: async () => {
            await saveSyncSettings();
            await syncNow();
            renderSettingsDom();
          },
        },
        icon("refresh-cw"),
        el("span", { text: syncState.syncing ? "Synchro…" : "Synchroniser" }),
      ),
    );
    actions.push(
      el("button", {
        type: "button",
        class: "btn btn-secondary btn-sm",
        disabled: syncState.testing,
        text: syncState.testing ? "Test…" : "Tester",
        onclick: testConnection,
      }),
    );
    if (provider === "local_folder" && syncState.config.path) {
      actions.push(
        el(
          "button",
          {
            type: "button",
            class: "icon-btn icon-btn-sm",
            title: "Ouvrir dans le Finder",
            "aria-label": "Ouvrir dans le Finder",
            onclick: () => invoke("reveal_sync_folder", { path: syncState.config.path }).catch((e) => toast(String(e), { error: true })),
          },
          icon("external-link"),
        ),
      );
    }
  }

  return el(
    "div",
    { class: configured ? "sync-hero is-connected" : "sync-hero" },
    el(
      "div",
      { class: "sync-hero-main" },
      el(
        "div",
        { class: "sync-hero-title-row" },
        el("span", { class: configured ? "sync-hero-dot is-on" : "sync-hero-dot" }),
        el("span", { class: "sync-hero-title", text: configured ? providerLabel() : "Stockage local uniquement" }),
        when ? el("span", { class: "sync-hero-when", text: `· ${when}` }) : null,
      ),
      el("div", { class: "sync-hero-sub", text: statsText }),
    ),
    actions.length ? el("div", { class: "sync-hero-actions" }, ...actions) : null,
  );
}

function renderGoogleQuickCard() {
  const active = syncState.config.provider === "google_drive" && hasSecret("gdrive_refresh_token");
  const busy = syncState.activatingId === "google_drive";
  return el(
    "button",
    {
      type: "button",
      class: active ? "sync-quick-card is-active" : "sync-quick-card",
      disabled: Boolean(syncState.activatingId),
      onclick: () => connectGoogle(),
    },
    el(
      "div",
      { class: "sync-quick-top" },
      el("span", { class: "sync-quick-name" }, icon("cloud"), "Google Drive"),
      el("span", {
        class: active ? "sync-quick-badge is-active" : "sync-quick-badge",
        text: busy ? "Connexion…" : active ? "Actif" : "1 clic · compte Google",
      }),
    ),
    el("span", { class: "sync-quick-detail", text: "Connexion dans ton navigateur · aucun jeton à copier" }),
  );
}

function renderDetectedTargets() {
  if (state.platform?.mobile) return null;
  const showGoogle = googleReady();
  if (!syncState.detected.length && !showGoogle) return null;
  return el(
    "div",
    { class: "settings-card" },
    el(
      "div",
      { class: "settings-card-head" },
      el("h4", { class: "settings-card-title", text: "Prêts en 1 clic sur ce Mac" }),
      el("span", { class: "field-hint", text: "Clique sur un service détecté pour activer et synchroniser immédiatement." }),
    ),
    el(
      "div",
      { class: "sync-quick-grid" },
      ...syncState.detected.map((t) => {
        const active = isTargetActive(t);
        const busy = syncState.activatingId === t.id;
        return el(
          "button",
          {
            type: "button",
            class: active ? "sync-quick-card is-active" : "sync-quick-card",
            disabled: Boolean(syncState.activatingId),
            onclick: () => activateDetectedTarget(t),
          },
          el(
            "div",
            { class: "sync-quick-top" },
            el("span", { class: "sync-quick-name" }, icon(t.provider === "github_gist" ? "git-branch" : "cloud"), t.label),
            el("span", {
              class: active ? "sync-quick-badge is-active" : "sync-quick-badge",
              text: busy ? "Connexion…" : active ? "Actif" : t.badge,
            }),
          ),
          el("span", { class: "sync-quick-detail", text: t.detail }),
        );
      }),
      showGoogle ? renderGoogleQuickCard() : null,
    ),
  );
}

function renderProviderCards() {
  const current = syncState.config.provider || "none";
  const mobile = Boolean(state.platform?.mobile);
  return el(
    "div",
    { class: "sync-provider-grid", role: "radiogroup", "aria-label": "Mode de synchronisation" },
    ...providers().filter((p) => !mobile || !p.desktopOnly).map((p) => {
      const active = p.id === current;
      return el(
        "button",
        {
          type: "button",
          role: "radio",
          "aria-checked": String(active),
          class: active ? "sync-provider-card is-active" : "sync-provider-card",
          onclick: () => {
            syncState.config = { ...syncState.config, provider: p.id };
            syncState.feedback = null;
            renderSettingsDom();
          },
        },
        el("div", { class: "sync-provider-head" }, icon(p.icon), el("span", { class: "sync-provider-name", text: p.label })),
        el("span", { class: "sync-provider-desc", text: p.desc }),
      );
    }),
  );
}

function renderAutomationAndBackup() {
  const autoCheck = el("input", {
    type: "checkbox",
    checked: Boolean(syncState.autoSync),
    onchange: async (e) => {
      const enabled = Boolean(e.target.checked);
      syncState.autoSync = enabled;
      await call("set_auto_sync", { enabled });
      if (enabled) startAutoSyncLoops();
      else stopAutoSyncLoops();
      toast(enabled ? "Synchronisation automatique activée" : "Synchronisation automatique désactivée");
    },
  });

  return el(
    "div",
    { class: "settings-card" },
    el(
      "div",
      { class: "settings-row" },
      el(
        "div",
        { class: "settings-row-text" },
        el("span", { class: "field-label", text: "Synchronisation automatique" }),
        el("span", { class: "field-hint", text: "Synchronise silencieusement au lancement, après tes modifications et toutes les 5 minutes." }),
      ),
      el("label", { class: "settings-switch" }, autoCheck, el("span", { class: "settings-switch-track" })),
    ),
    el(
      "div",
      { class: "settings-row" },
      el(
        "div",
        { class: "settings-row-text" },
        el("span", { class: "field-label", text: "Sauvegarde manuelle" }),
        el("span", { class: "field-hint", text: "Exporte ou fusionne un snapshot complet de ton coffre Brain." }),
      ),
      el(
        "div",
        { class: "sync-backup-actions" },
        el("button", { type: "button", class: "btn btn-secondary btn-sm", onclick: exportBackup }, icon("download"), el("span", { text: "Exporter .json" })),
        el("button", { type: "button", class: "btn btn-secondary btn-sm", onclick: importBackup }, icon("upload"), el("span", { text: "Importer .json" })),
      ),
    ),
    renderTransferRow(),
  );
}

function renderTransferRow() {
  const mobile = Boolean(state.platform?.mobile);
  if (!mobile) {
    return el(
      "div",
      { class: "settings-row" },
      el(
        "div",
        { class: "settings-row-text" },
        el("span", { class: "field-label", text: "Connecter un autre appareil" }),
        el("span", { class: "field-hint", text: "Copie la connexion puis colle-la dans Brain sur ton iPhone. Le code contient tes accès : ne le partage pas." }),
      ),
      el(
        "div",
        { class: "sync-backup-actions" },
        el(
          "button",
          {
            type: "button",
            class: "btn btn-secondary btn-sm",
            onclick: async () => {
              try {
                await navigator.clipboard.writeText(await invoke("export_sync_transfer"));
                toast("Connexion copiée : colle-la dans Brain sur ton iPhone");
              } catch (err) {
                toast(String(err), { error: true });
              }
            },
          },
          icon("copy"),
          el("span", { text: "Copier la connexion" }),
        ),
      ),
    );
  }

  const codeInput = el("input", {
    class: "input",
    type: "password",
    autocomplete: "off",
    placeholder: "brain-sync:...",
  });
  return el(
    "div",
    { class: "settings-row" },
    el(
      "div",
      { class: "settings-row-text" },
      el("span", { class: "field-label", text: "Connexion depuis le Mac" }),
      el("span", { class: "field-hint", text: "Sur le Mac : Réglages, Synchronisation, Copier la connexion. Puis colle le code ici." }),
      codeInput,
    ),
    el(
      "div",
      { class: "sync-backup-actions" },
      el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm",
          onclick: async () => {
            try {
              let code = codeInput.value.trim();
              if (!code) code = (await navigator.clipboard.readText()).trim();
              await invoke("import_sync_transfer", { code });
              applyConfigPayload(await invoke("get_sync_config"));
              const status = await syncNow({ silent: true });
              syncState.feedback = { ok: true, text: status?.message ? `Connecté · ${status.message}` : "Connecté" };
              toast("Connexion importée et synchronisée");
              startAutoSyncLoops();
            } catch (err) {
              syncState.feedback = { ok: false, text: String(err) };
              toast(String(err), { error: true });
            }
            await refreshSyncStatus();
            renderSettingsDom();
          },
        },
        icon("cloud"),
        el("span", { text: "Coller la connexion" }),
      ),
    ),
  );
}

export function renderSettingsDom() {
  const host = syncState.settingsHost;
  if (!host) return;

  const feedbackNode = syncState.feedback
    ? el(
        "div",
        { class: syncState.feedback.ok ? "sync-banner is-ok" : "sync-banner is-error" },
        icon(syncState.feedback.ok ? "check-circle" : "x"),
        el("span", { text: syncState.feedback.text }),
      )
    : null;

  host.replaceChildren(
    el(
      "div",
      { class: "sync-workspace" },
      renderHeroCard(),
      feedbackNode,
      renderDetectedTargets(),
      el(
        "div",
        { class: "settings-card" },
        el(
          "div",
          { class: "settings-card-head" },
          el("h4", { class: "settings-card-title", text: "Configuration avancée" }),
          el("span", { class: "field-hint", text: "Choisis ton stockage ou ajuste les paramètres du fournisseur actif." }),
        ),
        renderProviderCards(),
        currentProvider().render(syncState.config),
      ),
      renderAutomationAndBackup(),
    ),
  );
}

export async function renderSyncSettings(container) {
  const host = container || document.getElementById("sync-settings");
  if (!host) return;
  syncState.settingsHost = host;
  syncState.feedback = null;
  try {
    const [cfgRes, envRes] = await Promise.all([
      invoke("get_sync_config"),
      invoke("sync_environment").catch(() => null),
    ]);
    applyConfigPayload(cfgRes);
    if (envRes) {
      syncState.detected = envRes.targets || [];
      syncState.googleBuiltin = Boolean(envRes.google_builtin);
      syncState.stats = envRes.stats || syncState.stats;
      if (typeof envRes.auto_sync === "boolean") syncState.autoSync = envRes.auto_sync;
    }
  } catch {
    syncState.config = { provider: "none" };
    syncState.hasSecrets = {};
  }
  renderSettingsDom();
}

async function testConnection() {
  const { config, secrets } = collectForm();
  syncState.testing = true;
  syncState.feedback = null;
  renderSettingsDom();
  try {
    const message = await invoke("sync_test", { config, secrets });
    syncState.feedback = { ok: true, text: message || "Connexion réussie" };
  } catch (err) {
    syncState.feedback = { ok: false, text: String(err) };
  } finally {
    syncState.testing = false;
    renderSettingsDom();
  }
}

export async function saveSyncSettings() {
  if (!syncState.settingsHost) return;
  const { config, secrets } = collectForm();
  await call("save_sync_config", { config, secrets });
  syncState.config = config;
  await refreshSyncStatus();
  if (syncState.autoSync && config.provider !== "none") startAutoSyncLoops();
}
