use crate::state::{AppState, CmdResult, err};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

#[tauri::command(async)]
pub(crate) fn data_version(state: State<AppState>) -> CmdResult<i64> {
    state.store().data_version().map_err(err)
}

#[derive(Serialize)]
pub(crate) struct PlatformInfo {
    mobile: bool,
    os: &'static str,
}

#[tauri::command]
pub(crate) fn platform_info() -> PlatformInfo {
    PlatformInfo {
        mobile: cfg!(mobile),
        os: std::env::consts::OS,
    }
}

/// Opens a web address outside the app: the web view itself never opens a new window.
#[tauri::command]
pub(crate) fn open_link(url: String) -> CmdResult<()> {
    let url = reqwest::Url::parse(&url).map_err(err)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Seules les adresses web peuvent s'ouvrir".into());
    }
    #[cfg(desktop)]
    crate::desktop::open_in_browser(url.as_str())?;
    #[cfg(target_os = "ios")]
    {
        use objc2_foundation::{MainThreadMarker, NSDictionary, NSString, NSURL};
        let main = MainThreadMarker::new().ok_or("hors du fil principal")?;
        let address = NSURL::URLWithString(&NSString::from_str(url.as_str())).ok_or("Adresse invalide")?;
        let application = objc2_ui_kit::UIApplication::sharedApplication(main);
        unsafe { application.openURL_options_completionHandler(&address, &NSDictionary::new(), None) };
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    app.exit(0);
}

/// Writes an export into the Downloads folder (or app Documents on mobile) and returns its path.
#[tauri::command(async)]
pub(crate) fn save_export(app: AppHandle, name: String, bytes: Vec<u8>) -> CmdResult<String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '-' })
        .collect();
    #[cfg(desktop)]
    let dir = app.path().download_dir().map_err(err)?;
    #[cfg(mobile)]
    let dir = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(err)?;
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(safe.trim());
    std::fs::write(&path, bytes).map_err(err)?;
    Ok(path.display().to_string())
}

#[derive(Serialize)]
pub(crate) struct UpdateInfo {
    version: String,
    current: String,
    notes: Option<String>,
}

#[tauri::command]
pub(crate) async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    #[cfg(desktop)]
    {
        use tauri_plugin_updater::UpdaterExt;
        let update = app.updater().map_err(err)?.check().await.map_err(err)?;
        Ok(update.map(|u| UpdateInfo {
            version: u.version.clone(),
            current: u.current_version.clone(),
            notes: u.body.clone(),
        }))
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Ok(None)
    }
}

#[tauri::command]
pub(crate) async fn install_update(app: AppHandle) -> CmdResult<()> {
    #[cfg(desktop)]
    {
        use tauri_plugin_updater::UpdaterExt;
        let Some(update) = app.updater().map_err(err)?.check().await.map_err(err)? else {
            return Err("Brain est déjà à jour".into());
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(err)?;
        app.restart();
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err("Sur iOS, les mises à jour s'installent via Xcode ou TestFlight.".into())
    }
}
