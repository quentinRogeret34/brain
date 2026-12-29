use crate::state::{AppState, CmdResult, err};
use brain_core::{Item, page_text};
use tauri::State;

#[cfg(target_os = "macos")]
mod chrome {
    use crate::state::{CmdResult, err};
    use std::path::PathBuf;
    use tauri::{AppHandle, Manager};

    const HOST: &str = "app.brain.notes";
    /// Chrome derives it from the `key` of `extension/manifest.json`.
    const EXTENSION_ID: &str = "kbnnhlpghcmglmblkomfklhpphlobgke";

    fn host_file(app: &AppHandle) -> CmdResult<PathBuf> {
        let chrome = app.path().data_dir().map_err(err)?.join("Google/Chrome");
        if !chrome.is_dir() {
            return Err("Chrome n'est pas installé, ou n'a jamais été ouvert.".into());
        }
        Ok(chrome.join("NativeMessagingHosts").join(format!("{HOST}.json")))
    }

    pub(super) fn is_connected(app: &AppHandle) -> bool {
        host_file(app).is_ok_and(|file| file.exists())
    }

    pub(super) fn connect(app: &AppHandle) -> CmdResult<()> {
        let file = host_file(app)?;
        let bridge = std::env::current_exe().map_err(err)?.with_file_name("brain-mcp");
        if !bridge.exists() {
            return Err("le binaire brain-mcp est introuvable à côté de l'app.".into());
        }
        let host = serde_json::json!({
            "name": HOST,
            "description": "Enregistre des liens dans Brain",
            "path": bridge,
            "type": "stdio",
            "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
        });
        std::fs::create_dir_all(file.with_file_name("")).map_err(err)?;
        std::fs::write(file, serde_json::to_vec_pretty(&host).map_err(err)?).map_err(err)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use base64::Engine;
        use sha2::{Digest, Sha256};

        #[test]
        fn the_bridge_only_accepts_the_extension_of_this_repository() {
            let manifest: serde_json::Value =
                serde_json::from_str(include_str!("../../../../extension/manifest.json")).unwrap();
            let key = base64::engine::general_purpose::STANDARD.decode(manifest["key"].as_str().unwrap()).unwrap();
            let id: String = Sha256::digest(key)[..16]
                .iter()
                .flat_map(|byte| [byte >> 4, byte & 15])
                .map(|digit| char::from(b'a' + digit))
                .collect();
            assert_eq!(id, EXTENSION_ID);
        }
    }
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) fn chrome_connected(app: tauri::AppHandle) -> bool {
    chrome::is_connected(&app)
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) fn connect_chrome(app: tauri::AppHandle) -> CmdResult<()> {
    chrome::connect(&app)
}

/// Returns the summary without writing it: the interface first saves what was typed in the meantime.
#[tauri::command]
pub(crate) async fn summarize_link(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    let item = state.store().get_item(&id).map_err(err)?.ok_or("note introuvable")?;
    let page = page_to_send(&item)?;
    let backend = crate::chat::backend::Backend::resolve(&state)?;
    let summary = backend.summarize(&page).await.map_err(err)?;
    if summary.trim().is_empty() {
        return Err("le modèle n'a rien répondu.".into());
    }
    Ok(summary)
}

fn page_to_send(item: &Item) -> CmdResult<String> {
    if item.private {
        return Err("cette note est privée, son texte n'est pas envoyé à l'IA.".into());
    }
    let text = page_text(&item.body).ok_or("cette note n'a pas de texte de page.")?;
    Ok(format!("Résume cette page web, intitulée « {} » :\n\n{text}", item.title))
}

#[tauri::command(async)]
pub(crate) fn set_link_summary(state: State<AppState>, id: String, summary: String) -> CmdResult<Item> {
    state.store().set_link_summary(&id, &summary).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use brain_core::{NewLink, Store};

    #[test]
    fn a_private_page_is_not_sent() {
        let store = Store::open_in_memory().unwrap();
        let link = NewLink { url: "https://a.fr/", title: "Page", text: "secret", ..NewLink::default() };
        let (mut item, _) = store.save_link(&link).unwrap();
        assert!(page_to_send(&item).unwrap().contains("secret"));
        item.private = true;
        assert!(page_to_send(&item).is_err());
    }
}
