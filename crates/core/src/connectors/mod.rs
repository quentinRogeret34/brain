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

/// The services, by id. Each module has `spec`, `detect_cli`, `test_connection` and `search`:
/// adding a service means writing its module and one line here.
macro_rules! services {
    ($($id:literal => $service:ident),* $(,)?) => {
        pub fn all_specs() -> Vec<ConnectorSpec> {
            let mut specs = calendar::specs();
            specs.extend([$($service::spec()),*]);
            specs
        }

        pub fn detect_cli_for(id: &str) -> Option<String> {
            match id {
                $($id => $service::detect_cli(),)*
                _ => None,
            }
        }

        pub async fn test_connector(
            client: &reqwest::Client,
            config: &ConnectorConfig,
            secrets: &ConnectorSecrets,
        ) -> Result<String> {
            match config.id.as_str() {
                $($id => $service::test_connection(client, config, secrets).await,)*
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
                $($id => $service::search(client, config, secrets, query, kind_filter, limit).await,)*
                other => bail!("Connecteur inconnu : {other}"),
            }
        }
    };
}

services! {
    "github" => github,
    "gitlab" => gitlab,
    "git_local" => git_local,
    "google_drive" => gdrive,
    "notion" => notion,
    "linear" => linear,
    "jira" => jira,
    "local_files" => local_files,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_service_answers_under_the_id_of_its_spec() {
        let client = reqwest::Client::new();
        for spec in all_specs().into_iter().filter(|spec| !calendar::is_calendar(&spec.id)) {
            let config = ConnectorConfig { id: spec.id.clone(), ..Default::default() };
            let found = search_connector(&client, &config, &ConnectorSecrets::default(), "", None, 0).await;
            assert!(!found.is_err_and(|error| error.to_string().contains("Connecteur inconnu")), "{}", spec.id);
        }
    }
}
