import { syncState } from "../state.js";
import { githubGist } from "./github-gist.js";
import { googleDrive } from "./google-drive.js";
import { localFolder } from "./local-folder.js";
import { none } from "./none.js";
import { s3 } from "./s3.js";
import { webdav } from "./webdav.js";

/** In the order of the settings. A provider draws its fields (`render`) and reads them back (`collect`).
    A function because some providers import this module in turn. */
export const providers = () => [localFolder, githubGist, s3, webdav, googleDrive, none];

export const currentProvider = () => providers().find((provider) => provider.id === syncState.config.provider) ?? none;

export function emptySecrets() {
  return {
    s3_access_key: null,
    s3_secret_key: null,
    webdav_password: null,
    gdrive_access_token: null,
    gdrive_refresh_token: null,
    gdrive_client_id: null,
    gdrive_client_secret: null,
    github_token: null,
  };
}

export function collectForm() {
  const provider = currentProvider();
  const { config, secrets } = provider.collect(syncState.config);
  return { config: { provider: provider.id, ...config }, secrets: { ...emptySecrets(), ...secrets } };
}

export function providerLabel() {
  const provider = currentProvider();
  if (provider !== localFolder) return provider.label;
  const path = syncState.config.path || "";
  if (path.includes("com~apple~CloudDocs")) return "iCloud Drive";
  if (path.includes("Dropbox")) return "Dropbox";
  if (path.includes("GoogleDrive")) return "Google Drive (Bureau)";
  if (path.includes("OneDrive")) return "OneDrive";
  return "Dossier local";
}
