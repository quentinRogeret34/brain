import { invoke } from "../core/backend.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { flushSave } from "../note/save.js";
import { refreshReminders } from "../reminders/reminders.js";
import { onExternalChange } from "../shell/external-changes.js";
import { back } from "../shell/navigation.js";
import { refreshBoards } from "../shell/sidebar.js";
import { applyConfigPayload, syncState } from "./state.js";

export function stopAutoSyncLoops() {
  if (syncState.autoTimer) clearTimeout(syncState.autoTimer);
  if (syncState.periodicTimer) clearInterval(syncState.periodicTimer);
  syncState.autoTimer = null;
  syncState.periodicTimer = null;
}

export function startAutoSyncLoops() {
  stopAutoSyncLoops();
  const provider = syncState.config?.provider || "none";
  if (!syncState.autoSync || provider === "none") return;
  syncState.periodicTimer = setInterval(() => {
    if (syncState.autoSync && (syncState.config?.provider || "none") !== "none") {
      syncNow({ silent: true }).catch(() => {});
    }
  }, 5 * 60_000);
}

export function scheduleAutoSync() {
  const provider = syncState.config?.provider || "none";
  if (!syncState.autoSync || provider === "none") return;
  clearTimeout(syncState.autoTimer);
  syncState.autoTimer = setTimeout(() => {
    syncNow({ silent: true }).catch(() => {});
  }, 20_000);
}

/** iOS stops the timers of an app in the background: a sync that is waiting has to leave before. */
export function syncPending() {
  if (syncState.autoTimer) syncNow({ silent: true }).catch(() => {});
}

export async function refreshSyncStatus() {
  try {
    const res = await invoke("get_sync_config");
    applyConfigPayload(res);
  } catch {
    syncState.config = { provider: "none" };
  }
  if (syncState.autoSync && (syncState.config?.provider || "none") !== "none") {
    if (!syncState.periodicTimer) {
      startAutoSyncLoops();
      setTimeout(() => syncNow({ silent: true }).catch(() => {}), 8_000);
    }
  }
}

export async function syncNow({ silent = false } = {}) {
  if (syncState.syncing) return null;
  syncState.syncing = true;
  clearTimeout(syncState.autoTimer);
  syncState.autoTimer = null;

  try {
    await flushSave();
    const status = await invoke("sync_now");
    syncState.lastSync = status;
    const merged = Number(status?.items_merged ?? 0);

    if (merged > 0 || !silent) {
      if (merged > 0) await onExternalChange();
      else await refreshBoards();
      if (state.view === "note" && state.note && !state.allItems.some((item) => item.id === state.note.id)) {
        const gone = state.note.id;
        state.note = null;
        state.tabs = state.tabs.filter((id) => id !== gone);
        state.tabIndex = Math.max(0, Math.min(state.tabIndex, state.tabs.length - 1));
        await back();
      }
      await refreshReminders();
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
  }
}

export function bindSync() {
  document.addEventListener("visibilitychange", () => {
    if (document.hidden || !syncState.autoSync || (syncState.config?.provider || "none") === "none") return;
    if (Date.now() - (syncState.lastSync?.synced_at ?? 0) > 60_000) syncNow({ silent: true }).catch(() => {});
  });
}
