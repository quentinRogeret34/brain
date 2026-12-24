import { call, invoke } from "../core/backend.js";
import { toast } from "../core/toast.js";
import { refreshSyncStatus, startAutoSyncLoops, syncNow } from "./engine.js";
import { emptySecrets } from "./providers/index.js";
import { renderSettingsDom } from "./settings.js";
import { applyConfigPayload, hasSecret, syncState } from "./state.js";

export async function activateDetectedTarget(target) {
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
    await refreshSyncStatus();
    renderSettingsDom();
  }
}

export function googleReady() {
  return syncState.googleBuiltin || (hasSecret("gdrive_client_id") && hasSecret("gdrive_client_secret"));
}

export async function connectGoogle({ clientId = null, clientSecret = null } = {}) {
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
    await refreshSyncStatus();
    renderSettingsDom();
  }
}

export function isTargetActive(target) {
  if (target.provider === "github_gist") return syncState.config.provider === "github_gist";
  if (target.provider === "local_folder") {
    return syncState.config.provider === "local_folder" && (syncState.config.path || "").trim() === (target.path || "").trim();
  }
  return false;
}
