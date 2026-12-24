import { invoke } from "../../core/backend.js";
import { el, icon } from "../../core/dom.js";
import { toast } from "../../core/toast.js";
import { textInput, textOf } from "../fields.js";
import { syncState } from "../state.js";

let path = null;

export const localFolder = {
  id: "local_folder",
  label: "Dossier / Cloud",
  desc: "iCloud, Dropbox, Syncthing",
  icon: "folder",
  desktopOnly: true,

  render(config) {
    path = textInput(config.path ?? "", "~/Library/Mobile Documents/com~apple~CloudDocs/Brain");
    const browse = async () => {
      try {
        const picked = await invoke("pick_sync_folder");
        if (!picked) return;
        path.value = picked;
        syncState.config = { provider: "local_folder", path: picked };
        syncState.feedback = null;
      } catch (err) {
        toast(String(err), { error: true });
      }
    };
    const reveal = async () => {
      const folder = textOf(path);
      if (!folder) return toast("Indique d'abord un dossier", { error: true });
      try {
        await invoke("reveal_sync_folder", { path: folder });
      } catch (err) {
        toast(String(err), { error: true });
      }
    };
    return el(
      "div",
      { class: "sync-fields" },
      el(
        "div",
        { class: "field" },
        el("span", { class: "field-label", text: "Dossier synchronisé" }),
        el(
          "div",
          { class: "sync-path-row" },
          path,
          el("button", { type: "button", class: "btn btn-secondary btn-sm", onclick: browse }, icon("folder"), el("span", { text: "Parcourir…" })),
          el(
            "button",
            { type: "button", class: "btn btn-secondary btn-sm", title: "Ouvrir ce dossier dans le Finder", onclick: reveal },
            icon("external-link"),
            el("span", { text: "Finder" }),
          ),
        ),
        el("span", {
          class: "field-hint",
          text: "Brain écrit brain-sync.json dans ce dossier. iCloud, Dropbox, Google Drive ou Syncthing s'occupe du transport.",
        }),
      ),
    );
  },

  collect: (config) => ({ config: { path: textOf(path, config.path || "") } }),
};
