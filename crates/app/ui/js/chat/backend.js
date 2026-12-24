import { invoke } from "../core/backend.js";
import { el } from "../core/dom.js";
import { state } from "../core/state.js";
import { renderMessages } from "./messages.js";
import { chat } from "./state.js";

export function backendShortLabel(id) {
  const map = {
    claude: "Claude Code",
    agy: "Antigravity",
    gemini: "Gemini CLI",
    codex: "Codex CLI",
    api: "API",
    auto: "Auto",
  };
  return map[id] ?? id;
}

export function backendLogo(id) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const add = (tag, attrs) => {
    const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
    svg.append(node);
  };

  if (id === "claude") {
    // Anthropic / Claude starburst mark
    svg.setAttribute("class", "icon backend-logo is-claude");
    const rays = [
      [12, 12, 12, 2.8],
      [12, 12, 17.4, 4.6],
      [12, 12, 20.8, 9.2],
      [12, 12, 20.8, 14.8],
      [12, 12, 17.4, 19.4],
      [12, 12, 12, 21.2],
      [12, 12, 6.6, 19.4],
      [12, 12, 3.2, 14.8],
      [12, 12, 3.2, 9.2],
      [12, 12, 6.6, 4.6],
    ];
    for (const [x1, y1, x2, y2] of rays) {
      add("line", { x1, y1, x2, y2 });
    }
    add("circle", { cx: "12", cy: "12", r: "2.2", fill: "currentColor", stroke: "none" });
    return svg;
  }

  if (id === "gemini") {
    // Google Gemini 4-point star
    svg.setAttribute("class", "icon backend-logo is-filled");
    add("path", {
      d: "M12 2C12.55 7.45 16.55 11.45 22 12C16.55 12.55 12.55 16.55 12 22C11.45 16.55 7.45 12.55 2 12C7.45 11.45 11.45 7.45 12 2Z",
    });
    return svg;
  }

  if (id === "agy") {
    // Antigravity stylized delta + orbital arc
    svg.setAttribute("class", "icon backend-logo");
    add("path", { d: "M5.5 19.5 12 4.5l6.5 15" });
    add("path", { d: "M3.5 14.8c4.6 2.4 12.4 2.4 17 0" });
    return svg;
  }

  if (id === "codex") {
    // OpenAI / Codex hexagonal knot
    svg.setAttribute("class", "icon backend-logo is-filled");
    add("path", {
      d: "M22.28 9.82a5.98 5.98 0 0 0-.52-4.91 6.05 6.05 0 0 0-6.51-2.9A6.07 6.07 0 0 0 4.98 4.18a5.98 5.98 0 0 0-4 2.9 6.05 6.05 0 0 0 .74 7.1 5.98 5.98 0 0 0 .51 4.91 6.05 6.05 0 0 0 6.51 2.9 5.98 5.98 0 0 0 4.5 2.01 6.06 6.06 0 0 0 5.77-4.2 5.99 5.99 0 0 0 4-2.9 6.06 6.06 0 0 0-.75-7.07Zm-9.02 12.61a4.48 4.48 0 0 1-2.88-1.04l.14-.08 4.78-2.76a.8.8 0 0 0 .39-.68v-6.74l2.02 1.17a.07.07 0 0 1 .04.05v5.58a4.5 4.5 0 0 1-4.49 4.5ZM3.6 18.3a4.47 4.47 0 0 1-.54-3.01l.14.09 4.78 2.76a.77.77 0 0 0 .78 0l5.84-3.37v2.33a.08.08 0 0 1-.03.06l-4.84 2.79a4.5 4.5 0 0 1-6.14-1.65ZM2.34 7.9a4.49 4.49 0 0 1 2.37-1.97V11.6a.77.77 0 0 0 .39.68l5.81 3.35-2.02 1.17a.08.08 0 0 1-.07 0l-4.83-2.79A4.5 4.5 0 0 1 2.34 7.87Zm16.6 3.86-5.84-3.39 2.02-1.16a.08.08 0 0 1 .07 0l4.83 2.79a4.49 4.49 0 0 1-.68 8.1v-5.67a.79.79 0 0 0-.4-.67Zm2.01-3.02-.14-.09-4.77-2.78a.78.78 0 0 0-.79 0L9.41 9.23V6.9a.07.07 0 0 1 .03-.06l4.83-2.79a4.5 4.5 0 0 1 6.68 4.66ZM8.31 12.86l-2.02-1.16a.08.08 0 0 1-.04-.06V6.07a4.5 4.5 0 0 1 7.38-3.45l-.14.08-4.78 2.76a.8.8 0 0 0-.39.68Zm1.1-2.37 2.6-1.5 2.6 1.5v3l-2.6 1.5-2.6-1.5Z",
    });
    return svg;
  }

  if (id === "api") {
    // Cloud / Remote API
    svg.setAttribute("class", "icon backend-logo");
    add("path", { d: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" });
    return svg;
  }

  // Auto (sparkles)
  svg.setAttribute("class", "icon backend-logo");
  add("path", { d: "M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.14-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.14a.5.5 0 0 1 .96 0L14.06 8.5a2 2 0 0 0 1.44 1.44l6.14 1.58a.5.5 0 0 1 0 .96L15.5 14.06a2 2 0 0 0-1.44 1.44l-1.58 6.14a.5.5 0 0 1-.96 0Z" });
  return svg;
}

function renderBackendBtn(id) {
  if (!chat.refs.backendBtn) return;
  chat.refs.backendBtn.replaceChildren(
    backendLogo(id),
    el("span", { text: backendShortLabel(id) }),
  );
}

export async function refreshChatBackend() {
  if (!chat.refs.backendBtn) return;
  try {
    const info = await invoke("detect_chat_backends");
    const eff = info?.effective ?? "claude";
    chat.effectiveBackend = eff;
    renderBackendBtn(eff);
    chat.refs.backendBtn.title = `Moteur actif : ${backendShortLabel(eff)} (${info?.configured === "auto" ? "auto" : "manuel"}). Cliquer pour changer.`;
    if (!chat.messages.length) renderMessages();
  } catch {
    const fallback = state.platform?.mobile ? "api" : "claude";
    chat.effectiveBackend = fallback;
    renderBackendBtn(fallback);
  }
}
