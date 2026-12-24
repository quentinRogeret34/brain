import { scrollToBottom } from "../chat/messages.js";
import { isChatOpen, toggleChat } from "../chat/panel.js";
import { chat } from "../chat/state.js";
import { $ } from "../core/dom.js";
import { state } from "../core/state.js";
import { editor } from "../note/editor.js";
import { newNote, openDaily } from "../note/note.js";
import { startDictation } from "../voice/dictation.js";
import { back, go } from "./navigation.js";
import { openPalette } from "./palette.js";
import { SETTINGS_SECTIONS } from "./settings.js";

let swipeStart = null;

function setMobileDrawer(open) {
  document.body.classList.toggle("mobile-drawer-open", Boolean(open));
  const backdrop = $("#mobile-backdrop");
  if (backdrop) backdrop.hidden = !open;
}

export function syncMobileViewClasses() {
  document.body.classList.toggle("in-note-view", state.view === "note");
  $("#mnav-home")?.classList.toggle("is-active", ["home", "all"].includes(state.view));
  $("#mnav-today")?.classList.toggle("is-active", Boolean(state.view === "note" && state.note?.daily_date));
  $("#mnav-chat")?.classList.toggle("is-active", Boolean(isChatOpen()));
  document.querySelectorAll(".mobile-nav-item").forEach((item) => item.setAttribute("aria-current", item.classList.contains("is-active") ? "page" : "false"));
}

export function applyMobilePlatformCopy(mobile) {
  if (!mobile) return;
  if ($("#ritual-platform-hint")) {
    $("#ritual-platform-hint").textContent = "Reçois une notification pour préparer la note et le todo du lendemain, même app fermée.";
  }
  if ($("#keychain-hint")) $("#keychain-hint").textContent = "Stockée dans le trousseau iOS.";
  if ($("#about-keychain")) $("#about-keychain").textContent = "Trousseau iOS";
  if ($("#about-reminders")) $("#about-reminders").textContent = "Programmés, même app fermée";
  $("#chat-engine-hint").textContent = "Le chat passe par OpenRouter, ou par un serveur Ollama de ton réseau.";
  $("#chat-url-hint").textContent = "Par défaut OpenRouter. Pour Ollama, l'adresse de l'ordinateur sur ton réseau, par exemple http://192.168.1.20:11434/v1.";
  $("#connectors-hint").textContent = "Agendas (Apple, Google, iCloud, Outlook, iCal), GitHub, GitLab, Google Drive, Notion, Linear, Jira et serveurs MCP en ligne.";
  $("#voice-engine [value='local']").textContent = "Dictée d'iOS, sans assistant";
  SETTINGS_SECTIONS.general.sub = "Thème visuel de l'espace de travail.";
  SETTINGS_SECTIONS.ai.sub = "Modèle de chat, embeddings et clé OpenRouter.";
  SETTINGS_SECTIONS.integrations.title = "Intégrations";
  SETTINGS_SECTIONS.integrations.sub = "Connecte tes outils externes.";
  SETTINGS_SECTIONS.app.sub = "Stockage local et confidentialité.";
}

function runMobileEditorAction(action) {
  if (action === "dismiss-kbd") {
    document.activeElement?.blur?.();
    return;
  }
  if (action === "voice") {
    startDictation();
    return;
  }
  const view = editor.view;
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  if (action === "heading" || action === "task" || action === "bullet") {
    const prefix = action === "heading" ? "## " : action === "task" ? "- [ ] " : "- ";
    const insertAt = line.from;
    const exists = line.text.startsWith(prefix);
    view.dispatch({
      changes: exists ? { from: insertAt, to: insertAt + prefix.length, insert: "" } : { from: insertAt, to: insertAt, insert: prefix },
      selection: { anchor: exists ? Math.max(insertAt, head - prefix.length) : head + prefix.length },
    });
    view.focus();
    return;
  }
  if (action === "wikilink") {
    editor.insertText("[[");
    return;
  }
  if (action === "slash") {
    const prefix = line.text.trim() ? "\n/" : "/";
    const at = line.text.trim() ? line.to : line.from;
    editor.insertText(prefix, at);
    return;
  }
  if (action === "mention") {
    const before = line.text.slice(0, head - line.from);
    const needsSpace = before.length > 0 && !/\s$/.test(before);
    editor.insertText(needsSpace ? " @" : "@");
  }
}

function revealFocusedField() {
  if (isChatOpen() && chat.messages.length) return scrollToBottom(true);
  if (editor?.view?.hasFocus) editor.view.dispatch({ scrollIntoView: true });
  else document.activeElement?.scrollIntoView?.({ block: "nearest" });
}

export function bindMobile() {
  $("#mobile-editor-bar")?.addEventListener("pointerdown", (event) => {
    const btn = event.target.closest("[data-ed-action]");
    if (!btn) return;
    event.preventDefault();
    runMobileEditorAction(btn.dataset.edAction);
  });

  $("#mobile-menu-btn")?.addEventListener("click", () => setMobileDrawer(!document.body.classList.contains("mobile-drawer-open")));
  $("#mobile-menu-canvas")?.addEventListener("click", () => setMobileDrawer(!document.body.classList.contains("mobile-drawer-open")));
  $("#mobile-drawer-close")?.addEventListener("click", () => setMobileDrawer(false));
  $("#mobile-backdrop")?.addEventListener("click", () => setMobileDrawer(false));
  document.addEventListener(
    "touchstart",
    (event) => {
      if (event.touches.length !== 1 || document.querySelector("dialog[open]")) return;
      const t = event.touches[0];
      const drawerOpen = document.body.classList.contains("mobile-drawer-open");
      if ((drawerOpen && t.clientX < 340) || (!drawerOpen && t.clientX < 24 && !isChatOpen())) {
        swipeStart = { x: t.clientX, y: t.clientY, drawerOpen };
      }
    },
    { passive: true },
  );
  document.addEventListener(
    "touchend",
    (event) => {
      if (!swipeStart || !event.changedTouches.length) return;
      const t = event.changedTouches[0];
      const dx = t.clientX - swipeStart.x;
      const dy = Math.abs(t.clientY - swipeStart.y);
      if (dy < 60) {
        if (!swipeStart.drawerOpen && dx > 56) {
          if (state.view === "note") back();
          else setMobileDrawer(true);
        }
        else if (swipeStart.drawerOpen && dx < -56) setMobileDrawer(false);
      }
      swipeStart = null;
    },
    { passive: true },
  );

  $(".sidebar")?.addEventListener("click", (event) => {
    if (window.innerWidth <= 768 && event.target.closest(".nav-item")) {
      setMobileDrawer(false);
    }
  });
  $("#mnav-today")?.addEventListener("click", () => {
    setMobileDrawer(false);
    openDaily();
  });
  $("#mnav-home")?.addEventListener("click", () => {
    setMobileDrawer(false);
    go("home");
  });
  $("#mnav-new")?.addEventListener("click", () => {
    setMobileDrawer(false);
    newNote();
  });
  $("#mnav-search")?.addEventListener("click", () => {
    setMobileDrawer(false);
    openPalette();
  });
  $("#mnav-chat")?.addEventListener("click", () => {
    setMobileDrawer(false);
    toggleChat();
    syncMobileViewClasses();
  });
  window.addEventListener("brain:chat-toggle", syncMobileViewClasses);

  if (window.visualViewport) {
    const onViewportResize = () => {
      const mobile = Boolean(state.platform?.mobile);
      const panned = mobile ? 0 : window.visualViewport.offsetTop;
      // innerHeight briefly reports the reduced height while the iOS keyboard slides in.
      const offset = Math.max(0, Math.round(document.documentElement.clientHeight - window.visualViewport.height - panned));
      const keyboardLikely = offset > 120;
      const opening = keyboardLikely && !document.body.classList.contains("mobile-keyboard-open");
      document.documentElement.style.setProperty("--keyboard-offset", keyboardLikely ? `${offset}px` : "0px");
      document.body.classList.toggle("mobile-keyboard-open", keyboardLikely);
      if (!mobile) return;
      // iOS slides the whole page up to reveal the focused field, which pushes the header off screen.
      if (window.visualViewport.offsetTop > 0 || window.scrollY > 0) window.scrollTo(0, 0);
      if (opening) requestAnimationFrame(revealFocusedField);
    };
    window.visualViewport.addEventListener("resize", onViewportResize);
    window.visualViewport.addEventListener("scroll", onViewportResize);
  }
}
