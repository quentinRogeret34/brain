use crate::cli_agent::resolve_binary;
use crate::connectors::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};
use anyhow::{Context, Result, anyhow, bail};
use futures_util::future::{join, join3, join5};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, USER_AGENT};
use serde::Deserialize;
use std::collections::HashSet;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const API_BASE: &str = "https://api.github.com";
const USER_AGENT_VALUE: &str = "brain-app";
const ACCEPT_VALUE: &str = "application/vnd.github+json";
const API_VERSION_HEADER: &str = "x-github-api-version";
const API_VERSION_VALUE: &str = "2022-11-28";
const CLI_TIMEOUT: Duration = Duration::from_secs(3);

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "github".to_string(),
        name: "GitHub".to_string(),
        category: "code".to_string(),
        description: "Dépôts, branches, commits, pull requests et issues GitHub.".to_string(),
        icon: "git-branch".to_string(),
        resource_kinds: vec![
            "repo".to_string(),
            "branch".to_string(),
            "commit".to_string(),
            "pr".to_string(),
            "issue".to_string(),
        ],
        one_click_hint: "Détecte automatiquement gh CLI connecté, sinon un token GitHub suffit."
            .to_string(),
        fields: vec![
            ConnectorField {
                key: "default_repo".to_string(),
                label: "Dépôt par défaut (optionnel)".to_string(),
                placeholder: "owner/repo".to_string(),
                secret: false,
                required: false,
                default_value: None,
                hint: Some(
                    "Utilisé pour lister plus rapidement les branches, commits, PR et issues."
                        .to_string(),
                ),
            },
            ConnectorField {
                key: "token".to_string(),
                label: "Personal Access Token (optionnel si gh CLI est connecté)".to_string(),
                placeholder: "ghp_...".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: Some(
                    "Laissez vide si gh CLI est déjà authentifié sur cette machine.".to_string(),
                ),
            },
        ],
        supports_cli_auth: true,
    }
}

pub(crate) fn gh_cli_token() -> Option<String> {
    let bin = resolve_binary("gh")?;
    let mut child = Command::new(bin)
        .args(["auth", "token"])
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let mut stdout = child.stdout.take()?;
    let reader_handle = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        out
    });

    let deadline = Instant::now() + CLI_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    }?;

    if !status.success() {
        return None;
    }

    let raw = reader_handle.join().ok()?;
    let token = raw.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

pub fn detect_cli() -> Option<String> {
    gh_cli_token().map(|_| "gh CLI authentifié".to_string())
}

fn resolve_token(secrets: &ConnectorSecrets) -> Option<String> {
    resolve_token_with_fallback(secrets, gh_cli_token)
}

fn resolve_token_with_fallback<F>(secrets: &ConnectorSecrets, cli_fallback: F) -> Option<String>
where
    F: FnOnce() -> Option<String>,
{
    if let Some(tok) = secrets
        .values
        .get("token")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        return Some(tok.to_string());
    }
    cli_fallback()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn build_headers(token: &str) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    let auth = HeaderValue::from_str(&format!("Bearer {token}"))
        .context("Token GitHub invalide pour l'en-tête Authorization")?;
    headers.insert(AUTHORIZATION, auth);
    headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    headers.insert(ACCEPT, HeaderValue::from_static(ACCEPT_VALUE));
    headers.insert(
        HeaderName::from_static(API_VERSION_HEADER),
        HeaderValue::from_static(API_VERSION_VALUE),
    );
    Ok(headers)
}

#[derive(Debug, Deserialize)]
struct GhErrorBody {
    message: Option<String>,
}

async fn github_get_text(
    client: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
    headers: &HeaderMap,
) -> Result<String> {
    let resp = client
        .get(url)
        .headers(headers.clone())
        .query(query)
        .send()
        .await
        .with_context(|| format!("Requête GitHub impossible ({url})"))?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let detail = serde_json::from_str::<GhErrorBody>(&body)
            .ok()
            .and_then(|e| e.message)
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| {
                let trimmed = body.trim();
                if trimmed.is_empty() {
                    status
                        .canonical_reason()
                        .unwrap_or("Erreur HTTP")
                        .to_string()
                } else {
                    trimmed.chars().take(180).collect()
                }
            });
        bail!("GitHub API ({}) : {}", status.as_u16(), detail);
    }
    Ok(body)
}

#[derive(Debug, Deserialize)]
struct GhUser {
    login: String,
}

fn parse_user_login_json(body: &str) -> Result<String> {
    let user: GhUser =
        serde_json::from_str(body).context("Réponse GitHub /user invalide")?;
    let login = user.login.trim();
    if login.is_empty() {
        bail!("Réponse GitHub /user sans identifiant");
    }
    Ok(login.to_string())
}

pub async fn test_connection(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let token = resolve_token(secrets)
        .ok_or_else(|| anyhow!("Aucun token GitHub configuré et gh CLI n'est pas authentifié."))?;
    let headers = build_headers(&token)?;
    let url = format!("{API_BASE}/user");
    let body = github_get_text(client, &url, &[], &headers).await?;
    let login = parse_user_login_json(&body)?;
    test_result_ok(format!("Connecté à GitHub (@{login})"))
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

    let token = resolve_token(secrets)
        .ok_or_else(|| anyhow!("Aucun token GitHub configuré et gh CLI n'est pas authentifié."))?;
    let headers = build_headers(&token)?;
    let q = query.trim();
    let default_repo = config
        .settings
        .get("default_repo")
        .and_then(|raw| normalize_repo(raw));

    let normalized_kind = kind_filter
        .map(|k| k.trim().to_ascii_lowercase())
        .filter(|k| !k.is_empty());

    match normalized_kind.as_deref() {
        Some("repo" | "repos" | "repository") => {
            fetch_repos(client, &headers, q, limit).await
        }
        Some("branch" | "branches") => {
            let repo = match default_repo {
                Some(r) => Some(r),
                None => resolve_fallback_repo(client, &headers, q).await?,
            };
            match repo {
                Some(r) => fetch_branches(client, &headers, &r, q, limit).await,
                None => Ok(Vec::new()),
            }
        }
        Some("commit" | "commits") => {
            let repo = match default_repo {
                Some(r) => Some(r),
                None => resolve_fallback_repo(client, &headers, "").await?,
            };
            match repo {
                Some(r) => fetch_commits(client, &headers, &r, q, limit).await,
                None => Ok(Vec::new()),
            }
        }
        Some("pr" | "prs" | "pull_request" | "pull_requests") => {
            fetch_issues_or_prs(client, &headers, q, "pr", default_repo.as_deref(), limit).await
        }
        Some("issue" | "issues") => {
            fetch_issues_or_prs(client, &headers, q, "issue", default_repo.as_deref(), limit).await
        }
        Some(_) => Ok(Vec::new()),
        None => {
            let per_kind = limit.clamp(1, 15);
            if let Some(repo) = default_repo.as_deref() {
                let (repos_res, prs_res, issues_res, commits_res, branches_res) = join5(
                    fetch_repos(client, &headers, q, per_kind),
                    fetch_issues_or_prs(client, &headers, q, "pr", Some(repo), per_kind),
                    fetch_issues_or_prs(client, &headers, q, "issue", Some(repo), per_kind),
                    fetch_commits(client, &headers, repo, q, per_kind),
                    fetch_branches(client, &headers, repo, q, per_kind),
                )
                .await;
                combine_mixed_results(
                    vec![repos_res, prs_res, issues_res, commits_res, branches_res],
                    limit,
                )
            } else {
                let (repos_res, prs_res, issues_res) = join3(
                    fetch_repos(client, &headers, q, per_kind),
                    fetch_issues_or_prs(client, &headers, q, "pr", None, per_kind),
                    fetch_issues_or_prs(client, &headers, q, "issue", None, per_kind),
                )
                .await;

                let first_repo = repos_res
                    .as_ref()
                    .ok()
                    .and_then(|items| items.first())
                    .and_then(|r| normalize_repo(&r.title));

                let mut all_results = vec![repos_res, prs_res, issues_res];
                if let Some(repo) = first_repo.as_deref() {
                    let (commits_res, branches_res) = join(
                        fetch_commits(client, &headers, repo, q, per_kind),
                        fetch_branches(client, &headers, repo, q, per_kind),
                    )
                    .await;
                    all_results.push(commits_res);
                    all_results.push(branches_res);
                }

                combine_mixed_results(all_results, limit)
            }
        }
    }
}

fn combine_mixed_results(
    results: Vec<Result<Vec<ExternalResource>>>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let mut groups = Vec::new();
    let mut first_err: Option<anyhow::Error> = None;
    let mut any_ok = false;

    for res in results {
        match res {
            Ok(items) => {
                any_ok = true;
                groups.push(items);
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }

    if !any_ok
        && let Some(err) = first_err
    {
        return Err(err);
    }

    Ok(interleave_resources(groups, limit))
}

fn interleave_resources(
    groups: Vec<Vec<ExternalResource>>,
    limit: usize,
) -> Vec<ExternalResource> {
    let mut out = Vec::with_capacity(limit);
    let mut seen = HashSet::new();
    let max_len = groups.iter().map(Vec::len).max().unwrap_or(0);

    for idx in 0..max_len {
        for group in &groups {
            if out.len() >= limit {
                return out;
            }
            if let Some(item) = group.get(idx)
                && seen.insert(item.id.clone())
            {
                out.push(item.clone());
            }
        }
    }

    out
}

async fn resolve_fallback_repo(
    client: &reqwest::Client,
    headers: &HeaderMap,
    query: &str,
) -> Result<Option<String>> {
    let repos = fetch_repos(client, headers, query, 1).await?;
    if let Some(first) = repos.first() {
        return Ok(normalize_repo(&first.title));
    }
    if !query.is_empty() {
        let recent = fetch_repos(client, headers, "", 1).await?;
        if let Some(first) = recent.first() {
            return Ok(normalize_repo(&first.title));
        }
    }
    Ok(None)
}

async fn fetch_repos(
    client: &reqwest::Client,
    headers: &HeaderMap,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let url = format!("{API_BASE}/user/repos");
    let params = vec![
        ("sort", "updated".to_string()),
        ("per_page", "15".to_string()),
    ];
    let body = github_get_text(client, &url, &params, headers).await?;
    let mut items = parse_repos_json(&body, query, limit)?;

    if items.is_empty() && !query.is_empty() {
        let search_url = format!("{API_BASE}/search/repositories");
        let per_page = limit.clamp(1, 15).to_string();
        let search_params = vec![("q", query.to_string()), ("per_page", per_page)];
        let search_body = github_get_text(client, &search_url, &search_params, headers).await?;
        items = parse_repos_json(&search_body, "", limit)?;
    }

    Ok(items)
}

async fn fetch_branches(
    client: &reqwest::Client,
    headers: &HeaderMap,
    repo: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let url = format!("{API_BASE}/repos/{repo}/branches");
    let params = vec![("per_page", "15".to_string())];
    let body = github_get_text(client, &url, &params, headers).await?;
    parse_branches_json(repo, &body, query, limit)
}

async fn fetch_commits(
    client: &reqwest::Client,
    headers: &HeaderMap,
    repo: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let url = format!("{API_BASE}/repos/{repo}/commits");
    let params = vec![("per_page", "12".to_string())];
    let body = github_get_text(client, &url, &params, headers).await?;
    parse_commits_json(repo, &body, query, limit)
}

async fn fetch_issues_or_prs(
    client: &reqwest::Client,
    headers: &HeaderMap,
    query: &str,
    kind: &str,
    default_repo: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let search_q = build_issue_search_query(query, kind, default_repo);
    let url = format!("{API_BASE}/search/issues");
    let per_page = limit.clamp(1, 15).to_string();
    let params = vec![("q", search_q), ("per_page", per_page)];
    let body = github_get_text(client, &url, &params, headers).await?;
    parse_issues_json(&body, Some(kind), limit)
}

fn build_issue_search_query(query: &str, kind: &str, default_repo: Option<&str>) -> String {
    let trimmed = query.trim();
    let mut parts = Vec::new();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_string());
    }
    let kind_qualifier = if kind == "pr" { "is:pr" } else { "is:issue" };
    if !trimmed.contains(kind_qualifier) {
        parts.push(kind_qualifier.to_string());
    }
    if let Some(repo) = default_repo {
        if !trimmed.contains("repo:") {
            parts.push(format!("repo:{repo}"));
        }
    } else if trimmed.is_empty() {
        parts.push("involves:@me".to_string());
    }
    parts.join(" ")
}

fn normalize_repo(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "github.com/",
    ] {
        if let Some(stripped) = s.strip_prefix(prefix) {
            s = stripped;
            break;
        }
    }
    s = s.trim_matches('/');
    if let Some(stripped) = s.strip_suffix(".git") {
        s = stripped;
    }
    let mut parts = s.split('/');
    let owner = parts.next()?.trim();
    let repo = parts.next()?.trim();
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return None;
    }
    if owner.chars().any(char::is_whitespace) || repo.chars().any(char::is_whitespace) {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

fn encode_branch_path(branch: &str) -> String {
    let mut encoded = String::with_capacity(branch.len());
    for byte in branch.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(byte as char);
            }
            other => {
                encoded.push_str(&format!("%{other:02X}"));
            }
        }
    }
    encoded
}

fn compact_preview(text: &str, max_chars: usize) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let mut chars = collapsed.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        Some(format!("{head}…"))
    } else {
        Some(head)
    }
}

fn matches_query(haystack: &str, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let lower_haystack = haystack.to_ascii_lowercase();
    q.split_whitespace()
        .all(|term| lower_haystack.contains(&term.to_ascii_lowercase()))
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    full_name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    stargazers_count: u64,
    #[serde(default)]
    private: bool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum GhReposPayload {
    List(Vec<GhRepo>),
    Search { items: Vec<GhRepo> },
}

fn parse_repos_json(body: &str, query: &str, limit: usize) -> Result<Vec<ExternalResource>> {
    let payload: GhReposPayload =
        serde_json::from_str(body).context("Réponse GitHub dépôts invalide")?;
    let repos = match payload {
        GhReposPayload::List(list) => list,
        GhReposPayload::Search { items } => items,
    };

    let mut out = Vec::new();
    for repo in repos {
        if out.len() >= limit {
            break;
        }
        let search_blob = format!(
            "{} {}",
            repo.full_name,
            repo.description.as_deref().unwrap_or("")
        );
        if !matches_query(&search_blob, query) {
            continue;
        }

        let mut meta = Vec::new();
        if let Some(lang) = repo.language.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            meta.push(lang.to_string());
        }
        if repo.stargazers_count > 0 {
            meta.push(format!("★ {}", repo.stargazers_count));
        }
        if repo.private {
            meta.push("privé".to_string());
        }
        let subtitle = if meta.is_empty() {
            "Dépôt GitHub".to_string()
        } else {
            meta.join(" · ")
        };

        let url = repo
            .html_url
            .filter(|u| !u.trim().is_empty())
            .or_else(|| Some(format!("https://github.com/{}", repo.full_name)));
        let title = repo.full_name.clone();
        let preview = repo
            .description
            .as_deref()
            .and_then(|d| compact_preview(d, 160));
        let markdown = format_mention_markdown("github", "repo", &title, url.as_deref());

        out.push(ExternalResource {
            id: format!("github:repo:{}", repo.full_name),
            connector: "github".to_string(),
            kind: "repo".to_string(),
            title,
            subtitle,
            url,
            preview,
            markdown,
        });
    }

    Ok(out)
}

#[derive(Debug, Deserialize)]
struct GhBranchCommit {
    #[serde(default)]
    sha: String,
}

#[derive(Debug, Deserialize)]
struct GhBranch {
    name: String,
    #[serde(default)]
    commit: Option<GhBranchCommit>,
    #[serde(default)]
    protected: bool,
}

fn parse_branches_json(
    repo: &str,
    body: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let branches: Vec<GhBranch> =
        serde_json::from_str(body).context("Réponse GitHub branches invalide")?;
    let mut out = Vec::new();

    for branch in branches {
        if out.len() >= limit {
            break;
        }
        let search_blob = format!("{} {}", repo, branch.name);
        if !matches_query(&search_blob, query) {
            continue;
        }

        let short_sha: String = branch
            .commit
            .as_ref()
            .map(|c| c.sha.chars().take(7).collect())
            .unwrap_or_default();

        let mut meta = vec![repo.to_string()];
        if !short_sha.is_empty() {
            meta.push(short_sha.clone());
        }
        if branch.protected {
            meta.push("protégée".to_string());
        }

        let url = Some(format!(
            "https://github.com/{repo}/tree/{}",
            encode_branch_path(&branch.name)
        ));
        let title = branch.name.clone();
        let preview = if short_sha.is_empty() {
            None
        } else {
            Some(format!("Commit {short_sha}"))
        };
        let markdown = format_mention_markdown("github", "branch", &title, url.as_deref());

        out.push(ExternalResource {
            id: format!("github:branch:{repo}:{}", branch.name),
            connector: "github".to_string(),
            kind: "branch".to_string(),
            title,
            subtitle: meta.join(" · "),
            url,
            preview,
            markdown,
        });
    }

    Ok(out)
}

#[derive(Debug, Deserialize)]
struct GhCommitAuthor {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhCommitDetail {
    #[serde(default)]
    message: String,
    #[serde(default)]
    author: Option<GhCommitAuthor>,
}

#[derive(Debug, Deserialize)]
struct GhSimpleUser {
    #[serde(default)]
    login: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhCommit {
    sha: String,
    #[serde(default)]
    html_url: Option<String>,
    commit: GhCommitDetail,
    #[serde(default)]
    author: Option<GhSimpleUser>,
}

fn parse_commits_json(
    repo: &str,
    body: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let commits: Vec<GhCommit> =
        serde_json::from_str(body).context("Réponse GitHub commits invalide")?;
    let mut out = Vec::new();

    for item in commits {
        if out.len() >= limit {
            break;
        }

        let short_sha: String = item.sha.chars().take(7).collect();
        let first_line = item
            .commit
            .message
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        let author = item
            .author
            .as_ref()
            .and_then(|u| u.login.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|l| format!("@{l}"))
            .or_else(|| {
                item.commit
                    .author
                    .as_ref()
                    .and_then(|a| a.name.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "auteur inconnu".to_string());

        let search_blob = format!("{} {} {} {}", item.sha, first_line, author, repo);
        if !matches_query(&search_blob, query) {
            continue;
        }

        let title = if first_line.is_empty() {
            short_sha.clone()
        } else {
            format!("{short_sha} {first_line}")
        };

        let mut meta = vec![repo.to_string(), author];
        if let Some(date) = item
            .commit
            .author
            .as_ref()
            .and_then(|a| a.date.as_deref())
            .and_then(|d| d.get(..10))
        {
            meta.push(date.to_string());
        }

        let url = item
            .html_url
            .filter(|u| !u.trim().is_empty())
            .or_else(|| Some(format!("https://github.com/{repo}/commit/{}", item.sha)));

        let body_rest = item
            .commit
            .message
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ");
        let preview = compact_preview(&body_rest, 160).or_else(|| compact_preview(&first_line, 160));

        let markdown = format_mention_markdown("github", "commit", &title, url.as_deref());

        out.push(ExternalResource {
            id: format!("github:commit:{repo}:{short_sha}"),
            connector: "github".to_string(),
            kind: "commit".to_string(),
            title,
            subtitle: meta.join(" · "),
            url,
            preview,
            markdown,
        });
    }

    Ok(out)
}

#[derive(Debug, Deserialize)]
struct GhIssueSearchResponse {
    #[serde(default)]
    items: Vec<GhIssueItem>,
}

#[derive(Debug, Deserialize)]
struct GhIssueItem {
    number: u64,
    title: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    repository_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    user: Option<GhSimpleUser>,
    #[serde(default)]
    pull_request: Option<serde_json::Value>,
}

fn repo_from_api_url(repository_url: Option<&str>) -> Option<String> {
    let url = repository_url?.trim();
    url.strip_prefix("https://api.github.com/repos/")
        .and_then(normalize_repo)
}

fn parse_issues_json(
    body: &str,
    kind_override: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let parsed: GhIssueSearchResponse =
        serde_json::from_str(body).context("Réponse GitHub issues/PR invalide")?;
    let mut out = Vec::new();

    for item in parsed.items.into_iter().take(limit) {
        let kind = match kind_override {
            Some("pr") => "pr",
            Some("issue") => "issue",
            _ => {
                if item.pull_request.is_some() {
                    "pr"
                } else {
                    "issue"
                }
            }
        };

        let repo_name = repo_from_api_url(item.repository_url.as_deref());
        let state_label = if item.draft {
            "brouillon"
        } else if item.state.eq_ignore_ascii_case("closed") {
            "fermé"
        } else {
            "ouvert"
        };

        let mut meta = Vec::new();
        if let Some(ref repo) = repo_name {
            meta.push(repo.clone());
        }
        meta.push(state_label.to_string());
        if let Some(login) = item
            .user
            .as_ref()
            .and_then(|u| u.login.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            meta.push(format!("@{login}"));
        }

        let clean_title = item.title.trim();
        let title = format!("#{} {clean_title}", item.number);
        let url = item.html_url.filter(|u| !u.trim().is_empty());
        let preview = item.body.as_deref().and_then(|b| compact_preview(b, 160));
        let markdown = format_mention_markdown("github", kind, &title, url.as_deref());

        let id_scope = repo_name.as_deref().unwrap_or("github");
        out.push(ExternalResource {
            id: format!("github:{kind}:{id_scope}#{}", item.number),
            connector: "github".to_string(),
            kind: kind.to_string(),
            title,
            subtitle: meta.join(" · "),
            url,
            preview,
            markdown,
        });
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn spec_matches_contract() {
        let s = spec();
        assert_eq!(s.id, "github");
        assert_eq!(s.category, "code");
        assert_eq!(s.icon, "git-branch");
        assert!(s.supports_cli_auth);
        assert_eq!(
            s.resource_kinds,
            vec!["repo", "branch", "commit", "pr", "issue"]
        );
        assert_eq!(
            s.one_click_hint,
            "Détecte automatiquement gh CLI connecté, sinon un token GitHub suffit."
        );
        assert_eq!(s.fields.len(), 2);

        let default_repo = &s.fields[0];
        assert_eq!(default_repo.key, "default_repo");
        assert_eq!(default_repo.label, "Dépôt par défaut (optionnel)");
        assert_eq!(default_repo.placeholder, "owner/repo");
        assert!(!default_repo.secret);
        assert!(!default_repo.required);

        let token = &s.fields[1];
        assert_eq!(token.key, "token");
        assert_eq!(
            token.label,
            "Personal Access Token (optionnel si gh CLI est connecté)"
        );
        assert_eq!(token.placeholder, "ghp_...");
        assert!(token.secret);
        assert!(!token.required);
    }

    #[test]
    fn token_resolution_prefers_secret_then_cli_fallback() {
        let mut values = HashMap::new();
        values.insert("token".to_string(), "  ghp_explicit_123  ".to_string());
        let secrets = ConnectorSecrets { values };
        assert_eq!(
            resolve_token_with_fallback(&secrets, || Some("gho_cli_fallback".to_string())),
            Some("ghp_explicit_123".to_string())
        );

        let empty_secrets = ConnectorSecrets::default();
        assert_eq!(
            resolve_token_with_fallback(&empty_secrets, || Some("gho_cli_fallback".to_string())),
            Some("gho_cli_fallback".to_string())
        );

        let mut blank_values = HashMap::new();
        blank_values.insert("token".to_string(), "   ".to_string());
        let blank_secrets = ConnectorSecrets {
            values: blank_values,
        };
        assert_eq!(resolve_token_with_fallback(&blank_secrets, || None), None);
    }

    #[test]
    fn normalizes_repo_inputs() {
        assert_eq!(normalize_repo("acme/brain"), Some("acme/brain".to_string()));
        assert_eq!(
            normalize_repo("  https://github.com/acme/brain.git/ "),
            Some("acme/brain".to_string())
        );
        assert_eq!(
            normalize_repo("github.com/acme/brain"),
            Some("acme/brain".to_string())
        );
        assert_eq!(normalize_repo("only-owner"), None);
        assert_eq!(normalize_repo("a/b/c"), None);
        assert_eq!(normalize_repo(""), None);
    }

    #[test]
    fn builds_issue_and_pr_search_queries() {
        assert_eq!(
            build_issue_search_query("", "pr", None),
            "is:pr involves:@me"
        );
        assert_eq!(
            build_issue_search_query("", "issue", Some("acme/brain")),
            "is:issue repo:acme/brain"
        );
        assert_eq!(
            build_issue_search_query("oauth", "pr", Some("acme/brain")),
            "oauth is:pr repo:acme/brain"
        );
        assert_eq!(
            build_issue_search_query("crash", "issue", None),
            "crash is:issue"
        );
    }

    #[test]
    fn parses_repos_and_formats_mention_markdown() {
        let json = r#"[
            {
                "full_name": "acme/brain",
                "description": "Local-first knowledge workspace",
                "html_url": "https://github.com/acme/brain",
                "language": "Rust",
                "stargazers_count": 42,
                "private": true
            },
            {
                "full_name": "acme/other",
                "description": "Misc utilities",
                "html_url": "https://github.com/acme/other",
                "language": "TypeScript",
                "stargazers_count": 0,
                "private": false
            }
        ]"#;

        let filtered = parse_repos_json(json, "brain", 10).unwrap();
        assert_eq!(filtered.len(), 1);
        let r = &filtered[0];
        assert_eq!(r.id, "github:repo:acme/brain");
        assert_eq!(r.connector, "github");
        assert_eq!(r.kind, "repo");
        assert_eq!(r.title, "acme/brain");
        assert_eq!(r.subtitle, "Rust · ★ 42 · privé");
        assert_eq!(r.url.as_deref(), Some("https://github.com/acme/brain"));
        assert_eq!(r.preview.as_deref(), Some("Local-first knowledge workspace"));
        assert_eq!(
            r.markdown,
            "[@github:repo acme/brain](https://github.com/acme/brain)"
        );

        let search_json = r#"{"items":[{"full_name":"rust-lang/rust","description":"Rust compiler","html_url":"https://github.com/rust-lang/rust","language":"Rust","stargazers_count":99,"private":false}]}"#;
        let searched = parse_repos_json(search_json, "", 5).unwrap();
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].title, "rust-lang/rust");
    }

    #[test]
    fn parses_branches_and_formats_mention_markdown() {
        let json = r#"[
            {"name": "main", "commit": {"sha": "abcdef1234567890"}, "protected": true},
            {"name": "feat/connectors", "commit": {"sha": "1234567890abcdef"}, "protected": false}
        ]"#;

        let all = parse_branches_json("acme/brain", json, "", 10).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].kind, "branch");
        assert_eq!(all[0].title, "main");
        assert_eq!(all[0].subtitle, "acme/brain · abcdef1 · protégée");
        assert_eq!(
            all[0].url.as_deref(),
            Some("https://github.com/acme/brain/tree/main")
        );
        assert_eq!(
            all[0].markdown,
            "[@github:branch main](https://github.com/acme/brain/tree/main)"
        );

        let filtered = parse_branches_json("acme/brain", json, "conn", 10).unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "feat/connectors");
        assert_eq!(
            filtered[0].url.as_deref(),
            Some("https://github.com/acme/brain/tree/feat/connectors")
        );
    }

    #[test]
    fn parses_commits_with_short_sha_first_line_and_author() {
        let json = r#"[
            {
                "sha": "9f8e7d6c5b4a3210",
                "html_url": "https://github.com/acme/brain/commit/9f8e7d6c5b4a3210",
                "commit": {
                    "message": "feat: add github connector\n\nSupports repos, branches, commits, PRs and issues.",
                    "author": { "name": "Quentin", "date": "2026-12-20T22:10:00Z" }
                },
                "author": { "login": "quentin" }
            }
        ]"#;

        let commits = parse_commits_json("acme/brain", json, "", 10).unwrap();
        assert_eq!(commits.len(), 1);
        let c = &commits[0];
        assert_eq!(c.id, "github:commit:acme/brain:9f8e7d6");
        assert_eq!(c.kind, "commit");
        assert_eq!(c.title, "9f8e7d6 feat: add github connector");
        assert_eq!(c.subtitle, "acme/brain · @quentin · 2026-12-20");
        assert_eq!(
            c.preview.as_deref(),
            Some("Supports repos, branches, commits, PRs and issues.")
        );
        assert_eq!(
            c.markdown,
            "[@github:commit 9f8e7d6 feat: add github connector](https://github.com/acme/brain/commit/9f8e7d6c5b4a3210)"
        );
    }

    #[test]
    fn parses_prs_and_issues_with_sanitized_mention_markdown() {
        let pr_json = r#"{
            "items": [
                {
                    "number": 128,
                    "title": "[feat] Add GitHub connector",
                    "state": "open",
                    "draft": true,
                    "html_url": "https://github.com/acme/brain/pull/128",
                    "repository_url": "https://api.github.com/repos/acme/brain",
                    "body": "Implements GitHub search and gh CLI fallback.",
                    "user": { "login": "alice" },
                    "pull_request": { "url": "https://api.github.com/repos/acme/brain/pulls/128" }
                }
            ]
        }"#;

        let prs = parse_issues_json(pr_json, Some("pr"), 10).unwrap();
        assert_eq!(prs.len(), 1);
        let pr = &prs[0];
        assert_eq!(pr.id, "github:pr:acme/brain#128");
        assert_eq!(pr.kind, "pr");
        assert_eq!(pr.title, "#128 [feat] Add GitHub connector");
        assert_eq!(pr.subtitle, "acme/brain · brouillon · @alice");
        assert_eq!(
            pr.markdown,
            "[@github:pr #128 feat Add GitHub connector](https://github.com/acme/brain/pull/128)"
        );

        let issue_json = r#"{
            "items": [
                {
                    "number": 42,
                    "title": "Fix sync conflict edge case",
                    "state": "closed",
                    "draft": false,
                    "html_url": "https://github.com/acme/brain/issues/42",
                    "repository_url": "https://api.github.com/repos/acme/brain",
                    "body": "Details about LWW merge.",
                    "user": { "login": "bob" }
                }
            ]
        }"#;

        let issues = parse_issues_json(issue_json, Some("issue"), 10).unwrap();
        assert_eq!(issues.len(), 1);
        let issue = &issues[0];
        assert_eq!(issue.id, "github:issue:acme/brain#42");
        assert_eq!(issue.kind, "issue");
        assert_eq!(issue.title, "#42 Fix sync conflict edge case");
        assert_eq!(issue.subtitle, "acme/brain · fermé · @bob");
        assert_eq!(
            issue.markdown,
            "[@github:issue #42 Fix sync conflict edge case](https://github.com/acme/brain/issues/42)"
        );
    }

    #[test]
    fn parses_user_login_response() {
        assert_eq!(
            parse_user_login_json(r#"{"login":"octocat","id":1}"#).unwrap(),
            "octocat"
        );
        assert!(parse_user_login_json(r#"{"login":"  "}"#).is_err());
    }

    #[test]
    fn interleaves_mixed_results_up_to_limit() {
        let mk = |id: &str| ExternalResource {
            id: id.to_string(),
            connector: "github".to_string(),
            kind: "repo".to_string(),
            title: id.to_string(),
            subtitle: String::new(),
            url: None,
            preview: None,
            markdown: format!("`@github:repo {id}`"),
        };
        let mixed = interleave_resources(
            vec![
                vec![mk("r1"), mk("r2")],
                vec![mk("p1"), mk("p2")],
                vec![mk("i1")],
            ],
            4,
        );
        let ids: Vec<&str> = mixed.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["r1", "p1", "i1", "r2"]);
    }
}
