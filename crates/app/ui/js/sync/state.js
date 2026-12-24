export const syncState = {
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
  autoTimer: null,
  periodicTimer: null,
};

export function hasSecret(key) {
  if (typeof syncState.hasSecrets === "boolean") return syncState.hasSecrets;
  if (syncState.hasSecrets && typeof syncState.hasSecrets === "object") {
    return Boolean(syncState.hasSecrets[key] ?? syncState.hasSecrets.has_secret);
  }
  return false;
}

export function applyConfigPayload(res) {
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
