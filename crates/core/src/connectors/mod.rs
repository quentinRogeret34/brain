mod cli;
pub mod gdrive;
pub mod git_local;
pub mod github;
pub mod gitlab;
pub mod jira;
pub mod linear;
pub mod local_files;
pub mod notion;

use crate::calendar;
use anyhow::{Result, bail};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConnectorField {
    pub key: String,
    pub label: String,
    pub placeholder: String,
    pub secret: bool,
    pub required: bool,
    pub default_value: Option<String>,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConnectorSpec {
    pub id: String,
    pub name: String,
    pub category: String, // "code" | "drive" | "tasks" | "docs" | "files" | "calendar"
    pub description: String,
    pub icon: String,
    pub resource_kinds: Vec<String>,
    pub one_click_hint: String,
    pub fields: Vec<ConnectorField>,
    pub supports_cli_auth: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ConnectorConfig {
    pub id: String,
    pub enabled: bool,
    #[serde(default)]
    pub settings: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectorSecrets {
    #[serde(default)]
    pub values: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExternalResource {
    pub id: String,
    pub connector: String,
    pub kind: String, // "repo" | "project" | "branch" | "commit" | "pr" | "issue" | "doc" | "image" | "file" | "event"
    pub title: String,
    pub subtitle: String,
    pub url: Option<String>,
    pub preview: Option<String>,
    pub markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConnectorStatus {
    pub id: String,
    pub installed: bool,
    pub cli_detected: bool,
    pub cli_label: Option<String>,
    pub has_secrets: Vec<String>,
    pub settings: HashMap<String, String>,
}

pub fn format_mention_markdown(
    connector: &str,
    kind: &str,
    title: &str,
    url: Option<&str>,
) -> String {
    let clean_title = title.replace(['[', ']'], "").trim().to_string();
    let label = format!("@{connector}:{kind} {clean_title}");
    if kind == "image"
        && let Some(u) = url
    {
        return format!("![{clean_title}]({u})");
    }
    match url {
        Some(u) if !u.trim().is_empty() => format!("[{label}]({u})"),
        _ => format!("`{label}`"),
    }
}

pub fn test_result_ok(msg: impl Into<String>) -> Result<String> {
    Ok(msg.into())
}

pub fn all_specs() -> Vec<ConnectorSpec> {
    let mut specs = calendar::specs();
    specs.extend([
        github::spec(),
        gitlab::spec(),
        git_local::spec(),
        gdrive::spec(),
        notion::spec(),
        linear::spec(),
        jira::spec(),
        local_files::spec(),
    ]);
    specs
}

pub fn detect_cli_for(id: &str) -> Option<String> {
    match id {
        "github" => github::detect_cli(),
        "gitlab" => gitlab::detect_cli(),
        "git_local" => git_local::detect_cli(),
        "local_files" => local_files::detect_cli(),
        _ => None,
    }
}

pub async fn test_connector(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    match config.id.as_str() {
        "github" => github::test_connection(client, config, secrets).await,
        "gitlab" => gitlab::test_connection(client, config, secrets).await,
        "git_local" => git_local::test_connection(client, config, secrets).await,
        "google_drive" => gdrive::test_connection(client, config, secrets).await,
        "notion" => notion::test_connection(client, config, secrets).await,
        "linear" => linear::test_connection(client, config, secrets).await,
        "jira" => jira::test_connection(client, config, secrets).await,
        "local_files" => local_files::test_connection(client, config, secrets).await,
        id if calendar::is_calendar(id) => calendar::test_connection(client, config, secrets).await,
        other => bail!("Connecteur inconnu : {other}"),
    }
}

pub async fn search_connector(
    client: &reqwest::Client,
    config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
    query: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    match config.id.as_str() {
        "github" => github::search(client, config, secrets, query, kind_filter, limit).await,
        "gitlab" => gitlab::search(client, config, secrets, query, kind_filter, limit).await,
        "git_local" => git_local::search(client, config, secrets, query, kind_filter, limit).await,
        "google_drive" => gdrive::search(client, config, secrets, query, kind_filter, limit).await,
        "notion" => notion::search(client, config, secrets, query, kind_filter, limit).await,
        "linear" => linear::search(client, config, secrets, query, kind_filter, limit).await,
        "jira" => jira::search(client, config, secrets, query, kind_filter, limit).await,
        "local_files" => local_files::search(client, config, secrets, query, kind_filter, limit).await,
        other => bail!("Connecteur inconnu : {other}"),
    }
}

pub async fn search_all(
    client: &reqwest::Client,
    configs: &[(ConnectorConfig, ConnectorSecrets)],
    query: &str,
    kind_filter: Option<&str>,
    connector_filter: Option<&str>,
    limit: usize,
) -> Vec<ExternalResource> {
    let active: Vec<&(ConnectorConfig, ConnectorSecrets)> = configs
        .iter()
        .filter(|(c, _)| c.enabled && connector_filter.is_none_or(|f| f == c.id))
        .collect();
    if active.is_empty() {
        return Vec::new();
    }
    let per_conn = (limit.max(4) / active.len()).clamp(4, limit.max(4));
    let futs = active
        .into_iter()
        .map(|(cfg, sec)| search_connector(client, cfg, sec, query, kind_filter, per_conn));
    let results = join_all(futs).await;
    let mut merged = Vec::new();
    for list in results.into_iter().flatten() {
        merged.extend(list);
    }
    merged.truncate(limit);
    merged
}
