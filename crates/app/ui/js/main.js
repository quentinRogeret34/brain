import { bindBoardForm } from "./boards/actions.js";
import { bindCalendar } from "./calendar/calendar.js";
import { bindCanvas } from "./canvas/canvas.js";
import { bindCanvasFiles } from "./canvas/files.js";
import { bindCanvasNodes } from "./canvas/nodes.js";
import { bindCanvasPointer } from "./canvas/pointer.js";
import { bindCanvasView } from "./canvas/view.js";
import { initChat, openChat, toggleChat } from "./chat/panel.js";
import { bindMcpServers } from "./connectors/mcp-servers.js";
import { bindErrorLog, call, invoke } from "./core/backend.js";
import { $ } from "./core/dom.js";
import { bindMenu } from "./core/menu.js";
import { setRoutes } from "./core/routes.js";
import { state } from "./core/state.js";
import { bindToasts } from "./core/toast.js";
import { bindDrawings } from "./diagrams/drawings.js";
import { bindDiagramEditor } from "./diagrams/editor.js";
import { bindDiagramTheme } from "./diagrams/mermaid.js";
import { bindDiagramViewer } from "./diagrams/viewer.js";
import { bindFeed } from "./feed/feed.js";
import { bindBulkBar } from "./feed/selection.js";
import { bindSwipe } from "./feed/swipe.js";
import { bindHome } from "./home/home.js";
import { bindNoteActions } from "./note/actions.js";
import { discardStaleDraft } from "./note/draft.js";
import { bindEditor } from "./note/editor-setup.js";
import { bindExplore } from "./note/explore.js";
import { bindAttachments } from "./note/attachments.js";
import { bindLinkSummary } from "./note/link-summary.js";
import { bindIndexing, indexPending } from "./note/indexing.js";
import { bindInspector } from "./note/inspector.js";
import { bindLinkPreview } from "./note/link-preview.js";
import { bindNoteLinks, openLink } from "./note/links.js";
import { bindNote, newNote, openDaily, openNote } from "./note/note.js";
import { bindRelatedNotes } from "./note/related.js";
import { bindAutosave } from "./note/save.js";
import { bindTitle } from "./note/title.js";
import { bindReminders, openReminderAlert } from "./reminders/reminders.js";
import { refreshReminders } from "./reminders/state.js";
import { bindReminderViews } from "./reminders/views.js";
import { bindGlobalEvents } from "./shell/events.js";
import { bindExternalChanges } from "./shell/external-changes.js";
import { bindFocusMode } from "./shell/focus-mode.js";
import { applyMobilePlatformCopy, bindMobile, syncMobileViewClasses } from "./shell/mobile.js";
import { back, bindNavigation, go } from "./shell/navigation.js";
import { bindPalette, openPalette } from "./shell/palette.js";
import { bindSettings, openSettings } from "./shell/settings.js";
import { applySidebar, bindSidebar } from "./shell/sidebar.js";
import { applyCodeFont, applyPageWidth, bindTheme, restoreTheme } from "./shell/theme.js";
import { bindTour, startTourOnce } from "./shell/tour.js";
import { bindUpdates, checkUpdate } from "./shell/updates.js";
import { bindSync, refreshSyncStatus } from "./sync/engine.js";
import { bindDictation } from "./voice/dictation.js";
import { bindVoiceMode } from "./voice/voice-mode.js";

function bindAll() {
  setRoutes({ go, back, openNote, openDaily, newNote, openLink, openChat, toggleChat, openSettings, openPalette });
  bindErrorLog();
  bindToasts();
  bindMenu();

  bindNavigation();
  bindSidebar();
  bindSettings();
  bindTheme();
  bindFocusMode();
  bindPalette();
  bindTour();
  bindUpdates();

  bindBoardForm();
  bindFeed();
  bindBulkBar();
  bindSwipe();
  bindHome();

  bindEditor();
  bindNote();
  bindTitle();
  bindNoteActions();
  bindInspector();
  bindExplore();
  bindRelatedNotes();
  bindLinkPreview();
  bindAutosave();
  bindIndexing();
  bindLinkSummary();
  bindAttachments();
  bindNoteLinks();
  bindReminderViews();

  bindGlobalEvents();
  bindMobile();

  bindDiagramEditor();
  bindDiagramViewer();
  bindDiagramTheme();
  bindDrawings();
  bindCanvas();
  bindCanvasView();
  bindCanvasPointer();
  bindCanvasNodes();
  bindCanvasFiles();

  bindMcpServers();
  bindSync();
  bindExternalChanges();
}

async function boot() {
  const [platform, settings, theme, themeColors, layout, inspector, sidebar, expanded, pageWidth, codeFont] = await Promise.all([
    invoke("platform_info").catch(() => ({ mobile: false, os: "unknown" })),
    call("get_settings"),
    call("get_pref", { key: "theme" }),
    call("get_pref", { key: "theme_colors" }),
    call("get_pref", { key: "layout" }),
    call("get_pref", { key: "inspector" }),
    call("get_pref", { key: "sidebar" }),
    call("get_pref", { key: "expanded_boards" }),
    call("get_pref", { key: "page_width" }),
    call("get_pref", { key: "code_font" }),
  ]);
  state.platform = platform;
  document.body.classList.toggle("is-mobile", Boolean(platform?.mobile));
  applyMobilePlatformCopy(Boolean(platform?.mobile));
  state.settings = settings;
  restoreTheme(theme ?? "system", JSON.parse(themeColors ?? "null"));
  applyCodeFont(codeFont ?? "geist");
  await discardStaleDraft();
  state.layout = layout ?? "list";
  state.expanded = new Set(JSON.parse(expanded ?? "[]"));
  if (!platform?.mobile) {
    applySidebar(sidebar === "collapsed");
    applyPageWidth(Number(pageWidth ?? 0));
  }
  state.inspector = Boolean(!platform?.mobile && inspector === "1");
  $("#inspector-toggle").classList.toggle("is-active", state.inspector);
  bindReminders();
  bindDictation();
  bindVoiceMode();
  await refreshReminders();
  await go("home");
  syncMobileViewClasses();
  initChat($("#chat-panel"));
  refreshSyncStatus();
  bindCalendar();
  await openReminderAlert();
  if (!platform?.mobile) startTourOnce();
  indexPending();
  if (!platform?.mobile) setTimeout(checkUpdate, 3000);
}

bindAll();
boot();
