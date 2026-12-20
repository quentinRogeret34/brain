use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};
use crate::cli_agent::resolve_binary;
use anyhow::{Context, Result, bail};
use futures_util::future::join4;
use reqwest::StatusCode;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const DEFAULT_HOST: &str = "https://gitlab.com";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const CLI_TIMEOUT: Duration = Duration::from_millis(1500);
const USER_AGENT: &str = "Brain-App/0.1";

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "gitlab".to_string(),
        name: "GitLab".to_string(),
        category: "code".to_string(),
        description:
            "Projets, branches, commits, merge requests et issues (gitlab.com ou auto-hébergé)."
                .to_string(),
        icon: "git-branch".to_string(),
        resource_kinds: vec![
            "project".to_string(),
            "branch".to_string(),
            "commit".to_string(),
            "pr".to_string(),
            "issue".to_string(),
        ],
        one_click_hint: "Compatible gitlab.com et GitLab auto-hébergé (détecte aussi glab CLI)."
            .to_string(),
        fields: vec![
            ConnectorField {
                key: "host".to_string(),
                label: "Serveur GitLab".to_string(),
                placeholder: "https://gitlab.com".to_string(),
                secret: false,
                required: false,
                default_value: Some(DEFAULT_HOST.to_string()),
                hint: Some(
                    "URL de ton instance (ex. https://gitlab.com ou https://projects.dunordausud.net)."
                        .to_string(),
                ),
            },
            ConnectorField {
                key: "default_project".to_string(),
                label: "Projet par défaut (optionnel)".to_string(),
                placeholder: "groupe/projet".to_string(),
                secret: false,
                required: false,
                default_value: None,
                hint: Some(
                    "Chemin complet (ex. groupe/sous-groupe/projet) pour cibler branches et commits."
                        .to_string(),
                ),
            },
            ConnectorField {
                key: "token".to_string(),
                label: "Personal Access Token (optionnel si glab connecté)".to_string(),
                placeholder: "glpat-...".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: Some(
                    "Scope read_api suffisant. Optionnel si glab CLI est déjà configuré."
                        .to_string(),
                ),
            },
        ],
        supports_cli_auth: true,
    }
}

/// Normalizes a GitLab host URL: trims whitespace/trailing slashes, strips `/api/v4`,
/// and defaults to `https://gitlab.com` or prepends `https://` when scheme is omitted.
pub fn normalize_host(raw: Option<&str>) -> String {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return DEFAULT_HOST.to_string();
    }

    let with_scheme = if trimmed.len() >= 7
        && (trimmed[..7].eq_ignore_ascii_case("http://")
            || (trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("https://")))
    {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let mut clean = with_scheme.trim_end_matches('/').to_string();
    if let Some(stripped) = clean.strip_suffix("/api/v4") {
        clean = stripped.trim_end_matches('/').to_string();
    }
    if clean.is_empty() || clean == "https:" || clean == "http:" {
        DEFAULT_HOST.to_string()
    } else {
        clean
    }
}

fn host_display_name(normalized_host: &str) -> &str {
    normalized_host
        .strip_prefix("https://")
        .or_else(|| normalized_host.strip_prefix("http://"))
        .unwrap_or(normalized_host)
}

fn host_hostname(normalized_host: &str) -> &str {
    let without_scheme = host_display_name(normalized_host);
    without_scheme.split('/').next().unwrap_or(without_scheme)
}

/// RFC 3986 percent-encoding for path segments and project paths.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Normalizes a GitLab project identifier (numeric ID, `group/project`, `group/sub/project`,
/// or full project URL) and URL-encodes it for `/api/v4/projects/{id}`.
pub fn encode_project_id(project: &str) -> String {
    let clean = normalize_project_path(project);
    percent_encode(&clean)
}

fn normalize_project_path(project: &str) -> String {
    let mut s = project.trim();
    if let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        && let Some((_, path)) = rest.split_once('/')
    {
        s = path;
    }
    if let Some((before_dash, _)) = s.split_once("/-/") {
        s = before_dash;
    }
    let s = s.trim_matches('/');
    let s = s.strip_suffix(".git").unwrap_or(s);
    s.trim_matches('/').to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GlabConfig {
    default_host: Option<String>,
    hosts: Vec<GlabHostEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GlabHostEntry {
    host: String,
    token: Option<String>,
    user: Option<String>,
}

fn unquote_yaml(raw: &str) -> String {
    let trimmed = raw.trim();
    let unquoted = if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    unquoted.trim().to_string()
}

fn parse_glab_config(yaml: &str) -> GlabConfig {
    let mut default_host: Option<String> = None;
    let mut hosts: Vec<GlabHostEntry> = Vec::new();
    let mut in_hosts = false;
    let mut host_indent: Option<usize> = None;
    let mut current: Option<GlabHostEntry> = None;

    for raw_line in yaml.lines() {
        let without_cr = raw_line.trim_end_matches('\r');
        let trimmed = without_cr.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = without_cr.len() - without_cr.trim_start().len();

        if indent == 0 {
            if let Some(entry) = current.take() {
                hosts.push(entry);
            }
            in_hosts = false;
            host_indent = None;

            if trimmed == "hosts:" || trimmed.starts_with("hosts:") {
                in_hosts = true;
            } else if let Some(val) = trimmed.strip_prefix("host:") {
                let h = unquote_yaml(val);
                if !h.is_empty() {
                    default_host = Some(h);
                }
            }
            continue;
        }

        if !in_hosts {
            continue;
        }

        let expected_host_indent = *host_indent.get_or_insert(indent);
        if indent == expected_host_indent {
            if let Some(entry) = current.take() {
                hosts.push(entry);
            }
            if let Some(host_key) = trimmed.strip_suffix(':') {
                let host_name = unquote_yaml(host_key);
                if !host_name.is_empty() {
                    current = Some(GlabHostEntry {
                        host: host_name,
                        token: None,
                        user: None,
                    });
                }
            }
        } else if indent > expected_host_indent
            && let Some(entry) = current.as_mut()
            && let Some((k, v)) = trimmed.split_once(':')
        {
            let key = k.trim();
            let val = unquote_yaml(v);
            if !val.is_empty() {
                match key {
                    "token" => entry.token = Some(val),
                    "user" => entry.user = Some(val),
                    _ => {}
                }
            }
        }
    }

    if let Some(entry) = current.take() {
        hosts.push(entry);
    }

    GlabConfig {
        default_host,
        hosts,
    }
}

fn glab_config_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(dir) = std::env::var("GLAB_CONFIG_DIR")
        && !dir.trim().is_empty()
    {
        paths.push(PathBuf::from(dir).join("config.yml"));
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        paths.push(PathBuf::from(xdg).join("glab-cli").join("config.yml"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        let home_path = Path::new(&home);
        paths.push(home_path.join(".config").join("glab-cli").join("config.yml"));
        paths.push(
            home_path
                .join("Library")
                .join("Application Support")
                .join("glab-cli")
                .join("config.yml"),
        );
    }
    paths
}

fn load_glab_config() -> Option<GlabConfig> {
    for path in glab_config_paths() {
        if let Ok(contents) = std::fs::read_to_string(&path) {
            return Some(parse_glab_config(&contents));
        }
    }
    None
}

fn run_glab_with_timeout(
    bin: &Path,
    args: &[&str],
    timeout: Duration,
    capture_stdout: bool,
) -> Option<(bool, String)> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GLAB_NO_PROMPT", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if capture_stdout {
        cmd.stdout(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null());
    }

    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + timeout;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                if capture_stdout
                    && let Some(mut stdout) = child.stdout.take()
                {
                    let _ = std::io::Read::read_to_string(&mut stdout, &mut out);
                }
                return Some((status.success(), out));
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

pub fn detect_cli() -> Option<String> {
    let bin = resolve_binary("glab")?;

    if let Some(cfg) = load_glab_config() {
        if let Some(def) = cfg.default_host.as_deref()
            && let Some(entry) = cfg
                .hosts
                .iter()
                .find(|h| h.host.eq_ignore_ascii_case(def) && h.token.is_some())
        {
            return Some(format!("glab CLI ({})", entry.host));
        }
        if let Some(entry) = cfg.hosts.iter().find(|h| h.token.is_some()) {
            return Some(format!("glab CLI ({})", entry.host));
        }
    }

    for env_key in ["GITLAB_TOKEN", "GL_TOKEN"] {
        if let Ok(val) = std::env::var(env_key)
            && !val.trim().is_empty()
        {
            return Some("glab CLI (token env)".to_string());
        }
    }

    if let Some((true, _)) = run_glab_with_timeout(&bin, &["auth", "status"], CLI_TIMEOUT, false) {
        return Some("glab CLI authentifié".to_string());
    }

    None
}

fn resolve_token(secrets: &ConnectorSecrets, normalized_host: &str) -> Option<String> {
    if let Some(token) = secrets
        .values
        .get("token")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        return Some(token.to_string());
    }

    let hostname = host_hostname(normalized_host);

    if let Some(cfg) = load_glab_config()
        && let Some(entry) = cfg
            .hosts
            .iter()
            .find(|h| h.host.eq_ignore_ascii_case(hostname))
        && let Some(token) = entry.token.as_deref().filter(|t| !t.trim().is_empty())
    {
        return Some(token.trim().to_string());
    }

    if let Some(bin) = resolve_binary("glab")
        && let Some((true, stdout)) = run_glab_with_timeout(
            &bin,
            &["config", "get", "token", "--host", hostname],
            CLI_TIMEOUT,
            true,
        )
    {
        let token = stdout.trim();
        if !token.is_empty() {
            return Some(token.to_string());
        }
    }

    for env_key in ["GITLAB_TOKEN", "GL_TOKEN"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    None
}

fn require_token(secrets: &ConnectorSecrets, normalized_host: &str) -> Result<String> {
    resolve_token(secrets, normalized_host).ok_or_else(|| {
        anyhow::anyhow!(
            "Token GitLab manquant pour {}. Ajoute un Personal Access Token ou connecte-toi avec « glab auth login ».",
            host_display_name(normalized_host)
        )
    })
}

async fn gitlab_get_json(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    query_params: &[(&str, &str)],
) -> Result<Value> {
    let mut req = client
        .get(url)
        .timeout(REQUEST_TIMEOUT)
        .header("PRIVATE-TOKEN", token)
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT);
    if !query_params.is_empty() {
        req = req.query(query_params);
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("Impossible de joindre GitLab ({url})"))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let detail = extract_api_error(&body);
        match status {
            StatusCode::UNAUTHORIZED => {
                bail!("Authentification GitLab refusée (401) : vérifie ton Personal Access Token.")
            }
            StatusCode::FORBIDDEN => {
                bail!("Accès GitLab refusé (403) : le token doit avoir le scope read_api.")
            }
            StatusCode::NOT_FOUND => {
                bail!("Ressource GitLab introuvable (404) : {detail}")
            }
            _ => bail!("Erreur API GitLab ({status}) : {detail}"),
        }
    }

    resp.json::<Value>()
        .await
        .context("Réponse JSON GitLab invalide")
}

fn extract_api_error(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body)
        && let Some(msg) = val
            .get("message")
            .or_else(|| val.get("error"))
            .and_then(Value::as_str)
        && !msg.trim().is_empty()
    {
        return msg.trim().to_string();
    }
    let snippet: String = body.trim().chars().take(160).collect();
    if snippet.is_empty() {
        "réponse vide".to_string()
    } else {
        snippet
    }
}

fn parse_user_response(val: &Value) -> Result<String> {
    val.get("username")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("Réponse GitLab /user sans champ username"))
}

pub async fn test_connection(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let host = normalize_host(config.settings.get("host").map(String::as_str));
    let token = require_token(secrets, &host)?;
    let url = format!("{host}/api/v4/user");
    let val = gitlab_get_json(client, &url, &token, &[]).await?;
    let username = parse_user_response(&val)?;
    let display_host = host_display_name(&host);
    test_result_ok(format!("Connecté à GitLab (@{username} sur {display_host})"))
}

fn parse_projects(val: &Value, host: &str) -> Vec<ExternalResource> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let display_host = host_display_name(host);
    items
        .iter()
        .filter_map(|p| {
            let path = p
                .get("path_with_namespace")
                .and_then(Value::as_str)
                .or_else(|| p.get("name").and_then(Value::as_str))?
                .trim();
            if path.is_empty() {
                return None;
            }
            let pid = p
                .get("id")
                .and_then(|v| v.as_i64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
                .unwrap_or_else(|| path.to_string());
            let url = p
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string);
            let desc = p
                .get("description")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|d| !d.is_empty());
            let branch = p
                .get("default_branch")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|b| !b.is_empty());
            let subtitle = match (desc, branch) {
                (Some(d), _) => d.chars().take(120).collect(),
                (None, Some(b)) => format!("{display_host} · branche {b}"),
                (None, None) => display_host.to_string(),
            };
            let markdown = format_mention_markdown("gitlab", "project", path, url.as_deref());
            Some(ExternalResource {
                id: format!("gitlab:project:{pid}"),
                connector: "gitlab".to_string(),
                kind: "project".to_string(),
                title: path.to_string(),
                subtitle,
                url,
                preview: None,
                markdown,
            })
        })
        .collect()
}

fn parse_branches(val: &Value, host: &str, project_label: &str) -> Vec<ExternalResource> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|b| {
            let name = b.get("name").and_then(Value::as_str)?.trim();
            if name.is_empty() {
                return None;
            }
            let url = b
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    if project_label.contains('/') {
                        Some(format!(
                            "{host}/{project_label}/-/tree/{}",
                            percent_encode(name)
                        ))
                    } else {
                        None
                    }
                });
            let commit_short = b
                .pointer("/commit/short_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let commit_title = b
                .pointer("/commit/title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let is_default = b.get("default").and_then(Value::as_bool).unwrap_or(false);

            let mut parts = vec![project_label.to_string()];
            if is_default {
                parts.push("défaut".to_string());
            }
            if let Some(sha) = commit_short {
                match commit_title {
                    Some(ct) => parts.push(format!("{sha} {ct}")),
                    None => parts.push(sha.to_string()),
                }
            }
            let subtitle: String = parts.join(" · ").chars().take(120).collect();
            let markdown = format_mention_markdown("gitlab", "branch", name, url.as_deref());
            Some(ExternalResource {
                id: format!("gitlab:branch:{project_label}:{name}"),
                connector: "gitlab".to_string(),
                kind: "branch".to_string(),
                title: name.to_string(),
                subtitle,
                url,
                preview: None,
                markdown,
            })
        })
        .collect()
}

fn parse_commits(
    val: &Value,
    host: &str,
    project_label: &str,
    query: &str,
) -> Vec<ExternalResource> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let q_lower = query.trim().to_lowercase();
    items
        .iter()
        .filter_map(|c| {
            let full_id = c
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let short_id = c
                .get("short_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| full_id.get(..8).unwrap_or(full_id));
            let title_text = c
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if short_id.is_empty() && title_text.is_empty() {
                return None;
            }
            let author = c
                .get("author_name")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");

            if !q_lower.is_empty() {
                let haystack = format!("{short_id} {full_id} {title_text} {author}").to_lowercase();
                if !haystack.contains(&q_lower) {
                    return None;
                }
            }

            let display_title = if short_id.is_empty() {
                title_text.to_string()
            } else if title_text.is_empty() {
                short_id.to_string()
            } else {
                format!("{short_id} {title_text}")
            };

            let url = c
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    if !full_id.is_empty() && project_label.contains('/') {
                        Some(format!("{host}/{project_label}/-/commit/{full_id}"))
                    } else {
                        None
                    }
                });

            let date = c
                .get("authored_date")
                .or_else(|| c.get("created_at"))
                .and_then(Value::as_str)
                .and_then(|d| d.get(..10));
            let mut parts = vec![project_label.to_string()];
            if !author.is_empty() {
                parts.push(author.to_string());
            }
            if let Some(d) = date {
                parts.push(d.to_string());
            }
            let subtitle = parts.join(" · ");
            let markdown =
                format_mention_markdown("gitlab", "commit", &display_title, url.as_deref());
            let id_suffix = if !full_id.is_empty() {
                full_id
            } else {
                short_id
            };
            Some(ExternalResource {
                id: format!("gitlab:commit:{project_label}:{id_suffix}"),
                connector: "gitlab".to_string(),
                kind: "commit".to_string(),
                title: display_title,
                subtitle,
                url,
                preview: None,
                markdown,
            })
        })
        .collect()
}

fn parse_merge_requests(val: &Value) -> Vec<ExternalResource> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|mr| {
            let raw_title = mr.get("title").and_then(Value::as_str)?.trim();
            if raw_title.is_empty() {
                return None;
            }
            let iid = mr.get("iid").and_then(Value::as_i64);
            let title = match iid {
                Some(n) => format!("!{n} {raw_title}"),
                None => raw_title.to_string(),
            };
            let id_str = mr
                .get("id")
                .and_then(Value::as_i64)
                .map(|n| n.to_string())
                .or_else(|| iid.map(|n| n.to_string()))
                .unwrap_or_else(|| raw_title.to_string());
            let url = mr
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string);

            let state = mr.get("state").and_then(Value::as_str).unwrap_or("opened");
            let author = mr
                .pointer("/author/username")
                .or_else(|| mr.pointer("/author/name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let ref_full = mr
                .pointer("/references/full")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let src = mr.get("source_branch").and_then(Value::as_str);
            let dst = mr.get("target_branch").and_then(Value::as_str);

            let mut parts = vec![state.to_string()];
            if let Some(r) = ref_full {
                parts.push(r.to_string());
            }
            if let Some(a) = author {
                parts.push(format!("@{a}"));
            }
            if let (Some(s), Some(t)) = (src, dst) {
                parts.push(format!("{s} → {t}"));
            }
            let subtitle: String = parts.join(" · ").chars().take(120).collect();
            let markdown = format_mention_markdown("gitlab", "pr", &title, url.as_deref());
            Some(ExternalResource {
                id: format!("gitlab:pr:{id_str}"),
                connector: "gitlab".to_string(),
                kind: "pr".to_string(),
                title,
                subtitle,
                url,
                preview: None,
                markdown,
            })
        })
        .collect()
}

fn parse_issues(val: &Value) -> Vec<ExternalResource> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|issue| {
            let raw_title = issue.get("title").and_then(Value::as_str)?.trim();
            if raw_title.is_empty() {
                return None;
            }
            let iid = issue.get("iid").and_then(Value::as_i64);
            let title = match iid {
                Some(n) => format!("#{n} {raw_title}"),
                None => raw_title.to_string(),
            };
            let id_str = issue
                .get("id")
                .and_then(Value::as_i64)
                .map(|n| n.to_string())
                .or_else(|| iid.map(|n| n.to_string()))
                .unwrap_or_else(|| raw_title.to_string());
            let url = issue
                .get("web_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string);

            let state = issue
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("opened");
            let author = issue
                .pointer("/author/username")
                .or_else(|| issue.pointer("/author/name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let ref_full = issue
                .pointer("/references/full")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let mut parts = vec![state.to_string()];
            if let Some(r) = ref_full {
                parts.push(r.to_string());
            }
            if let Some(a) = author {
                parts.push(format!("@{a}"));
            }
            let subtitle: String = parts.join(" · ").chars().take(120).collect();
            let markdown = format_mention_markdown("gitlab", "issue", &title, url.as_deref());
            Some(ExternalResource {
                id: format!("gitlab:issue:{id_str}"),
                connector: "gitlab".to_string(),
                kind: "issue".to_string(),
                title,
                subtitle,
                url,
                preview: None,
                markdown,
            })
        })
        .collect()
}

fn interleave_resources(
    buckets: Vec<Vec<ExternalResource>>,
    limit: usize,
) -> Vec<ExternalResource> {
    if limit == 0 {
        return Vec::new();
    }
    let mut iters: Vec<_> = buckets.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::with_capacity(limit);
    loop {
        let mut progressed = false;
        for iter in &mut iters {
            if let Some(item) = iter.next() {
                out.push(item);
                progressed = true;
                if out.len() >= limit {
                    return out;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchScope {
    All,
    Project,
    Branch,
    Commit,
    Pr,
    Issue,
    Unsupported,
}

fn resolve_scope(kind_filter: Option<&str>) -> SearchScope {
    match kind_filter.map(|k| k.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("all") => SearchScope::All,
        Some("project") | Some("repo") => SearchScope::Project,
        Some("branch") => SearchScope::Branch,
        Some("commit") => SearchScope::Commit,
        Some("pr") | Some("mr") | Some("merge_request") => SearchScope::Pr,
        Some("issue") => SearchScope::Issue,
        Some(_) => SearchScope::Unsupported,
    }
}

async fn fetch_projects(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    query: &str,
    per_page: &str,
) -> Result<(Vec<ExternalResource>, Option<String>)> {
    let url = format!("{host}/api/v4/projects");
    let mut params = vec![
        ("membership", "true"),
        ("order_by", "last_activity_at"),
        ("per_page", per_page),
    ];
    let q = query.trim();
    if !q.is_empty() {
        params.push(("search", q));
    }
    let val = gitlab_get_json(client, &url, token, &params).await?;
    let first_path = val
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|p| {
            p.get("path_with_namespace")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| p.get("id").and_then(Value::as_i64).map(|id| id.to_string()))
        });
    Ok((parse_projects(&val, host), first_path))
}

async fn fetch_branches(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    project_path: &str,
    query: &str,
) -> Result<Vec<ExternalResource>> {
    let encoded_id = encode_project_id(project_path);
    let url = format!("{host}/api/v4/projects/{encoded_id}/repository/branches");
    let mut params = vec![("per_page", "15")];
    let q = query.trim();
    if !q.is_empty() {
        params.push(("search", q));
    }
    let val = gitlab_get_json(client, &url, token, &params).await?;
    Ok(parse_branches(&val, host, project_path))
}

async fn fetch_commits(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    project_path: &str,
    query: &str,
) -> Result<Vec<ExternalResource>> {
    let encoded_id = encode_project_id(project_path);
    let url = format!("{host}/api/v4/projects/{encoded_id}/repository/commits");
    let val = gitlab_get_json(client, &url, token, &[("per_page", "12")]).await?;
    Ok(parse_commits(&val, host, project_path, query))
}

async fn fetch_merge_requests(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    default_project: Option<&str>,
    query: &str,
) -> Result<Vec<ExternalResource>> {
    let (url, mut params) = match default_project {
        Some(proj) => {
            let encoded_id = encode_project_id(proj);
            (
                format!("{host}/api/v4/projects/{encoded_id}/merge_requests"),
                vec![("per_page", "12")],
            )
        }
        None => (
            format!("{host}/api/v4/merge_requests"),
            vec![("scope", "all"), ("per_page", "12")],
        ),
    };
    let q = query.trim();
    if !q.is_empty() {
        params.push(("search", q));
    }
    let val = gitlab_get_json(client, &url, token, &params).await?;
    Ok(parse_merge_requests(&val))
}

async fn fetch_issues(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    default_project: Option<&str>,
    query: &str,
) -> Result<Vec<ExternalResource>> {
    let (url, mut params) = match default_project {
        Some(proj) => {
            let encoded_id = encode_project_id(proj);
            (
                format!("{host}/api/v4/projects/{encoded_id}/issues"),
                vec![("per_page", "12")],
            )
        }
        None => (
            format!("{host}/api/v4/issues"),
            vec![("scope", "all"), ("per_page", "12")],
        ),
    };
    let q = query.trim();
    if !q.is_empty() {
        params.push(("search", q));
    }
    let val = gitlab_get_json(client, &url, token, &params).await?;
    Ok(parse_issues(&val))
}

async fn resolve_target_project(
    client: &reqwest::Client,
    host: &str,
    token: &str,
    default_project: Option<&str>,
) -> Result<Option<String>> {
    if let Some(proj) = default_project {
        return Ok(Some(proj.to_string()));
    }
    let (_, first) = fetch_projects(client, host, token, "", "1").await?;
    Ok(first)
}

pub async fn search(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
    query: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    if limit == 0 {
        return Ok(Vec::new());
    }

    let scope = resolve_scope(kind_filter);
    if scope == SearchScope::Unsupported {
        return Ok(Vec::new());
    }

    let host = normalize_host(config.settings.get("host").map(String::as_str));
    let token = require_token(secrets, &host)?;
    let default_project = config
        .settings
        .get("default_project")
        .map(|s| normalize_project_path(s))
        .filter(|s| !s.is_empty());

    match scope {
        SearchScope::Project => {
            let (mut items, _) = fetch_projects(client, &host, &token, query, "15").await?;
            items.truncate(limit);
            Ok(items)
        }
        SearchScope::Branch => {
            let Some(proj) =
                resolve_target_project(client, &host, &token, default_project.as_deref()).await?
            else {
                return Ok(Vec::new());
            };
            let mut items = fetch_branches(client, &host, &token, &proj, query).await?;
            items.truncate(limit);
            Ok(items)
        }
        SearchScope::Commit => {
            let Some(proj) =
                resolve_target_project(client, &host, &token, default_project.as_deref()).await?
            else {
                return Ok(Vec::new());
            };
            let mut items = fetch_commits(client, &host, &token, &proj, query).await?;
            items.truncate(limit);
            Ok(items)
        }
        SearchScope::Pr => {
            let mut items =
                fetch_merge_requests(client, &host, &token, default_project.as_deref(), query)
                    .await?;
            items.truncate(limit);
            Ok(items)
        }
        SearchScope::Issue => {
            let mut items =
                fetch_issues(client, &host, &token, default_project.as_deref(), query).await?;
            items.truncate(limit);
            Ok(items)
        }
        SearchScope::All => {
            let (proj_res, mr_res, issue_res, fallback_proj_res) = join4(
                fetch_projects(client, &host, &token, query, "15"),
                fetch_merge_requests(client, &host, &token, default_project.as_deref(), query),
                fetch_issues(client, &host, &token, default_project.as_deref(), query),
                async {
                    if default_project.is_some() || query.trim().is_empty() {
                        Ok(None)
                    } else {
                        fetch_projects(client, &host, &token, "", "1")
                            .await
                            .map(|(_, first)| first)
                    }
                },
            )
            .await;

            let mut first_error: Option<anyhow::Error> = None;
            let mut any_ok = false;

            let (projects, matched_first_proj) = match proj_res {
                Ok(v) => {
                    any_ok = true;
                    v
                }
                Err(e) => {
                    first_error.get_or_insert(e);
                    (Vec::new(), None)
                }
            };
            let mrs = match mr_res {
                Ok(v) => {
                    any_ok = true;
                    v
                }
                Err(e) => {
                    first_error.get_or_insert(e);
                    Vec::new()
                }
            };
            let issues = match issue_res {
                Ok(v) => {
                    any_ok = true;
                    v
                }
                Err(e) => {
                    first_error.get_or_insert(e);
                    Vec::new()
                }
            };

            let fallback_proj = fallback_proj_res.ok().flatten();
            let repo_target = default_project
                .or(matched_first_proj)
                .or(fallback_proj);

            let (branches, commits) = if let Some(target) = repo_target {
                let (b_res, c_res) = futures_util::future::join(
                    fetch_branches(client, &host, &token, &target, query),
                    fetch_commits(client, &host, &token, &target, query),
                )
                .await;
                let b = match b_res {
                    Ok(v) => {
                        any_ok = true;
                        v
                    }
                    Err(e) => {
                        first_error.get_or_insert(e);
                        Vec::new()
                    }
                };
                let c = match c_res {
                    Ok(v) => {
                        any_ok = true;
                        v
                    }
                    Err(e) => {
                        first_error.get_or_insert(e);
                        Vec::new()
                    }
                };
                (b, c)
            } else {
                (Vec::new(), Vec::new())
            };

            if !any_ok
                && let Some(err) = first_error
            {
                return Err(err);
            }

            Ok(interleave_resources(
                vec![projects, mrs, issues, branches, commits],
                limit,
            ))
        }
        SearchScope::Unsupported => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn spec_matches_gitlab_requirements() {
        let s = spec();
        assert_eq!(s.id, "gitlab");
        assert_eq!(s.category, "code");
        assert_eq!(s.icon, "git-branch");
        assert!(s.supports_cli_auth);
        assert_eq!(
            s.resource_kinds,
            vec!["project", "branch", "commit", "pr", "issue"]
        );
        assert_eq!(
            s.one_click_hint,
            "Compatible gitlab.com et GitLab auto-hébergé (détecte aussi glab CLI)."
        );
        assert_eq!(s.fields.len(), 3);

        let host_field = &s.fields[0];
        assert_eq!(host_field.key, "host");
        assert_eq!(host_field.placeholder, "https://gitlab.com");
        assert_eq!(
            host_field.default_value.as_deref(),
            Some("https://gitlab.com")
        );
        assert!(!host_field.secret);
        assert!(!host_field.required);

        let proj_field = &s.fields[1];
        assert_eq!(proj_field.key, "default_project");
        assert_eq!(proj_field.placeholder, "groupe/projet");
        assert!(!proj_field.secret);
        assert!(!proj_field.required);

        let token_field = &s.fields[2];
        assert_eq!(token_field.key, "token");
        assert_eq!(token_field.placeholder, "glpat-...");
        assert!(token_field.secret);
        assert!(!token_field.required);
    }

    #[test]
    fn normalizes_gitlab_and_self_hosted_urls() {
        assert_eq!(normalize_host(None), "https://gitlab.com");
        assert_eq!(normalize_host(Some("   ")), "https://gitlab.com");
        assert_eq!(
            normalize_host(Some("https://projects.dunordausud.net/")),
            "https://projects.dunordausud.net"
        );
        assert_eq!(
            normalize_host(Some("https://projects.dunordausud.net/api/v4/")),
            "https://projects.dunordausud.net"
        );
        assert_eq!(
            normalize_host(Some("projects.dunordausud.net")),
            "https://projects.dunordausud.net"
        );
        assert_eq!(
            normalize_host(Some("http://gitlab.local:8080/")),
            "http://gitlab.local:8080"
        );
        assert_eq!(
            host_display_name("https://projects.dunordausud.net"),
            "projects.dunordausud.net"
        );
    }

    #[test]
    fn encodes_project_paths_and_urls() {
        assert_eq!(encode_project_id("groupe/projet"), "groupe%2Fprojet");
        assert_eq!(
            encode_project_id("org/sous-groupe/mon projet"),
            "org%2Fsous-groupe%2Fmon%20projet"
        );
        assert_eq!(
            encode_project_id("/groupe/projet.git/"),
            "groupe%2Fprojet"
        );
        assert_eq!(
            encode_project_id("https://projects.dunordausud.net/team/app/-/tree/main"),
            "team%2Fapp"
        );
        assert_eq!(encode_project_id("42"), "42");
    }

    #[test]
    fn parses_glab_config_yaml() {
        let yaml = r#"
git_protocol: ssh
host: projects.dunordausud.net
hosts:
    gitlab.com:
        token: glpat-public123
        user: quentin
    projects.dunordausud.net:
        token: "glpat-selfhosted456"
        api_protocol: https
        user: qadmin
"#;
        let cfg = parse_glab_config(yaml);
        assert_eq!(cfg.default_host.as_deref(), Some("projects.dunordausud.net"));
        assert_eq!(cfg.hosts.len(), 2);
        assert_eq!(cfg.hosts[0].host, "gitlab.com");
        assert_eq!(cfg.hosts[0].token.as_deref(), Some("glpat-public123"));
        assert_eq!(cfg.hosts[1].host, "projects.dunordausud.net");
        assert_eq!(cfg.hosts[1].token.as_deref(), Some("glpat-selfhosted456"));
        assert_eq!(cfg.hosts[1].user.as_deref(), Some("qadmin"));
    }

    #[test]
    fn parses_user_projects_branches_commits_mrs_and_issues() {
        let user_json = json!({ "id": 7, "username": "alice", "name": "Alice" });
        assert_eq!(parse_user_response(&user_json).unwrap(), "alice");

        let host = "https://projects.dunordausud.net";
        let projects_json = json!([
            {
                "id": 101,
                "path_with_namespace": "team/brain",
                "description": "Base de connaissances",
                "default_branch": "main",
                "web_url": "https://projects.dunordausud.net/team/brain"
            }
        ]);
        let projects = parse_projects(&projects_json, host);
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].kind, "project");
        assert_eq!(projects[0].title, "team/brain");
        assert_eq!(projects[0].subtitle, "Base de connaissances");
        assert_eq!(
            projects[0].markdown,
            "[@gitlab:project team/brain](https://projects.dunordausud.net/team/brain)"
        );

        let branches_json = json!([
            {
                "name": "feat/gitlab-connector",
                "default": false,
                "web_url": "https://projects.dunordausud.net/team/brain/-/tree/feat/gitlab-connector",
                "commit": {
                    "short_id": "a1b2c3d4",
                    "title": "Add GitLab connector"
                }
            }
        ]);
        let branches = parse_branches(&branches_json, host, "team/brain");
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].kind, "branch");
        assert_eq!(branches[0].title, "feat/gitlab-connector");
        assert!(branches[0].subtitle.contains("a1b2c3d4"));
        assert_eq!(
            branches[0].markdown,
            "[@gitlab:branch feat/gitlab-connector](https://projects.dunordausud.net/team/brain/-/tree/feat/gitlab-connector)"
        );

        let commits_json = json!([
            {
                "id": "a1b2c3d4e5f67890",
                "short_id": "a1b2c3d4",
                "title": "Fix OAuth header",
                "author_name": "Alice",
                "authored_date": "2026-12-20T10:00:00Z",
                "web_url": "https://projects.dunordausud.net/team/brain/-/commit/a1b2c3d4e5f67890"
            },
            {
                "id": "deadbeef12345678",
                "short_id": "deadbeef",
                "title": "Update README",
                "author_name": "Bob",
                "authored_date": "2026-12-19T10:00:00Z",
                "web_url": "https://projects.dunordausud.net/team/brain/-/commit/deadbeef12345678"
            }
        ]);
        let filtered = parse_commits(&commits_json, host, "team/brain", "alice");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].kind, "commit");
        assert_eq!(filtered[0].title, "a1b2c3d4 Fix OAuth header");
        assert!(filtered[0].subtitle.contains("Alice"));
        assert!(filtered[0].subtitle.contains("2026-12-20"));

        let by_sha = parse_commits(&commits_json, host, "team/brain", "deadb");
        assert_eq!(by_sha.len(), 1);
        assert_eq!(by_sha[0].title, "deadbeef Update README");

        let mrs_json = json!([
            {
                "id": 500,
                "iid": 12,
                "title": "Support self-hosted GitLab",
                "state": "opened",
                "source_branch": "feat/gitlab",
                "target_branch": "main",
                "author": { "username": "alice" },
                "references": { "full": "team/brain!12" },
                "web_url": "https://projects.dunordausud.net/team/brain/-/merge_requests/12"
            }
        ]);
        let mrs = parse_merge_requests(&mrs_json);
        assert_eq!(mrs.len(), 1);
        assert_eq!(mrs[0].kind, "pr");
        assert_eq!(mrs[0].title, "!12 Support self-hosted GitLab");
        assert!(mrs[0].subtitle.contains("feat/gitlab → main"));
        assert_eq!(
            mrs[0].markdown,
            "[@gitlab:pr !12 Support self-hosted GitLab](https://projects.dunordausud.net/team/brain/-/merge_requests/12)"
        );

        let issues_json = json!([
            {
                "id": 900,
                "iid": 42,
                "title": "Ajouter détection glab CLI",
                "state": "opened",
                "author": { "username": "quentin" },
                "references": { "full": "team/brain#42" },
                "web_url": "https://projects.dunordausud.net/team/brain/-/issues/42"
            }
        ]);
        let issues = parse_issues(&issues_json);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, "issue");
        assert_eq!(issues[0].title, "#42 Ajouter détection glab CLI");
        assert!(issues[0].subtitle.contains("@quentin"));
        assert_eq!(
            issues[0].markdown,
            "[@gitlab:issue #42 Ajouter détection glab CLI](https://projects.dunordausud.net/team/brain/-/issues/42)"
        );
    }

    #[test]
    fn interleaves_multi_kind_results_respecting_limit() {
        let mk = |id: &str, kind: &str| ExternalResource {
            id: id.into(),
            connector: "gitlab".into(),
            kind: kind.into(),
            title: id.into(),
            subtitle: String::new(),
            url: None,
            preview: None,
            markdown: format!("`@gitlab:{kind} {id}`"),
        };
        let res = interleave_resources(
            vec![
                vec![mk("p1", "project"), mk("p2", "project")],
                vec![mk("m1", "pr")],
                vec![mk("i1", "issue"), mk("i2", "issue")],
            ],
            4,
        );
        let ids: Vec<&str> = res.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["p1", "m1", "i1", "p2"]);
    }
}
