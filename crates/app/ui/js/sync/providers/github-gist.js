import { el, icon } from "../../core/dom.js";
import { advanced, labeled, secretInput, textInput, textOf } from "../fields.js";
import { syncState } from "../state.js";

let fileName = null;
let gistId = null;
let token = null;

export const githubGist = {
  id: "github_gist",
  label: "GitHub privé",
  desc: "Gist secret · gh CLI",
  icon: "git-branch",
  desktopOnly: true,

  render(config) {
    const detected = syncState.detected.some((target) => target.id === "github_gist");
    fileName = textInput(config.file_name ?? "brain-sync.json", "brain-sync.json");
    gistId = textInput(config.gist_id ?? "", "Détecté ou créé automatiquement");
    token = secretInput("github_token", detected ? "Optionnel (gh CLI déjà connecté)" : "ghp_... (scope gist)", "Token enregistré");
    return el(
      "div",
      { class: "sync-fields" },
      el(
        "div",
        { class: detected ? "sync-auth-pill is-ready" : "sync-auth-pill" },
        icon(detected ? "check-circle" : "git-branch"),
        el("span", {
          text: detected
            ? "gh CLI détecté et authentifié — aucune clé à saisir, ton Gist reste strictement privé."
            : "Connecte-toi via `gh auth login` dans le terminal ou renseigne un Personal Access Token (scope gist).",
        }),
      ),
      advanced(
        "Options avancées (Gist ID, token manuel)",
        el("div", { class: "sync-grid" }, labeled("Nom du fichier", fileName), labeled("Gist ID (optionnel)", gistId)),
        labeled("Personal Access Token (optionnel)", token, "Stocké dans le trousseau."),
      ),
    );
  },

  collect: (config) => ({
    config: { gist_id: textOf(gistId, null), file_name: textOf(fileName, config.file_name || "brain-sync.json") },
    secrets: { github_token: textOf(token, null) },
  }),
};
