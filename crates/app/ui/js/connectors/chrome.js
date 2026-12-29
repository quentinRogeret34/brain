import { call, invoke } from "../core/backend.js";
import { $ } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";

export async function renderChromeCard() {
  const available = state.platform?.os === "macos";
  $("#chrome-card").hidden = !available;
  if (!available) return;
  const connected = await invoke("chrome_connected").catch(() => false);
  $("#connect-chrome").textContent = connected ? "Reconnecter" : "Connecter Chrome";
  $("#chrome-hint").textContent = connected
    ? "Connectée. Reconnecte-la si tu déplaces Brain."
    : "Enregistre la page ouverte dans tes notes, même quand Brain est fermé.";
}

async function connectChrome() {
  await call("connect_chrome");
  toast("Chrome est connecté à Brain");
  await renderChromeCard();
}

export function bindChromeCard() {
  $("#connect-chrome").addEventListener("click", connectChrome);
}
