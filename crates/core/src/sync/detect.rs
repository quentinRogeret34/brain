use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetectedSyncTarget {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub detail: String,
    pub path: Option<String>,
    pub badge: String,
    pub recommended: bool,
}

/// Detects ready-to-use 1-click sync targets on the current machine (iCloud Drive, Dropbox,
/// Google Drive Desktop, OneDrive, and authenticated `gh` CLI for GitHub private Gist).
pub fn detect_sync_targets() -> Vec<DetectedSyncTarget> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    if let Some(ref h) = home {
        // 1. iCloud Drive (macOS)
        let icloud = h.join("Library/Mobile Documents/com~apple~CloudDocs");
        if icloud.is_dir() {
            out.push(DetectedSyncTarget {
                id: "icloud".into(),
                label: "iCloud Drive".into(),
                provider: "local_folder".into(),
                detail: "~/Library/Mobile Documents/com~apple~CloudDocs/Brain".into(),
                path: Some("~/Library/Mobile Documents/com~apple~CloudDocs/Brain".into()),
                badge: "1 clic · macOS".into(),
                recommended: true,
            });
        }

        // 2. GitHub private Gist via `gh` CLI
        if crate::connectors::github::gh_cli_token().is_some() {
            out.push(DetectedSyncTarget {
                id: "github_gist".into(),
                label: "GitHub Gist privé".into(),
                provider: "github_gist".into(),
                detail: "Via gh CLI authentifié · zéro clé à copier".into(),
                path: None,
                badge: "1 clic · gh CLI".into(),
                recommended: out.is_empty(),
            });
        }

        // 3. Dropbox
        let cloud_storage = h.join("Library/CloudStorage");
        let dropbox_candidates = [cloud_storage.join("Dropbox"), h.join("Dropbox")];
        if let Some(dbx) = dropbox_candidates.into_iter().find(|p| p.is_dir()) {
            let target = dbx.join("Brain");
            let display = compact_home_path(&target, h);
            out.push(DetectedSyncTarget {
                id: "dropbox".into(),
                label: "Dropbox".into(),
                provider: "local_folder".into(),
                detail: display.clone(),
                path: Some(display),
                badge: "1 clic".into(),
                recommended: false,
            });
        }

        // 4. Google Drive Desktop & OneDrive inside ~/Library/CloudStorage
        if let Ok(entries) = fs::read_dir(&cloud_storage) {
            let mut gdrive_added = false;
            let mut onedrive_added = false;
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if !gdrive_added && name.starts_with("GoogleDrive-") {
                    let sub = ["My Drive", "Mon Drive"]
                        .into_iter()
                        .map(|s| path.join(s))
                        .find(|p| p.is_dir())
                        .unwrap_or_else(|| path.clone());
                    let target = sub.join("Brain");
                    let display = compact_home_path(&target, h);
                    out.push(DetectedSyncTarget {
                        id: "gdrive_desktop".into(),
                        label: "Google Drive (Bureau)".into(),
                        provider: "local_folder".into(),
                        detail: display.clone(),
                        path: Some(display),
                        badge: "1 clic".into(),
                        recommended: false,
                    });
                    gdrive_added = true;
                } else if !onedrive_added && name.starts_with("OneDrive") {
                    let target = path.join("Brain");
                    let display = compact_home_path(&target, h);
                    out.push(DetectedSyncTarget {
                        id: "onedrive".into(),
                        label: "OneDrive".into(),
                        provider: "local_folder".into(),
                        detail: display.clone(),
                        path: Some(display),
                        badge: "1 clic".into(),
                        recommended: false,
                    });
                    onedrive_added = true;
                }
            }
        }
    }

    out
}

fn compact_home_path(path: &Path, home: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(home) {
        format!("~/{}", rel.display())
    } else {
        path.display().to_string()
    }
}
