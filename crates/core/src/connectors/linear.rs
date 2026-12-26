use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};

const GRAPHQL_ENDPOINT: &str = "https://api.linear.app/graphql";
const VIEWER_QUERY: &str = "{ viewer { name email } }";
const ISSUE_SEARCH_QUERY: &str = "query($q: String!, $n: Int!) { issueSearch(query: $q, first: $n) { nodes { id identifier title url state { name } team { key } } } }";
const ISSUES_RECENT_QUERY: &str = "query($n: Int!) { issues(first: $n, orderBy: updatedAt) { nodes { id identifier title url state { name } team { key } } } }";
const PROJECTS_QUERY: &str =
    "query($n: Int!) { projects(first: $n) { nodes { id name state url description } } }";

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "linear".to_string(),
        name: "Linear".to_string(),
        category: "tasks".to_string(),
        description: "Recherche et mentionne tes issues et projets Linear via l'API GraphQL."
            .to_string(),
        icon: "check-circle".to_string(),
        resource_kinds: vec!["issue".to_string(), "project".to_string()],
        one_click_hint: "Mentionne tes issues Linear (ex. ENG-42) et projets dans tes notes."
            .to_string(),
        fields: vec![ConnectorField {
            key: "api_key".to_string(),
            label: "Clé API Linear".to_string(),
            placeholder: "lin_api_...".to_string(),
            secret: true,
            required: true,
            default_value: None,
            hint: Some(
                "Settings > Security & access > Personal API keys dans Linear.".to_string(),
            ),
        }],
        supports_cli_auth: false,
    }
}

fn api_key(secrets: &ConnectorSecrets) -> Result<&str> {
    secrets
        .values
        .get("api_key")
        .map(String::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .ok_or_else(|| anyhow!("Clé API Linear manquante (champ api_key requis)"))
}

#[derive(Debug, Deserialize)]
struct GraphQlEnvelope {
    data: Option<Value>,
    errors: Option<Vec<GraphQlError>>,
}

#[derive(Debug, Deserialize)]
struct GraphQlError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct ViewerData {
    viewer: Option<LinearViewer>,
}

#[derive(Debug, Deserialize)]
struct LinearViewer {
    name: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NodeList<T> {
    #[serde(default = "Vec::new")]
    nodes: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct IssuesData {
    #[serde(rename = "issueSearch")]
    issue_search: Option<NodeList<LinearIssue>>,
    issues: Option<NodeList<LinearIssue>>,
}

#[derive(Debug, Deserialize)]
struct LinearIssue {
    #[serde(default)]
    id: String,
    #[serde(default)]
    identifier: String,
    #[serde(default)]
    title: String,
    url: Option<String>,
    state: Option<NamedRef>,
    team: Option<TeamRef>,
}

#[derive(Debug, Deserialize)]
struct NamedRef {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TeamRef {
    key: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProjectsData {
    projects: Option<NodeList<LinearProject>>,
}

#[derive(Debug, Deserialize)]
struct LinearProject {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    state: Option<String>,
    url: Option<String>,
    description: Option<String>,
}

fn extract_graphql_data(body: &str) -> Result<Value> {
    let envelope: GraphQlEnvelope = serde_json::from_str(body)
        .with_context(|| format!("réponse GraphQL Linear inattendue : {body}"))?;
    if let Some(errors) = envelope.errors
        && !errors.is_empty()
    {
        let joined = errors
            .into_iter()
            .map(|e| e.message)
            .collect::<Vec<_>>()
            .join(" ; ");
        bail!("Erreur GraphQL Linear : {joined}");
    }
    envelope
        .data
        .ok_or_else(|| anyhow!("Réponse GraphQL Linear sans champ data"))
}

async fn graphql_request(
    client: &reqwest::Client,
    key: &str,
    query: &str,
    variables: Option<Value>,
) -> Result<Value> {
    let payload = match variables {
        Some(vars) => json!({ "query": query, "variables": vars }),
        None => json!({ "query": query }),
    };

    let response = client
        .post(GRAPHQL_ENDPOINT)
        .header("Authorization", key)
        .json(&payload)
        .send()
        .await
        .context("requête GraphQL Linear impossible")?;

    let status = response.status();
    let text = response.text().await?;
    if !status.is_success() {
        bail!("Linear {status} : {text}");
    }
    extract_graphql_data(&text)
}

fn parse_viewer_name(data: Value) -> Result<String> {
    let parsed: ViewerData =
        serde_json::from_value(data).context("champ viewer Linear invalide")?;
    let viewer = parsed
        .viewer
        .ok_or_else(|| anyhow!("Réponse Linear sans viewer"))?;
    let name = viewer
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            viewer
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("utilisateur");
    Ok(name.to_string())
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let mut chars = trimmed.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", truncated.trim_end())
    } else {
        truncated
    }
}

fn parse_issues_data(data: Value) -> Result<Vec<ExternalResource>> {
    let parsed: IssuesData =
        serde_json::from_value(data).context("données d'issues Linear invalides")?;
    let nodes = parsed
        .issue_search
        .or(parsed.issues)
        .map(|list| list.nodes)
        .unwrap_or_default();

    let mut resources = Vec::with_capacity(nodes.len());
    for issue in nodes {
        let identifier = issue.identifier.trim();
        let raw_title = issue.title.trim();
        let title = match (identifier.is_empty(), raw_title.is_empty()) {
            (false, false) => format!("{identifier} {raw_title}"),
            (false, true) => identifier.to_string(),
            (true, false) => raw_title.to_string(),
            (true, true) => continue,
        };

        let id_suffix = if !issue.id.trim().is_empty() {
            issue.id.trim()
        } else if !identifier.is_empty() {
            identifier
        } else {
            &title
        };

        let mut subtitle_parts = Vec::new();
        if let Some(team_key) = issue
            .team
            .and_then(|t| t.key)
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
        {
            subtitle_parts.push(team_key);
        }
        if let Some(state_name) = issue
            .state
            .and_then(|s| s.name)
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
        {
            subtitle_parts.push(state_name);
        }
        let subtitle = if subtitle_parts.is_empty() {
            "Issue Linear".to_string()
        } else {
            subtitle_parts.join(" · ")
        };

        let url = issue
            .url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        let markdown = format_mention_markdown("linear", "issue", &title, url.as_deref());

        resources.push(ExternalResource {
            id: format!("linear:issue:{id_suffix}"),
            connector: "linear".to_string(),
            kind: "issue".to_string(),
            title,
            subtitle,
            url,
            preview: None,
            markdown,
        });
    }
    Ok(resources)
}

fn parse_projects_data(data: Value, query: &str) -> Result<Vec<ExternalResource>> {
    let parsed: ProjectsData =
        serde_json::from_value(data).context("données de projets Linear invalides")?;
    let nodes = parsed.projects.map(|list| list.nodes).unwrap_or_default();
    let needle = query.trim().to_lowercase();

    let mut resources = Vec::new();
    for project in nodes {
        let name = project.name.trim();
        if name.is_empty() {
            continue;
        }
        let state = project
            .state
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let description = project
            .description
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty());

        if !needle.is_empty() {
            let matches_name = name.to_lowercase().contains(&needle);
            let matches_desc = description
                .map(|d| d.to_lowercase().contains(&needle))
                .unwrap_or(false);
            let matches_state = state
                .map(|s| s.to_lowercase().contains(&needle))
                .unwrap_or(false);
            if !matches_name && !matches_desc && !matches_state {
                continue;
            }
        }

        let id_suffix = if !project.id.trim().is_empty() {
            project.id.trim()
        } else {
            name
        };

        let title = name.to_string();
        let subtitle = state.unwrap_or("Projet Linear").to_string();
        let url = project
            .url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        let preview = description.map(|d| truncate_preview(d, 180));
        let markdown = format_mention_markdown("linear", "project", &title, url.as_deref());

        resources.push(ExternalResource {
            id: format!("linear:project:{id_suffix}"),
            connector: "linear".to_string(),
            kind: "project".to_string(),
            title,
            subtitle,
            url,
            preview,
            markdown,
        });
    }
    Ok(resources)
}

fn merge_results(
    mut issues: Vec<ExternalResource>,
    mut projects: Vec<ExternalResource>,
    limit: usize,
) -> Vec<ExternalResource> {
    if limit == 0 {
        return Vec::new();
    }
    if issues.len() + projects.len() <= limit {
        issues.extend(projects);
        return issues;
    }
    if issues.is_empty() {
        projects.truncate(limit);
        return projects;
    }
    if projects.is_empty() {
        issues.truncate(limit);
        return issues;
    }

    let project_slots = if limit >= 2 {
        projects.len().min((limit / 3).max(1))
    } else {
        0
    };
    let issue_slots = limit.saturating_sub(project_slots);
    issues.truncate(issue_slots);
    projects.truncate(project_slots);
    issues.extend(projects);
    issues
}

pub fn detect_cli() -> Option<String> {
    None
}

pub async fn test_connection(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let key = api_key(secrets)?;
    let data = graphql_request(client, key, VIEWER_QUERY, None).await?;
    let name = parse_viewer_name(data)?;
    test_result_ok(format!("Connecté à Linear ({name})"))
}

pub async fn search(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
    query: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let key = api_key(secrets)?;
    if limit == 0 {
        return Ok(Vec::new());
    }

    let want_issues = matches!(kind_filter, None | Some("") | Some("issue"));
    let want_projects = matches!(kind_filter, None | Some("") | Some("project"));
    if !want_issues && !want_projects {
        return Ok(Vec::new());
    }

    let trimmed_query = query.trim();
    let issue_limit = limit.clamp(1, 50) as i64;

    let issues = if want_issues {
        let data = if trimmed_query.is_empty() {
            graphql_request(
                client,
                key,
                ISSUES_RECENT_QUERY,
                Some(json!({ "n": issue_limit })),
            )
            .await?
        } else {
            graphql_request(
                client,
                key,
                ISSUE_SEARCH_QUERY,
                Some(json!({ "q": trimmed_query, "n": issue_limit })),
            )
            .await?
        };
        parse_issues_data(data)?
    } else {
        Vec::new()
    };

    let projects = if want_projects {
        let project_limit = if trimmed_query.is_empty() {
            limit.clamp(1, 50)
        } else {
            limit.clamp(30, 50)
        } as i64;
        let data = graphql_request(
            client,
            key,
            PROJECTS_QUERY,
            Some(json!({ "n": project_limit })),
        )
        .await?;
        parse_projects_data(data, trimmed_query)?
    } else {
        Vec::new()
    };

    Ok(merge_results(issues, projects, limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_matches_linear_contract() {
        let s = spec();
        assert_eq!(s.id, "linear");
        assert_eq!(s.name, "Linear");
        assert_eq!(s.category, "tasks");
        assert_eq!(s.icon, "check-circle");
        assert!(!s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["issue", "project"]);
        assert_eq!(
            s.one_click_hint,
            "Mentionne tes issues Linear (ex. ENG-42) et projets dans tes notes."
        );
        assert_eq!(s.fields.len(), 1);

        let f = &s.fields[0];
        assert_eq!(f.key, "api_key");
        assert_eq!(f.label, "Clé API Linear");
        assert_eq!(f.placeholder, "lin_api_...");
        assert!(f.secret);
        assert!(f.required);
        assert_eq!(
            f.hint.as_deref(),
            Some("Settings > Security & access > Personal API keys dans Linear.")
        );
    }

    #[test]
    fn api_key_requires_non_empty_secret() {
        let empty = ConnectorSecrets::default();
        assert!(api_key(&empty).is_err());

        let mut secrets = ConnectorSecrets::default();
        secrets
            .values
            .insert("api_key".to_string(), "  lin_api_secret_123  ".to_string());
        assert_eq!(api_key(&secrets).unwrap(), "lin_api_secret_123");
    }

    #[test]
    fn parses_viewer_name_and_errors() {
        let body = r#"{ "data": { "viewer": { "name": "Quentin", "email": "q@example.com" } } }"#;
        let data = extract_graphql_data(body).unwrap();
        assert_eq!(parse_viewer_name(data).unwrap(), "Quentin");

        let fallback_body = r#"{ "data": { "viewer": { "name": "", "email": "q@example.com" } } }"#;
        let fallback_data = extract_graphql_data(fallback_body).unwrap();
        assert_eq!(parse_viewer_name(fallback_data).unwrap(), "q@example.com");

        let err_body = r#"{ "errors": [{ "message": "Authentication required" }] }"#;
        let err = extract_graphql_data(err_body).unwrap_err();
        assert!(err.to_string().contains("Authentication required"));
    }

    #[test]
    fn parses_issue_search_response() {
        let body = r#"{
            "data": {
                "issueSearch": {
                    "nodes": [
                        {
                            "id": "iss-1",
                            "identifier": "ENG-42",
                            "title": "Fix sync conflict resolution",
                            "url": "https://linear.app/brain/issue/ENG-42",
                            "state": { "name": "In Progress" },
                            "team": { "key": "ENG" }
                        },
                        {
                            "id": "iss-2",
                            "identifier": "OPS-7",
                            "title": "Rotate API keys",
                            "url": null,
                            "state": null,
                            "team": { "key": "OPS" }
                        }
                    ]
                }
            }
        }"#;

        let data = extract_graphql_data(body).unwrap();
        let items = parse_issues_data(data).unwrap();
        assert_eq!(items.len(), 2);

        assert_eq!(items[0].id, "linear:issue:iss-1");
        assert_eq!(items[0].connector, "linear");
        assert_eq!(items[0].kind, "issue");
        assert_eq!(items[0].title, "ENG-42 Fix sync conflict resolution");
        assert_eq!(items[0].subtitle, "ENG · In Progress");
        assert_eq!(
            items[0].url.as_deref(),
            Some("https://linear.app/brain/issue/ENG-42")
        );
        assert_eq!(
            items[0].markdown,
            "[@linear:issue ENG-42 Fix sync conflict resolution](https://linear.app/brain/issue/ENG-42)"
        );

        assert_eq!(items[1].title, "OPS-7 Rotate API keys");
        assert_eq!(items[1].subtitle, "OPS");
        assert_eq!(items[1].url, None);
        assert_eq!(items[1].markdown, "`@linear:issue OPS-7 Rotate API keys`");
    }

    #[test]
    fn parses_recent_issues_response() {
        let body = r#"{
            "data": {
                "issues": {
                    "nodes": [
                        {
                            "id": "iss-99",
                            "identifier": "DES-9",
                            "title": "Polish sidebar icons",
                            "url": "https://linear.app/brain/issue/DES-9",
                            "state": { "name": "Todo" },
                            "team": { "key": "DES" }
                        }
                    ]
                }
            }
        }"#;

        let data = extract_graphql_data(body).unwrap();
        let items = parse_issues_data(data).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "DES-9 Polish sidebar icons");
        assert_eq!(items[0].subtitle, "DES · Todo");
    }

    #[test]
    fn parses_and_filters_projects_response() {
        let body = r#"{
            "data": {
                "projects": {
                    "nodes": [
                        {
                            "id": "proj-1",
                            "name": "Mobile Sync v2",
                            "state": "started",
                            "url": "https://linear.app/brain/project/mobile-sync",
                            "description": "Offline-first synchronization across macOS and iOS"
                        },
                        {
                            "id": "proj-2",
                            "name": "Billing Overhaul",
                            "state": "planned",
                            "url": "https://linear.app/brain/project/billing",
                            "description": "Stripe integration and invoicing"
                        }
                    ]
                }
            }
        }"#;

        let all_data = extract_graphql_data(body).unwrap();
        let all = parse_projects_data(all_data, "").unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "linear:project:proj-1");
        assert_eq!(all[0].kind, "project");
        assert_eq!(all[0].title, "Mobile Sync v2");
        assert_eq!(all[0].subtitle, "started");
        assert_eq!(
            all[0].preview.as_deref(),
            Some("Offline-first synchronization across macOS and iOS")
        );
        assert_eq!(
            all[0].markdown,
            "[@linear:project Mobile Sync v2](https://linear.app/brain/project/mobile-sync)"
        );

        let filtered_data = extract_graphql_data(body).unwrap();
        let by_name = parse_projects_data(filtered_data, "sync").unwrap();
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].title, "Mobile Sync v2");

        let desc_data = extract_graphql_data(body).unwrap();
        let by_desc = parse_projects_data(desc_data, "stripe").unwrap();
        assert_eq!(by_desc.len(), 1);
        assert_eq!(by_desc[0].title, "Billing Overhaul");
    }

    #[test]
    fn merge_results_respects_limit_without_starving_projects() {
        let make = |kind: &str, i: usize| ExternalResource {
            id: format!("linear:{kind}:{i}"),
            connector: "linear".to_string(),
            kind: kind.to_string(),
            title: format!("{kind}-{i}"),
            subtitle: String::new(),
            url: None,
            preview: None,
            markdown: String::new(),
        };

        let issues: Vec<_> = (0..6).map(|i| make("issue", i)).collect();
        let projects: Vec<_> = (0..3).map(|i| make("project", i)).collect();

        let merged = merge_results(issues, projects, 6);
        assert_eq!(merged.len(), 6);
        assert_eq!(merged.iter().filter(|r| r.kind == "issue").count(), 4);
        assert_eq!(merged.iter().filter(|r| r.kind == "project").count(), 2);
    }
}
