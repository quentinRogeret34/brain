import { invoke } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { toast } from "../core/toast.js";

async function installUpdate(version) {
  toast(`Téléchargement de Brain ${version}...`, { icon: "download", sticky: true });
  try {
    await invoke("install_update");
  } catch (error) {
    toast(`Mise à jour impossible : ${error}`, { error: true });
  }
}

export async function checkUpdate({ manual = false } = {}) {
  const hint = $("#update-hint");
  try {
    const update = await invoke("check_update");
    if (update) {
      if (hint) hint.textContent = `Brain ${update.version} disponible (installée : ${update.current}).`;
      toast(`Brain ${update.version} est disponible`, {
        icon: "download",
        action: "Mettre à jour",
        onAction: () => installUpdate(update.version),
        sticky: true,
      });
    } else if (manual) {
      if (hint) hint.textContent = "Brain est à jour.";
      toast("Brain est à jour");
    }
  } catch (error) {
    if (manual) toast(`Vérification impossible : ${error}`, { error: true });
  }
}

export function bindUpdates() {
  $("#check-update").addEventListener("click", () => checkUpdate({ manual: true }));
}
