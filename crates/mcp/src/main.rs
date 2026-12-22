//! MCP server (stdio, JSON-RPC 2.0) exposing Brain notes to agents such as Claude Code.

use anyhow::{Context, Result, anyhow, bail};
use brain_core::{
    Item, OpenRouter, Store, format_canonical_tag, french_daily_title, parse_reminder_spec, rrf,
};
use chrono::{Datelike, Duration, Local};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOL_VERSION: &str = "2025-06-18";
const DEFAULT_MODEL: &str = "openai/text-embedding-3-small";
const SEARCH_MIN_SCORE: f32 = 0.3;
const INSTRUCTIONS: &str = "Brain est la base de notes personnelle de l'utilisateur. Les notes sont en Markdown ; \
[[Titre]] crée un lien vers une autre note ; @rappel(YYYY-MM-DD HH:MM) ou @rappel(YYYY-MM-DD HH:MM | daily) \
programme un rappel avec notification ; un bloc ```mermaid contient un diagramme Mermaid ; \
un bloc ```drawing contient l'identifiant d'un dessin Excalidraw (son texte est inclus par read_note). \
Les notes sont rangées dans des boards. Cherche avant de créer pour éviter les doublons. \
Les notes marquées privées ne sont jamais exposées.";

fn database_path() -> Result<PathBuf> {
    if let Ok(path) = std::env::var("BRAIN_DB") {
        return Ok(PathBuf::from(path));
    }
    Ok(dirs::data_dir()
        .context("dossier de données introuvable")?
        .join("app.brain.notes")
        .join("brain.db"))
}

fn tools() -> Value {
    let string = |description: &str| json!({ "type": "string", "description": description });
    let integer = |description: &str| json!({ "type": "integer", "description": description });
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": { "type": "object", "properties": properties, "required": required }
        })
    };
    json!([
        tool(
            "search_notes",
            "Cherche dans les notes (mots-clés et, si configuré, sens). Renvoie id, titre, board et extrait.",
            json!({ "query": string("Texte recherché"), "limit": integer("Nombre maximum de résultats (10 par défaut)"), "board": string("Nom ou id d'un board pour filtrer") }),
            &["query"]
        ),
        tool(
            "list_notes",
            "Liste les notes récentes, éventuellement d'un board.",
            json!({ "board": string("Nom ou id du board"), "limit": integer("Nombre maximum (30 par défaut)") }),
            &[]
        ),
        tool(
            "read_note",
            "Lit une note complète en Markdown (par id ou titre), avec board, statut, rétroliens et texte des dessins.",
            json!({ "id": string("Identifiant de la note"), "title": string("Titre exact de la note") }),
            &[]
        ),
        tool(
            "create_note",
            "Crée une note. Le corps est en Markdown (liens [[Titre]], blocs ```mermaid acceptés).",
            json!({ "title": string("Titre"), "body": string("Contenu Markdown"), "board": string("Nom ou id d'un board existant") }),
            &["title"]
        ),
        tool(
            "update_note",
            "Modifie une note : nouveau titre, corps remplacé, ou texte ajouté à la fin (append).",
            json!({ "id": string("Identifiant"), "title": string("Nouveau titre"), "body": string("Nouveau corps complet"), "append": string("Texte à ajouter à la fin") }),
            &["id"]
        ),
        tool(
            "append_to_daily",
            "Ajoute une ligne horodatée à la note du jour (créée si besoin).",
            json!({ "text": string("Texte à ajouter") }),
            &["text"]
        ),
        tool("list_boards", "Liste les boards avec leur nombre de notes.", json!({}), &[]),
        tool("create_board", "Crée un board.", json!({ "name": string("Nom du board") }), &["name"]),
        tool(
            "link_notes",
            "Crée un lien entre deux notes (visible dans le panneau Liées).",
            json!({ "a": string("Id de la première note"), "b": string("Id de la seconde note") }),
            &["a", "b"]
        ),
        tool("get_backlinks", "Notes qui contiennent un lien [[...]] vers cette note.", json!({ "id": string("Identifiant") }), &["id"]),
        tool(
            "related_notes",
            "Notes proches par le sens (embeddings déjà calculés par l'app).",
            json!({ "id": string("Identifiant"), "limit": integer("Nombre maximum (5 par défaut)") }),
            &["id"]
        ),
        tool(
            "list_tasks",
            "Tâches Markdown (- [ ]) de toutes les notes.",
            json!({ "include_done": { "type": "boolean", "description": "Inclure les tâches terminées" } }),
            &[]
        ),
        tool(
            "list_reminders",
            "Liste les rappels planifiés (tags inline @rappel(...) et rappels de notes).",
            json!({ "include_done": { "type": "boolean", "description": "Inclure les rappels terminés ou ignorés" } }),
            &[]
        ),
        tool(
            "add_reminder",
            "Ajoute un rappel sur une note ou en tâche inline @rappel(...). Accepte les dates ISO (2026-12-22 09:00) ou le français naturel (demain 9h, dans 1h, tous les jours 18h30).",
            json!({
                "when": string("Date/heure du rappel (ex: 'demain 9h', '2026-12-22 09:00', 'tous les jours 18h30')"),
                "id": string("Identifiant de la note (optionnel : note du jour par défaut si text est fourni)"),
                "title": string("Titre exact de la note cible"),
                "text": string("Texte de tâche à ajouter avec @rappel(...) ; si omis, attache un rappel à la note entière"),
                "recurrence": string("Récurrence optionnelle : daily, weekdays, weekly, monthly")
            }),
            &["when"]
        ),
        tool(
            "complete_reminder",
            "Marque un rappel comme fait (coche aussi la tâche Markdown ou avance à la prochaine occurrence si récurrent).",
            json!({ "id": string("Identifiant du rappel") }),
            &["id"]
        ),
        tool(
            "snooze_reminder",
            "Reporte un rappel à une nouvelle date/heure (ex: 'dans 1h', 'demain 9h', '2026-12-23 09:00').",
            json!({ "id": string("Identifiant du rappel"), "when": string("Nouvelle date/heure") }),
            &["id", "when"]
        ),
        tool(
            "prepare_tomorrow",
            "Ouvre ou crée la note du lendemain et reporte optionnellement les tâches non cochées d'aujourd'hui.",
            json!({ "carry_over": { "type": "boolean", "description": "Reporter les tâches - [ ] non cochées d'aujourd'hui (true par défaut)" } }),
            &[]
        )
    ])
}

struct Server {
    store: Store,
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

fn summary(item: &Item, boards: &[brain_core::Board]) -> Value {
    let board = item
        .board_id
        .as_ref()
        .and_then(|id| boards.iter().find(|b| &b.id == id))
        .map(|b| b.name.clone());
    let snippet: String = item.body.chars().take(200).collect();
    json!({ "id": item.id, "title": item.title, "board": board, "status": item.status, "snippet": snippet })
}

const DAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const MONTHS: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre",
];

impl Server {
    fn model(&self) -> String {
        self.store
            .setting("embedding_model")
            .ok()
            .flatten()
            .unwrap_or_else(|| DEFAULT_MODEL.to_string())
    }

    fn resolve_board(&self, value: Option<&str>) -> Result<Option<String>> {
        let Some(value) = value else { return Ok(None) };
        let boards = self.store.list_boards()?;
        boards
            .iter()
            .find(|b| b.id == value || b.name.eq_ignore_ascii_case(value.trim()))
            .map(|b| Some(b.id.clone()))
            .ok_or_else(|| anyhow!("board introuvable : {value}"))
    }

    fn note(&self, args: &Value) -> Result<Item> {
        let item = if let Some(id) = str_arg(args, "id") {
            self.store.get_item(id)?.ok_or_else(|| anyhow!("note introuvable : {id}"))?
        } else if let Some(title) = str_arg(args, "title") {
            self.store.resolve_title(title)?.ok_or_else(|| anyhow!("aucune note intitulée « {title} »"))?
        } else {
            bail!("indique id ou title")
        };
        // Private notes never leave the app, whatever the agent asks.
        if item.private {
            bail!("cette note est privée et n'est pas accessible aux agents");
        }
        Ok(item)
    }

    fn semantic(&self, query: &str, limit: usize) -> Vec<Item> {
        let Ok(key) = keyring::Entry::new("brain", "openrouter").and_then(|e| e.get_password()) else {
            return Vec::new();
        };
        let model = self.model();
        let embedder = OpenRouter::new(key, model.clone());
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
            return Vec::new();
        };
        let Ok(mut vectors) = runtime.block_on(embedder.embed(&[query.to_string()])) else {
            return Vec::new();
        };
        self.store
            .nearest(&model, &vectors.remove(0), limit, &[])
            .map(|found| found.into_iter().filter(|s| s.score >= SEARCH_MIN_SCORE).map(|s| s.item).collect())
            .unwrap_or_default()
    }

    fn call(&self, name: &str, args: &Value) -> Result<Value> {
        let boards = self.store.list_boards()?;
        let limit = |default: u64| args.get("limit").and_then(Value::as_u64).unwrap_or(default) as usize;
        Ok(match name {
            "search_notes" => {
                let query = str_arg(args, "query").context("query manquant")?;
                let board = self.resolve_board(str_arg(args, "board"))?;
                let text = self.store.search_text(query, 20)?;
                let mut found = rrf(vec![text, self.semantic(query, 20)]);
                found.retain(|i| !i.private);
                if let Some(board) = board {
                    found.retain(|i| i.board_id.as_deref() == Some(board.as_str()));
                }
                found.truncate(limit(10));
                json!(found.iter().map(|i| summary(i, &boards)).collect::<Vec<_>>())
            }
            "list_notes" => {
                let board = self.resolve_board(str_arg(args, "board"))?;
                let items: Vec<Item> = self.store.list_items(board.as_deref())?.into_iter().filter(|i| !i.private).collect();
                json!(items.iter().take(limit(30)).map(|i| summary(i, &boards)).collect::<Vec<_>>())
            }
            "read_note" => json!(self.render_note(&self.note(args)?, &boards)?),
            "create_note" => {
                let title = str_arg(args, "title").context("title manquant")?;
                let board = self.resolve_board(str_arg(args, "board"))?;
                let item = self.store.create_note(title, args["body"].as_str().unwrap_or(""), board.as_deref())?;
                summary(&item, &boards)
            }
            "update_note" => {
                let item = self.note(args)?;
                let title = str_arg(args, "title").unwrap_or(&item.title).to_string();
                let mut body = args["body"].as_str().map(String::from).unwrap_or_else(|| item.body.clone());
                if let Some(extra) = str_arg(args, "append") {
                    body = if body.trim().is_empty() { extra.to_string() } else { format!("{}\n\n{extra}", body.trim_end()) };
                }
                summary(&self.store.update_item(&item.id, &title, &body)?, &boards)
            }
            "append_to_daily" => {
                let text = str_arg(args, "text").context("text manquant")?;
                let now = Local::now();
                let date = now.format("%Y-%m-%d").to_string();
                let title = format!(
                    "{} {} {} {}",
                    DAYS[now.weekday().num_days_from_monday() as usize],
                    now.day(),
                    MONTHS[now.month0() as usize],
                    now.year()
                );
                let line = format!("- {} {text}", now.format("%H:%M"));
                summary(&self.store.append_to_daily(&date, &title, &line)?, &boards)
            }
            "list_boards" => json!(boards.iter().map(|b| json!({ "id": b.id, "name": b.name, "parent_id": b.parent_id, "notes": b.item_count })).collect::<Vec<_>>()),
            "create_board" => {
                let board = self.store.create_board(str_arg(args, "name").context("name manquant")?)?;
                json!({ "id": board.id, "name": board.name })
            }
            "link_notes" => {
                let (a, b) = (str_arg(args, "a").context("a manquant")?, str_arg(args, "b").context("b manquant")?);
                self.store.link(a, b, "manual")?;
                json!({ "linked": [a, b] })
            }
            "get_backlinks" => {
                let item = self.note(args)?;
                json!(self.store.backlinks(&item.id)?.iter().filter(|i| !i.private).map(|i| summary(i, &boards)).collect::<Vec<_>>())
            }
            "related_notes" => {
                let item = self.note(args)?;
                let model = self.model();
                let Some(vector) = self.store.embedding(&item.id, &model)? else {
                    return Ok(json!({ "message": "Cette note n'est pas encore indexée par l'app." }));
                };
                let found = self.store.nearest(&model, &vector, limit(5), &[item.id.as_str()])?;
                json!(found.iter().filter(|s| !s.item.private).map(|s| json!({ "note": summary(&s.item, &boards), "score": s.score })).collect::<Vec<_>>())
            }
            "list_tasks" => {
                let include_done = args["include_done"].as_bool().unwrap_or(false);
                let mut tasks = Vec::new();
                for item in self.store.list_items(None)?.into_iter().filter(|i| !i.private) {
                    for line in item.body.lines() {
                        let trimmed = line.trim_start();
                        let done = trimmed.starts_with("- [x]") || trimmed.starts_with("- [X]");
                        if (trimmed.starts_with("- [ ]") || (include_done && done)) && trimmed.len() > 6 {
                            tasks.push(json!({ "note_id": item.id, "note": item.title, "task": &trimmed[6..], "done": done }));
                        }
                    }
                }
                json!(tasks)
            }
            "list_reminders" => {
                let include_done = args["include_done"].as_bool().unwrap_or(false);
                let rems: Vec<Value> = self
                    .store
                    .list_reminders(include_done)?
                    .into_iter()
                    .filter(|r| {
                        self.store
                            .get_item(&r.item_id)
                            .ok()
                            .flatten()
                            .map(|i| !i.private)
                            .unwrap_or(false)
                    })
                    .map(|r| json!(r))
                    .collect();
                json!(rems)
            }
            "add_reminder" => {
                let when = str_arg(args, "when").context("when manquant")?;
                let now = Local::now();
                let (remind_at, parsed_rec) = parse_reminder_spec(when, now)
                    .ok_or_else(|| anyhow!("date de rappel incomprise : {when}"))?;
                let rec = str_arg(args, "recurrence")
                    .map(String::from)
                    .or(parsed_rec);

                if let Some(text) = str_arg(args, "text") {
                    let tag = format_canonical_tag(remind_at, rec.as_deref());
                    let line = format!("- [ ] {text} {tag}");
                    let item = if str_arg(args, "id").is_some() || str_arg(args, "title").is_some() {
                        let target = self.note(args)?;
                        let body = if target.body.trim().is_empty() {
                            line
                        } else {
                            format!("{}\n{line}", target.body.trim_end())
                        };
                        self.store.update_item(&target.id, &target.title, &body)?
                    } else {
                        let date = now.format("%Y-%m-%d").to_string();
                        let title = french_daily_title(now.date_naive());
                        self.store.append_to_daily(&date, &title, &line)?
                    };
                    json!({ "note": summary(&item, &boards), "tag": tag, "remind_at": remind_at })
                } else {
                    let target = self.note(args)?;
                    let rem = self
                        .store
                        .set_note_reminder(&target.id, remind_at, rec.as_deref())?;
                    json!(rem)
                }
            }
            "complete_reminder" => {
                let id = str_arg(args, "id").context("id manquant")?;
                json!(self.store.complete_reminder(id)?)
            }
            "snooze_reminder" => {
                let id = str_arg(args, "id").context("id manquant")?;
                let when = str_arg(args, "when").context("when manquant")?;
                let (remind_at, _) = parse_reminder_spec(when, Local::now())
                    .ok_or_else(|| anyhow!("date de report incomprise : {when}"))?;
                json!(self.store.snooze_reminder(id, remind_at)?)
            }
            "prepare_tomorrow" => {
                let carry = args["carry_over"].as_bool().unwrap_or(true);
                let today_date = Local::now().date_naive();
                let tomorrow_date = today_date + Duration::days(1);
                let today = today_date.format("%Y-%m-%d").to_string();
                let tomorrow = tomorrow_date.format("%Y-%m-%d").to_string();
                let tomorrow_title = french_daily_title(tomorrow_date);
                let (item, carried_count) = if carry {
                    self.store
                        .carry_over_tasks_to_daily(&today, &tomorrow, &tomorrow_title)?
                } else {
                    (self.store.open_daily(&tomorrow, &tomorrow_title)?, 0)
                };
                json!({ "note": summary(&item, &boards), "carried_count": carried_count })
            }
            _ => bail!("outil inconnu : {name}"),
        })
    }

    fn render_note(&self, item: &Item, boards: &[brain_core::Board]) -> Result<String> {
        let mut out = format!("# {}\n\n", if item.title.is_empty() { "Sans titre" } else { &item.title });
        out.push_str(&format!("id: {}\n", item.id));
        if let Some(board) = item.board_id.as_ref().and_then(|id| boards.iter().find(|b| &b.id == id)) {
            out.push_str(&format!("board: {}\n", board.name));
        }
        if let Some(status) = &item.status {
            out.push_str(&format!("statut: {status}\n"));
        }
        out.push('\n');
        out.push_str(&item.body);
        let mut lines = item.body.lines();
        let mut drawings = Vec::new();
        while let Some(line) = lines.next() {
            if line.trim() == "```drawing"
                && let Some(id) = lines.next()
                && let Some(drawing) = self.store.get_drawing(id.trim())?
            {
                drawings.push(format!("- {} : {}", drawing.title, drawing.text().replace('\n', " / ")));
            }
        }
        if !drawings.is_empty() {
            out.push_str("\n\n## Texte des dessins\n");
            out.push_str(&drawings.join("\n"));
        }
        let backlinks: Vec<Item> = self.store.backlinks(&item.id)?.into_iter().filter(|i| !i.private).collect();
        if !backlinks.is_empty() {
            out.push_str("\n\n## Rétroliens\n");
            for link in backlinks {
                out.push_str(&format!("- {} ({})\n", link.title, link.id));
            }
        }
        Ok(out)
    }

    fn handle(&self, request: &Value) -> Option<Value> {
        let id = request.get("id")?.clone();
        let method = request["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": request["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "brain", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let params = &request["params"];
                let name = params["name"].as_str().unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                Ok(match self.call(name, &args) {
                    Ok(Value::String(text)) => json!({ "content": [{ "type": "text", "text": text }] }),
                    Ok(value) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default() }] }),
                    Err(error) => json!({ "content": [{ "type": "text", "text": error.to_string() }], "isError": true }),
                })
            }
            _ => Err(json!({ "code": -32601, "message": format!("méthode inconnue : {method}") })),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        })
    }
}

fn main() -> Result<()> {
    let path = database_path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let server = Server { store: Store::open(&path)? };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => server.handle(&request),
            Err(error) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": error.to_string() } })),
        };
        if let Some(response) = response {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
