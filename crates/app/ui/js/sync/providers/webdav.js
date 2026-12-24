import { el } from "../../core/dom.js";
import { labeled, presetBar, secretInput, textInput, textOf } from "../fields.js";

const PRESETS = [
  { label: "Nextcloud", url: "https://cloud.exemple.fr/remote.php/dav/files/<user>/Brain/" },
  { label: "Infomaniak kDrive", url: "https://connect.drive.infomaniak.com/Brain/" },
  { label: "Koofr", url: "https://app.koofr.net/dav/Koofr/Brain/" },
];

let url = null;
let username = null;
let password = null;

export const webdav = {
  id: "webdav",
  label: "WebDAV",
  desc: "Nextcloud, kDrive",
  icon: "cloud",

  render(config) {
    url = textInput(config.url ?? "", "https://cloud.exemple.fr/remote.php/dav/files/moi/Brain/", "url");
    username = textInput(config.username ?? "", "Identifiant");
    password = secretInput("webdav_password", "Mot de passe d'application");
    return el(
      "div",
      { class: "sync-fields" },
      presetBar("Modèle :", PRESETS, (preset) => {
        url.value = preset.url;
        url.focus();
      }),
      labeled("URL WebDAV", url),
      el("div", { class: "sync-grid" }, labeled("Utilisateur", username), labeled("Mot de passe", password)),
      el("span", { class: "field-hint", text: "Mot de passe stocké dans le trousseau." }),
    );
  },

  collect: () => ({
    config: { url: textOf(url), username: textOf(username) },
    secrets: { webdav_password: textOf(password, null) },
  }),
};
