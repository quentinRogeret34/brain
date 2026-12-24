import { invoke } from "../core/backend.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { updateFeed } from "../feed/feed.js";
import { refreshReminders } from "../reminders/reminders.js";
import { refreshBoards } from "../shell/sidebar.js";

export async function exportBackup() {
  try {
    if (state.platform?.mobile) return await shareBackup();
    if (await invoke("export_sync_backup")) toast("Sauvegarde exportée");
  } catch (err) {
    if (err?.name === "AbortError") return;
    toast(`Export impossible : ${err}`, { error: true });
  }
}

async function shareBackup() {
  const json = await invoke("export_sync_snapshot_json");
  const name = `brain-backup-${new Date().toISOString().slice(0, 10)}.json`;
  const file = new File([json], name, { type: "application/json" });
  if (navigator.canShare?.({ files: [file] })) {
    await navigator.share({ files: [file], title: name });
    toast("Sauvegarde partagée");
    return;
  }
  await invoke("save_export", { name, bytes: Array.from(new TextEncoder().encode(json)) });
  toast(`Sauvegarde enregistrée (${name})`);
}

export async function importBackup() {
  if (!state.platform?.mobile) return showMerged(() => invoke("import_sync_backup"));
  const picker = document.createElement("input");
  picker.type = "file";
  picker.accept = ".json,application/json";
  picker.onchange = () => {
    const file = picker.files?.[0];
    if (file) showMerged(async () => invoke("import_sync_snapshot_json", { json: await file.text() }));
  };
  picker.click();
}

async function showMerged(merge) {
  try {
    const report = await merge();
    if (!report) return;
    const total = (report.items_merged || 0) + (report.boards_merged || 0) + (report.drawings_merged || 0);
    await refreshBoards();
    if (state.view !== "note") updateFeed();
    await refreshReminders();
    toast(total > 0 ? `Sauvegarde fusionnée : ${total} élément${total > 1 ? "s" : ""}` : "Sauvegarde déjà à jour");
  } catch (err) {
    toast(`Import impossible : ${err}`, { error: true });
  }
}
