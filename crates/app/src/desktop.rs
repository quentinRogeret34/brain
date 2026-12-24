use crate::logging::log_line;
use crate::state::{CmdResult, err};
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Prefix of the ids of the menu items handled by the web view.
const MENU_ACTION: &str = "menu-";

/// The app still quits when the web view does not answer.
const QUIT_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) fn show_capture(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("capture") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "capture", WebviewUrl::App("capture.html".into()))
        .title("Capture")
        .inner_size(560.0, 200.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .focused(true)
        .build();
}

pub(crate) fn open_in_browser(url: &str) -> CmdResult<()> {
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(url).spawn().map(|_| ()).map_err(err)
}

/// Shows a macOS file dialog, given as the AppleScript that opens it. `None` when the user cancels.
#[cfg(target_os = "macos")]
pub(crate) fn ask_path(dialog: &str) -> CmdResult<Option<String>> {
    let output = std::process::Command::new("osascript")
        .args(["-e", &format!("POSIX path of ({dialog})")])
        .output()
        .map_err(err)?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((output.status.success() && !path.is_empty()).then_some(path))
}

pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(crate) fn setup(app: &App) -> tauri::Result<()> {
    build_tray(app)?;
    build_menu(app)?;
    register_capture_shortcut(app)
}

/// Lets the web view save what was just typed. It answers with the `quit` command.
fn quit(app: &AppHandle) {
    let _ = app.emit("quit-requested", ());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(QUIT_TIMEOUT);
        app.exit(0);
    });
}

/// Keeps Brain running discreetly in the menu bar so reminders fire even when the window is closed.
fn build_tray(app: &App) -> tauri::Result<()> {
    let tray_open = MenuItemBuilder::with_id("tray-open", "Ouvrir Brain").build(app)?;
    let tray_capture =
        MenuItemBuilder::with_id("tray-capture", "Capture rapide (⌘⇧Espace)").build(app)?;
    let tray_voice = MenuItemBuilder::with_id("tray-voice", "Mode vocal").build(app)?;
    let tray_today = MenuItemBuilder::with_id("tray-today", "Note du jour").build(app)?;
    let tray_tomorrow =
        MenuItemBuilder::with_id("tray-tomorrow", "Préparer demain").build(app)?;
    let tray_quit = MenuItemBuilder::with_id("tray-quit", "Quitter Brain").build(app)?;
    let tray_menu = MenuBuilder::new(app)
        .items(&[&tray_open, &tray_capture, &tray_voice, &tray_today, &tray_tomorrow])
        .separator()
        .item(&tray_quit)
        .build()?;
    let mut tray_builder = TrayIconBuilder::new()
        .menu(&tray_menu)
        .tooltip("Brain")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-open" => show_main(app),
            "tray-capture" => show_capture(app),
            "tray-voice" => {
                show_main(app);
                let _ = app.emit("menu-action", "voice");
            }
            "tray-today" => {
                show_main(app);
                let _ = app.emit("tray-action", "today");
            }
            "tray-tomorrow" => {
                show_main(app);
                let _ = app.emit("tray-action", "prepare-tomorrow");
            }
            "tray-quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    let _ = tray_builder.build(app);
    Ok(())
}

fn build_menu(app: &App) -> tauri::Result<()> {
    // The default macOS menu binds Cmd+W to "Close Window"; the app uses it to close a note tab.
    let action = |id: &str, label: &str, keys: Option<&str>| {
        let item = MenuItemBuilder::with_id(format!("{MENU_ACTION}{id}"), label);
        match keys {
            Some(keys) => item.accelerator(keys).build(app),
            None => item.build(app),
        }
    };
    let app_menu = SubmenuBuilder::new(app, "Brain")
        .about_with_text("À propos de Brain", None)
        .separator()
        .item(&action("settings", "Réglages...", Some("CmdOrCtrl+,"))?)
        .separator()
        .hide_with_text("Masquer Brain")
        .hide_others_with_text("Masquer les autres")
        .show_all_with_text("Tout afficher")
        .separator()
        .item(&action("quit", "Quitter Brain", Some("CmdOrCtrl+Q"))?)
        .build()?;
    let file_menu = SubmenuBuilder::new(app, "Fichier")
        .item(&action("new-note", "Nouvelle note", Some("CmdOrCtrl+N"))?)
        .item(&action("today", "Note du jour", Some("CmdOrCtrl+D"))?)
        .item(&action("capture", "Capture rapide", None)?)
        .separator()
        .item(&action("close-tab", "Fermer la note", Some("CmdOrCtrl+W"))?)
        .build()?;
    let edit_menu = SubmenuBuilder::new(app, "Édition")
        .undo_with_text("Annuler")
        .redo_with_text("Rétablir")
        .separator()
        .cut_with_text("Couper")
        .copy_with_text("Copier")
        .paste_with_text("Coller")
        .select_all_with_text("Tout sélectionner")
        .separator()
        .item(&action("search", "Rechercher...", Some("CmdOrCtrl+K"))?)
        .build()?;
    let view_menu = SubmenuBuilder::new(app, "Présentation")
        .item(&action("home", "Accueil", None)?)
        .item(&action("tasks", "Tâches", None)?)
        .item(&action("trash", "Corbeille", None)?)
        .separator()
        .item(&action("sidebar", "Barre latérale", Some("Ctrl+Cmd+S"))?)
        .item(&action("inspector", "Panneau de la note", Some("CmdOrCtrl+Shift+I"))?)
        .item(&action("chat", "Chat et agents", Some("CmdOrCtrl+J"))?)
        .item(&action("voice", "Mode vocal", Some("CmdOrCtrl+Shift+J"))?)
        .item(&action("focus", "Mode focus", Some("CmdOrCtrl+Shift+F"))?)
        .build()?;
    let window_menu = SubmenuBuilder::new(app, "Fenêtre")
        .minimize_with_text("Placer dans le Dock")
        .fullscreen_with_text("Plein écran")
        .build()?;
    let help_menu = SubmenuBuilder::new(app, "Aide")
        .item(&action("tour", "Visite guidée", None)?)
        .build()?;
    let menu = MenuBuilder::new(app)
        .items(&[&app_menu, &file_menu, &edit_menu, &view_menu, &window_menu, &help_menu])
        .build()?;
    app.on_menu_event(|app, event| match event.id().as_ref().strip_prefix(MENU_ACTION) {
        Some("capture") => show_capture(app),
        Some("quit") => quit(app),
        Some(action) => {
            show_main(app);
            let _ = app.emit("menu-action", action);
        }
        None => {}
    });
    app.set_menu(menu)?;
    Ok(())
}

fn register_capture_shortcut(app: &App) -> tauri::Result<()> {
    let capture = Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::Space);
    app.handle().plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |app, shortcut, event| {
                if shortcut == &capture && event.state() == ShortcutState::Pressed {
                    show_capture(app);
                }
            })
            .build(),
    )?;
    // Another app can already own this shortcut: Brain has to start anyway.
    if let Err(error) = app.global_shortcut().register(capture) {
        log_line(&format!("raccourci de capture indisponible : {error}"));
    }
    Ok(())
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == "main"
        && let WindowEvent::CloseRequested { api, .. } = event
    {
        api.prevent_close();
        let _ = window.hide();
        // The microphone must not stay open behind a hidden window.
        let _ = window.emit("voice-dismiss", ());
    }
}
