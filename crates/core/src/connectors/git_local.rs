use crate::cli_agent::resolve_binary;
use crate::connectors::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};
use anyhow::{Result, bail};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_ROOT_DIR: &str = "~/Developer";
const MAX_SCAN_DEPTH: usize = 2;
const MAX_SCAN_DIRS: usize = 500;
const MAX_REPOS: usize = 25;
const MAX_COMMIT_REPOS: usize = 6;
const MAX_COMMITS_PER_REPO: usize = 8;
const MAX_FILE_RESULTS: usize = 10;

const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "Library",
    "Caches",
    "__pycache__",
];

#[derive(Debug, Clone)]
struct DiscoveredRepo {
    name: String,
    path: PathBuf,
    path_str: String,
    modified: SystemTime,
}

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "git_local".to_string(),
        name: "Git Local".to_string(),
        category: "code".to_string(),
        description: "Explore tes dépôts Git locaux : projets, branches, commits et fichiers."
            .to_string(),
        icon: "git-commit".to_string(),
        resource_kinds: vec![
            "repo".to_string(),
            "branch".to_string(),
            "commit".to_string(),
            "file".to_string(),
        ],
        one_click_hint:
            "100 % local et hors ligne : scanne tes dépôts Git (commits, branches, projets)."
                .to_string(),
        fields: vec![ConnectorField {
            key: "root_dir".to_string(),
            label: "Dossier des dépôts Git".to_string(),
            placeholder: DEFAULT_ROOT_DIR.to_string(),
            secret: false,
            required: false,
            default_value: Some(DEFAULT_ROOT_DIR.to_string()),
            hint: Some("Scanne les dépôts Git jusqu'à 2 niveaux de profondeur.".to_string()),
        }],
        supports_cli_auth: true,
    }
}

pub fn detect_cli() -> Option<String> {
    resolve_binary("git").map(|_| "git disponible localement".to_string())
}

pub async fn test_connection(
    _client: &reqwest::Client,
    config: &ConnectorConfig,
    _secrets: &ConnectorSecrets,
) -> Result<String> {
    if resolve_binary("git").is_none() {
        bail!("Binaire `git` introuvable sur cette machine.");
    }

    let root = resolve_root_dir(config);
    if !root.is_dir() {
        bail!("Dossier introuvable : {}", root.display());
    }

    let repos = discover_repos(&root);
    test_result_ok(format!(
        "{} dépôt(s) Git détecté(s) dans {}",
        repos.len(),
        root.display()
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

    let Some(git_bin) = resolve_binary("git") else {
        bail!("Binaire `git` introuvable sur cette machine.");
    };

    let root = resolve_root_dir(config);
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let filter = kind_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
    let want_kind = |kind: &str| filter.is_none_or(|f| f.eq_ignore_ascii_case(kind));

    let want_repo = want_kind("repo");
    let want_branch = want_kind("branch");
    let want_commit = want_kind("commit");
    let want_file = want_kind("file");

    if !(want_repo || want_branch || want_commit || want_file) {
        return Ok(Vec::new());
    }

    let mut repos = discover_repos(&root);
    repos.truncate(MAX_REPOS);
    if repos.is_empty() {
        return Ok(Vec::new());
    }

    let query_trimmed = query.trim();
    if !query_trimmed.is_empty() {
        repos.sort_by(|a, b| {
            let a_match = matches_query(query_trimmed, &[&a.name]);
            let b_match = matches_query(query_trimmed, &[&b.name]);
            b_match
                .cmp(&a_match)
                .then_with(|| b.modified.cmp(&a.modified))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    let mut repo_items = Vec::new();
    let mut branch_items = Vec::new();
    let mut commit_items = Vec::new();
    let mut file_items = Vec::new();

    if want_repo {
        for repo in &repos {
            let branch = current_branch(&git_bin, &repo.path);
            let title = repo.name.clone();
            let subtitle = match &branch {
                Some(b) => format!("branche {b} · {}", repo.path_str),
                None => repo.path_str.clone(),
            };
            if matches_query(
                query_trimmed,
                &[&title, &subtitle, &repo.name, branch.as_deref().unwrap_or("")],
            ) {
                let url = Some(format!("file://{}", repo.path_str));
                let markdown = format_mention_markdown("git", "repo", &title, url.as_deref());
                repo_items.push(ExternalResource {
                    id: format!("git_local:repo:{}", repo.path_str),
                    connector: "git_local".to_string(),
                    kind: "repo".to_string(),
                    title,
                    subtitle,
                    url,
                    preview: None,
                    markdown,
                });
                if repo_items.len() >= limit {
                    break;
                }
            }
        }
    }

    if want_branch {
        'branch_repos: for repo in &repos {
            let Some(out) = run_git(&git_bin, &repo.path, &["branch", "--format=%(refname:short)"])
            else {
                continue;
            };
            let active = current_branch(&git_bin, &repo.path);
            for raw_line in out.lines() {
                let branch = raw_line.trim();
                if branch.is_empty() {
                    continue;
                }
                let title = format!("{}/{}", repo.name, branch);
                let subtitle = if active.as_deref() == Some(branch) {
                    format!("{} · branche active", repo.name)
                } else {
                    format!("Dépôt {}", repo.name)
                };
                if matches_query(query_trimmed, &[&title, &subtitle, &repo.name, branch]) {
                    let url = Some(format!("file://{}", repo.path_str));
                    let markdown = format_mention_markdown("git", "branch", &title, url.as_deref());
                    branch_items.push(ExternalResource {
                        id: format!("git_local:branch:{}:{}", repo.path_str, branch),
                        connector: "git_local".to_string(),
                        kind: "branch".to_string(),
                        title,
                        subtitle,
                        url,
                        preview: None,
                        markdown,
                    });
                    if branch_items.len() >= limit {
                        break 'branch_repos;
                    }
                }
            }
        }
    }

    if want_commit {
        let commit_repos: Vec<&DiscoveredRepo> = if query_trimmed.is_empty() {
            repos.iter().take(MAX_COMMIT_REPOS).collect()
        } else {
            let matching_by_name: Vec<&DiscoveredRepo> = repos
                .iter()
                .filter(|r| matches_query(query_trimmed, &[&r.name]))
                .collect();
            if matching_by_name.len() >= MAX_COMMIT_REPOS {
                matching_by_name
            } else {
                repos.iter().take(MAX_COMMIT_REPOS).collect()
            }
        };

        let log_limit = MAX_COMMITS_PER_REPO.to_string();
        'commit_repos: for repo in commit_repos {
            let Some(out) = run_git(
                &git_bin,
                &repo.path,
                &[
                    "log",
                    "-n",
                    &log_limit,
                    "--pretty=format:%h%x1f%s%x1f%an%x1f%ar",
                ],
            ) else {
                continue;
            };
            for line in out.lines() {
                let mut parts = line.splitn(4, '\x1f');
                let hash = parts.next().unwrap_or("").trim();
                let subject = parts.next().unwrap_or("").trim();
                let author = parts.next().unwrap_or("").trim();
                let rel_date = parts.next().unwrap_or("").trim();
                if hash.is_empty() || subject.is_empty() {
                    continue;
                }
                let title = format!("{hash} {subject}");
                let subtitle = match (author.is_empty(), rel_date.is_empty()) {
                    (false, false) => format!("{} · {author} · {rel_date}", repo.name),
                    (false, true) => format!("{} · {author}", repo.name),
                    (true, false) => format!("{} · {rel_date}", repo.name),
                    (true, true) => repo.name.clone(),
                };
                if matches_query(query_trimmed, &[&title, &subtitle, &repo.name]) {
                    let url = Some(format!("file://{}", repo.path_str));
                    let markdown = format_mention_markdown("git", "commit", &title, url.as_deref());
                    commit_items.push(ExternalResource {
                        id: format!("git_local:commit:{}:{}", repo.path_str, hash),
                        connector: "git_local".to_string(),
                        kind: "commit".to_string(),
                        title,
                        subtitle,
                        url,
                        preview: None,
                        markdown,
                    });
                    if commit_items.len() >= limit {
                        break 'commit_repos;
                    }
                }
            }
        }
    }

    if want_file {
        let file_cap = MAX_FILE_RESULTS.min(limit);
        let file_repos = if query_trimmed.is_empty() {
            &repos[..repos.len().min(MAX_COMMIT_REPOS)]
        } else {
            &repos[..]
        };

        'file_repos: for repo in file_repos {
            let Some(out) = run_git(&git_bin, &repo.path, &["ls-files"]) else {
                continue;
            };
            for raw_line in out.lines() {
                let rel = raw_line.trim();
                if rel.is_empty() {
                    continue;
                }
                let title = rel.to_string();
                let subtitle = format!("Dépôt {}", repo.name);
                if matches_query(query_trimmed, &[&title, &subtitle, &repo.name]) {
                    let file_path = repo.path.join(rel);
                    let url = Some(format!("file://{}", file_path.display()));
                    let markdown = format_mention_markdown("git", "file", &title, url.as_deref());
                    file_items.push(ExternalResource {
                        id: format!("git_local:file:{}:{}", repo.path_str, rel),
                        connector: "git_local".to_string(),
                        kind: "file".to_string(),
                        title,
                        subtitle,
                        url,
                        preview: None,
                        markdown,
                    });
                    if file_items.len() >= file_cap {
                        break 'file_repos;
                    }
                }
            }
        }
    }

    if filter.is_some() {
        let mut out = Vec::new();
        out.extend(repo_items);
        out.extend(branch_items);
        out.extend(commit_items);
        out.extend(file_items);
        out.truncate(limit);
        return Ok(out);
    }

    Ok(merge_buckets(
        vec![repo_items, branch_items, commit_items, file_items],
        limit,
    ))
}

fn merge_buckets(buckets: Vec<Vec<ExternalResource>>, limit: usize) -> Vec<ExternalResource> {
    let total: usize = buckets.iter().map(Vec::len).sum();
    if total <= limit {
        return buckets.into_iter().flatten().collect();
    }

    let mut queues: Vec<VecDeque<ExternalResource>> = buckets
        .into_iter()
        .filter(|b| !b.is_empty())
        .map(VecDeque::from)
        .collect();
    let mut out = Vec::with_capacity(limit);

    while out.len() < limit {
        let mut progressed = false;
        for q in &mut queues {
            if out.len() >= limit {
                break;
            }
            if let Some(item) = q.pop_front() {
                out.push(item);
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }

    out
}

fn resolve_root_dir(config: &ConnectorConfig) -> PathBuf {
    let raw = config
        .settings
        .get("root_dir")
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_ROOT_DIR);
    expand_tilde(raw)
}

fn expand_tilde(path: &str) -> PathBuf {
    let trimmed = path.trim();
    if (trimmed == "~" || trimmed.starts_with("~/"))
        && let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE"))
    {
        let rest = trimmed.strip_prefix("~/").unwrap_or("");
        return if rest.is_empty() {
            PathBuf::from(home)
        } else {
            PathBuf::from(home).join(rest)
        };
    }
    PathBuf::from(trimmed)
}

fn should_skip_dir(name: &str) -> bool {
    name.starts_with('.') || SKIP_DIRS.contains(&name)
}

fn repo_modified_time(repo_path: &Path) -> SystemTime {
    let candidates = [
        repo_path.join(".git/logs/HEAD"),
        repo_path.join(".git/index"),
        repo_path.join(".git/HEAD"),
        repo_path.join(".git"),
        repo_path.to_path_buf(),
    ];
    candidates
        .iter()
        .filter_map(|p| fs::metadata(p).ok()?.modified().ok())
        .max()
        .unwrap_or(UNIX_EPOCH)
}

fn discover_repos(root: &Path) -> Vec<DiscoveredRepo> {
    let mut repos = Vec::new();
    let mut visited_dirs = 0usize;
    scan_dir(root, 0, &mut visited_dirs, &mut repos);
    repos.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    repos
}

fn scan_dir(
    dir: &Path,
    depth: usize,
    visited_dirs: &mut usize,
    out: &mut Vec<DiscoveredRepo>,
) {
    if *visited_dirs >= MAX_SCAN_DIRS {
        return;
    }
    *visited_dirs += 1;

    if dir.join(".git").exists() {
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| dir.display().to_string());
        let path_str = dir.display().to_string();
        out.push(DiscoveredRepo {
            name,
            path: dir.to_path_buf(),
            path_str,
            modified: repo_modified_time(dir),
        });
        return;
    }

    if depth >= MAX_SCAN_DEPTH {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        if *visited_dirs >= MAX_SCAN_DIRS {
            break;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if should_skip_dir(name_str) {
            continue;
        }
        scan_dir(&entry.path(), depth + 1, visited_dirs, out);
    }
}

fn run_git(git_bin: &Path, repo_path: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(git_bin)
        .arg("--no-optional-locks")
        .arg("-c")
        .arg("core.quotepath=false")
        .arg("-C")
        .arg(repo_path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn current_branch(git_bin: &Path, repo_path: &Path) -> Option<String> {
    let raw = run_git(git_bin, repo_path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .or_else(|| run_git(git_bin, repo_path, &["symbolic-ref", "--short", "HEAD"]))?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn matches_query(query: &str, fields: &[&str]) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let lower_query = q.to_lowercase();
    let lower_fields: Vec<String> = fields.iter().map(|f| f.to_lowercase()).collect();
    lower_query
        .split_whitespace()
        .all(|term| lower_fields.iter().any(|field| field.contains(term)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    use uuid::Uuid;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
            fs::create_dir_all(&path).expect("create temp test dir");
            Self(path)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn block_on_ready<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(val) => val,
            Poll::Pending => panic!("git_local async fn unexpectedly yielded Pending"),
        }
    }

    fn git_ok(dir: &Path, args: &[&str]) {
        let git_bin = resolve_binary("git").expect("git binary must be installed for tests");
        let output = Command::new(git_bin)
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("run git command");
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn config_for_dir(dir: &Path) -> ConnectorConfig {
        let mut settings = HashMap::new();
        settings.insert("root_dir".to_string(), dir.display().to_string());
        ConnectorConfig {
            id: "git_local".to_string(),
            enabled: true,
            settings,
        }
    }

    #[test]
    fn spec_and_cli_detection_match_contract() {
        let s = spec();
        assert_eq!(s.id, "git_local");
        assert_eq!(s.category, "code");
        assert_eq!(s.icon, "git-commit");
        assert!(s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["repo", "branch", "commit", "file"]);
        assert_eq!(
            s.one_click_hint,
            "100 % local et hors ligne : scanne tes dépôts Git (commits, branches, projets)."
        );
        assert_eq!(s.fields.len(), 1);
        assert_eq!(s.fields[0].key, "root_dir");
        assert_eq!(s.fields[0].default_value.as_deref(), Some("~/Developer"));
        assert!(!s.fields[0].secret);
        assert!(!s.fields[0].required);

        assert_eq!(
            detect_cli().as_deref(),
            Some("git disponible localement")
        );
    }

    #[test]
    fn expands_tilde_paths() {
        let expanded = expand_tilde("~/Developer");
        assert!(expanded.ends_with("Developer"));
        assert!(!expanded.to_string_lossy().starts_with("~/"));
        assert_eq!(expand_tilde("/tmp/repos"), PathBuf::from("/tmp/repos"));
    }

    #[test]
    fn test_connection_and_search_find_repo_branch_commit_and_file() {
        let guard = TempDirGuard::new("brain-git-local");
        let root = &guard.0;

        // Depth-1 repo with commits, branch, and tracked files.
        let alpha = root.join("alpha-app");
        fs::create_dir_all(alpha.join("src")).expect("create alpha/src");
        git_ok(&alpha, &["init"]);
        git_ok(&alpha, &["config", "user.name", "Brain Tester"]);
        git_ok(&alpha, &["config", "user.email", "tester@brain.local"]);
        fs::write(alpha.join("README.md"), "# Alpha App\n").expect("write README");
        fs::write(alpha.join("src/engine.rs"), "pub fn run() {}\n").expect("write engine.rs");
        git_ok(&alpha, &["add", "."]);
        git_ok(&alpha, &["commit", "-m", "Initial engine setup"]);
        git_ok(&alpha, &["checkout", "-b", "feat/search-index"]);
        fs::write(alpha.join("src/index.rs"), "pub fn index() {}\n").expect("write index.rs");
        git_ok(&alpha, &["add", "."]);
        git_ok(&alpha, &["commit", "-m", "Add local search index"]);

        // Depth-2 repo should also be discovered.
        let beta = root.join("org").join("beta-lib");
        fs::create_dir_all(&beta).expect("create org/beta-lib");
        git_ok(&beta, &["init"]);
        git_ok(&beta, &["config", "user.name", "Brain Tester"]);
        git_ok(&beta, &["config", "user.email", "tester@brain.local"]);
        fs::write(beta.join("lib.rs"), "pub const VERSION: u32 = 1;\n").expect("write lib.rs");
        git_ok(&beta, &["add", "."]);
        git_ok(&beta, &["commit", "-m", "Bootstrap beta library"]);

        // Ignored directory inside node_modules must be skipped.
        let ignored = root.join("node_modules").join("ignored-pkg");
        fs::create_dir_all(ignored.join(".git")).expect("create ignored .git");

        let client = reqwest::Client::new();
        let cfg = config_for_dir(root);
        let secrets = ConnectorSecrets::default();

        let status_msg = block_on_ready(test_connection(&client, &cfg, &secrets))
            .expect("test_connection should succeed");
        assert_eq!(
            status_msg,
            format!("2 dépôt(s) Git détecté(s) dans {}", root.display())
        );

        // Full search with empty query finds repo, branch, commit, and file.
        let all = block_on_ready(search(&client, &cfg, &secrets, "", None, 30))
            .expect("search should succeed");
        assert!(
            all.iter()
                .any(|r| r.kind == "repo" && r.title == "alpha-app" && r.subtitle.contains("feat/search-index")),
            "expected alpha-app repo in {all:#?}"
        );
        assert!(
            all.iter().any(|r| r.kind == "repo" && r.title == "beta-lib"),
            "expected depth-2 beta-lib repo in {all:#?}"
        );
        assert!(
            !all.iter().any(|r| r.title.contains("ignored-pkg")),
            "node_modules repo must be skipped"
        );
        assert!(
            all.iter()
                .any(|r| r.kind == "branch" && r.title.contains("feat/search-index")),
            "expected feat/search-index branch in {all:#?}"
        );
        assert!(
            all.iter()
                .any(|r| r.kind == "commit" && r.title.contains("Add local search index")),
            "expected commit in {all:#?}"
        );
        assert!(
            all.iter()
                .any(|r| r.kind == "file" && r.title == "src/engine.rs"),
            "expected tracked file in {all:#?}"
        );

        for res in &all {
            assert_eq!(res.connector, "git_local");
            assert!(
                res.url.as_deref().is_some_and(|u| u.starts_with("file://")),
                "expected file:// URL on {res:#?}"
            );
            assert!(
                res.markdown.starts_with(&format!("[@git:{}", res.kind)),
                "expected clean mention markdown on {res:#?}"
            );
        }

        // Filtered branch search.
        let branches = block_on_ready(search(
            &client,
            &cfg,
            &secrets,
            "search-index",
            Some("branch"),
            10,
        ))
        .expect("branch search should succeed");
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].kind, "branch");
        assert!(branches[0].title.contains("feat/search-index"));

        // Filtered commit search (case-insensitive).
        let commits = block_on_ready(search(
            &client,
            &cfg,
            &secrets,
            "INITIAL ENGINE",
            Some("commit"),
            10,
        ))
        .expect("commit search should succeed");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].kind, "commit");
        assert!(commits[0].title.contains("Initial engine setup"));

        // Filtered file search.
        let files = block_on_ready(search(
            &client,
            &cfg,
            &secrets,
            "engine.rs",
            Some("file"),
            10,
        ))
        .expect("file search should succeed");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].kind, "file");
        assert_eq!(files[0].title, "src/engine.rs");

        // Unknown query returns empty.
        let none = block_on_ready(search(&client, &cfg, &secrets, "does-not-exist-xyz", None, 10))
            .expect("empty search should succeed");
        assert!(none.is_empty());
    }
}
