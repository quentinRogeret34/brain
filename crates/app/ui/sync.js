(() => {
  const PROVIDERS = [
    { id: "local_folder", label: "Dossier / Cloud", desc: "iCloud, Dropbox, Syncthing", icon: "folder" },
    { id: "github_gist", label: "GitHub privé", desc: "Gist secret · gh CLI", icon: "git-branch" },
    { id: "s3", label: "S3 / R2 / MinIO", desc: "Stockage objet", icon: "hard-drive" },
    { id: "webdav", label: "WebDAV", desc: "Nextcloud, kDrive", icon: "cloud" },
    { id: "google_drive", label: "Google Drive API", desc: "OAuth REST v3", icon: "cloud" },
    { id: "none", label: "Désactivée", desc: "Local uniquement", icon: "lock" },
  ];

  const S3_PRESETS = [
    { label: "Cloudflare R2", endpoint: "https://<account-id>.r2.cloudflarestorage.com", region: "auto", path_style: true },
    { label: "AWS S3", endpoint: "https://s3.eu-west-3.amazonaws.com", region: "eu-west-3", path_style: false },
    { label: "Scaleway", endpoint: "https://s3.fr-par.scw.cloud", region: "fr-par", path_style: true },
    { label: "Backblaze B2", endpoint: "https://s3.eu-central-003.backblazeb2.com", region: "eu-central-003", path_style: true },
    { label: "MinIO local", endpoint: "http://localhost:9000", region: "us-east-1", path_style: true, desktopOnly: true },
  ];

  const WEBDAV_PRESETS = [
    { label: "Nextcloud", url: "https://cloud.exemple.fr/remote.php/dav/files/<user>/Brain/" },
    { label: "Infomaniak kDrive", url: "https://connect.drive.infomaniak.com/Brain/" },
    { label: "Koofr", url: "https://app.koofr.net/dav/Koofr/Brain/" },
  ];

  const EXTRA_ICONS = {
    "refresh-cw": [
      ["path", { d: "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" }],
      ["path", { d: "M21 3v5h-5" }],
      ["path", { d: "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" }],
      ["path", { d: "M8 16H3v5" }],
    ],
    cloud: [["path", { d: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" }]],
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
    autoSync: true,
    detected: [],
    googleBuiltin: false,
    stats: { notes: 0, boards: 0, reminders: 0 },
    syncing: false,
    testing: false,
    activatingId: null,
    feedback: null, // { ok: boolean, text: string }
    settingsHost: null,
    formRefs: {},
    statusBound: false,
    autoTimer: null,
    periodicTimer: null,
    reviewsCollapsed: null,
    dueItems: [],
    reviewHost: null,
  };

  function providerLabel(id) {
    if (id === "local_folder") {
      const p = syncState.config?.path || "";
      if (p.includes("com~apple~CloudDocs")) return "iCloud Drive";
      if (p.includes("Dropbox")) return "Dropbox";
      if (p.includes("GoogleDrive")) return "Google Drive (Bureau)";
      if (p.includes("OneDrive")) return "OneDrive";
      return "Dossier local";
    }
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
    if (typeof res.auto_sync === "boolean") syncState.autoSync = res.auto_sync;
    if (res.last_sync) syncState.lastSync = res.last_sync;
    else if (res.synced_at) syncState.lastSync = { synced_at: res.synced_at, ok: true };
  }

  function emptySecrets() {
    return {
      s3_access_key: null,
      s3_secret_key: null,
      webdav_password: null,
      gdrive_access_token: null,
      gdrive_refresh_token: null,
      gdrive_client_id: null,
      gdrive_client_secret: null,
      github_token: null,
    };
  }

  /* Collect form values into { config, secrets } */

  function collectForm() {
    const provider = syncState.config.provider || "none";
    const r = syncState.formRefs;
    const secrets = emptySecrets();
    const optVal = (input) => {
      const v = input?.value?.trim();
      return v ? v : null;
    };

    if (provider === "local_folder") {
      return {
        config: {
          provider: "local_folder",
          path: r.localPath?.value?.trim() || syncState.config.path || "",
        },
        secrets,
      };
    }

    if (provider === "github_gist") {
      secrets.github_token = optVal(r.githubToken);
      return {
        config: {
          provider: "github_gist",
          gist_id: optVal(r.githubGistId),
          file_name: r.githubFileName?.value?.trim() || syncState.config.file_name || "brain-sync.json",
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

  /* 1-click activation for detected targets */

  async function activateDetectedTarget(target) {
    if (syncState.activatingId) return;
    syncState.activatingId = target.id;
    syncState.feedback = null;
    renderSettingsDom();

    try {
      const config =
        target.provider === "github_gist"
          ? { provider: "github_gist", gist_id: null, file_name: "brain-sync.json" }
          : { provider: "local_folder", path: target.path };
      await call("save_sync_config", { config, secrets: emptySecrets() });
      syncState.config = config;
      const msg = await invoke("sync_test", { config, secrets: emptySecrets() });
      const status = await syncNow({ silent: true });
      syncState.feedback = {
        ok: true,
        text: status?.message ? `${target.label} activé · ${status.message}` : `${target.label} activé · ${msg}`,
      };
      toast(`${target.label} connecté et synchronisé`);
      startAutoSyncLoops();
    } catch (err) {
      syncState.feedback = { ok: false, text: String(err) };
    } finally {
      syncState.activatingId = null;
      await refreshStatus();
      renderSettingsDom();
    }
  }

  function googleReady() {
    return syncState.googleBuiltin || (hasSecret("gdrive_client_id") && hasSecret("gdrive_client_secret"));
  }

  async function connectGoogle({ clientId = null, clientSecret = null } = {}) {
    if (syncState.activatingId) return;
    syncState.activatingId = "google_drive";
    syncState.feedback = { ok: true, text: "Termine la connexion dans ton navigateur…" };
    renderSettingsDom();

    try {
      await invoke("google_drive_connect", { clientId, clientSecret });
      applyConfigPayload(await invoke("get_sync_config"));
      const status = await syncNow({ silent: true });
      syncState.feedback = {
        ok: true,
        text: status?.message ? `Google Drive connecté · ${status.message}` : "Google Drive connecté",
      };
      toast("Google Drive connecté et synchronisé");
      startAutoSyncLoops();
    } catch (err) {
      syncState.feedback = { ok: false, text: String(err) };
    } finally {
      syncState.activatingId = null;
      await refreshStatus();
      renderSettingsDom();
    }
  }

  function isTargetActive(target) {
    if (target.provider === "github_gist") return syncState.config.provider === "github_gist";
    if (target.provider === "local_folder") {
      return syncState.config.provider === "local_folder" && (syncState.config.path || "").trim() === (target.path || "").trim();
    }
    return false;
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
        text: "Tes notes et rappels restent uniquement sur cet appareil. Choisis un mode ci-dessus pour activer la synchronisation.",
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
      const browseBtn = el(
        "button",
        {
          type: "button",
          class: "btn btn-secondary btn-sm",
          onclick: async () => {
            try {
              const picked = await invoke("pick_sync_folder");
              if (picked) {
                refs.localPath.value = picked;
                syncState.config = { provider: "local_folder", path: picked };
                syncState.feedback = null;
              }
            } catch (err) {
              toast(String(err), { error: true });
            }
          },
        },
        uiIcon("folder"),
        el("span", { text: "Parcourir…" }),
      );
      const revealBtn = el(
        "button",
        {
          type: "button",
          class: "btn btn-secondary btn-sm",
          title: "Ouvrir ce dossier dans le Finder",
          onclick: async () => {
            const p = refs.localPath.value.trim();
            if (!p) return toast("Indique d'abord un dossier", { error: true });
            try {
              await invoke("reveal_sync_folder", { path: p });
            } catch (err) {
              toast(String(err), { error: true });
            }
          },
        },
        uiIcon("external-link"),
        el("span", { text: "Finder" }),
      );
      return el(
        "div",
        { class: "sync-fields" },
        el(
          "div",
          { class: "field" },
          el("span", { class: "field-label", text: "Dossier synchronisé" }),
          el("div", { class: "sync-path-row" }, refs.localPath, browseBtn, revealBtn),
          el("span", {
            class: "field-hint",
            text: "Brain écrit brain-sync.json dans ce dossier. iCloud, Dropbox, Google Drive ou Syncthing s'occupe du transport.",
          }),
        ),
      );
    }

    if (provider === "github_gist") {
      const ghDetected = syncState.detected.some((t) => t.id === "github_gist");
      refs.githubFileName = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.file_name ?? "brain-sync.json",
        placeholder: "brain-sync.json",
      });
      refs.githubGistId = el("input", {
        class: "input",
        type: "text",
        autocomplete: "off",
        value: cfg.gist_id ?? "",
        placeholder: "Détecté ou créé automatiquement",
      });
      refs.githubToken = el("input", {
        class: "input",
        type: "password",
        autocomplete: "off",
        placeholder: hasSecret("github_token")
          ? "Token enregistré"
          : ghDetected
            ? "Optionnel (gh CLI déjà connecté)"
            : "ghp_... (scope gist)",
      });

      return el(
        "div",
        { class: "sync-fields" },
        el(
          "div",
          { class: ghDetected ? "sync-auth-pill is-ready" : "sync-auth-pill" },
          uiIcon(ghDetected ? "check-circle" : "git-branch"),
          el("span", {
            text: ghDetected
              ? "gh CLI détecté et authentifié — aucune clé à saisir, ton Gist reste strictement privé."
              : "Connecte-toi via `gh auth login` dans le terminal ou renseigne un Personal Access Token (scope gist).",
          }),
        ),
        el(
          "details",
          { class: "sync-advanced" },
          el("summary", { class: "sync-advanced-toggle", text: "Options avancées (Gist ID, token manuel)" }),
          el("div", { class: "sync-grid" }, buildField("Nom du fichier", refs.githubFileName), buildField("Gist ID (optionnel)", refs.githubGistId)),
          buildField("Personal Access Token (optionnel)", refs.githubToken, "Stocké dans le trousseau."),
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

      const presetBar = el(
        "div",
        { class: "sync-presets" },
        el("span", { class: "sync-presets-label", text: "Pré-remplir :" }),
        ...S3_PRESETS.filter((p) => !p.desktopOnly || !state.platform?.mobile).map((p) =>
          el("button", {
            type: "button",
            class: "sync-preset-chip",
            text: p.label,
            onclick: () => {
              refs.s3Endpoint.value = p.endpoint;
              refs.s3Region.value = p.region;
              refs.s3PathStyle.checked = p.path_style;
              refs.s3Bucket.focus();
            },
          }),
        ),
      );

      return el(
        "div",
        { class: "sync-fields" },
        presetBar,
        buildField("Endpoint S3", refs.s3Endpoint),
        el("div", { class: "sync-grid" }, buildField("Région", refs.s3Region), buildField("Bucket", refs.s3Bucket)),
        el("div", { class: "sync-grid" }, buildField("Access Key ID", refs.s3AccessKey), buildField("Secret Access Key", refs.s3SecretKey)),
        el(
          "details",
          { class: "sync-advanced" },
          el("summary", { class: "sync-advanced-toggle", text: "Options avancées (clé fichier, path-style)" }),
          buildField("Clé du fichier", refs.s3Key),
          el("label", { class: "check-label sync-check" }, refs.s3PathStyle, "Utiliser des URL path-style (MinIO, R2, Scaleway)"),
        ),
        el("span", { class: "field-hint", text: "Clés stockées dans le trousseau. Laisse vide pour conserver les clés actuelles." }),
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

      const presetBar = el(
        "div",
        { class: "sync-presets" },
        el("span", { class: "sync-presets-label", text: "Modèle :" }),
        ...WEBDAV_PRESETS.map((p) =>
          el("button", {
            type: "button",
            class: "sync-preset-chip",
            text: p.label,
            onclick: () => {
              refs.webdavUrl.value = p.url;
              refs.webdavUrl.focus();
            },
          }),
        ),
      );

      return el(
        "div",
        { class: "sync-fields" },
        presetBar,
        buildField("URL WebDAV", refs.webdavUrl),
        el("div", { class: "sync-grid" }, buildField("Utilisateur", refs.webdavUser), buildField("Mot de passe", refs.webdavPassword)),
        el("span", { class: "field-hint", text: "Mot de passe stocké dans le trousseau." }),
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

      const connected = hasSecret("gdrive_refresh_token");
      const busy = syncState.activatingId === "google_drive";
      const connectBtn = el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm",
          disabled: Boolean(syncState.activatingId),
          onclick: () =>
            connectGoogle({
              clientId: refs.gdriveClientId.value.trim() || null,
              clientSecret: refs.gdriveClientSecret.value.trim() || null,
            }),
        },
        uiIcon("cloud"),
        el("span", { text: busy ? "Connexion…" : connected ? "Reconnecter Google" : "Se connecter avec Google" }),
      );
      const clientFields = el(
        "div",
        { class: "sync-grid" },
        buildField("Client ID", refs.gdriveClientId),
        buildField("Client Secret", refs.gdriveClientSecret),
      );

      return el(
        "div",
        { class: "sync-fields" },
        el(
          "div",
          { class: connected ? "sync-auth-pill is-ready" : "sync-auth-pill" },
          uiIcon(connected ? "check-circle" : "cloud"),
          el("span", {
            text: connected
              ? "Compte Google connecté. Le jeton se renouvelle tout seul."
              : "Brain ouvre ton navigateur, tu autorises l'accès, c'est tout.",
          }),
        ),
        syncState.googleBuiltin
          ? null
          : el("span", { class: "field-hint", text: "Une seule fois : colle l'ID client et le secret de ton projet Google Cloud (fichier JSON téléchargé)." }),
        syncState.googleBuiltin ? null : clientFields,
        el("div", { class: "sync-backup-actions" }, connectBtn),
        el(
          "details",
          { class: "sync-advanced" },
          el("summary", { class: "sync-advanced-toggle", text: "Dossier, fichier et jetons manuels" }),
          el("div", { class: "sync-grid" }, buildField("Nom du fichier", refs.gdriveFileName), buildField("ID de dossier (optionnel)", refs.gdriveFolderId)),
          buildField("Access Token OAuth", refs.gdriveAccessToken),
          buildField("Refresh Token", refs.gdriveRefreshToken),
          syncState.googleBuiltin ? clientFields : null,
        ),
      );
    }

    return null;
  }

  function renderHeroCard() {
    const provider = syncState.config.provider || "none";
    const configured = provider !== "none";
    const when = syncState.lastSync?.synced_at && typeof ago === "function" ? ago(syncState.lastSync.synced_at) : null;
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
              await saveSettings({ silent: true });
              await syncNow();
              renderSettingsDom();
            },
          },
          uiIcon("refresh-cw"),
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
            uiIcon("external-link"),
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
          el("span", { class: "sync-hero-title", text: configured ? providerLabel(provider) : "Stockage local uniquement" }),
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
        el("span", { class: "sync-quick-name" }, uiIcon("cloud"), "Google Drive"),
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
              el("span", { class: "sync-quick-name" }, uiIcon(t.provider === "github_gist" ? "git-branch" : "cloud"), t.label),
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
    const list = mobile ? PROVIDERS.filter((p) => !["local_folder", "github_gist"].includes(p.id)) : PROVIDERS;
    return el(
      "div",
      { class: "sync-provider-grid", role: "radiogroup", "aria-label": "Mode de synchronisation" },
      ...list.map((p) => {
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
          el("div", { class: "sync-provider-head" }, uiIcon(p.icon), el("span", { class: "sync-provider-name", text: p.label })),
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

    const exportBtn = el(
      "button",
      {
        type: "button",
        class: "btn btn-secondary btn-sm",
        onclick: async () => {
          try {
            if (state.platform?.mobile) {
              const json = await invoke("export_sync_snapshot_json");
              const fileName = `brain-backup-${new Date().toISOString().slice(0, 10)}.json`;
              const file = new File([json], fileName, { type: "application/json" });
              if (navigator.canShare && navigator.canShare({ files: [file] })) {
                await navigator.share({ files: [file], title: fileName });
                toast("Sauvegarde partagée");
                return;
              }
              const bytes = Array.from(new TextEncoder().encode(json));
              await invoke("save_export", { name: fileName, bytes });
              toast(`Sauvegarde enregistrée (${fileName})`);
              return;
            }
            const path = await invoke("export_sync_backup");
            if (path) toast("Sauvegarde exportée");
          } catch (err) {
            if (err?.name === "AbortError") return;
            toast(`Export impossible : ${err}`, { error: true });
          }
        },
      },
      uiIcon("download"),
      el("span", { text: "Exporter .json" }),
    );

    const importBtn = el(
      "button",
      {
        type: "button",
        class: "btn btn-secondary btn-sm",
        onclick: async () => {
          try {
            if (state.platform?.mobile) {
              const picker = document.createElement("input");
              picker.type = "file";
              picker.accept = ".json,application/json";
              picker.onchange = async () => {
                const file = picker.files?.[0];
                if (!file) return;
                try {
                  const json = await file.text();
                  const res = await invoke("import_sync_snapshot_json", { json });
                  const total = (res.items_merged || 0) + (res.boards_merged || 0) + (res.drawings_merged || 0);
                  await refreshBoards();
                  if (state.view !== "note") await loadFeed();
                  await window.BrainReminders?.refresh?.();
                  toast(total > 0 ? `Sauvegarde fusionnée : ${total} élément${total > 1 ? "s" : ""}` : "Sauvegarde déjà à jour");
                } catch (err) {
                  toast(`Import impossible : ${err}`, { error: true });
                }
              };
              picker.click();
              return;
            }
            const res = await invoke("import_sync_backup");
            if (!res) return;
            const total = (res.items_merged || 0) + (res.boards_merged || 0) + (res.drawings_merged || 0);
            await refreshBoards();
            if (state.view !== "note") await loadFeed();
            await window.BrainReminders?.refresh?.();
            toast(total > 0 ? `Sauvegarde fusionnée : ${total} élément${total > 1 ? "s" : ""}` : "Sauvegarde déjà à jour");
          } catch (err) {
            toast(`Import impossible : ${err}`, { error: true });
          }
        },
      },
      uiIcon("upload"),
      el("span", { text: "Importer .json" }),
    );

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
        el("div", { class: "sync-backup-actions" }, exportBtn, importBtn),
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
            uiIcon("copy"),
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
              await refreshStatus();
              renderSettingsDom();
            },
          },
          uiIcon("cloud"),
          el("span", { text: "Coller la connexion" }),
        ),
      ),
    );
  }

  function renderSettingsDom() {
    const host = syncState.settingsHost;
    if (!host) return;

    const feedbackNode = syncState.feedback
      ? el(
          "div",
          { class: syncState.feedback.ok ? "sync-banner is-ok" : "sync-banner is-error" },
          uiIcon(syncState.feedback.ok ? "check-circle" : "x"),
          el("span", { text: syncState.feedback.text }),
        )
      : null;

    const dynamicFields = renderProviderFields();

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
          dynamicFields,
        ),
        renderAutomationAndBackup(),
      ),
    );
  }

  async function renderSettings(container) {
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

  async function saveSettings({ silent = false } = {}) {
    if (!syncState.settingsHost) return;
    const { config, secrets } = collectForm();
    await call("save_sync_config", { config, secrets });
    syncState.config = config;
    await refreshStatus();
    if (syncState.autoSync && config.provider !== "none") startAutoSyncLoops();
    if (!silent) {
      updateSidebarIndicator();
    }
  }

  /* Sidebar status indicator & auto-sync */

  function updateSidebarIndicator() {
    const btn = document.getElementById("sync-status");
    if (!btn) return;
    if (!syncState.statusBound) {
      syncState.statusBound = true;
      btn.addEventListener("click", () => {
        if ((syncState.config?.provider || "none") === "none") {
          if (typeof openSettings === "function") openSettings("sync");
        } else {
          syncNow();
        }
      });
    }

    const provider = syncState.config?.provider || "none";
    btn.classList.toggle("is-syncing", syncState.syncing);
    btn.classList.toggle("is-configured", provider !== "none");

    const labelEl = btn.querySelector(".nav-label");
    if (labelEl) {
      labelEl.textContent = syncState.syncing
        ? "Sync…"
        : provider === "none"
          ? "Sync"
          : providerLabel(provider);
    }

    const iconEl = btn.querySelector(".icon");
    if (iconEl) iconEl.classList.toggle("is-spin", syncState.syncing);

    const lastWhen = syncState.lastSync?.synced_at && typeof ago === "function" ? ago(syncState.lastSync.synced_at) : null;
    btn.title =
      provider === "none"
        ? "Configurer la synchronisation"
        : lastWhen
          ? `${providerLabel(provider)} · dernière synchro ${lastWhen} (cliquer pour synchroniser)`
          : `${providerLabel(provider)} · cliquer pour synchroniser`;
  }

  function stopAutoSyncLoops() {
    if (syncState.autoTimer) clearTimeout(syncState.autoTimer);
    if (syncState.periodicTimer) clearInterval(syncState.periodicTimer);
    syncState.autoTimer = null;
    syncState.periodicTimer = null;
  }

  function startAutoSyncLoops() {
    stopAutoSyncLoops();
    const provider = syncState.config?.provider || "none";
    if (!syncState.autoSync || provider === "none") return;
    syncState.periodicTimer = setInterval(() => {
      if (syncState.autoSync && (syncState.config?.provider || "none") !== "none") {
        syncNow({ silent: true }).catch(() => {});
      }
    }, 5 * 60_000);
  }

  function scheduleAutoSync() {
    const provider = syncState.config?.provider || "none";
    if (!syncState.autoSync || provider === "none") return;
    clearTimeout(syncState.autoTimer);
    syncState.autoTimer = setTimeout(() => {
      syncNow({ silent: true }).catch(() => {});
    }, 20_000);
  }

  async function refreshStatus() {
    try {
      const res = await invoke("get_sync_config");
      applyConfigPayload(res);
    } catch {
      syncState.config = { provider: "none" };
    }
    updateSidebarIndicator();
    if (syncState.autoSync && (syncState.config?.provider || "none") !== "none") {
      if (!syncState.periodicTimer) {
        startAutoSyncLoops();
        setTimeout(() => syncNow({ silent: true }).catch(() => {}), 8_000);
      }
    }
  }

  async function syncNow({ silent = false } = {}) {
    if (syncState.syncing) return null;
    syncState.syncing = true;
    updateSidebarIndicator();

    try {
      const status = await invoke("sync_now");
      syncState.lastSync = status;
      const merged = Number(status?.items_merged ?? 0);

      if (merged > 0 || !silent) {
        await refreshBoards();
        if (state.view === "note" && state.note && !state.allItems.some((item) => item.id === state.note.id)) {
          const gone = state.note.id;
          state.note = null;
          state.tabs = state.tabs.filter((id) => id !== gone);
          state.tabIndex = Math.max(0, Math.min(state.tabIndex, state.tabs.length - 1));
          await back();
        } else if (state.view === "note" && state.note && merged > 0) {
          await openNote(state.note.id);
        } else if (state.view !== "note" && merged > 0) {
          await loadFeed();
        }
        await window.BrainReminders?.refresh?.();
      }

      if (merged > 0) {
        toast(`Synchronisé : ${merged} élément${merged > 1 ? "s" : ""} fusionné${merged > 1 ? "s" : ""}`);
      } else if (!silent) {
        toast("Déjà à jour");
      }
      return status;
    } catch (err) {
      if (!silent) toast(`Sync impossible : ${err}`, { error: true });
      throw err;
    } finally {
      syncState.syncing = false;
      updateSidebarIndicator();
    }
  }

  /* Spaced-Repetition Review Strip */

  function renderReviewsDom() {
    const host = syncState.reviewHost;
    if (!host) return;
    // Open, the list would push the notes below the fold.
    syncState.reviewsCollapsed ??= true;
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
                el(
                  "button",
                  {
                    type: "button",
                    class: "icon-btn icon-btn-sm",
                    title: "Retirer des révisions",
                    "aria-label": `Retirer ${item.title || UNTITLED} des révisions`,
                    onclick: async () => {
                      await call("set_review", { id: item.id, enabled: false });
                      syncState.dueItems = syncState.dueItems.filter((i) => i.id !== item.id);
                      renderReviewsDom();
                      toast("Retirée des révisions");
                    },
                  },
                  uiIcon("x"),
                ),
              ),
            );
            return row;
          }),
        );

    host.replaceChildren(...[header, rows].filter(Boolean));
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
    scheduleAutoSync,
    renderReviews,
  };
})();
