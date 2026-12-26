use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};

use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};

const API_BASE: &str = "https://api.notion.com/v1";
const NOTION_VERSION: &str = "2022-06-28";

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "notion".to_string(),
        name: "Notion".to_string(),
        category: "docs".to_string(),
        description: "Pages et bases de données Notion.".to_string(),
        icon: "file-text".to_string(),
        resource_kinds: vec!["doc".to_string(), "project".to_string()],
        one_click_hint: "Recherche et mentionne tes pages et bases de données Notion.".to_string(),
        fields: vec![ConnectorField {
            key: "token".to_string(),
            label: "Internal Integration Token".to_string(),
            placeholder: "ntn_... ou secret_...".to_string(),
            secret: true,
            required: true,
            default_value: None,
            hint: Some(
                "notion.so/my-integrations puis partage les pages voulues avec l'intégration."
                    .to_string(),
            ),
        }],
        supports_cli_auth: false,
    }
}

fn require_token(secrets: &ConnectorSecrets) -> Result<&str> {
    secrets
        .values
        .get("token")
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Token Notion manquant (Internal Integration Token requis)."))
}

fn format_notion_error(status: reqwest::StatusCode, body: &str) -> anyhow::Error {
    if let Ok(json) = serde_json::from_str::<Value>(body)
        && let Some(msg) = json.get("message").and_then(Value::as_str)
        && !msg.trim().is_empty()
    {
        return anyhow!("Erreur Notion ({status}): {msg}");
    }
    anyhow!("Erreur Notion ({status}): {body}")
}

pub fn detect_cli() -> Option<String> {
    None
}

pub async fn test_connection(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let token = require_token(secrets)?;

    let resp = client
        .get(format!("{API_BASE}/users/me"))
        .bearer_auth(token)
        .header("Notion-Version", NOTION_VERSION)
        .send()
        .await
        .context("Connexion à l'API Notion impossible")?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .context("Lecture de la réponse Notion impossible")?;
    if !status.is_success() {
        return Err(format_notion_error(status, &text));
    }

    let payload: Value =
        serde_json::from_str(&text).context("Réponse JSON Notion invalide")?;
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            payload
                .pointer("/bot/workspace_name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("Intégration");

    test_result_ok(format!("Connecté à Notion ({name})"))
}

pub async fn search(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
    query: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let token = require_token(secrets)?;
    if limit == 0 {
        return Ok(Vec::new());
    }
    let Some(body) = build_search_body(query, kind_filter, limit) else {
        return Ok(Vec::new());
    };

    let resp = client
        .post(format!("{API_BASE}/search"))
        .bearer_auth(token)
        .header("Notion-Version", NOTION_VERSION)
        .json(&body)
        .send()
        .await
        .context("Requête de recherche Notion impossible")?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .context("Lecture de la réponse Notion impossible")?;
    if !status.is_success() {
        return Err(format_notion_error(status, &text));
    }

    let payload: Value =
        serde_json::from_str(&text).context("Réponse JSON Notion invalide")?;
    let results = payload
        .get("results")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(parse_search_result)
                .take(limit)
                .collect()
        })
        .unwrap_or_default();

    Ok(results)
}

fn build_search_body(query: &str, kind_filter: Option<&str>, limit: usize) -> Option<Value> {
    let filter_object = match kind_filter.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("all") => None,
        Some("doc") | Some("page") => Some("page"),
        Some("project") | Some("database") => Some("database"),
        Some(_) => return None,
    };

    let page_size = limit.clamp(1, 100);
    let mut body = json!({
        "query": query.trim(),
        "page_size": page_size,
        "sort": {
            "direction": "descending",
            "timestamp": "last_edited_time",
        }
    });

    if let Some(obj) = filter_object {
        body["filter"] = json!({
            "property": "object",
            "value": obj,
        });
    }

    Some(body)
}

fn extract_rich_text(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return String::new();
    };
    let mut out = String::new();
    for item in items {
        if let Some(plain) = item.get("plain_text").and_then(Value::as_str) {
            out.push_str(plain);
        } else if let Some(content) = item.pointer("/text/content").and_then(Value::as_str) {
            out.push_str(content);
        }
    }
    out.trim().to_string()
}

pub(crate) fn extract_title(item: &Value) -> String {
    let object_type = item.get("object").and_then(Value::as_str);

    if object_type == Some("database")
        && let Some(title_val) = item.get("title")
    {
        let title = extract_rich_text(title_val);
        if !title.is_empty() {
            return title;
        }
    }

    if let Some(props) = item.get("properties").and_then(Value::as_object) {
        for prop in props.values() {
            if prop.get("type").and_then(Value::as_str) == Some("title")
                && let Some(title_val) = prop.get("title")
            {
                let title = extract_rich_text(title_val);
                if !title.is_empty() {
                    return title;
                }
            }
        }
        for prop in props.values() {
            if prop.get("id").and_then(Value::as_str) == Some("title")
                && let Some(title_val) = prop.get("title")
            {
                let title = extract_rich_text(title_val);
                if !title.is_empty() {
                    return title;
                }
            }
        }
        if let Some(prop) = props.get("title").or_else(|| props.get("Name"))
            && let Some(title_val) = prop.get("title")
        {
            let title = extract_rich_text(title_val);
            if !title.is_empty() {
                return title;
            }
        }
    }

    if let Some(title_val) = item.get("title") {
        if let Some(s) = title_val.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        } else {
            let title = extract_rich_text(title_val);
            if !title.is_empty() {
                return title;
            }
        }
    }

    "Sans titre".to_string()
}

fn parse_search_result(item: &Value) -> Option<ExternalResource> {
    let object_type = item.get("object").and_then(Value::as_str)?;
    let (kind, base_subtitle) = match object_type {
        "database" => ("project", "Base Notion"),
        "page" => ("doc", "Page Notion"),
        _ => return None,
    };

    let id = item
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let title = extract_title(item);
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let edited_date = item
        .get("last_edited_time")
        .and_then(Value::as_str)
        .and_then(|ts| ts.get(..10));
    let subtitle = match edited_date {
        Some(date) => format!("{base_subtitle} · {date}"),
        None => base_subtitle.to_string(),
    };

    let preview = item
        .get("description")
        .map(extract_rich_text)
        .filter(|s| !s.is_empty());

    let markdown = format_mention_markdown("notion", kind, &title, url.as_deref());

    Some(ExternalResource {
        id,
        connector: "notion".to_string(),
        kind: kind.to_string(),
        title,
        subtitle,
        url,
        preview,
        markdown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_matches_notion_metadata() {
        let s = spec();
        assert_eq!(s.id, "notion");
        assert_eq!(s.name, "Notion");
        assert_eq!(s.category, "docs");
        assert_eq!(s.icon, "file-text");
        assert!(!s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["doc", "project"]);
        assert_eq!(
            s.one_click_hint,
            "Recherche et mentionne tes pages et bases de données Notion."
        );
        assert_eq!(s.fields.len(), 1);

        let token_field = &s.fields[0];
        assert_eq!(token_field.key, "token");
        assert_eq!(token_field.label, "Internal Integration Token");
        assert_eq!(token_field.placeholder, "ntn_... ou secret_...");
        assert!(token_field.secret);
        assert!(token_field.required);
        assert_eq!(
            token_field.hint.as_deref(),
            Some("notion.so/my-integrations puis partage les pages voulues avec l'intégration.")
        );
    }

    #[test]
    fn extract_title_from_database_payload() {
        let db = json!({
            "object": "database",
            "id": "db-123",
            "last_edited_time": "2026-03-14T10:20:00.000Z",
            "url": "https://www.notion.so/db-123",
            "title": [
                { "type": "text", "plain_text": "Roadmap " },
                { "type": "text", "text": { "content": "Produit 2026" } }
            ],
            "description": [
                { "type": "text", "plain_text": "Suivi des trimestres" }
            ]
        });

        assert_eq!(extract_title(&db), "Roadmap Produit 2026");

        let res = parse_search_result(&db).expect("database should parse");
        assert_eq!(res.id, "db-123");
        assert_eq!(res.connector, "notion");
        assert_eq!(res.kind, "project");
        assert_eq!(res.title, "Roadmap Produit 2026");
        assert_eq!(res.subtitle, "Base Notion · 2026-03-14");
        assert_eq!(res.url.as_deref(), Some("https://www.notion.so/db-123"));
        assert_eq!(res.preview.as_deref(), Some("Suivi des trimestres"));
        assert_eq!(
            res.markdown,
            "[@notion:project Roadmap Produit 2026](https://www.notion.so/db-123)"
        );
    }

    #[test]
    fn extract_title_from_page_with_custom_title_property() {
        let page = json!({
            "object": "page",
            "id": "page-456",
            "last_edited_time": "2026-04-02T08:00:00.000Z",
            "url": "https://www.notion.so/page-456",
            "properties": {
                "Statut": {
                    "id": "abc",
                    "type": "select",
                    "select": { "name": "En cours" }
                },
                "Nom du projet": {
                    "id": "title",
                    "type": "title",
                    "title": [
                        { "type": "text", "plain_text": "Architecture " },
                        { "type": "text", "plain_text": "Brain v2" }
                    ]
                }
            }
        });

        assert_eq!(extract_title(&page), "Architecture Brain v2");

        let res = parse_search_result(&page).expect("page should parse");
        assert_eq!(res.id, "page-456");
        assert_eq!(res.connector, "notion");
        assert_eq!(res.kind, "doc");
        assert_eq!(res.title, "Architecture Brain v2");
        assert_eq!(res.subtitle, "Page Notion · 2026-04-02");
        assert_eq!(
            res.markdown,
            "[@notion:doc Architecture Brain v2](https://www.notion.so/page-456)"
        );
    }

    #[test]
    fn extract_title_falls_back_when_empty() {
        let empty_page = json!({
            "object": "page",
            "id": "page-empty",
            "properties": {
                "title": {
                    "id": "title",
                    "type": "title",
                    "title": []
                }
            }
        });
        assert_eq!(extract_title(&empty_page), "Sans titre");

        let empty_db = json!({
            "object": "database",
            "id": "db-empty",
            "title": []
        });
        assert_eq!(extract_title(&empty_db), "Sans titre");
    }

    #[test]
    fn build_search_body_applies_filters_and_sort() {
        let doc_body = build_search_body("  notes ", Some("doc"), 15).unwrap();
        assert_eq!(doc_body["query"], "notes");
        assert_eq!(doc_body["page_size"], 15);
        assert_eq!(doc_body["filter"]["property"], "object");
        assert_eq!(doc_body["filter"]["value"], "page");
        assert_eq!(doc_body["sort"]["direction"], "descending");
        assert_eq!(doc_body["sort"]["timestamp"], "last_edited_time");

        let project_body = build_search_body("roadmap", Some("project"), 250).unwrap();
        assert_eq!(project_body["page_size"], 100);
        assert_eq!(project_body["filter"]["value"], "database");

        let all_body = build_search_body("", None, 10).unwrap();
        assert!(all_body.get("filter").is_none());

        assert!(build_search_body("x", Some("repo"), 10).is_none());
    }
}
