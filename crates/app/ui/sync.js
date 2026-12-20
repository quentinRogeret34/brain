(() => {
  const PROVIDERS = [
    { id: "none", label: "Désactivée" },
    { id: "local_folder", label: "Dossier local" },
    { id: "s3", label: "S3 / R2 / MinIO" },
    { id: "webdav", label: "WebDAV" },
    { id: "google_drive", label: "Google Drive" },
  ];

  const EXTRA_ICONS = {
    "refresh-cw": [
      ["path", { d: "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" }],
      ["path", { d: "M21 3v5h-5" }],
      ["path", { d: "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" }],
      ["path", { d: "M8 16H3v5" }],
    ],
    cloud: [
      ["path", { d: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" }],
    ],
  };

  function uiIcon(name) {
    if (document.getElementById(`i-${name}`) && typeof icon === "function") {
      return icon(name);
    }
    const defs = EXTRA_ICONS[name];
    if (!defs) return typeof icon === "function" ? icon("restore") : el("span");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "icon");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    for (const [tag, attrs] of defs) {
      const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
      for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
      svg.append(node);
    }
    return svg;
  }

  const syncState = {
    config: { provider: "none" },
    hasSecrets: {},
    lastSync: null,
    syncing: false,
    testing: false,
    feedback: null, // { ok: boolean, text: string }
    settingsHost: null,
    formRefs: {},
    statusBound: false,
    reviewsCollapsed: false,
    dueItems: [],
    reviewHost: null,
  };

  function providerLabel(id) {
    return PROVIDERS.find((p) => p.id === id)?.label ?? "Sync";
  }

  function hasSecret(key) {
    if (typeof syncState.hasSecrets === "boolean") return syncState.hasSecrets;
    if (syncState.hasSecrets && typeof syncState.hasSecrets === "object") {
      return Boolean(syncState.hasSecrets[key] ?? syncState.hasSecrets.has_secret);
    }
    return false;
  }

  function applyConfigPayload(res) {
    if (!res) {
      syncState.config = { provider: "none" };
      syncState.hasSecrets = {};
      syncState.lastSync = null;
      return;
    }
    syncState.config = res.config ?? (res.provider ? res : { provider: "none" });
    syncState.hasSecrets = res.has_secrets ?? res.has_secret ?? {};
    if (res.last_sync) syncState.lastSync = res.last_sync;
    else if (res.synced_at) syncState.lastSync = { synced_at: res.synced_at, ok: true };
  }

  /* Collect form values into { config, secrets } */

  function collectForm() {
    const provider = syncState.config.provider || "none";
    const r = syncState.formRefs;
    const secrets = {
      s3_access_key: null,
      s3_secret_key: null,
      webdav_password: null,
      gdrive_access_token: null,
      gdrive_refresh_token: null,
      gdrive_client_id: null,
      gdrive_client_secret: null,
    };

    const optVal = (input) => {
      const v = input?.value?.trim();
      return v ? v : null;
    };

    if (provider === "local_folder") {
      return {
        config: {
          provider: "local_folder",
          path: r.localPath?.value?.trim() || "",
        },
        secrets,
      };
    }

    if (provider === "s3") {
      secrets.s3_access_key = optVal(r.s3AccessKey);
      secrets.s3_secret_key = optVal(r.s3SecretKey);
      return {
        config: {
          provider: "s3",
          endpoint: r.s3Endpoint?.value?.trim() || "",
          region: r.s3Region?.value?.trim() || "auto",
          bucket: r.s3Bucket?.value?.trim() || "",
          key: r.s3Key?.value?.trim() || "brain-sync.json",
          path_style: Boolean(r.s3PathStyle?.checked),
        },
        secrets,
      };
    }

    if (provider === "webdav") {
      secrets.webdav_password = optVal(r.webdavPassword);
      return {
        config: {
          provider: "webdav",
          url: r.webdavUrl?.value?.trim() || "",
          username: r.webdavUser?.value?.trim() || "",
        },
        secrets,
      };
    }

    if (provider === "google_drive") {
      secrets.gdrive_access_token = optVal(r.gdriveAccessToken);
      secrets.gdrive_refresh_token = optVal(r.gdriveRefreshToken);
      secrets.gdrive_client_id = optVal(r.gdriveClientId);
      secrets.gdrive_client_secret = optVal(r.gdriveClientSecret);
      return {
        config: {
          provider: "google_drive",
          file_name: r.gdriveFileName?.value?.trim() || "brain-sync.json",
          folder_id: optVal(r.gdriveFolderId),
        },
        secrets,
      };
    }

    return { config: { provider: "none" }, secrets };
  }

  /* Settings UI */

  function buildField(label, input, hint) {
    return el(
      "label",
      { class: "field" },
      el("span", { class: "field-label", text: label }),
      input,
      hint ? el("span", { class: "field-hint", text: hint }) : null,
    );
  }

  function renderProviderFields() {
    const provider = syncState.config.provider || "none";
    const cfg = syncState.config;
    const refs = {};
    syncState.formRefs = refs;

    if (provider === "none") {
      return el("p", {
        class: "field-hint sync-none-hint",
        text: "Tes notes restent uniquement sur cet appareil. Choisis un fournisseur pour synchroniser sans serveur Brain.",
      });
    }

    if (provider === "local_folder") {
      refs.localPath = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.path ?? "",
        placeholder: "~/Library/Mobile Documents/com~apple~CloudDocs/Brain",
      });
      return el(
        "div",
        { class: "sync-fields" },
        buildField(
          "Dossier de synchronisation",
          refs.localPath,
          "Fonctionne avec iCloud Drive, Syncthing, Dropbox ou Nextcloud Desktop.",
        ),
      );
    }

    if (provider === "s3") {
      refs.s3Endpoint = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.endpoint ?? "",
        placeholder: "https://<compte>.r2.cloudflarestorage.com",
      });
      refs.s3Region = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.region ?? "auto",
        placeholder: "auto ou eu-west-3",
      });
      refs.s3Bucket = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.bucket ?? "",
        placeholder: "brain-notes",
      });
      refs.s3Key = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.key ?? "brain-sync.json",
        placeholder: "brain-sync.json",
      });
      refs.s3PathStyle = el("input", {
        type: "checkbox",
        checked: Boolean(cfg.path_style),
      });
      refs.s3AccessKey = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("s3_access_key") ? "Enregistrée" : "AKIA...",
      });
      refs.s3SecretKey = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("s3_secret_key") ? "Enregistrée" : "Clé secrète",
      });

      return el(
        "div",
        { class: "sync-fields" },
        buildField("Endpoint S3", refs.s3Endpoint, "AWS S3, Cloudflare R2, Backblaze B2, MinIO ou Scaleway."),
        el(
          "div",
          { class: "sync-grid" },
          buildField("Région", refs.s3Region),
          buildField("Bucket", refs.s3Bucket),
        ),
        buildField("Clé du fichier", refs.s3Key),
        el("label", { class: "check-label sync-check" }, refs.s3PathStyle, "Utiliser des URL path-style (MinIO, R2, Scaleway)"),
        el(
          "div",
          { class: "sync-grid" },
          buildField("Access Key ID", refs.s3AccessKey),
          buildField("Secret Access Key", refs.s3SecretKey),
        ),
        el("span", { class: "field-hint", text: "Clés stockées dans le trousseau du système. Laisse vide pour conserver les clés actuelles." }),
      );
    }

    if (provider === "webdav") {
      refs.webdavUrl = el("input", {
        class: "input",
        type: "url",
        autocomplete: "off",
        value: cfg.url ?? "",
        placeholder: "https://cloud.exemple.fr/remote.php/dav/files/moi/Brain/",
      });
      refs.webdavUser = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.username ?? "",
        placeholder: "Identifiant",
      });
      refs.webdavPassword = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("webdav_password") ? "Enregistrée" : "Mot de passe d'application",
      });

      return el(
        "div",
        { class: "sync-fields" },
        buildField("URL WebDAV", refs.webdavUrl, "Nextcloud, Infomaniak kDrive, OwnCloud ou Koofr."),
        el(
          "div",
          { class: "sync-grid" },
          buildField("Utilisateur", refs.webdavUser),
          buildField("Mot de passe", refs.webdavPassword),
        ),
        el("span", { class: "field-hint", text: "Mot de passe stocké dans le trousseau du système." }),
      );
    }

    if (provider === "google_drive") {
      refs.gdriveFileName = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.file_name ?? "brain-sync.json",
        placeholder: "brain-sync.json",
      });
      refs.gdriveFolderId = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.folder_id ?? "",
        placeholder: "Optionnel (appDataFolder par défaut)",
      });
      refs.gdriveAccessToken = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("gdrive_access_token") ? "Enregistrée" : "ya29...",
      });
      refs.gdriveRefreshToken = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("gdrive_refresh_token") ? "Enregistrée" : "Optionnel",
      });
      refs.gdriveClientId = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("gdrive_client_id") ? "Enregistrée" : "Optionnel",
      });
      refs.gdriveClientSecret = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("gdrive_client_secret") ? "Enregistrée" : "Optionnel",
      });

      return el(
        "div",
        { class: "sync-fields" },
        el(
          "div",
          { class: "sync-grid" },
          buildField("Nom du fichier", refs.gdriveFileName),
          buildField("ID de dossier (optionnel)", refs.gdriveFolderId),
        ),
        buildField("Access Token OAuth", refs.gdriveAccessToken, "Stocké dans le trousseau. Vide = dossier applicatif privé appDataFolder."),
        el(
          "details",
          { class: "sync-advanced" },
          el("summary", { class: "sync-advanced-toggle", text: "Renouvellement automatique (Refresh Token)" }),
          buildField("Refresh Token", refs.gdriveRefreshToken),
          el(
            "div",
            { class: "sync-grid" },
            buildField("Client ID", refs.gdriveClientId),
            buildField("Client Secret", refs.gdriveClientSecret),
          ),
        ),
      );
    }

    return null;
  }

  function renderSettingsDom() {
    const host = syncState.settingsHost;
    if (!host) return;
    const provider = syncState.config.provider || "none";

    const selectEl = el(
      "select",
      {
        id: "sync-provider",
        onchange: (e) => {
          const nextProvider = e.target.value;
          syncState.config = { ...syncState.config, provider: nextProvider };
          syncState.feedback = null;
          renderSettingsDom();
        },
      },
      ...PROVIDERS.map((p) =>
        el("option", {
          value: p.id,
          text: p.label,
          selected: p.id === provider,
        }),
      ),
    );

    const providerField = el(
      "div",
      { class: "field" },
      el("span", { class: "field-label", text: "Synchronisation multi-appareils" }),
      el("label", { class: "select sync-select" }, selectEl, uiIcon("chevron-down")),
    );

    const dynamicFields = renderProviderFields();

    const testBtn = el(
      "button",
      {
        type: "button",
        class: "btn btn-secondary btn-sm",
        disabled: provider === "none" || syncState.testing,
        text: syncState.testing ? "Test en cours…" : "Tester la connexion",
        onclick: testConnection,
      },
    );

    const nowBtn = el(
      "button",
      {
        type: "button",
        class: "btn btn-secondary btn-sm",
        disabled: provider === "none" || syncState.syncing,
        onclick: async () => {
          await saveSettings({ silent: true });
          await syncNow();
          renderSettingsDom();
        },
      },
      uiIcon("refresh-cw"),
      el("span", { text: syncState.syncing ? "Synchronisation…" : "Synchroniser" }),
    );

    const statusLine = el("div", { class: "sync-status-line" });
    if (syncState.feedback) {
      statusLine.append(
        el("span", {
          class: syncState.feedback.ok ? "sync-feedback is-ok" : "sync-feedback is-error",
          text: syncState.feedback.text,
        }),
      );
    } else if (syncState.lastSync?.synced_at) {
      const when = typeof ago === "function" ? ago(syncState.lastSync.synced_at) : "";
      statusLine.append(
        el("span", {
          class: "sync-feedback",
          text: `Dernière synchronisation : ${when}`,
        }),
      );
    }

    host.replaceChildren(
      el("div", { class: "sync-section" },
        providerField,
        dynamicFields,
        provider !== "none"
          ? el("div", { class: "sync-actions" }, testBtn, nowBtn)
          : null,
        statusLine.childNodes.length ? statusLine : null,
      ),
    );
  }

  async function renderSettings(container) {
    const host = container || document.getElementById("sync-settings");
    if (!host) return;
    syncState.settingsHost = host;
    syncState.feedback = null;
    try {
      const res = await invoke("get_sync_config");
      applyConfigPayload(res);
    } catch {
      // Keep default state
    }
    renderSettingsDom();
  }

  async function testConnection() {
    if (syncState.testing) return;
    syncState.testing = true;
    syncState.feedback = null;
    renderSettingsDom();
    try {
      const payload = collectForm();
      const message = await invoke("sync_test", payload);
      syncState.feedback = { ok: true, text: typeof message === "string" && message ? message : "Connexion réussie" };
    } catch (error) {
      syncState.feedback = { ok: false, text: String(error) };
    } finally {
      syncState.testing = false;
      renderSettingsDom();
    }
  }

  async function saveSettings({ silent = false } = {}) {
    if (!syncState.settingsHost) return;
    const payload = collectForm();
    await call("save_sync_config", payload);
    syncState.config = payload.config;
    await refreshStatus();
    if (!silent) {
      syncState.feedback = null;
    }
  }

  /* Sidebar status + Sync execution */

  function updateSidebarIndicator() {
    const btn = document.getElementById("sync-status");
    if (!btn) return;
    if (!syncState.statusBound) {
      syncState.statusBound = true;
      btn.addEventListener("click", () => {
        if ((syncState.config?.provider || "none") === "none") {
          if (typeof openSettings === "function") openSettings();
        } else {
          syncNow();
        }
      });
    }

    const provider = syncState.config?.provider || "none";
    btn.classList.toggle("is-syncing", syncState.syncing);
    btn.classList.toggle("is-configured", provider !== "none");

    const label = syncState.syncing
      ? "Synchronisation…"
      : provider === "none"
        ? "Sync désactivée"
        : syncState.lastSync?.synced_at
          ? `${providerLabel(provider)} · ${typeof ago === "function" ? ago(syncState.lastSync.synced_at) : "synchronisé"}`
          : `Synchroniser (${providerLabel(provider)})`;

    btn.title = provider === "none" ? "Configurer la synchronisation dans les réglages" : "Synchroniser maintenant";
    const iconNode = uiIcon(provider === "none" ? "cloud" : "refresh-cw");
    if (syncState.syncing) iconNode.classList.add("is-spin");
    btn.replaceChildren(iconNode, el("span", { class: "nav-label", text: label }));
  }

  async function refreshStatus() {
    try {
      const res = await invoke("get_sync_config");
      applyConfigPayload(res);
    } catch {
      // Backend may not be configured yet
    }
    updateSidebarIndicator();
  }

  async function syncNow() {
    if (syncState.syncing) return;
    syncState.syncing = true;
    updateSidebarIndicator();

    try {
      const status = await call("sync_now");
      syncState.lastSync = status;
      const merged = Number(status?.items_merged ?? 0);

      await refreshBoards();
      if (state.view === "note" && state.note && merged > 0) {
        await openNote(state.note.id);
      } else if (state.view !== "note") {
        await loadFeed();
      }

      if (merged > 0) {
        toast(`Synchronisé : ${merged} note${merged > 1 ? "s" : ""} fusionnée${merged > 1 ? "s" : ""}`);
      } else {
        toast("Déjà à jour");
      }
      return status;
    } finally {
      syncState.syncing = false;
      updateSidebarIndicator();
    }
  }

  /* Spaced-Repetition Review Strip */

  function renderReviewsDom() {
    const host = syncState.reviewHost;
    if (!host) return;
    const items = syncState.dueItems;
    if (!items.length) {
      host.hidden = true;
      host.replaceChildren();
      return;
    }

    host.hidden = false;
    const header = el(
      "div",
      { class: "review-head" },
      el(
        "button",
        {
          type: "button",
          class: "review-toggle",
          "aria-expanded": String(!syncState.reviewsCollapsed),
          onclick: () => {
            syncState.reviewsCollapsed = !syncState.reviewsCollapsed;
            renderReviewsDom();
          },
        },
        uiIcon(syncState.reviewsCollapsed ? "chevron-right" : "chevron-down"),
        uiIcon("restore"),
        el("span", { class: "review-title", text: "À réviser" }),
        el("span", { class: "review-count tabular", text: String(items.length) }),
      ),
      el("span", { class: "review-subtitle", text: "Rappel actif espacé" }),
    );

    const rows = syncState.reviewsCollapsed
      ? null
      : el(
          "ul",
          { class: "review-list" },
          ...items.map((item) => {
            const row = el(
              "li",
              { class: "review-row" },
              el(
                "button",
                {
                  type: "button",
                  class: "review-note-btn",
                  onclick: () => openNote(item.id),
                },
                el("span", { class: "review-note-title", text: item.title || UNTITLED }),
                item.board_id && boardName(item.board_id)
                  ? el("span", { class: "chip chip-quiet", text: boardName(item.board_id) })
                  : null,
              ),
              el(
                "div",
                { class: "review-actions" },
                el(
                  "button",
                  {
                    type: "button",
                    class: "btn btn-sm review-coach-btn",
                    title: "Lancer une session de rappel actif avec le Coach",
                    onclick: async () => {
                      await openNote(item.id);
                      window.BrainChat?.open({
                        agent: "coach",
                        prompt: "Pose-moi une question de rappel actif sur cette note sans me donner la réponse.",
                      });
                    },
                  },
                  uiIcon("sparkles"),
                  el("span", { text: "Coach" }),
                ),
                el(
                  "div",
                  { class: "review-ratings", role: "group", "aria-label": "Évaluer la mémorisation" },
                  ratingButton(item, "again", "À revoir"),
                  ratingButton(item, "good", "Bien"),
                  ratingButton(item, "easy", "Facile"),
                ),
              ),
            );
            return row;
          }),
        );

    host.replaceChildren(header, rows);
  }

  function ratingButton(item, rating, label) {
    return el("button", {
      type: "button",
      class: `review-rate-btn is-${rating}`,
      text: label,
      onclick: async (event) => {
        const row = event.currentTarget.closest(".review-row");
        if (row) row.classList.add("is-leaving");
        try {
          await call("mark_reviewed", { id: item.id, rating });
          syncState.dueItems = syncState.dueItems.filter((i) => i.id !== item.id);
          setTimeout(() => renderReviewsDom(), 150);
          toast(
            rating === "again"
              ? "Programmée pour demain"
              : rating === "easy"
                ? "Bien ancrée · prochain rappel espacé"
                : "Révision enregistrée",
          );
        } catch {
          if (row) row.classList.remove("is-leaving");
        }
      },
    });
  }

  async function renderReviews(container) {
    const host = container || document.getElementById("review-strip");
    if (!host) return;
    syncState.reviewHost = host;
    try {
      const items = await invoke("due_for_review", { limit: 4 });
      syncState.dueItems = Array.isArray(items) ? items : [];
    } catch {
      syncState.dueItems = [];
    }
    renderReviewsDom();
  }

  window.BrainSync = {
    renderSettings,
    saveSettings,
    syncNow,
    refreshStatus,
    renderReviews,
  };
})();
