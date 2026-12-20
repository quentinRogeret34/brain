use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use serde::Deserialize;

use super::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ExternalResource,
    format_mention_markdown, test_result_ok,
};

const GOOGLE_OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_ABOUT_URL: &str = "https://www.googleapis.com/drive/v3/about";
const GOOGLE_DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";

const DRIVE_FILE_FIELDS: &str =
    "files(id,name,mimeType,webViewLink,thumbnailLink,modifiedTime,size)";

const DOC_MIME_QUERY: &str = "(mimeType = 'application/vnd.google-apps.document' \
    or mimeType = 'application/vnd.google-apps.spreadsheet' \
    or mimeType = 'application/vnd.google-apps.presentation' \
    or mimeType = 'application/pdf' \
    or mimeType = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document' \
    or mimeType = 'application/msword')";

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct DriveAboutResponse {
    user: Option<DriveUser>,
}

#[derive(Debug, Deserialize)]
struct DriveUser {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "emailAddress")]
    email_address: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFile>,
}

#[derive(Debug, Deserialize)]
struct DriveFile {
    id: String,
    name: String,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    #[serde(rename = "webViewLink")]
    web_view_link: Option<String>,
    #[serde(rename = "thumbnailLink")]
    thumbnail_link: Option<String>,
    #[serde(rename = "modifiedTime")]
    modified_time: Option<String>,
    size: Option<String>,
}

pub fn spec() -> ConnectorSpec {
    ConnectorSpec {
        id: "google_drive".to_string(),
        name: "Google Drive".to_string(),
        category: "drive".to_string(),
        description: "Google Docs, Sheets, Slides, PDF, images et dossiers Google Drive."
            .to_string(),
        icon: "hard-drive".to_string(),
        resource_kinds: vec![
            "doc".to_string(),
            "image".to_string(),
            "file".to_string(),
            "project".to_string(),
        ],
        one_click_hint: "Recherche et mentionne tes Google Docs, PDF, images et dossiers Drive."
            .to_string(),
        fields: vec![
            ConnectorField {
                key: "folder_id".to_string(),
                label: "ID de dossier racine (optionnel)".to_string(),
                placeholder: "Tout mon Drive".to_string(),
                secret: false,
                required: false,
                default_value: None,
                hint: None,
            },
            ConnectorField {
                key: "access_token".to_string(),
                label: "OAuth Access Token".to_string(),
                placeholder: "ya29....".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: Some(
                    "Réutilise automatiquement le token Drive configuré dans Synchronisation si laissé vide."
                        .to_string(),
                ),
            },
            ConnectorField {
                key: "refresh_token".to_string(),
                label: "OAuth Refresh Token (optionnel)".to_string(),
                placeholder: "1//...".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: None,
            },
            ConnectorField {
                key: "client_id".to_string(),
                label: "Client ID OAuth (optionnel)".to_string(),
                placeholder: "....apps.googleusercontent.com".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: None,
            },
            ConnectorField {
                key: "client_secret".to_string(),
                label: "Client Secret OAuth (optionnel)".to_string(),
                placeholder: "GOCSPX-...".to_string(),
                secret: true,
                required: false,
                default_value: None,
                hint: None,
            },
        ],
        supports_cli_auth: false,
    }
}

pub async fn test_connection(
    client: &reqwest::Client,
    _config: &ConnectorConfig,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let body = drive_get_json(
        client,
        secrets,
        GOOGLE_DRIVE_ABOUT_URL,
        &[("fields", "user(displayName,emailAddress)")],
    )
    .await
    .context("test de connexion Google Drive impossible")?;

    let message = parse_about_response(&body)?;
    test_result_ok(message)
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

    let normalized_kind = normalize_kind_filter(kind_filter);
    if let Some(kind) = normalized_kind.as_deref()
        && !matches!(kind, "doc" | "image" | "file" | "project")
    {
        return Ok(Vec::new());
    }

    let folder_id = config
        .settings
        .get("folder_id")
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let drive_query = build_drive_query(folder_id, query, normalized_kind.as_deref());
    let page_size = limit.clamp(1, 100).to_string();

    let body = drive_get_json(
        client,
        secrets,
        GOOGLE_DRIVE_FILES_URL,
        &[
            ("q", drive_query.as_str()),
            ("fields", DRIVE_FILE_FIELDS),
            ("orderBy", "modifiedTime desc"),
            ("pageSize", page_size.as_str()),
            ("includeItemsFromAllDrives", "true"),
            ("supportsAllDrives", "true"),
        ],
    )
    .await
    .context("recherche Google Drive impossible")?;

    parse_files_response(&body, normalized_kind.as_deref(), limit)
}

fn secret_value<'a>(
    secrets: &'a ConnectorSecrets,
    primary: &str,
    fallback: &str,
) -> Option<&'a str> {
    [primary, fallback].into_iter().find_map(|key| {
        secrets
            .values
            .get(key)
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    })
}

fn refresh_credentials(secrets: &ConnectorSecrets) -> Option<(&str, &str, &str)> {
    let refresh_token = secret_value(secrets, "refresh_token", "gdrive_refresh_token")?;
    let client_id = secret_value(secrets, "client_id", "gdrive_client_id")?;
    let client_secret = secret_value(secrets, "client_secret", "gdrive_client_secret")?;
    Some((refresh_token, client_id, client_secret))
}

async fn refresh_access_token(
    client: &reqwest::Client,
    secrets: &ConnectorSecrets,
) -> Result<String> {
    let (refresh_token, client_id, client_secret) = refresh_credentials(secrets).context(
        "refresh_token, client_id et client_secret sont requis pour rafraîchir le jeton Google Drive",
    )?;

    let response = client
        .post(GOOGLE_OAUTH_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .context("rafraîchissement du jeton OAuth Google Drive impossible")?;

    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!(
            "Échec du rafraîchissement OAuth Google ({status}) : {}",
            truncate_body(&text)
        );
    }

    let parsed: OAuthTokenResponse = serde_json::from_str(&text)
        .with_context(|| format!("réponse OAuth Google inattendue : {}", truncate_body(&text)))?;
    let token = parsed.access_token.trim();
    if token.is_empty() {
        bail!("réponse OAuth Google sans access_token");
    }
    Ok(token.to_string())
}

async fn resolve_access_token(
    client: &reqwest::Client,
    secrets: &ConnectorSecrets,
) -> Result<(String, bool)> {
    if let Some(token) = secret_value(secrets, "access_token", "gdrive_access_token") {
        return Ok((token.to_string(), false));
    }
    if refresh_credentials(secrets).is_some() {
        let refreshed = refresh_access_token(client, secrets).await?;
        return Ok((refreshed, true));
    }
    bail!(
        "Jeton OAuth Google Drive manquant : renseigne un Access Token ou Refresh Token + Client ID + Client Secret."
    );
}

async fn drive_get_json(
    client: &reqwest::Client,
    secrets: &ConnectorSecrets,
    url: &str,
    query_params: &[(&str, &str)],
) -> Result<String> {
    let (mut token, mut refreshed) = resolve_access_token(client, secrets).await?;

    loop {
        let response = client
            .get(url)
            .bearer_auth(&token)
            .query(query_params)
            .send()
            .await
            .context("requête Google Drive impossible")?;

        let status = response.status();
        if status == StatusCode::UNAUTHORIZED && !refreshed && refresh_credentials(secrets).is_some()
        {
            token = refresh_access_token(client, secrets).await?;
            refreshed = true;
            continue;
        }

        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!("Erreur Google Drive ({status}) : {}", truncate_body(&text));
        }

        return Ok(text);
    }
}

fn normalize_kind_filter(kind_filter: Option<&str>) -> Option<String> {
    let trimmed = kind_filter?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(lower.as_str(), "all" | "tout") {
        None
    } else {
        Some(lower)
    }
}

fn escape_drive_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

fn build_drive_query(folder_id: Option<&str>, query: &str, kind_filter: Option<&str>) -> String {
    let mut clauses = vec!["trashed = false".to_string()];

    if let Some(folder) = folder_id.map(str::trim).filter(|s| !s.is_empty()) {
        clauses.push(format!("'{}' in parents", escape_drive_query(folder)));
    }

    let trimmed_query = query.trim();
    if !trimmed_query.is_empty() {
        clauses.push(format!(
            "name contains '{}'",
            escape_drive_query(trimmed_query)
        ));
    }

    match normalize_kind_filter(kind_filter).as_deref() {
        Some("image") => clauses.push("mimeType contains 'image/'".to_string()),
        Some("project") => {
            clauses.push("mimeType = 'application/vnd.google-apps.folder'".to_string())
        }
        Some("doc") => clauses.push(DOC_MIME_QUERY.to_string()),
        Some("file") => clauses.push(
            "mimeType != 'application/vnd.google-apps.folder' and not mimeType contains 'image/'"
                .to_string(),
        ),
        _ => {}
    }

    clauses.join(" and ")
}

fn classify_mime_type(mime_type: Option<&str>) -> &'static str {
    let Some(mime) = mime_type.map(str::trim).filter(|s| !s.is_empty()) else {
        return "file";
    };
    let lower = mime.to_ascii_lowercase();
    if lower.starts_with("image/") {
        "image"
    } else if lower == "application/vnd.google-apps.folder" {
        "project"
    } else if matches!(
        lower.as_str(),
        "application/vnd.google-apps.document"
            | "application/vnd.google-apps.spreadsheet"
            | "application/vnd.google-apps.presentation"
            | "application/pdf"
            | "application/msword"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            | "text/plain"
            | "text/markdown"
    ) {
        "doc"
    } else {
        "file"
    }
}

fn mime_label(mime_type: Option<&str>, kind: &str) -> &'static str {
    match mime_type.map(str::trim) {
        Some("application/vnd.google-apps.document") => "Google Doc",
        Some("application/vnd.google-apps.spreadsheet") => "Google Sheet",
        Some("application/vnd.google-apps.presentation") => "Google Slides",
        Some("application/vnd.google-apps.folder") => "Dossier Drive",
        Some("application/pdf") => "PDF",
        Some(
            "application/msword"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ) => "Document Word",
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet") => "Excel",
        Some("application/vnd.openxmlformats-officedocument.presentationml.presentation") => {
            "PowerPoint"
        }
        _ => match kind {
            "image" => "Image",
            "project" => "Dossier Drive",
            "doc" => "Document",
            _ => "Fichier Drive",
        },
    }
}

fn format_size(size: Option<&str>) -> Option<String> {
    let bytes: u64 = size?.trim().parse().ok()?;
    if bytes < 1024 {
        Some(format!("{bytes} o"))
    } else if bytes < 1024 * 1024 {
        Some(format!("{} Ko", bytes / 1024))
    } else if bytes < 1024 * 1024 * 1024 {
        Some(format!("{:.1} Mo", bytes as f64 / (1024.0 * 1024.0)))
    } else {
        Some(format!(
            "{:.1} Go",
            bytes as f64 / (1024.0 * 1024.0 * 1024.0)
        ))
    }
}

fn format_modified_date(modified_time: Option<&str>) -> Option<String> {
    let trimmed = modified_time?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let date_part = trimmed.split('T').next().unwrap_or(trimmed).trim();
    if date_part.is_empty() {
        None
    } else {
        Some(date_part.to_string())
    }
}

fn parse_about_response(body: &str) -> Result<String> {
    let parsed: DriveAboutResponse = serde_json::from_str(body).with_context(|| {
        format!(
            "réponse Google Drive about inattendue : {}",
            truncate_body(body)
        )
    })?;
    let email = parsed
        .user
        .as_ref()
        .and_then(|u| u.email_address.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let display_name = parsed
        .user
        .as_ref()
        .and_then(|u| u.display_name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let identity = email.or(display_name).unwrap_or("compte Google");
    Ok(format!("Connecté à Google Drive ({identity})"))
}

fn parse_files_response(
    body: &str,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<ExternalResource>> {
    let parsed: DriveFileList = serde_json::from_str(body)
        .with_context(|| format!("réponse Google Drive inattendue : {}", truncate_body(body)))?;
    let expected_kind = normalize_kind_filter(kind_filter);

    let mut resources = Vec::new();
    for file in parsed.files {
        let kind = classify_mime_type(file.mime_type.as_deref());
        if let Some(expected) = expected_kind.as_deref()
            && kind != expected
        {
            continue;
        }

        let url = file
            .web_view_link
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let preview = if kind == "image" {
            file.thumbnail_link
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        } else {
            None
        };

        let mut subtitle_parts = vec![mime_label(file.mime_type.as_deref(), kind).to_string()];
        if let Some(size_label) = format_size(file.size.as_deref()) {
            subtitle_parts.push(size_label);
        }
        if let Some(date_label) = format_modified_date(file.modified_time.as_deref()) {
            subtitle_parts.push(date_label);
        }

        let markdown = format_mention_markdown("drive", kind, &file.name, url.as_deref());

        resources.push(ExternalResource {
            id: file.id,
            connector: "google_drive".to_string(),
            kind: kind.to_string(),
            title: file.name,
            subtitle: subtitle_parts.join(" · "),
            url,
            preview,
            markdown,
        });

        if resources.len() >= limit {
            break;
        }
    }

    Ok(resources)
}

fn truncate_body(body: &str) -> String {
    let clean = body.trim();
    if clean.chars().count() <= 240 {
        clean.to_string()
    } else {
        let prefix: String = clean.chars().take(240).collect();
        format!("{prefix}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_matches_requirements() {
        let s = spec();
        assert_eq!(s.id, "google_drive");
        assert_eq!(s.category, "drive");
        assert_eq!(s.icon, "hard-drive");
        assert!(!s.supports_cli_auth);
        assert_eq!(s.resource_kinds, vec!["doc", "image", "file", "project"]);
        assert_eq!(
            s.one_click_hint,
            "Recherche et mentionne tes Google Docs, PDF, images et dossiers Drive."
        );

        let keys: Vec<&str> = s.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "folder_id",
                "access_token",
                "refresh_token",
                "client_id",
                "client_secret"
            ]
        );
        assert!(!s.fields[0].secret);
        assert!(s.fields[1..].iter().all(|f| f.secret));
        assert!(s.fields.iter().all(|f| !f.required));
        assert_eq!(
            s.fields[1].hint.as_deref(),
            Some(
                "Réutilise automatiquement le token Drive configuré dans Synchronisation si laissé vide."
            )
        );
    }

    #[test]
    fn drive_query_escapes_quotes_backslashes_and_applies_filters() {
        let q = build_drive_query(
            Some("folder'123\\root"),
            "Q4 'Roadmap' \\ Draft\nFinal",
            Some("image"),
        );
        assert_eq!(
            q,
            "trashed = false and 'folder\\'123\\\\root' in parents and name contains 'Q4 \\'Roadmap\\' \\\\ Draft Final' and mimeType contains 'image/'"
        );

        let q_doc = build_drive_query(None, "spec", Some("doc"));
        assert!(q_doc.starts_with("trashed = false and name contains 'spec' and ("));
        assert!(q_doc.contains("application/vnd.google-apps.document"));
        assert!(q_doc.contains("application/vnd.google-apps.spreadsheet"));
        assert!(q_doc.contains("application/vnd.google-apps.presentation"));
        assert!(q_doc.contains("application/pdf"));
        assert!(q_doc.contains(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        ));

        let q_folder = build_drive_query(None, "", Some("project"));
        assert_eq!(
            q_folder,
            "trashed = false and mimeType = 'application/vnd.google-apps.folder'"
        );

        let q_all = build_drive_query(None, "   ", None);
        assert_eq!(q_all, "trashed = false");
    }

    #[test]
    fn mime_type_classification_covers_all_kinds() {
        assert_eq!(classify_mime_type(Some("image/png")), "image");
        assert_eq!(classify_mime_type(Some("IMAGE/JPEG")), "image");
        assert_eq!(
            classify_mime_type(Some("application/vnd.google-apps.folder")),
            "project"
        );
        assert_eq!(
            classify_mime_type(Some("application/vnd.google-apps.document")),
            "doc"
        );
        assert_eq!(
            classify_mime_type(Some("application/vnd.google-apps.spreadsheet")),
            "doc"
        );
        assert_eq!(
            classify_mime_type(Some("application/vnd.google-apps.presentation")),
            "doc"
        );
        assert_eq!(classify_mime_type(Some("application/pdf")), "doc");
        assert_eq!(
            classify_mime_type(Some(
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            )),
            "doc"
        );
        assert_eq!(classify_mime_type(Some("application/zip")), "file");
        assert_eq!(classify_mime_type(None), "file");
    }

    #[test]
    fn parses_about_and_files_json_responses() {
        let about_json = r#"{
            "user": {
                "displayName": "Alice Martin",
                "emailAddress": "alice@example.com"
            }
        }"#;
        assert_eq!(
            parse_about_response(about_json).unwrap(),
            "Connecté à Google Drive (alice@example.com)"
        );

        let files_json = r#"{
            "files": [
                {
                    "id": "img-1",
                    "name": "Architecture.png",
                    "mimeType": "image/png",
                    "webViewLink": "https://drive.google.com/file/d/img-1/view",
                    "thumbnailLink": "https://lh3.googleusercontent.com/thumb-img-1",
                    "modifiedTime": "2026-12-20T10:15:00.000Z",
                    "size": "245760"
                },
                {
                    "id": "doc-1",
                    "name": "Roadmap [2026]",
                    "mimeType": "application/vnd.google-apps.document",
                    "webViewLink": "https://docs.google.com/document/d/doc-1/edit",
                    "thumbnailLink": "https://lh3.googleusercontent.com/thumb-doc-1",
                    "modifiedTime": "2026-12-19T08:00:00.000Z"
                },
                {
                    "id": "dir-1",
                    "name": "Design System",
                    "mimeType": "application/vnd.google-apps.folder",
                    "webViewLink": "https://drive.google.com/drive/folders/dir-1",
                    "modifiedTime": "2026-12-18T12:00:00.000Z"
                },
                {
                    "id": "zip-1",
                    "name": "export.zip",
                    "mimeType": "application/zip",
                    "modifiedTime": "2026-12-17T12:00:00.000Z",
                    "size": "2097152"
                }
            ]
        }"#;

        let all = parse_files_response(files_json, None, 10).unwrap();
        assert_eq!(all.len(), 4);

        // Image: thumbnailLink goes to preview and markdown uses ![title](url)
        assert_eq!(all[0].id, "img-1");
        assert_eq!(all[0].connector, "google_drive");
        assert_eq!(all[0].kind, "image");
        assert_eq!(
            all[0].preview.as_deref(),
            Some("https://lh3.googleusercontent.com/thumb-img-1")
        );
        assert_eq!(
            all[0].markdown,
            "![Architecture.png](https://drive.google.com/file/d/img-1/view)"
        );
        assert_eq!(all[0].subtitle, "Image · 240 Ko · 2026-12-20");

        // Google Doc: preview is None (images only), brackets cleaned in mention markdown
        assert_eq!(all[1].kind, "doc");
        assert_eq!(all[1].preview, None);
        assert_eq!(
            all[1].markdown,
            "[@drive:doc Roadmap 2026](https://docs.google.com/document/d/doc-1/edit)"
        );
        assert_eq!(all[1].subtitle, "Google Doc · 2026-12-19");

        // Folder -> project
        assert_eq!(all[2].kind, "project");
        assert_eq!(
            all[2].markdown,
            "[@drive:project Design System](https://drive.google.com/drive/folders/dir-1)"
        );

        // Archive without webViewLink -> file with inline code mention
        assert_eq!(all[3].kind, "file");
        assert_eq!(all[3].url, None);
        assert_eq!(all[3].markdown, "`@drive:file export.zip`");
        assert_eq!(all[3].subtitle, "Fichier Drive · 2.0 Mo · 2026-12-17");

        // Filtering by kind works cleanly
        let only_images = parse_files_response(files_json, Some("image"), 10).unwrap();
        assert_eq!(only_images.len(), 1);
        assert_eq!(only_images[0].id, "img-1");

        let only_files = parse_files_response(files_json, Some("file"), 10).unwrap();
        assert_eq!(only_files.len(), 1);
        assert_eq!(only_files[0].id, "zip-1");
    }
}
