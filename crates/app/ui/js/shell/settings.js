import { refreshChatBackend } from "../chat/backend.js";
import { bindChromeCard, renderChromeCard } from "../connectors/chrome.js";
import { renderMcpServerInfo } from "../connectors/mcp-servers.js";
import { call, invoke } from "../core/backend.js";
import { $, el } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { indexPending } from "../note/indexing.js";
import { renderReminderSettings, saveReminderSettings } from "../reminders/settings.js";
import { renderSyncSettings, saveSyncSettings } from "../sync/settings.js";
import { saveVoiceEngine } from "../voice/voice-mode.js";
import { pageWidthSlider, renderThemePicker, revertTheme, saveTheme } from "./theme.js";

export const SETTINGS_SECTIONS = {
  general: {
    title: "Apparence",
    sub: "Thème, largeur des pages, police du code et raccourcis.",
  },
  reminders: {
    title: "Rappels",
    sub: "Notifications, tags @rappel(...) et rituel « Préparer demain ».",
  },
  ai: {
    title: "IA & Modèles",
    sub: "Moteur de chat, CLIs locaux, embeddings et clé OpenRouter.",
  },
  sync: {
    title: "Synchronisation",
    sub: "Synchronise tes notes et rappels entre tes appareils sans serveur Brain.",
  },
  integrations: {
    title: "Intégrations & MCP",
    sub: "Donne accès à Brain à Chrome et à tes agents IA.",
  },
  app: {
    title: "Application",
    sub: "Mises à jour, visite guidée, stockage local et confidentialité.",
  },
};

let activeSettingsTab = "general";

function setSettingsTab(tab) {
  const next = SETTINGS_SECTIONS[tab] ? tab : "general";
  activeSettingsTab = next;
  const meta = SETTINGS_SECTIONS[next];
  if ($("#settings-section-title")) $("#settings-section-title").textContent = meta.title;
  if ($("#settings-section-sub")) $("#settings-section-sub").textContent = meta.sub;
  document.querySelectorAll(".settings-tab").forEach((btn) => {
    const active = btn.dataset.settingsTab === next;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-selected", String(active));
    if (active) btn.scrollIntoView({ inline: "center", block: "nearest" });
  });
  document.querySelectorAll(".settings-panel").forEach((panel) => {
    panel.hidden = panel.dataset.settingsPanel !== next;
  });
  const body = $(".settings-body");
  if (body) body.scrollTop = 0;
}

function updateChatBackendFields() {
  const mobile = Boolean(state.platform?.mobile);
  const mode = mobile ? "api" : $("#chat-backend")?.value ?? "auto";
  const isApi = mode === "api";
  const cliGroup = $("#settings-cli-group");
  const apiGroup = $("#settings-api-group");
  if (cliGroup) cliGroup.hidden = isApi || mobile;
  if (apiGroup) apiGroup.hidden = !mobile && !isApi && mode !== "auto";
}

export async function openSettings(section) {
  closeFloating();
  state.settings = await call("get_settings");
  const mobile = Boolean(state.platform?.mobile);
  $("#api-key").value = "";
  $("#api-key").placeholder = state.settings.has_key ? "Clé enregistrée (vide pour la garder)" : "sk-or-...";
  const keyBadge = $("#api-key-status");
  if (keyBadge) {
    keyBadge.textContent = state.settings.has_key ? "Enregistrée" : "Non configurée";
    keyBadge.classList.toggle("is-configured", Boolean(state.settings.has_key));
  }
  $("#model").value = state.settings.model;
  const backendSel = $("#chat-backend");
  if (backendSel) {
    backendSel.value = mobile ? "api" : state.settings.chat_backend ?? "auto";
  }
  if ($("#chat-cli-model")) $("#chat-cli-model").value = state.settings.chat_cli_model ?? "";
  if ($("#chat-model")) $("#chat-model").value = state.settings.chat_model ?? "";
  if ($("#chat-base-url")) $("#chat-base-url").value = state.settings.chat_base_url ?? "";
  updateChatBackendFields();
  $("#voice-engine").value = state.settings.voice_engine ?? "local";

  if ($("#chat-backend-hint")) {
    if (!mobile) {
      invoke("detect_chat_backends")
        .then((info) => {
          const clis = info?.clis ?? [];
          const pillsHost = $("#chat-cli-pills");
          if (pillsHost) {
            pillsHost.replaceChildren(
              ...clis.map((c) =>
                el(
                  "span",
                  { class: c.installed ? "cli-pill is-installed" : "cli-pill" },
                  el("span", { class: "cli-pill-dot" }),
                  c.label.replace(" (local)", ""),
                ),
              ),
            );
          }
          const found = clis.filter((c) => c.installed).map((c) => c.label.replace(" (local)", ""));
          $("#chat-backend-hint").textContent = found.length
            ? `Prêt en local sans clé API (${found.join(", ")}).`
            : "Aucun CLI local détecté : sélectionne API HTTP (OpenRouter ou Ollama).";
        })
        .catch(() => {});
    }
  }
  renderThemePicker();
  renderMcpServerInfo();
  renderChromeCard();
  if ($("#ritual-settings")) renderReminderSettings($("#ritual-settings"));
  if ($("#sync-settings")) renderSyncSettings($("#sync-settings"));
  setSettingsTab(typeof section === "string" ? section : activeSettingsTab);
  $("#page-width").replaceChildren(pageWidthSlider());
  $("#settings").returnValue = "";
  $("#settings").showModal();
  $("#settings").focus({ preventScroll: true });
  $(".settings-tab.is-active")?.scrollIntoView({ block: "nearest", inline: "center" });
}

async function onSettingsClose() {
  if ($("#settings").returnValue !== "save") {
    revertTheme();
    return;
  }
  await saveTheme();
  const key = $("#api-key").value.trim();
  await call("save_settings", {
    apiKey: key || null,
    model: $("#model").value,
    chatBackend: $("#chat-backend")?.value ?? null,
    chatCliModel: $("#chat-cli-model")?.value ?? null,
    chatModel: $("#chat-model")?.value ?? null,
    chatBaseUrl: $("#chat-base-url")?.value ?? null,
  });
  const voiceEngine = $("#voice-engine").value;
  if (voiceEngine !== (state.settings.voice_engine ?? "local")) await saveVoiceEngine(voiceEngine);
  await saveReminderSettings();
  await saveSyncSettings();
  state.settings = await call("get_settings");
  refreshChatBackend();
  toast("Réglages enregistrés");
  await indexPending();
}

export function bindSettings() {
  $("#open-settings").addEventListener("click", () => openSettings());
  $("#settings-close")?.addEventListener("click", () => $("#settings").close("cancel"));
  $("#chat-backend")?.addEventListener("change", updateChatBackendFields);
  bindChromeCard();
  document.querySelectorAll(".settings-tab").forEach((btn) =>
    btn.addEventListener("click", () => setSettingsTab(btn.dataset.settingsTab)),
  );
  $("#settings").addEventListener("close", onSettingsClose);
}
