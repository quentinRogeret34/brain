use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};

use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};

const DEFAULT_ROOTS: &str = "~/Documents\n~/Pictures";
const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 1500;
const SKIP_DIRS: &[&str] = &["node_modules", "target", "Library", ".git"];

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "local_files".to_string(),
        name: "Fichiers & Médias locaux".to_string(),
        category: "files".to_string(),
        description: "Indexe et mentionne tes images, PDF et documents locaux (Documents, Pictures, iCloud Drive, Nextcloud, Obsidian).".to_string(),
        icon: "image".to_string(),
        resource_kinds: vec!["image".to_string(), "doc".to_string(), "file".to_string()],
        one_click_hint: "Mentionne et insère des images, PDF et documents depuis tes dossiers locaux ou iCloud.".to_string(),
        fields: vec![ConnectorField {
            key: "roots".to_string(),
            label: "Dossiers à indexer (un par ligne)".to_string(),
            placeholder: DEFAULT_ROOTS.to_string(),
            secret: false,
            required: false,
            default_value: Some(DEFAULT_ROOTS.to_string()),
            hint: Some(
                "Compatible iCloud Drive, Dropbox, Obsidian Vault et dossiers locaux.".to_string(),
            ),
        }],
        supports_cli_auth: true,
    }
}

pub fn detect_cli() -> Option<String> {
    Some("Prêt (accès fichiers local)".to_string())
}

pub async fn test_connection(
    _client: &reqwest::Client,
    config: &ConnectorConfig,
    _secrets: &ConnectorSecrets,
) -> Result<String> {
    let roots = configured_roots(config);
    let accessible = roots.iter().filter(|path| path.is_dir()).count();
    if accessible == 0 {
        bail!("Aucun dossier accessible parmi les chemins configurés");
    }
    test_result_ok(format!(
        "{accessible} dossier(s) accessible(s) (images et documents prêts)"
    ))
}

pub async fn search(
    _client: &reqwest::Client,
    config: &ConnectorConfig,
    _secrets: &ConnectorSecrets,
    query: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    if limit == 0 {
        return Ok(Vec::new());
    }

    let query_lower = query.trim().to_lowercase();
    let query_tokens: Vec<&str> = query_lower.split_whitespace().collect();
    let kind_filter = kind_filter
        .map(str::trim)
        .filter(|k| !k.is_empty() && !k.eq_ignore_ascii_case("all"));

    let home = home_dir();
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    let mut seen_roots: HashSet<PathBuf> = HashSet::new();

    for root in configured_roots(config) {
        if !root.is_dir() {
            continue;
        }
        let dedup_key = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        if seen_roots.insert(dedup_key) {
            queue.push_back((root, 0));
        }
    }

    let mut scanned = 0usize;
    let mut matches: Vec<(SystemTime, ExternalResource)> = Vec::new();

    while let Some((dir, depth)) = queue.pop_front() {
        if scanned >= MAX_ENTRIES {
            break;
        }

        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            if scanned >= MAX_ENTRIES {
                break;
            }
            scanned += 1;

            let file_name_os = entry.file_name();
            let Some(filename) = file_name_os.to_str() else {
                continue;
            };

            let Ok(ft) = entry.file_type() else {
                continue;
            };

            if ft.is_dir() {
                if should_skip_name(filename, true) {
                    continue;
                }
                if depth + 1 < MAX_DEPTH {
                    queue.push_back((entry.path(), depth + 1));
                }
                continue;
            }

            if !ft.is_file() || should_skip_name(filename, false) {
                continue;
            }

            let path = entry.path();
            let kind = classify_extension(&path);

            if let Some(kf) = kind_filter
                && !kind.eq_ignore_ascii_case(kf)
            {
                continue;
            }

            if kind == "file" && query_tokens.is_empty() {
                continue;
            }

            if !query_tokens.is_empty() {
                let filename_lower = filename.to_lowercase();
                let parent_lower = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                let matched = query_tokens
                    .iter()
                    .all(|tok| filename_lower.contains(tok) || parent_lower.contains(tok));
                if !matched {
                    continue;
                }
            }

            let meta = entry.metadata().ok();
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .unwrap_or(UNIX_EPOCH);
            let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);

            let file_url = path_to_file_url(&path);
            let preview = if kind == "image" {
                Some(file_url.clone())
            } else {
                None
            };
            let markdown = format_mention_markdown("local", kind, filename, Some(&file_url));

            matches.push((
                modified,
                ExternalResource {
                    id: path.to_string_lossy().into_owned(),
                    connector: "local_files".to_string(),
                    kind: kind.to_string(),
                    title: filename.to_string(),
                    subtitle: format_subtitle(&path, size_bytes, home.as_deref()),
                    url: Some(file_url),
                    preview,
                    markdown,
                },
            ));
        }
    }

    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    matches.truncate(limit);

    Ok(matches.into_iter().map(|(_, res)| res).collect())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn expand_tilde(raw: &str, home: Option<&Path>) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(home_path) = home {
        if trimmed == "~" {
            return home_path.to_path_buf();
        }
        if let Some(rest) = trimmed
            .strip_prefix("~/")
            .or_else(|| trimmed.strip_prefix("~\\"))
        {
            return home_path.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn configured_roots(config: &ConnectorConfig) -> Vec<PathBuf> {
    let raw = config
        .settings
        .get("roots")
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_ROOTS);

    let home = home_dir();
    let mut roots = Vec::new();
    let mut seen = HashSet::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let expanded = expand_tilde(trimmed, home.as_deref());
        if seen.insert(expanded.clone()) {
            roots.push(expanded);
        }
    }

    roots
}

fn should_skip_name(name: &str, is_dir: bool) -> bool {
    if name.starts_with('.') {
        return true;
    }
    is_dir && SKIP_DIRS.contains(&name)
}

fn classify_extension(path: &Path) -> &'static str {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return "file";
    };
    match ext.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "image",
        "md" | "pdf" | "txt" | "docx" | "pages" | "csv" | "json" => "doc",
        _ => "file",
    }
}

fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let normalized = if std::path::MAIN_SEPARATOR == '\\' {
        raw.replace('\\', "/")
    } else {
        raw.into_owned()
    };

    let mut encoded = String::with_capacity(normalized.len() + 16);
    if normalized.starts_with('/') {
        encoded.push_str("file://");
    } else {
        encoded.push_str("file:///");
    }

    for (idx, byte) in normalized.bytes().enumerate() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/')
            || (byte == b':' && idx == 1);
        if keep {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut encoded, "%{byte:02X}");
        }
    }

    encoded
}

fn format_subtitle(path: &Path, size_bytes: u64, home: Option<&Path>) -> String {
    let parent_display = path
        .parent()
        .map(|parent| {
            if let Some(home_path) = home
                && let Ok(rel) = parent.strip_prefix(home_path)
            {
                let rel_str = rel.to_string_lossy();
                if rel_str.is_empty() {
                    return "~".to_string();
                }
                return format!("~/{rel_str}");
            }
            parent.to_string_lossy().into_owned()
        })
        .unwrap_or_default();

    let size_label = format_size(size_bytes);
    if parent_display.is_empty() {
        size_label
    } else {
        format!("{parent_display} · {size_label}")
    }
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;

    if bytes >= GB {
        format!("{:.1} Go", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} Mo", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} Ko", bytes / KB)
    } else {
        format!("{bytes} o")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context as TaskContext, Poll, Waker};
    use std::thread;
    use std::time::Duration;

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let mut pinned = pin!(future);
        let waker = Waker::noop();
        let mut cx = TaskContext::from_waker(waker);
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("future unexpectedly returned Pending in synchronous test"),
        }
    }

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn config_with_roots(roots: &str) -> ConnectorConfig {
        let mut settings = HashMap::new();
        settings.insert("roots".to_string(), roots.to_string());
        ConnectorConfig {
            id: "local_files".to_string(),
            enabled: true,
            settings,
        }
    }

    #[test]
    fn spec_and_detect_cli_match_contract() {
        let s = spec();
        assert_eq!(s.id, "local_files");
        assert_eq!(s.category, "files");
        assert_eq!(s.icon, "image");
        assert!(s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["image", "doc", "file"]);
        assert_eq!(s.fields.len(), 1);
        assert_eq!(s.fields[0].key, "roots");
        assert_eq!(
            s.fields[0].default_value.as_deref(),
            Some("~/Documents\n~/Pictures")
        );
        assert_eq!(detect_cli().as_deref(), Some("Prêt (accès fichiers local)"));
    }

    #[test]
    fn test_connection_counts_accessible_roots() {
        let temp = TempDirGuard::new("brain-local-files-conn");
        let missing = temp.path().join("does-not-exist");
        let roots = format!("{}\n{}", temp.path().display(), missing.display());
        let config = config_with_roots(&roots);
        let client = reqwest::Client::new();
        let secrets = ConnectorSecrets::default();

        let msg = block_on_ready(test_connection(&client, &config, &secrets)).unwrap();
        assert_eq!(
            msg,
            "1 dossier(s) accessible(s) (images et documents prêts)"
        );

        let bad_config = config_with_roots(&missing.display().to_string());
        assert!(block_on_ready(test_connection(&client, &bad_config, &secrets)).is_err());
    }

    #[test]
    fn search_indexes_images_docs_and_filters_properly() {
        let temp = TempDirGuard::new("brain-local-files-search");
        let nested = temp.path().join("Projets");
        let skipped_nm = temp.path().join("node_modules");
        let skipped_hidden = temp.path().join(".hidden");
        let too_deep = temp.path().join("a").join("b").join("c").join("d");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&skipped_nm).unwrap();
        fs::create_dir_all(&skipped_hidden).unwrap();
        fs::create_dir_all(&too_deep).unwrap();

        let md_path = temp.path().join("architecture.md");
        let pdf_path = nested.join("spec produit.pdf");
        let png_path = nested.join("schema (v2).png");
        let bin_path = temp.path().join("archive.bin");

        fs::write(&md_path, b"# Architecture").unwrap();
        thread::sleep(Duration::from_millis(15));
        fs::write(&pdf_path, b"%PDF-1.4").unwrap();
        thread::sleep(Duration::from_millis(15));
        fs::write(&png_path, b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(&bin_path, b"raw-bytes").unwrap();

        // Ignored files
        fs::write(temp.path().join(".secret.md"), b"hidden").unwrap();
        fs::write(skipped_nm.join("pkg.json"), b"{}").unwrap();
        fs::write(skipped_hidden.join("note.md"), b"hidden dir").unwrap();
        fs::write(too_deep.join("deep.md"), b"depth 5").unwrap();

        let config = config_with_roots(&temp.path().display().to_string());
        let client = reqwest::Client::new();
        let secrets = ConnectorSecrets::default();

        // 1. Default search (empty query, no filter): returns .png, .pdf, .md (excludes .bin & skipped)
        // Sorted by most recently modified first (png written last, md written first).
        let all = block_on_ready(search(&client, &config, &secrets, "", None, 20)).unwrap();
        let titles: Vec<&str> = all.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles.len(), 3, "unexpected results: {titles:?}");
        assert_eq!(titles[0], "schema (v2).png");
        assert!(titles.contains(&"spec produit.pdf"));
        assert!(titles.contains(&"architecture.md"));

        // Verify image resource metadata & percent-encoded file:// URL
        let img = all.iter().find(|r| r.title == "schema (v2).png").unwrap();
        assert_eq!(img.connector, "local_files");
        assert_eq!(img.kind, "image");
        let url = img.url.as_deref().unwrap();
        assert!(url.starts_with("file:///"));
        assert!(url.ends_with("schema%20%28v2%29.png"), "url was {url}");
        assert_eq!(img.preview.as_deref(), Some(url));
        assert_eq!(img.markdown, format!("![schema (v2).png]({url})"));

        // Verify doc resource metadata
        let doc = all.iter().find(|r| r.title == "architecture.md").unwrap();
        assert_eq!(doc.kind, "doc");
        assert!(doc.preview.is_none());
        assert!(
            doc.markdown
                .starts_with("[@local:doc architecture.md](file:///")
        );

        // 2. kind_filter = Some("image") returns only images
        let images =
            block_on_ready(search(&client, &config, &secrets, "", Some("image"), 20)).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].title, "schema (v2).png");
        assert_eq!(images[0].kind, "image");

        // 3. Case-insensitive query on parent folder ("projets") matches nested pdf & png
        let by_parent =
            block_on_ready(search(&client, &config, &secrets, "PROJETS", None, 20)).unwrap();
        let parent_titles: Vec<&str> = by_parent.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(parent_titles.len(), 2);
        assert!(parent_titles.contains(&"spec produit.pdf"));
        assert!(parent_titles.contains(&"schema (v2).png"));

        // 4. Other file extensions ("file") are included when query explicitly matches
        let other =
            block_on_ready(search(&client, &config, &secrets, "archive", None, 20)).unwrap();
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].title, "archive.bin");
        assert_eq!(other[0].kind, "file");
        assert!(other[0].preview.is_none());
        assert!(
            other[0]
                .markdown
                .starts_with("[@local:file archive.bin](file:///")
        );
    }
}
