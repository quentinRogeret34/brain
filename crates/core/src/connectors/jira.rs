use anyhow::{Context, Result, bail};
use base64::Engine;
use futures_util::future::join;
use serde::Deserialize;

use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};

const CONNECTOR_ID: &str = "jira";
const ISSUE_FIELDS: &str = "summary,status,project,issuetype,priority";
const PROJECT_MAX_RESULTS: usize = 10;

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: CONNECTOR_ID.into(),
        name: "Jira".into(),
        category: "tasks".into(),
        description: "Recherche tes tickets Jira et projets Atlassian Cloud pour les mentionner dans tes notes.".into(),
        icon: "ticket".into(),
        resource_kinds: vec!["issue".into(), "project".into()],
        one_click_hint: "Mentionne tes tickets Jira (ex. PROJ-123) et projets dans tes notes."
            .into(),
        fields: vec![
            ConnectorField {
                key: "domain".into(),
                label: "Domaine Jira".into(),
                placeholder: "https://mon-equipe.atlassian.net".into(),
                secret: false,
                required: true,
                default_value: None,
                hint: None,
            },
            ConnectorField {
                key: "email".into(),
                label: "Email Atlassian".into(),
                placeholder: "quentin@exemple.com".into(),
                secret: false,
                required: true,
                default_value: None,
                hint: None,
            },
            ConnectorField {
                key: "api_token".into(),
                label: "API Token Atlassian".into(),
                placeholder: "ATATT3x...".into(),
                secret: true,
                required: true,
                default_value: None,
                hint: Some(
                    "Généré depuis id.atlassian.com/manage-profile/security/api-tokens.".into(),
                ),
            },
        ],
        supports_cli_auth: false,
    }
}

struct JiraCredentials {
    domain: String,
    email: String,
    auth_header: String,
}

pub fn normalize_domain(raw: &str) -> Result<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        bail!("Domaine Jira requis (ex. https://mon-equipe.atlassian.net)");
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("https://{trimmed}"))
    }
}

pub fn basic_auth_header(email: &str, api_token: &str) -> String {
    let raw = format!("{email}:{api_token}");
    let encoded = base64::engine::general_purpose::STANDARD.encode(raw.as_bytes());
    format!("Basic {encoded}")
}

fn credentials(config: &ConnectorConfig, secrets: &ConnectorSecrets) -> Result<JiraCredentials> {
    let domain_raw = config
        .settings
        .get("domain")
        .map(String::as_str)
        .unwrap_or("");
    let domain = normalize_domain(domain_raw)?;

    let email = config
        .settings
        .get("email")
        .or_else(|| secrets.values.get("email"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .context("Email Atlassian requis")?
        .to_string();

    let api_token = secrets
        .values
        .get("api_token")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .context("API Token Atlassian requis")?;

    let auth_header = basic_auth_header(&email, api_token);
    Ok(JiraCredentials {
        domain,
        email,
        auth_header,
    })
}

pub fn escape_jql(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '"' => out.push_str(r#"\""#),
            '\r' | '\n' | '\t' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

pub fn build_jql(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        "ORDER BY updated DESC".to_string()
    } else {
        let escaped = escape_jql(trimmed);
        format!(r#"summary ~ "{escaped}" OR key = "{escaped}" ORDER BY updated DESC"#)
    }
}

fn build_fallback_jql(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        "updated >= -365d ORDER BY updated DESC".to_string()
    } else {
        let escaped = escape_jql(trimmed);
        format!(r#"summary ~ "{escaped}" ORDER BY updated DESC"#)
    }
}

fn truncate_error_body(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.chars().count() <= 240 {
        trimmed.to_string()
    } else {
        let snippet: String = trimmed.chars().take(240).collect();
        format!("{snippet}…")
    }
}

#[derive(Debug, Deserialize)]
struct JiraMyself {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "emailAddress")]
    email_address: Option<String>,
    #[serde(rename = "accountId")]
    account_id: Option<String>,
}

fn parse_myself_display_name(body: &str, fallback_email: &str) -> Result<String> {
    let me: JiraMyself = serde_json::from_str(body)
        .with_context(|| format!("réponse Jira /myself inattendue : {}", truncate_error_body(body)))?;
    let name = me
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            me.email_address
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            me.account_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(fallback_email);
    Ok(name.to_string())
}

pub async fn test_connection(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let creds = credentials(config, secrets)?;
    let url = format!("{}/rest/api/3/myself", creds.domain);
    let resp = client
        .get(&url)
        .header("Authorization", &creds.auth_header)
        .header("Accept", "application/json")
        .send()
        .await
        .context("requête Jira /rest/api/3/myself impossible")?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("Jira HTTP {} : {}", status.as_u16(), truncate_error_body(&body));
    }

    let display_name = parse_myself_display_name(&body, &creds.email)?;
    test_result_ok(format!("Connecté à Jira ({display_name})"))
}

#[derive(Debug, Deserialize)]
struct JiraIssueSearchResponse {
    #[serde(default)]
    issues: Vec<JiraIssue>,
}

#[derive(Debug, Deserialize)]
struct JiraIssue {
    key: String,
    #[serde(default)]
    fields: JiraIssueFields,
}

#[derive(Debug, Default, Deserialize)]
struct JiraIssueFields {
    summary: Option<String>,
    status: Option<JiraNamed>,
    project: Option<JiraProjectRef>,
    issuetype: Option<JiraNamed>,
    priority: Option<JiraNamed>,
}

#[derive(Debug, Deserialize)]
struct JiraNamed {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JiraProjectRef {
    key: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JiraProjectSearchResponse {
    #[serde(default)]
    values: Vec<JiraProject>,
}

#[derive(Debug, Deserialize)]
struct JiraProject {
    key: String,
    name: String,
    #[serde(rename = "projectTypeKey")]
    project_type_key: Option<String>,
}

pub fn parse_issues_response(body: &str, domain: &str) -> Result<Vec<ExternalResource>> {
    let parsed: JiraIssueSearchResponse = serde_json::from_str(body)
        .with_context(|| format!("réponse Jira issues inattendue : {}", truncate_error_body(body)))?;
    let base = domain.trim_end_matches('/');

    let mut out = Vec::with_capacity(parsed.issues.len());
    for issue in parsed.issues {
        let key = issue.key.trim();
        if key.is_empty() {
            continue;
        }
        let summary = issue
            .fields
            .summary
            .as_deref()
            .map(str::trim)
            .unwrap_or("");
        let title = if summary.is_empty() {
            key.to_string()
        } else {
            format!("{key} {summary}")
        };

        let project_label = issue
            .fields
            .project
            .as_ref()
            .and_then(|p| {
                p.name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or_else(|| p.key.as_deref().map(str::trim).filter(|s| !s.is_empty()))
            })
            .unwrap_or("");

        let status_label = issue
            .fields
            .status
            .as_ref()
            .and_then(|s| s.name.as_deref().map(str::trim).filter(|v| !v.is_empty()))
            .unwrap_or("");

        let subtitle = match (project_label.is_empty(), status_label.is_empty()) {
            (false, false) => format!("{project_label} · {status_label}"),
            (false, true) => project_label.to_string(),
            (true, false) => status_label.to_string(),
            (true, true) => String::new(),
        };

        let preview_parts: Vec<&str> = [
            issue
                .fields
                .issuetype
                .as_ref()
                .and_then(|t| t.name.as_deref().map(str::trim).filter(|v| !v.is_empty())),
            issue
                .fields
                .priority
                .as_ref()
                .and_then(|p| p.name.as_deref().map(str::trim).filter(|v| !v.is_empty())),
        ]
        .into_iter()
        .flatten()
        .collect();
        let preview = if preview_parts.is_empty() {
            None
        } else {
            Some(preview_parts.join(" · "))
        };

        let url = Some(format!("{base}/browse/{key}"));
        let markdown = format_mention_markdown(CONNECTOR_ID, "issue", &title, url.as_deref());

        out.push(ExternalResource {
            id: format!("jira:issue:{key}"),
            connector: CONNECTOR_ID.into(),
            kind: "issue".into(),
            title,
            subtitle,
            url,
            preview,
            markdown,
        });
    }

    Ok(out)
}

pub fn parse_projects_response(body: &str, domain: &str) -> Result<Vec<ExternalResource>> {
    let parsed: JiraProjectSearchResponse = serde_json::from_str(body)
        .with_context(|| {
            format!(
                "réponse Jira projects inattendue : {}",
                truncate_error_body(body)
            )
        })?;
    let base = domain.trim_end_matches('/');

    let mut out = Vec::with_capacity(parsed.values.len());
    for proj in parsed.values {
        let key = proj.key.trim();
        let name = proj.name.trim();
        if key.is_empty() && name.is_empty() {
            continue;
        }
        let title = if name.is_empty() {
            key.to_string()
        } else if key.is_empty() {
            name.to_string()
        } else {
            format!("{key} — {name}")
        };

        let subtitle = match proj
            .project_type_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(kind) => format!("Projet Jira · {kind}"),
            None => "Projet Jira".into(),
        };

        let url = if key.is_empty() {
            None
        } else {
            Some(format!("{base}/browse/{key}"))
        };
        let markdown = format_mention_markdown(CONNECTOR_ID, "project", &title, url.as_deref());

        out.push(ExternalResource {
            id: format!("jira:project:{key}"),
            connector: CONNECTOR_ID.into(),
            kind: "project".into(),
            title,
            subtitle,
            url,
            preview: None,
            markdown,
        });
    }

    Ok(out)
}

async fn request_issues(
    client: &reqwest::Client,
    creds: &JiraCredentials,
    endpoint: &str,
    jql: &str,
    max_results: usize,
) -> Result<(reqwest::StatusCode, String)> {
    let url = format!("{}{endpoint}", creds.domain);
    let max_str = max_results.to_string();
    let resp = client
        .get(&url)
        .header("Authorization", &creds.auth_header)
        .header("Accept", "application/json")
        .query(&[
            ("jql", jql),
            ("maxResults", max_str.as_str()),
            ("fields", ISSUE_FIELDS),
        ])
        .send()
        .await
        .with_context(|| format!("requête Jira {endpoint} impossible"))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    Ok((status, body))
}

async fn search_issues(
    client: &reqwest::Client,
    creds: &JiraCredentials,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let max_results = limit.clamp(1, 50);
    let jql = build_jql(query);

    let (mut status, mut body) =
        request_issues(client, creds, "/rest/api/3/search/jql", &jql, max_results).await?;

    // On Jira Cloud, `/rest/api/3/search/jql` returns 400 when `key = "..."` is not a valid issue key
    // or when an empty-query `ORDER BY updated DESC` is rejected as an unbounded query.
    if status.as_u16() == 400 {
        let fallback_jql = build_fallback_jql(query);
        let retry =
            request_issues(client, creds, "/rest/api/3/search/jql", &fallback_jql, max_results)
                .await?;
        status = retry.0;
        body = retry.1;
    }

    // Fallback to legacy `/rest/api/3/search` if `/search/jql` is not supported (404/405).
    if status.as_u16() == 404 || status.as_u16() == 405 {
        let legacy =
            request_issues(client, creds, "/rest/api/3/search", &jql, max_results).await?;
        status = legacy.0;
        body = legacy.1;
        if status.as_u16() == 400 {
            let fallback_jql = build_fallback_jql(query);
            let retry =
                request_issues(client, creds, "/rest/api/3/search", &fallback_jql, max_results)
                    .await?;
            status = retry.0;
            body = retry.1;
        }
    }

    if !status.is_success() {
        bail!(
            "Jira issues HTTP {} : {}",
            status.as_u16(),
            truncate_error_body(&body)
        );
    }

    parse_issues_response(&body, &creds.domain)
}

async fn search_projects(
    client: &reqwest::Client,
    creds: &JiraCredentials,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let max_results = limit.clamp(1, PROJECT_MAX_RESULTS);
    let url = format!("{}/rest/api/3/project/search", creds.domain);
    let max_str = max_results.to_string();
    let trimmed = query.trim();

    let mut params: Vec<(&str, &str)> = vec![("maxResults", max_str.as_str())];
    if !trimmed.is_empty() {
        params.push(("query", trimmed));
    }

    let resp = client
        .get(&url)
        .header("Authorization", &creds.auth_header)
        .header("Accept", "application/json")
        .query(&params)
        .send()
        .await
        .context("requête Jira /rest/api/3/project/search impossible")?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!(
            "Jira projects HTTP {} : {}",
            status.as_u16(),
            truncate_error_body(&body)
        );
    }

    parse_projects_response(&body, &creds.domain)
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

    let filter = kind_filter.map(str::trim).filter(|s| !s.is_empty());
    let want_issues = matches!(filter, None | Some("issue"));
    let want_projects = matches!(filter, None | Some("project"));

    if !want_issues && !want_projects {
        return Ok(Vec::new());
    }

    let creds = credentials(config, secrets)?;

    let mut results = match (want_issues, want_projects) {
        (true, false) => search_issues(client, &creds, query, limit).await?,
        (false, true) => search_projects(client, &creds, query, limit).await?,
        (true, true) => {
            let (issues_res, projects_res) = join(
                search_issues(client, &creds, query, limit),
                search_projects(client, &creds, query, limit.min(PROJECT_MAX_RESULTS)),
            )
            .await;

            match (issues_res, projects_res) {
                (Ok(mut issues), Ok(projects)) => {
                    issues.extend(projects);
                    issues
                }
                (Ok(issues), Err(_)) => issues,
                (Err(_), Ok(projects)) => projects,
                (Err(issue_err), Err(_)) => return Err(issue_err),
            }
        }
        (false, false) => Vec::new(),
    };

    results.truncate(limit);
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_matches_jira_contract() {
        let s = spec();
        assert_eq!(s.id, "jira");
        assert_eq!(s.name, "Jira");
        assert_eq!(s.category, "tasks");
        assert_eq!(s.icon, "ticket");
        assert!(!s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["issue", "project"]);
        assert_eq!(
            s.one_click_hint,
            "Mentionne tes tickets Jira (ex. PROJ-123) et projets dans tes notes."
        );

        assert_eq!(s.fields.len(), 3);

        let domain = &s.fields[0];
        assert_eq!(domain.key, "domain");
        assert_eq!(domain.label, "Domaine Jira");
        assert_eq!(domain.placeholder, "https://mon-equipe.atlassian.net");
        assert!(!domain.secret);
        assert!(domain.required);

        let email = &s.fields[1];
        assert_eq!(email.key, "email");
        assert_eq!(email.label, "Email Atlassian");
        assert_eq!(email.placeholder, "quentin@exemple.com");
        assert!(!email.secret);
        assert!(email.required);

        let token = &s.fields[2];
        assert_eq!(token.key, "api_token");
        assert_eq!(token.label, "API Token Atlassian");
        assert_eq!(token.placeholder, "ATATT3x...");
        assert!(token.secret);
        assert!(token.required);
        assert_eq!(
            token.hint.as_deref(),
            Some("Généré depuis id.atlassian.com/manage-profile/security/api-tokens.")
        );
    }

    #[test]
    fn basic_auth_encodes_email_and_token() {
        let header = basic_auth_header("quentin@exemple.com", "ATATT3xSecret");
        // base64("quentin@exemple.com:ATATT3xSecret")
        let expected = format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode("quentin@exemple.com:ATATT3xSecret")
        );
        assert_eq!(header, expected);
        assert!(header.starts_with("Basic "));
    }

    #[test]
    fn normalize_domain_handles_scheme_and_trailing_slashes() {
        assert_eq!(
            normalize_domain("https://mon-equipe.atlassian.net/").unwrap(),
            "https://mon-equipe.atlassian.net"
        );
        assert_eq!(
            normalize_domain("  mon-equipe.atlassian.net/// ").unwrap(),
            "https://mon-equipe.atlassian.net"
        );
        assert_eq!(
            normalize_domain("http://jira.internal:8080/").unwrap(),
            "http://jira.internal:8080"
        );
        assert!(normalize_domain("   ").is_err());
    }

    #[test]
    fn jql_builder_handles_empty_and_escaped_queries() {
        assert_eq!(build_jql(""), "ORDER BY updated DESC");
        assert_eq!(build_jql("   \t\n  "), "ORDER BY updated DESC");

        assert_eq!(
            build_jql("PROJ-123"),
            r#"summary ~ "PROJ-123" OR key = "PROJ-123" ORDER BY updated DESC"#
        );

        assert_eq!(
            build_jql(r#"  fix "auth\oauth" bug  "#),
            r#"summary ~ "fix \"auth\\oauth\" bug" OR key = "fix \"auth\\oauth\" bug" ORDER BY updated DESC"#
        );

        assert_eq!(
            escape_jql("line1\nline2\t\"quoted\"\\end"),
            r#"line1 line2 \"quoted\"\\end"#
        );

        assert_eq!(
            build_fallback_jql(""),
            "updated >= -365d ORDER BY updated DESC"
        );
        assert_eq!(
            build_fallback_jql("login"),
            r#"summary ~ "login" ORDER BY updated DESC"#
        );
    }

    #[test]
    fn parse_issues_response_formats_titles_subtitles_urls_and_markdown() {
        let json = r#"{
            "issues": [
                {
                    "id": "10001",
                    "key": "PROJ-123",
                    "fields": {
                        "summary": "Corriger le timeout [OAuth]",
                        "status": { "name": "In Progress" },
                        "project": { "key": "PROJ", "name": "Platform" },
                        "issuetype": { "name": "Bug" },
                        "priority": { "name": "High" }
                    }
                },
                {
                    "id": "10002",
                    "key": "OPS-42",
                    "fields": {
                        "summary": "Migrer Postgres",
                        "status": null,
                        "project": { "key": "OPS" }
                    }
                }
            ]
        }"#;

        let items = parse_issues_response(json, "https://mon-equipe.atlassian.net/").unwrap();
        assert_eq!(items.len(), 2);

        let first = &items[0];
        assert_eq!(first.id, "jira:issue:PROJ-123");
        assert_eq!(first.connector, "jira");
        assert_eq!(first.kind, "issue");
        assert_eq!(first.title, "PROJ-123 Corriger le timeout [OAuth]");
        assert_eq!(first.subtitle, "Platform · In Progress");
        assert_eq!(
            first.url.as_deref(),
            Some("https://mon-equipe.atlassian.net/browse/PROJ-123")
        );
        assert_eq!(first.preview.as_deref(), Some("Bug · High"));
        assert_eq!(
            first.markdown,
            "[@jira:issue PROJ-123 Corriger le timeout OAuth](https://mon-equipe.atlassian.net/browse/PROJ-123)"
        );

        let second = &items[1];
        assert_eq!(second.title, "OPS-42 Migrer Postgres");
        assert_eq!(second.subtitle, "OPS");
        assert_eq!(
            second.url.as_deref(),
            Some("https://mon-equipe.atlassian.net/browse/OPS-42")
        );
        assert_eq!(second.preview, None);
    }

    #[test]
    fn parse_projects_response_formats_titles_urls_and_markdown() {
        let json = r#"{
            "maxResults": 10,
            "startAt": 0,
            "total": 2,
            "values": [
                {
                    "id": "10000",
                    "key": "PROJ",
                    "name": "Platform Engineering",
                    "projectTypeKey": "software"
                },
                {
                    "id": "10001",
                    "key": "DESIGN",
                    "name": "Design System"
                }
            ]
        }"#;

        let items = parse_projects_response(json, "https://mon-equipe.atlassian.net").unwrap();
        assert_eq!(items.len(), 2);

        let first = &items[0];
        assert_eq!(first.id, "jira:project:PROJ");
        assert_eq!(first.connector, "jira");
        assert_eq!(first.kind, "project");
        assert_eq!(first.title, "PROJ — Platform Engineering");
        assert_eq!(first.subtitle, "Projet Jira · software");
        assert_eq!(
            first.url.as_deref(),
            Some("https://mon-equipe.atlassian.net/browse/PROJ")
        );
        assert_eq!(
            first.markdown,
            "[@jira:project PROJ — Platform Engineering](https://mon-equipe.atlassian.net/browse/PROJ)"
        );

        let second = &items[1];
        assert_eq!(second.title, "DESIGN — Design System");
        assert_eq!(second.subtitle, "Projet Jira");
        assert_eq!(
            second.url.as_deref(),
            Some("https://mon-equipe.atlassian.net/browse/DESIGN")
        );
    }

    #[test]
    fn parse_myself_uses_display_name_with_fallbacks() {
        assert_eq!(
            parse_myself_display_name(
                r#"{"displayName":"Quentin D.","emailAddress":"q@example.com"}"#,
                "fallback@example.com"
            )
            .unwrap(),
            "Quentin D."
        );
        assert_eq!(
            parse_myself_display_name(
                r#"{"displayName":"   ","emailAddress":"q@example.com"}"#,
                "fallback@example.com"
            )
            .unwrap(),
            "q@example.com"
        );
        assert_eq!(
            parse_myself_display_name(r#"{}"#, "fallback@example.com").unwrap(),
            "fallback@example.com"
        );
    }
}
