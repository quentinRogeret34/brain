import { el, icon } from "../../core/dom.js";
import { connectGoogle } from "../connect.js";
import { advanced, labeled, secretInput, textInput, textOf } from "../fields.js";
import { hasSecret, syncState } from "../state.js";

let fileName = null;
let folderId = null;
let accessToken = null;
let refreshToken = null;
let clientId = null;
let clientSecret = null;

export const googleDrive = {
  id: "google_drive",
  label: "Google Drive API",
  desc: "OAuth REST v3",
  icon: "cloud",

  render(config) {
    fileName = textInput(config.file_name ?? "brain-sync.json", "brain-sync.json");
    folderId = textInput(config.folder_id ?? "", "Optionnel (appDataFolder par défaut)");
    accessToken = secretInput("gdrive_access_token", "ya29...");
    refreshToken = secretInput("gdrive_refresh_token", "Optionnel");
    clientId = secretInput("gdrive_client_id", "Optionnel");
    clientSecret = secretInput("gdrive_client_secret", "Optionnel");

    const connected = hasSecret("gdrive_refresh_token");
    const busy = syncState.activatingId === "google_drive";
    const connect = () => connectGoogle({ clientId: textOf(clientId, null), clientSecret: textOf(clientSecret, null) });
    const clientFields = el("div", { class: "sync-grid" }, labeled("Client ID", clientId), labeled("Client Secret", clientSecret));
    return el(
      "div",
      { class: "sync-fields" },
      el(
        "div",
        { class: connected ? "sync-auth-pill is-ready" : "sync-auth-pill" },
        icon(connected ? "check-circle" : "cloud"),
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
      el(
        "div",
        { class: "sync-backup-actions" },
        el(
          "button",
          { type: "button", class: "btn btn-primary btn-sm", disabled: Boolean(syncState.activatingId), onclick: connect },
          icon("cloud"),
          el("span", { text: busy ? "Connexion…" : connected ? "Reconnecter Google" : "Se connecter avec Google" }),
        ),
      ),
      advanced(
        "Dossier, fichier et jetons manuels",
        el("div", { class: "sync-grid" }, labeled("Nom du fichier", fileName), labeled("ID de dossier (optionnel)", folderId)),
        labeled("Access Token OAuth", accessToken),
        labeled("Refresh Token", refreshToken),
        syncState.googleBuiltin ? clientFields : null,
      ),
    );
  },

  collect: () => ({
    config: { file_name: textOf(fileName, "brain-sync.json"), folder_id: textOf(folderId, null) },
    secrets: {
      gdrive_access_token: textOf(accessToken, null),
      gdrive_refresh_token: textOf(refreshToken, null),
      gdrive_client_id: textOf(clientId, null),
      gdrive_client_secret: textOf(clientSecret, null),
    },
  }),
};
