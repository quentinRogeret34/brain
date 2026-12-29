//! MCP server (stdio, JSON-RPC 2.0) exposing Brain notes to agents such as Claude Code.

mod chrome;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use brain_core::{
    Item, MAX_ATTACHMENT_BYTES, OpenRouter, Store, attachment_ids, attachment_markdown, download, expand_sync_path,
    format_canonical_tag, french_daily_title, parse_reminder_spec, rrf,
};
use chrono::{Duration, Local, NaiveDate};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOL_VERSION: &str = "2025-06-18";
const DEFAULT_MODEL: &str = "openai/text-embedding-3-small";
const SEARCH_MIN_SCORE: f32 = 0.3;
// Agents refuse heavier images.
const MAX_READ_BYTES: usize = 3 * 1024 * 1024;
const INSTRUCTIONS: &str = "Brain est la base de notes personnelle de l'utilisateur. Les notes sont en Markdown ; \
[[Titre]] crée un lien vers une autre note ; @rappel(YYYY-MM-DD HH:MM) ou @rappel(YYYY-MM-DD HH:MM | daily) \
programme un rappel avec notification ; un bloc ```mermaid contient un diagramme Mermaid ; \
un bloc ```drawing contient l'identifiant d'un dessin Excalidraw (son texte est inclus par read_note) ; \
![nom](attachment:id) montre une image gardée dans Brain : ajoute-la avec add_attachment plutôt que par un lien vers le web, \
et regarde-la avec read_attachment. \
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
            "add_attachment",
            "Copie un fichier dans une note : image (PNG, JPEG, GIF, WebP, HEIC, AVIF), PDF, son (MP3, M4A, WAV) ou vidéo (MP4, MOV), 10 Mo maximum. Donne une seule source : url, path ou data. Renvoie le Markdown du fichier.",
            json!({
                "id": string("Identifiant de la note"),
                "title": string("Titre exact de la note"),
                "url": string("Adresse web publique du fichier, que Brain télécharge"),
                "path": string("Chemin du fichier sur cette machine"),
                "data": string("Contenu du fichier en base64"),
                "name": string("Nom ou description, affiché si l'image manque"),
                "append": { "type": "boolean", "description": "Ajouter le fichier à la fin de la note (true par défaut). Avec false, place toi-même le Markdown renvoyé avec update_note." }
            }),
            &[]
        ),
        tool(
            "read_attachment",
            "Renvoie une image, un PDF ou un son d'une note, dans son format d'origine.",
            json!({ "id": string("Identifiant de la note"), "title": string("Titre exact de la note"), "attachment": string("Identifiant du fichier, après attachment: dans la note") }),
            &["attachment"]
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
    // The note of the day can be private: an agent may add to it, but not read what it holds.
    let snippet: String = if item.private { String::new() } else { item.body.chars().take(200).collect() };
    json!({ "id": item.id, "title": item.title, "board": board, "status": item.status, "snippet": snippet })
}

fn limit(args: &Value, default: u64) -> usize {
    args.get("limit").and_then(Value::as_u64).unwrap_or(default) as usize
}

fn day(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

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
        if let Some(id) = str_arg(args, "id") {
            self.visible_note(id)
        } else if let Some(title) = str_arg(args, "title") {
            let item = self.store.resolve_title(title)?.ok_or_else(|| anyhow!("aucune note intitulée « {title} »"))?;
            self.visible_note(&item.id)
        } else {
            bail!("indique id ou title")
        }
    }

    /// Private notes never leave the app, whatever the agent asks.
    fn visible_note(&self, id: &str) -> Result<Item> {
        let item = self.store.get_item(id)?.ok_or_else(|| anyhow!("note introuvable : {id}"))?;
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
        match name {
            "search_notes" => self.search_notes(args),
            "list_notes" => self.list_notes(args),
            "read_note" => self.render_note(&self.note(args)?).map(Value::String),
            "create_note" => self.create_note(args),
            "update_note" => self.update_note(args),
            "add_attachment" => self.add_attachment(args),
            "read_attachment" => self.read_attachment(args),
            "append_to_daily" => self.append_to_daily(args),
            "list_boards" => self.list_boards(),
            "create_board" => {
                let board = self.store.create_board(str_arg(args, "name").context("name manquant")?)?;
                Ok(json!({ "id": board.id, "name": board.name }))
            }
            "link_notes" => self.link_notes(args),
            "get_backlinks" => self.summaries(&self.store.backlinks(&self.note(args)?.id)?),
            "related_notes" => self.related_notes(args),
            "list_tasks" => self.list_tasks(args),
            "list_reminders" => self.list_reminders(args),
            "add_reminder" => self.add_reminder(args),
            "complete_reminder" => Ok(json!(self.store.complete_reminder(self.reminder_id(args)?)?)),
            "snooze_reminder" => self.snooze_reminder(args),
            "prepare_tomorrow" => self.prepare_tomorrow(args),
            _ => bail!("outil inconnu : {name}"),
        }
    }

    fn summary(&self, item: &Item) -> Result<Value> {
        Ok(summary(item, &self.store.list_boards()?))
    }

    fn summaries(&self, items: &[Item]) -> Result<Value> {
        let boards = self.store.list_boards()?;
        Ok(items.iter().filter(|item| !item.private).map(|item| summary(item, &boards)).collect())
    }

    fn search_notes(&self, args: &Value) -> Result<Value> {
        let query = str_arg(args, "query").context("query manquant")?;
        let board = self.resolve_board(str_arg(args, "board"))?;
        let mut found = rrf(vec![self.store.search_text(query, 20)?, self.semantic(query, 20)]);
        found.retain(|item| !item.private && (board.is_none() || item.board_id == board));
        found.truncate(limit(args, 10));
        self.summaries(&found)
    }

    fn list_notes(&self, args: &Value) -> Result<Value> {
        let board = self.resolve_board(str_arg(args, "board"))?;
        let mut items = self.store.list_items(board.as_deref())?;
        items.retain(|item| !item.private);
        items.truncate(limit(args, 30));
        self.summaries(&items)
    }

    fn create_note(&self, args: &Value) -> Result<Value> {
        let title = str_arg(args, "title").context("title manquant")?;
        let board = self.resolve_board(str_arg(args, "board"))?;
        self.summary(&self.store.create_note(title, args["body"].as_str().unwrap_or(""), board.as_deref())?)
    }

    fn update_note(&self, args: &Value) -> Result<Value> {
        let item = self.note(args)?;
        let title = str_arg(args, "title").unwrap_or(&item.title);
        let mut body = args["body"].as_str().unwrap_or(&item.body).to_string();
        if let Some(extra) = str_arg(args, "append") {
            body = if body.trim().is_empty() { extra.to_string() } else { format!("{}\n\n{extra}", body.trim_end()) };
        }
        if title != item.title || body != item.body {
            self.store.save_revision(&item.id, "Avant modification par un agent")?;
        }
        self.summary(&self.store.update_item(&item.id, title, &body)?)
    }

    fn add_attachment(&self, args: &Value) -> Result<Value> {
        let item = self.note(args)?;
        let sources = ["url", "path", "data"].map(|key| str_arg(args, key));
        let (data, source) = match sources {
            [Some(url), None, None] => {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
                (runtime.block_on(download(url, MAX_ATTACHMENT_BYTES))?, url.split(['?', '#']).next().unwrap_or(url))
            }
            [None, Some(path), None] => {
                let file = expand_sync_path(path);
                let size = std::fs::metadata(&file).with_context(|| format!("fichier introuvable : {path}"))?.len();
                if size > MAX_ATTACHMENT_BYTES as u64 {
                    bail!("fichier trop lourd : {} Mo maximum", MAX_ATTACHMENT_BYTES / 1024 / 1024);
                }
                (std::fs::read(&file)?, path)
            }
            [None, None, Some(data)] => (STANDARD.decode(data.trim()).context("data n'est pas du base64")?, ""),
            _ => bail!("indique une seule source : url, path ou data"),
        };
        let attachment = self.store.add_attachment(data)?;
        let name = str_arg(args, "name").or_else(|| source.rsplit(['/', '\\']).next()).unwrap_or_default();
        let markdown = attachment_markdown(name, &attachment);
        if args["append"].as_bool().unwrap_or(true) {
            self.update_note(&json!({ "id": item.id, "append": markdown }))?;
        }
        Ok(json!({ "note": item.id, "attachment": attachment.id, "mime_type": attachment.mime, "markdown": markdown }))
    }

    /// An MCP content block. The file has to be in a note that the agent may read.
    fn read_attachment(&self, args: &Value) -> Result<Value> {
        let id = str_arg(args, "attachment").context("attachment manquant")?.trim_start_matches("attachment:");
        if !attachment_ids(&self.note(args)?.body).contains(id) {
            bail!("cette note ne contient pas le fichier {id}");
        }
        let file = self.store.attachment(id)?.context("fichier absent de cet appareil : il arrivera avec la synchronisation")?;
        if file.data.len() > MAX_READ_BYTES {
            bail!("fichier trop lourd pour être lu par un agent : {} Mo maximum", MAX_READ_BYTES / 1024 / 1024);
        }
        let data = STANDARD.encode(&file.data);
        Ok(match file.mime.split('/').next() {
            Some(kind @ ("image" | "audio")) => json!({ "type": kind, "data": data, "mimeType": file.mime }),
            _ => json!({ "type": "resource", "resource": { "uri": format!("attachment:{id}"), "mimeType": file.mime, "blob": data } }),
        })
    }

    fn append_to_daily(&self, args: &Value) -> Result<Value> {
        let text = str_arg(args, "text").context("text manquant")?;
        let now = Local::now();
        let line = format!("- {} {text}", now.format("%H:%M"));
        self.summary(&self.store.append_to_daily(&day(now.date_naive()), &french_daily_title(now.date_naive()), &line)?)
    }

    fn list_boards(&self) -> Result<Value> {
        let boards = self.store.list_boards()?;
        Ok(boards
            .iter()
            .map(|b| json!({ "id": b.id, "name": b.name, "parent_id": b.parent_id, "notes": b.item_count }))
            .collect())
    }

    fn link_notes(&self, args: &Value) -> Result<Value> {
        let (a, b) = (str_arg(args, "a").context("a manquant")?, str_arg(args, "b").context("b manquant")?);
        self.visible_note(a)?;
        self.visible_note(b)?;
        self.store.link(a, b, "manual")?;
        Ok(json!({ "linked": [a, b] }))
    }

    fn related_notes(&self, args: &Value) -> Result<Value> {
        let item = self.note(args)?;
        let model = self.model();
        let Some(vector) = self.store.embedding(&item.id, &model)? else {
            return Ok(json!({ "message": "Cette note n'est pas encore indexée par l'app." }));
        };
        let boards = self.store.list_boards()?;
        let found = self.store.nearest(&model, &vector, limit(args, 5), &[item.id.as_str()])?;
        Ok(found
            .iter()
            .filter(|s| !s.item.private)
            .map(|s| json!({ "note": summary(&s.item, &boards), "score": s.score }))
            .collect())
    }

    fn list_tasks(&self, args: &Value) -> Result<Value> {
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
        Ok(json!(tasks))
    }

    fn list_reminders(&self, args: &Value) -> Result<Value> {
        let mut reminders = self.store.list_reminders(args["include_done"].as_bool().unwrap_or(false))?;
        reminders.retain(|reminder| self.visible_note(&reminder.item_id).is_ok());
        Ok(json!(reminders))
    }

    fn add_reminder(&self, args: &Value) -> Result<Value> {
        let when = str_arg(args, "when").context("when manquant")?;
        let now = Local::now();
        let (remind_at, spoken) =
            parse_reminder_spec(when, now).ok_or_else(|| anyhow!("date de rappel incomprise : {when}"))?;
        let recurrence = str_arg(args, "recurrence").map(String::from).or(spoken);
        let Some(text) = str_arg(args, "text") else {
            return Ok(json!(self.store.set_note_reminder(&self.note(args)?.id, remind_at, recurrence.as_deref())?));
        };
        let tag = format_canonical_tag(remind_at, recurrence.as_deref());
        let line = format!("- [ ] {text} {tag}");
        let item = if str_arg(args, "id").is_some() || str_arg(args, "title").is_some() {
            let target = self.note(args)?;
            let body = if target.body.trim().is_empty() { line } else { format!("{}\n{line}", target.body.trim_end()) };
            self.store.update_item(&target.id, &target.title, &body)?
        } else {
            let today = now.date_naive();
            self.store.append_to_daily(&day(today), &french_daily_title(today), &line)?
        };
        Ok(json!({ "note": self.summary(&item)?, "tag": tag, "remind_at": remind_at }))
    }

    fn snooze_reminder(&self, args: &Value) -> Result<Value> {
        let id = self.reminder_id(args)?;
        let when = str_arg(args, "when").context("when manquant")?;
        let (remind_at, _) = parse_reminder_spec(when, Local::now())
            .ok_or_else(|| anyhow!("date de report incomprise : {when}"))?;
        Ok(json!(self.store.snooze_reminder(id, remind_at)?))
    }

    fn prepare_tomorrow(&self, args: &Value) -> Result<Value> {
        let today = Local::now().date_naive();
        let tomorrow = today + Duration::days(1);
        let title = french_daily_title(tomorrow);
        // Tomorrow's note is not private, so the tasks of a private day stay where they are.
        let private = self.store.find_daily(&day(today))?.is_some_and(|item| item.private);
        let (item, carried_count) = if !private && args["carry_over"].as_bool().unwrap_or(true) {
            self.store.carry_over_tasks_to_daily(&day(today), &day(tomorrow), &title)?
        } else {
            (self.store.open_daily(&day(tomorrow), &title)?, 0)
        };
        Ok(json!({ "note": self.summary(&item)?, "carried_count": carried_count }))
    }

    /// The reminder an agent names, unless it belongs to a private note.
    fn reminder_id<'a>(&self, args: &'a Value) -> Result<&'a str> {
        let id = str_arg(args, "id").context("id manquant")?;
        if let Some(reminder) = self.store.get_reminder(id)? {
            self.visible_note(&reminder.item_id)?;
        }
        Ok(id)
    }

    fn render_note(&self, item: &Item) -> Result<String> {
        let boards = self.store.list_boards()?;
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
                    Ok(block) if name == "read_attachment" => json!({ "content": [block] }),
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
    if chrome::is_caller(std::env::args().nth(1)) {
        return chrome::answer_one(&server.store, &mut stdin.lock(), &mut stdout);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server { store: Store::open_in_memory().unwrap() }
    }

    #[test]
    fn every_listed_tool_is_handled() {
        let server = server();
        for tool in tools().as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            if let Err(error) = server.call(name, &json!({})) {
                assert!(!error.to_string().contains("outil inconnu"), "{name}");
            }
        }
        assert!(server.call("nope", &json!({})).is_err());
    }

    #[test]
    fn an_update_keeps_the_previous_text() {
        let server = server();
        let note = server.store.create_note("Plan", "avant", None).unwrap();
        server.call("update_note", &json!({ "id": note.id, "body": "après" })).unwrap();
        server.call("update_note", &json!({ "id": note.id, "body": "après" })).unwrap();
        let revisions = server.store.list_revisions(&note.id).unwrap();
        assert_eq!(revisions.iter().map(|r| r.body.as_str()).collect::<Vec<_>>(), ["avant"]);

        server.call("update_note", &json!({ "id": note.id, "append": "suite" })).unwrap();
        assert_eq!(server.store.get_item(&note.id).unwrap().unwrap().body, "après\n\nsuite");
    }

    #[test]
    fn a_file_goes_into_a_note_and_comes_back_with_its_type() {
        let server = server();
        let note = server.store.create_note("Photo", "avant", None).unwrap();
        let path = std::env::temp_dir().join(format!("brain-{}.pdf", note.id));
        std::fs::write(&path, b"%PDF-1.7").unwrap();
        let png = STANDARD.encode(b"\x89PNG image");
        let added = server.call("add_attachment", &json!({ "id": note.id, "data": png, "name": "Vue" })).unwrap();
        let pdf = server.call("add_attachment", &json!({ "id": note.id, "path": path, "append": false })).unwrap();
        std::fs::remove_file(&path).unwrap();
        let body = server.store.get_item(&note.id).unwrap().unwrap().body;
        assert_eq!(body, format!("avant\n\n{}", added["markdown"].as_str().unwrap()));
        assert!(pdf["markdown"].as_str().unwrap().starts_with("[brain-"));

        let read = |attachment: &Value| {
            let params = json!({ "name": "read_attachment", "arguments": { "id": note.id, "attachment": attachment } });
            server.handle(&json!({ "id": 1, "method": "tools/call", "params": params })).unwrap()["result"].clone()
        };
        assert_eq!(read(&added["attachment"]), json!({ "content": [{ "type": "image", "data": png, "mimeType": "image/png" }] }));
        assert_eq!(read(&pdf["attachment"])["isError"], true, "not in the note");
        server.call("update_note", &json!({ "id": note.id, "append": pdf["markdown"] })).unwrap();
        assert_eq!(read(&pdf["attachment"])["content"][0]["resource"]["mimeType"], "application/pdf");

        for wrong in [json!({}), json!({ "data": png, "url": "https://a.fr/b.png" }), json!({ "data": "dGV4dGU=" }), json!({ "url": "http://127.0.0.1/a.png" })] {
            let mut args = wrong.clone();
            args["id"] = json!(note.id);
            assert!(server.call("add_attachment", &args).is_err(), "{wrong}");
        }
        server.store.set_private(&note.id, true).unwrap();
        assert!(read(&added["attachment"])["content"][0]["text"].as_str().unwrap().contains("privée"));
    }

    #[test]
    fn private_notes_stay_out_of_reach() {
        let server = server();
        let open = server.store.create_note("Ouverte", "", None).unwrap();
        let secret = server.store.create_note("Secrète", "- [ ] Docteur @rappel(2099-01-04 09:00)", None).unwrap();
        server.store.set_private(&secret.id, true).unwrap();
        let reminder = server.store.reminders_for_item(&secret.id).unwrap().remove(0);

        for (tool, args) in [
            ("read_note", json!({ "id": secret.id })),
            ("update_note", json!({ "title": "Secrète", "body": "" })),
            ("link_notes", json!({ "a": open.id, "b": secret.id })),
            ("complete_reminder", json!({ "id": reminder.id })),
            ("snooze_reminder", json!({ "id": reminder.id, "when": "demain 9h" })),
        ] {
            let error = server.call(tool, &args).unwrap_err().to_string();
            assert!(error.contains("privée"), "{tool}: {error}");
        }
        assert!(server.store.linked(&open.id).unwrap().is_empty());
        assert_eq!(server.store.get_reminder(&reminder.id).unwrap().unwrap(), reminder);
        for tool in ["list_reminders", "list_tasks"] {
            assert_eq!(server.call(tool, &json!({})).unwrap(), json!([]), "{tool}");
        }

        let today = Local::now().date_naive();
        let daily = server.store.append_to_daily(&day(today), "Aujourd'hui", "rendez-vous secret").unwrap();
        server.store.set_private(&daily.id, true).unwrap();
        let answer = server.call("append_to_daily", &json!({ "text": "ajout" })).unwrap();
        assert!(!answer.to_string().contains("secret"), "{answer}");
        server.store.append_to_daily(&day(today), "Aujourd'hui", "- [ ] tâche secrète").unwrap();
        assert_eq!(server.call("prepare_tomorrow", &json!({})).unwrap()["carried_count"], 0);
    }
}
