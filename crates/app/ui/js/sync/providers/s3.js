import { el } from "../../core/dom.js";
import { state } from "../../core/state.js";
import { advanced, labeled, presetBar, secretInput, textInput, textOf } from "../fields.js";

const PRESETS = [
  { label: "Cloudflare R2", endpoint: "https://<account-id>.r2.cloudflarestorage.com", region: "auto", path_style: true },
  { label: "AWS S3", endpoint: "https://s3.eu-west-3.amazonaws.com", region: "eu-west-3", path_style: false },
  { label: "Scaleway", endpoint: "https://s3.fr-par.scw.cloud", region: "fr-par", path_style: true },
  { label: "Backblaze B2", endpoint: "https://s3.eu-central-003.backblazeb2.com", region: "eu-central-003", path_style: true },
  { label: "MinIO local", endpoint: "http://localhost:9000", region: "us-east-1", path_style: true, desktopOnly: true },
];

let endpoint = null;
let region = null;
let bucket = null;
let key = null;
let pathStyle = null;
let accessKey = null;
let secretKey = null;

export const s3 = {
  id: "s3",
  label: "S3 / R2 / MinIO",
  desc: "Stockage objet",
  icon: "hard-drive",

  render(config) {
    endpoint = textInput(config.endpoint ?? "", "https://<compte>.r2.cloudflarestorage.com");
    region = textInput(config.region ?? "auto", "auto ou eu-west-3");
    bucket = textInput(config.bucket ?? "", "brain-notes");
    key = textInput(config.key ?? "brain-sync.json", "brain-sync.json");
    pathStyle = el("input", { type: "checkbox", checked: Boolean(config.path_style) });
    accessKey = secretInput("s3_access_key", "AKIA...");
    secretKey = secretInput("s3_secret_key", "Clé secrète");
    const presets = PRESETS.filter((preset) => !preset.desktopOnly || !state.platform?.mobile);
    return el(
      "div",
      { class: "sync-fields" },
      presetBar("Pré-remplir :", presets, (preset) => {
        endpoint.value = preset.endpoint;
        region.value = preset.region;
        pathStyle.checked = preset.path_style;
        bucket.focus();
      }),
      labeled("Endpoint S3", endpoint),
      el("div", { class: "sync-grid" }, labeled("Région", region), labeled("Bucket", bucket)),
      el("div", { class: "sync-grid" }, labeled("Access Key ID", accessKey), labeled("Secret Access Key", secretKey)),
      advanced(
        "Options avancées (clé fichier, path-style)",
        labeled("Clé du fichier", key),
        el("label", { class: "check-label sync-check" }, pathStyle, "Utiliser des URL path-style (MinIO, R2, Scaleway)"),
      ),
      el("span", { class: "field-hint", text: "Clés stockées dans le trousseau. Laisse vide pour conserver les clés actuelles." }),
    );
  },

  collect: () => ({
    config: {
      endpoint: textOf(endpoint),
      region: textOf(region, "auto"),
      bucket: textOf(bucket),
      key: textOf(key, "brain-sync.json"),
      path_style: Boolean(pathStyle?.checked),
    },
    secrets: { s3_access_key: textOf(accessKey, null), s3_secret_key: textOf(secretKey, null) },
  }),
};
