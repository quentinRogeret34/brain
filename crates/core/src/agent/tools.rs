use super::Proposal;
use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use uuid::Uuid;

const MAX_TOOL_RESULT_BYTES: usize = 48_000;

pub(super) fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "search_notes",
                "description": "Recherche des notes dans Brain par mots-clés ou concept (FTS + sémantique).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Requête de recherche." },
                        "board_id": { "type": "string", "description": "Optionnel : restreindre à un board." },
                        "limit": { "type": "integer", "description": "Nombre maximal de résultats (1 à 20, défaut 8)." }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_note",
                "description": "Lit le contenu complet d'une note par son identifiant (échoue si la note est privée).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Identifiant de la note." }
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_boards",
                "description": "Liste tous les boards existants dans Brain.",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_backlinks",
                "description": "Récupère les notes qui pointent vers la note donnée.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Identifiant de la note cible." }
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_due_reviews",
                "description": "Liste les notes dues pour une révision par répétition espacée.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Nombre maximal de notes à retourner (défaut 5)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_reminders",
                "description": "Liste les rappels planifiés et en retard (tags inline @rappel(...) et rappels de notes).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Nombre maximal de rappels à retourner (défaut 15)." }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_events",
                "description": "Liste les réunions et événements des calendriers de l'utilisateur, du jour `from` au jour `to` inclus.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "from": { "type": "string", "description": "Premier jour, au format AAAA-MM-JJ." },
                        "to": { "type": "string", "description": "Dernier jour, au format AAAA-MM-JJ." }
                    },
                    "required": ["from", "to"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Effectue une recherche web (DuckDuckGo) et retourne jusqu'à 5 résultats sourcés.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Requête web." }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_edit",
                "description": "Soumet une proposition de modification complète d'une note (affichée en diff à l'utilisateur, jamais appliquée automatiquement).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note à modifier." },
                        "new_title": { "type": "string", "description": "Nouveau titre complet de la note." },
                        "new_body": { "type": "string", "description": "Nouveau contenu Markdown complet de la note." },
                        "summary": { "type": "string", "description": "Résumé court des changements proposés." }
                    },
                    "required": ["item_id", "new_title", "new_body", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_insert",
                "description": "Soumet un extrait (texte, section ou bloc Mermaid) à insérer dans une note existante.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note cible." },
                        "snippet": { "type": "string", "description": "Extrait Markdown ou bloc ```mermaid à insérer." },
                        "title": { "type": "string", "description": "Titre court de la proposition." },
                        "summary": { "type": "string", "description": "Résumé court de l'insertion." }
                    },
                    "required": ["item_id", "snippet", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_note",
                "description": "Soumet la création d'une nouvelle note structurée et sourcée à valider par l'utilisateur.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "Titre de la nouvelle note." },
                        "body": { "type": "string", "description": "Contenu Markdown complet avec sources et liens [[Titre]]." },
                        "board_id": { "type": "string", "description": "Optionnel : identifiant du board cible, s'il existe déjà." },
                        "board_path": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Optionnel, à la place de board_id : noms des boards depuis la racine. Ceux qui manquent sont créés à la validation."
                        },
                        "summary": { "type": "string", "description": "Résumé court de la note proposée." }
                    },
                    "required": ["title", "body", "summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_board",
                "description": "Soumet la création d'un board sans note, à valider par l'utilisateur. Pour un nouveau board et sa note, `propose_note` avec `board_path` suffit.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "board_path": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Noms des boards depuis la racine, celui à créer en dernier."
                        },
                        "summary": { "type": "string", "description": "Résumé court de la proposition." }
                    },
                    "required": ["board_path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "propose_classify",
                "description": "Soumet une proposition de classification (board, statut, épinglage, liens [[ ]]) sans modifier la note.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "item_id": { "type": "string", "description": "Identifiant de la note à classer." },
                        "board_id": { "type": "string", "description": "Identifiant du board proposé." },
                        "board_name": { "type": "string", "description": "Nom du board proposé." },
                        "status": { "type": "string", "description": "Statut proposé (ex: inbox, active, done, archived)." },
                        "pin": { "type": "boolean", "description": "Épingler ou non la note." },
                        "links": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Titres de notes liées à suggérer."
                        },
                        "summary": { "type": "string", "description": "Justification courte de la classification." }
                    },
                    "required": ["item_id", "summary"]
                }
            }
        }),
    ]
}

pub(super) fn tool_label(name: &str) -> &'static str {
    match name {
        "search_notes" => "Recherche dans les notes",
        "read_note" => "Lecture d'une note",
        "list_boards" => "Liste des boards",
        "get_backlinks" => "Liens entrants",
        "list_due_reviews" => "Notes à réviser",
        "list_reminders" => "Rappels planifiés",
        "list_events" => "Agenda",
        "web_search" => "Recherche web",
        "propose_edit" => "Proposition de modification",
        "propose_insert" => "Proposition d'insertion",
        "propose_note" => "Proposition de note",
        "propose_board" => "Proposition de board",
        "propose_classify" => "Proposition de classification",
        _ => "Outil",
    }
}

pub(super) fn summarize_tool_call(name: &str, args: &Value) -> String {
    match name {
        "search_notes" | "web_search" => optional_str(args, "query")
            .map(|q| format!("« {} »", truncate_chars(q, 60)))
            .unwrap_or_else(|| "Recherche…".into()),
        "read_note" | "get_backlinks" => optional_str(args, "id")
            .map(|id| format!("Note {}", truncate_chars(id, 24)))
            .unwrap_or_else(|| "Chargement…".into()),
        "list_boards" => "Chargement des boards…".into(),
        "list_due_reviews" => "Vérification des révisions…".into(),
        "list_reminders" => "Vérification des rappels…".into(),
        "list_events" => match (optional_str(args, "from"), optional_str(args, "to")) {
            (Some(from), Some(to)) if from != to => format!("Du {} au {}", truncate_chars(from, 10), truncate_chars(to, 10)),
            (Some(day), _) => format!("Le {}", truncate_chars(day, 10)),
            _ => "Lecture de l'agenda…".into(),
        },
        "propose_edit" | "propose_insert" | "propose_note" | "propose_board" | "propose_classify" => {
            optional_str(args, "summary")
                .map(|s| truncate_chars(s, 80))
                .unwrap_or_else(|| "Préparation de la proposition…".into())
        }
        _ => "Exécution…".into(),
    }
}

pub(super) fn summarize_tool_result(name: &str, value: &Value) -> String {
    match name {
        "search_notes" => {
            let count = count_items(value);
            format!("{count} note(s) trouvée(s)")
        }
        "read_note" => value
            .get("title")
            .and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("« {} »", truncate_chars(t.trim(), 60)))
            .unwrap_or_else(|| "Note lue".into()),
        "list_boards" => {
            let count = count_items(value);
            format!("{count} board(s)")
        }
        "get_backlinks" => {
            let count = count_items(value);
            format!("{count} lien(s) entrant(s)")
        }
        "list_due_reviews" => {
            let count = count_items(value);
            format!("{count} note(s) à réviser")
        }
        "list_reminders" => {
            let count = count_items(value);
            format!("{count} rappel(s)")
        }
        "list_events" => {
            let count = count_items(value);
            format!("{count} événement(s)")
        }
        "web_search" => {
            if value.get("warning").is_some() {
                "Recherche web indisponible".into()
            } else {
                let count = value
                    .get("results")
                    .and_then(Value::as_array)
                    .map(Vec::len)
                    .unwrap_or(0);
                format!("{count} résultat(s) web")
            }
        }
        "propose_edit" | "propose_insert" | "propose_note" | "propose_board" | "propose_classify" => {
            "Proposition prête".into()
        }
        _ => "Terminé".into(),
    }
}

fn count_items(value: &Value) -> usize {
    if let Some(arr) = value.as_array() {
        return arr.len();
    }
    for key in ["items", "results", "notes", "boards", "backlinks", "due", "reminders", "events"] {
        if let Some(arr) = value.get(key).and_then(Value::as_array) {
            return arr.len();
        }
    }
    0
}

pub(super) fn collect_note_refs(value: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    collect_note_refs_into(value, &mut out);
    out
}

fn collect_note_refs_into(value: &Value, out: &mut Vec<(String, String)>) {
    match value {
        Value::Array(arr) => {
            for entry in arr {
                collect_note_refs_into(entry, out);
            }
        }
        Value::Object(map) => {
            if let (Some(id), Some(title)) = (
                map.get("id").and_then(Value::as_str),
                map.get("title").and_then(Value::as_str),
            ) {
                let clean_id = id.trim();
                let clean_title = title.trim();
                if !clean_id.is_empty() && !clean_title.is_empty() {
                    out.push((clean_id.to_string(), clean_title.to_string()));
                }
            }
            if let Some(item) = map.get("item") {
                collect_note_refs_into(item, out);
            }
            for key in ["items", "results", "notes"] {
                if let Some(nested) = map.get(key) {
                    collect_note_refs_into(nested, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn parse_tool_arguments(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(trimmed).context("arguments JSON de l'outil invalides")
}

pub(super) fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("paramètre requis manquant : {key}"))
}

pub(super) fn optional_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn encode_tool_output(value: &Value) -> String {
    let serialized = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    if serialized.len() <= MAX_TOOL_RESULT_BYTES {
        return serialized;
    }
    let mut end = MAX_TOOL_RESULT_BYTES;
    while end > 0 && !serialized.is_char_boundary(end) {
        end -= 1;
    }
    json!({
        "truncated": true,
        "preview": &serialized[..end],
    })
    .to_string()
}

pub(super) fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

/// How many results a tool was asked for.
pub(super) fn limit(args: &Value, default: usize, max: usize) -> usize {
    args.get("limit").and_then(Value::as_u64).map_or(default, |asked| (asked as usize).clamp(1, max))
}

/// The change that a `propose_*` tool submits to the user. `None` for any other tool.
pub(super) fn proposal_from(name: &str, args: &Value) -> Result<Option<Proposal>> {
    let summary = |default: &str| optional_str(args, "summary").unwrap_or(default).to_string();
    let (kind, title, summary, payload) = match name {
        "propose_edit" => {
            let item_id = required_str(args, "item_id")?;
            let new_title = required_str(args, "new_title")?;
            let new_body = required_str(args, "new_body")?;
            let title = match new_title.trim() {
                "" => "Modifier la note".to_string(),
                name => format!("Modifier « {name} »"),
            };
            let payload = json!({ "item_id": item_id, "new_title": new_title, "new_body": new_body });
            ("edit_note", title, summary("Proposition de modification de la note"), payload)
        }
        "propose_insert" => {
            let item_id = required_str(args, "item_id")?;
            let snippet = required_str(args, "snippet")?;
            let title = optional_str(args, "title").unwrap_or("Insérer un extrait").to_string();
            let payload = json!({ "item_id": item_id, "snippet": snippet });
            ("insert_snippet", title, summary("Proposition d'insertion dans la note"), payload)
        }
        "propose_note" => {
            let title = required_str(args, "title")?;
            let payload = json!({
                "title": title,
                "body": required_str(args, "body")?,
                "board_id": optional_str(args, "board_id"),
                "board_path": args.get("board_path"),
            });
            ("create_note", format!("Créer « {} »", title.trim()), summary("Proposition de nouvelle note"), payload)
        }
        "propose_board" => {
            let path: Vec<String> = serde_json::from_value(args["board_path"].clone())
                .context("board_path doit être une liste de noms")?;
            let title = format!("Créer le board « {} »", path.last().context("board_path est vide")?.trim());
            ("create_board", title, summary(""), json!({ "board_path": path }))
        }
        "propose_classify" => {
            let links: Vec<&str> = args
                .get("links")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|link| link.trim().trim_start_matches("[[").trim_end_matches("]]").trim())
                .filter(|link| !link.is_empty())
                .collect();
            let payload = json!({
                "item_id": required_str(args, "item_id")?,
                "board_id": optional_str(args, "board_id"),
                "board_name": optional_str(args, "board_name"),
                "status": optional_str(args, "status"),
                "pin": args.get("pin").and_then(Value::as_bool),
                "links": links,
            });
            let summary = summary("Proposition de classification et de liens");
            ("classify_note", "Classer et relier la note".to_string(), summary, payload)
        }
        _ => return Ok(None),
    };
    Ok(Some(Proposal {
        id: Uuid::new_v4().to_string(),
        kind: kind.into(),
        title,
        summary,
        payload,
        status: "pending".into(),
    }))
}
