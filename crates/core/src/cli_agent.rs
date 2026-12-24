use crate::agent::{
    AgentEvent, AgentResult, ChatTurn, Proposal, ToolStep, agent_system_prompt, web_search,
};
use anyhow::{Context, Result, bail};
use futures_util::future::join;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CliBackendInfo {
    pub id: String,
    pub label: String,
    pub binary: String,
    pub installed: bool,
    pub path: Option<String>,
}

const KNOWN_CLIS: &[(&str, &str, &str)] = &[
    ("claude", "Claude Code (local)", "claude"),
    ("agy", "Antigravity (agy)", "agy"),
    ("gemini", "Gemini CLI (local)", "gemini"),
    ("codex", "Codex CLI (local)", "codex"),
];

/// Without a terminal, agy cancels the whole turn when a tool needs a permission, and still reports a success.
/// A denied tool only fails its own call, so the answer still comes.
const AGY_SETTINGS: &str =
    r#"{"permissions":{"deny":["mcp(*)","command(*)","read_file(*)","write_file(*)","read_url(*)"]}}"#;
const AGY_NO_TOOLS: &str = "\nTu n'as accès à aucun outil : n'appelle ni outil, ni serveur MCP, ni commande, ni fichier. Réponds directement avec le contexte fourni et tes connaissances.";

/// GUI apps on macOS start with a minimal PATH; search standard Homebrew/user bin dirs too.
pub fn resolve_binary(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(path_env) = std::env::var("PATH") {
        dirs.extend(std::env::split_paths(&path_env));
    }
    for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let p = PathBuf::from(extra);
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        for rel in [".local/bin", ".npm-global/bin", ".cargo/bin", ".volta/bin"] {
            let p = Path::new(&home).join(rel);
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    for dir in dirs {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn detect_cli_backends() -> Vec<CliBackendInfo> {
    KNOWN_CLIS
        .iter()
        .map(|(id, label, bin)| {
            let found = resolve_binary(bin);
            CliBackendInfo {
                id: (*id).to_string(),
                label: (*label).to_string(),
                binary: (*bin).to_string(),
                installed: found.is_some(),
                path: found.map(|p| p.display().to_string()),
            }
        })
        .collect()
}

pub fn pick_auto_backend(has_api_key: bool, is_local_api: bool) -> String {
    for (id, _, bin) in KNOWN_CLIS {
        if resolve_binary(bin).is_some() {
            return (*id).to_string();
        }
    }
    if has_api_key || is_local_api {
        "api".to_string()
    } else {
        "claude".to_string()
    }
}

fn proposal_instructions(agent_id: &str) -> &'static str {
    match agent_id {
        "redacteur" => "\nSi tu proposes une modification de la note, ajoute à la fin un bloc exact :\n```brain-proposal\n{\"kind\":\"edit_note\",\"title\":\"Modification proposée\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"new_title\":\"...\",\"new_body\":\"...\"}}\n```\nnew_body remplace toute la note. Pour ajouter un texte à la fin, ou si tu n'as qu'une version coupée de la note, utilise plutôt :\n```brain-proposal\n{\"kind\":\"insert_snippet\",\"title\":\"Ajout proposé\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"snippet\":\"...\"}}\n```",
        "mermaid" => "\nSi tu proposes un diagramme à insérer dans la note active, ajoute à la fin un bloc exact :\n```brain-proposal\n{\"kind\":\"insert_snippet\",\"title\":\"Diagramme Mermaid\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"snippet\":\"```mermaid\\n...\\n```\"}}\n```",
        "classifieur" => "\nAjoute à la fin un bloc exact avec tes recommandations :\n```brain-proposal\n{\"kind\":\"classify_note\",\"title\":\"Classification proposée\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"board_name\":\"...\",\"status\":\"active\",\"pin\":false,\"links\":[\"Titre\"]}}\n```",
        "recherche" => "\nSi l'utilisateur veut sauvegarder la synthèse, ajoute à la fin un bloc exact :\n```brain-proposal\n{\"kind\":\"create_note\",\"title\":\"Créer une note sourcée\",\"summary\":\"...\",\"payload\":{\"title\":\"...\",\"body\":\"...\",\"board_path\":null}}\n```\nS'il nomme un board, board_path donne son chemin depuis la racine, par exemple [\"<board>\",\"<sous-board>\"] : les boards qui manquent sont créés à la validation.",
        "coach" => "",
        _ => concat!(
            "\nTu n'écris pas toi-même dans les notes, mais tu peux préparer un changement que l'utilisateur valide d'un clic. ",
            "Dès qu'il demande d'ajouter, de modifier, de corriger ou de créer une note ou un board, ne réponds jamais que c'est impossible et ne lui demande pas de copier-coller : ",
            "annonce le changement en une phrase, sans en répéter le contenu, puis termine par un bloc exact, en JSON valide sur une seule ligne (retours à la ligne écrits \\n), sous l'une de ces formes.\n",
            "Ajouter à la fin d'une note :\n```brain-proposal\n{\"kind\":\"insert_snippet\",\"title\":\"Ajouter à « <titre de la note> »\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"snippet\":\"...\"}}\n```\n",
            "Modifier une note, ou ajouter ailleurs qu'à la fin :\n```brain-proposal\n{\"kind\":\"edit_note\",\"title\":\"Modifier « <titre de la note> »\",\"summary\":\"...\",\"payload\":{\"item_id\":\"<id>\",\"new_title\":\"...\",\"new_body\":\"...\"}}\n```\n",
            "Créer une note :\n```brain-proposal\n{\"kind\":\"create_note\",\"title\":\"Créer « <titre> »\",\"summary\":\"...\",\"payload\":{\"title\":\"...\",\"body\":\"...\",\"board_path\":[\"<board>\",\"<sous-board>\"]}}\n```\n",
            "Créer un board sans note :\n```brain-proposal\n{\"kind\":\"create_board\",\"title\":\"Créer le board « <nom> »\",\"summary\":\"...\",\"payload\":{\"board_path\":[\"<board>\",\"<sous-board>\"]}}\n```\n",
            "board_path est le chemin du board depuis la racine, avec les noms exacts de la liste des boards. Les boards qui manquent sont créés à la validation : ",
            "ne dis jamais que tu ne peux pas créer un board, et un seul bloc create_note suffit pour un nouveau board et sa note. Mets null si l'utilisateur ne nomme aucun board. ",
            "Reprends l'id exact donné dans le contexte. « La note », sans précision, désigne la note active. ",
            "new_body remplace toute la note : recopie à l'identique ce qui ne change pas, et n'utilise edit_note que si le contexte contient la note entière. ",
            "Si tu n'en as qu'un extrait ou une version coupée, utilise insert_snippet. ",
            "Sans demande de ce genre, n'ajoute aucun bloc."
        ),
    }
}

fn build_cli_prompt(
    system: &str,
    history: &[ChatTurn],
    context_block: &str,
    user_prompt: &str,
    include_system_inline: bool,
) -> String {
    let mut out = String::new();
    if include_system_inline {
        out.push_str(system);
        out.push_str("\n\n");
    }
    if !context_block.trim().is_empty() {
        out.push_str("## Contexte de tes notes Brain\n");
        out.push_str(context_block);
        out.push_str("\n\n");
    }
    if !history.is_empty() {
        out.push_str("## Historique récent de la conversation\n");
        for turn in history.iter().rev().take(8).rev() {
            let who = if turn.role == "user" { "Utilisateur" } else { "Assistant" };
            out.push_str(who);
            out.push_str(" : ");
            out.push_str(&turn.content);
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str("## Demande actuelle\n");
    out.push_str(user_prompt);
    out
}

/// Extracts `brain-proposal` fenced JSON blocks from CLI output and returns `(clean_text, proposals)`.
pub fn parse_cli_proposals(text: &str) -> (String, Vec<Proposal>) {
    let mut proposals = Vec::new();
    let mut cleaned = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find("```brain-proposal") {
        cleaned.push_str(&rest[..start]);
        let after_tag = &rest[start + "```brain-proposal".len()..];
        let body_start = after_tag.find('\n').map(|i| i + 1).unwrap_or(0);
        let after_nl = &after_tag[body_start..];
        // The JSON holds its line breaks escaped, so only a fence at the start of a line closes the block.
        if let Some(end) = after_nl.find("\n```") {
            let json_str = after_nl[..end].trim();
            if let Ok(val) = serde_json::from_str::<Value>(json_str)
                && let Some(kind) = val.get("kind").and_then(Value::as_str)
            {
                proposals.push(Proposal {
                    id: Uuid::new_v4().to_string(),
                    kind: kind.to_string(),
                    title: val
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Proposition IA")
                        .to_string(),
                    summary: val
                        .get("summary")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    payload: val.get("payload").cloned().unwrap_or(Value::Null),
                    status: "pending".to_string(),
                });
            } else {
                cleaned.push_str(&rest[start..rest.len() - after_nl.len() + end + 4]);
            }
            rest = &after_nl[end + 4..];
        } else {
            cleaned.push_str(&rest[start..]);
            rest = "";
        }
    }
    cleaned.push_str(rest);
    (cleaned.trim().to_string(), proposals)
}

/// Parses a single JSON line from a local CLI stream into an optional text delta or final text.
pub fn parse_cli_json_line(backend: &str, line: &str) -> (Option<String>, Option<String>) {
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        return (None, None);
    };
    match backend {
        "claude" => {
            if val.get("type").and_then(Value::as_str) == Some("stream_event") {
                let delta = val
                    .pointer("/event/delta/text")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                return (delta, None);
            }
            if val.get("type").and_then(Value::as_str) == Some("result") {
                let final_text = val
                    .get("result")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                return (None, final_text);
            }
            (None, None)
        }
        "agy" => {
            if val.get("event").and_then(Value::as_str) == Some("step_update") {
                let delta = val
                    .pointer("/step_update/text_delta")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                return (delta, None);
            }
            if val.get("event").and_then(Value::as_str) == Some("result") {
                let final_text = val
                    .pointer("/result/response")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                return (None, final_text);
            }
            (None, None)
        }
        "gemini" => {
            let kind = val.get("type").and_then(Value::as_str);
            if kind == Some("message") && val.get("role").and_then(Value::as_str) == Some("assistant") {
                let text = val.get("content").and_then(Value::as_str).map(str::to_string);
                if val.get("delta").and_then(Value::as_bool).unwrap_or(false) {
                    return (text, None);
                }
                return (None, text);
            }
            if kind == Some("result") {
                let text = val
                    .get("response")
                    .or_else(|| val.get("result"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                return (None, text);
            }
            (None, None)
        }
        "codex" => {
            if let Some(delta) = val.get("delta").and_then(Value::as_str) {
                return (Some(delta.to_string()), None);
            }
            if val.get("type").and_then(Value::as_str) == Some("item.completed")
                && val.pointer("/item/type").and_then(Value::as_str) == Some("agent_message")
            {
                let text = val.pointer("/item/text").and_then(Value::as_str).map(str::to_string);
                return (None, text);
            }
            (None, None)
        }
        _ => (None, None),
    }
}

fn build_cli_command(
    backend: &str,
    bin_path: &Path,
    model: Option<&str>,
    system: &str,
    prompt: &str,
) -> Result<Command> {
    let mut cmd = Command::new(bin_path);
    // Give child processes a rich PATH so node/homebrew shims work when launched from Brain.app.
    let mut path_parts: Vec<String> = vec![
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ];
    if let Ok(home) = std::env::var("HOME") {
        path_parts.insert(0, format!("{home}/.local/bin"));
    }
    if let Ok(existing) = std::env::var("PATH") {
        path_parts.push(existing);
    }
    cmd.env("PATH", path_parts.join(":"));

    let model = model.map(str::trim).filter(|m| !m.is_empty());

    match backend {
        "claude" => {
            cmd.args([
                "-p",
                prompt,
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                "--tools",
                "",
                "--no-session-persistence",
                "--setting-sources",
                "",
                "--strict-mcp-config",
                "--system-prompt",
                system,
            ]);
            if let Some(m) = model {
                cmd.args(["--model", m]);
            }
        }
        "agy" => {
            cmd.args(["-p", prompt, "--output-format", "stream-json", "--settings", AGY_SETTINGS]);
            if let Some(m) = model {
                cmd.args(["--model", m]);
            }
        }
        "gemini" => {
            cmd.args(["-p", prompt, "-o", "stream-json"]);
            if let Some(m) = model {
                cmd.args(["-m", m]);
            }
        }
        "codex" => {
            cmd.args(["exec", "--json", prompt]);
            if let Some(m) = model {
                cmd.args(["-m", m]);
            }
        }
        other => bail!("Moteur CLI local inconnu : {other}"),
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(cmd)
}

/// Dropping the future kills the CLI, so stopping a chat stops the process behind it.
async fn stream_cli_answer(cmd: Command, backend: &str, on_event: &impl Fn(AgentEvent)) -> Result<String> {
    let program = cmd.get_program().display().to_string();
    let mut child = tokio::process::Command::from(cmd)
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("Impossible de lancer {program}"))?;
    let stdout = child.stdout.take().context("stdout indisponible")?;
    let mut stderr = child.stderr.take().context("stderr indisponible")?;

    let answer = async {
        let mut streamed = String::new();
        let mut final_fallback = String::new();
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let (delta, final_text) = parse_cli_json_line(backend, line.trim());
            if let Some(chunk) = delta {
                streamed.push_str(&chunk);
                on_event(AgentEvent::Delta { text: chunk });
            }
            if let Some(full) = final_text {
                final_fallback = full;
            }
        }
        if streamed.is_empty() { final_fallback } else { streamed }
    };
    let mut err_out = String::new();
    let (text, _) = join(answer, stderr.read_to_string(&mut err_out)).await;
    child.wait().await?;

    if text.trim().is_empty() {
        bail!(
            "{}",
            err_out
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Le CLI n'a renvoyé aucune réponse. Réessaie, ou choisis un autre moteur dans Réglages.")
        );
    }
    Ok(text)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_cli_agent<F>(
    backend: &str,
    model: Option<&str>,
    agent_id: &str,
    history: &[ChatTurn],
    context_block: &str,
    user_prompt: &str,
    on_event: F,
) -> Result<AgentResult>
where
    F: Fn(AgentEvent) + Send + Sync + 'static,
{
    let bin_name = KNOWN_CLIS
        .iter()
        .find(|(id, _, _)| *id == backend)
        .map(|(_, _, b)| *b)
        .ok_or_else(|| anyhow::anyhow!("Moteur CLI inconnu : {backend}"))?;
    let bin_path = resolve_binary(bin_name).ok_or_else(|| {
        anyhow::anyhow!("CLI « {bin_name} » introuvable sur cette machine. Installe-le ou choisis un autre moteur dans Réglages.")
    })?;

    let mut steps: Vec<ToolStep> = Vec::new();
    let mut full_context = context_block.to_string();

    if agent_id == "recherche" {
        let step_id = Uuid::new_v4().to_string();
        let running = ToolStep {
            id: step_id.clone(),
            tool: "web_search".to_string(),
            label: "Recherche web".to_string(),
            status: "running".to_string(),
            summary: user_prompt.chars().take(60).collect(),
        };
        on_event(AgentEvent::Step { step: running });
        let http = reqwest::Client::new();
        match web_search(&http, user_prompt).await {
            Ok(val) => {
                let count = val
                    .get("results")
                    .and_then(Value::as_array)
                    .map(|a| a.len())
                    .unwrap_or(0);
                let done = ToolStep {
                    id: step_id,
                    tool: "web_search".to_string(),
                    label: "Recherche web".to_string(),
                    status: "done".to_string(),
                    summary: format!("{count} résultat{}", if count > 1 { "s" } else { "" }),
                };
                steps.push(done.clone());
                on_event(AgentEvent::Step { step: done });
                if count > 0 {
                    full_context.push_str("\n\n### Résultats web\n");
                    full_context.push_str(&val.to_string());
                }
            }
            Err(e) => {
                let err_step = ToolStep {
                    id: step_id,
                    tool: "web_search".to_string(),
                    label: "Recherche web".to_string(),
                    status: "error".to_string(),
                    summary: e.to_string(),
                };
                steps.push(err_step.clone());
                on_event(AgentEvent::Step { step: err_step });
            }
        }
    }

    let mut system = format!("{}{}", agent_system_prompt(agent_id), proposal_instructions(agent_id));
    if backend == "agy" {
        system.push_str(AGY_NO_TOOLS);
    }
    let include_system_inline = backend != "claude";
    let prompt = build_cli_prompt(&system, history, &full_context, user_prompt, include_system_inline);

    let cli_step_id = Uuid::new_v4().to_string();
    let cli_label = KNOWN_CLIS
        .iter()
        .find(|(id, _, _)| *id == backend)
        .map(|(_, label, _)| (*label).to_string())
        .unwrap_or_else(|| backend.to_string());
    on_event(AgentEvent::Step {
        step: ToolStep {
            id: cli_step_id.clone(),
            tool: backend.to_string(),
            label: cli_label.clone(),
            status: "running".to_string(),
            summary: "Génération locale...".to_string(),
        },
    });

    let cmd = build_cli_command(backend, &bin_path, model, &system, &prompt)?;
    let raw_text = stream_cli_answer(cmd, backend, &on_event).await?;
    on_event(AgentEvent::Step {
        step: ToolStep {
            id: cli_step_id,
            tool: backend.to_string(),
            label: cli_label,
            status: "done".to_string(),
            summary: "Réponse terminée".to_string(),
        },
    });

    let (clean_content, proposals) = parse_cli_proposals(&raw_text);
    let final_step = ToolStep {
        id: Uuid::new_v4().to_string(),
        tool: backend.to_string(),
        label: KNOWN_CLIS
            .iter()
            .find(|(id, _, _)| *id == backend)
            .map(|(_, label, _)| (*label).to_string())
            .unwrap_or_else(|| backend.to_string()),
        status: "done".to_string(),
        summary: "Réponse locale".to_string(),
    };
    steps.push(final_step);

    Ok(AgentResult {
        content: clean_content,
        steps,
        proposals,
        citations: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_and_agy_stream_json_lines() {
        let claude_delta = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Bonjour"}}}"#;
        assert_eq!(parse_cli_json_line("claude", claude_delta), (Some("Bonjour".into()), None));

        let claude_result = r#"{"type":"result","result":"Bonjour complet"}"#;
        assert_eq!(parse_cli_json_line("claude", claude_result), (None, Some("Bonjour complet".into())));

        let agy_delta = r#"{"event":"step_update","step_update":{"step_type":"agent_response","text_delta":"Salut"}}"#;
        assert_eq!(parse_cli_json_line("agy", agy_delta), (Some("Salut".into()), None));

        let agy_res = r#"{"event":"result","result":{"status":"SUCCESS","response":"Salut final"}}"#;
        assert_eq!(parse_cli_json_line("agy", agy_res), (None, Some("Salut final".into())));

        let gemini_delta = r#"{"type":"message","role":"assistant","content":"Hello","delta":true}"#;
        assert_eq!(parse_cli_json_line("gemini", gemini_delta), (Some("Hello".into()), None));
    }

    #[test]
    fn agy_runs_with_its_tools_denied() {
        let cmd = build_cli_command("agy", Path::new("agy"), None, "", "Salut").unwrap();
        let args: Vec<&str> = cmd.get_args().filter_map(|a| a.to_str()).collect();
        let settings = args.iter().position(|a| *a == "--settings").map(|i| args[i + 1]).unwrap();
        let settings: Value = serde_json::from_str(settings).unwrap();
        let denied = settings["permissions"]["deny"].as_array().unwrap();
        assert!(denied.contains(&Value::from("mcp(*)")));
    }

    #[test]
    fn extracts_brain_proposal_blocks_cleanly() {
        let raw = "Voici ma suggestion.\n\n```brain-proposal\n{\"kind\":\"insert_snippet\",\"title\":\"Diagramme\",\"summary\":\"Flux simple\",\"payload\":{\"item_id\":\"n1\",\"snippet\":\"graph TD\\nA-->B\"}}\n```\n";
        let (clean, proposals) = parse_cli_proposals(raw);
        assert_eq!(clean, "Voici ma suggestion.");
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].kind, "insert_snippet");
        assert_eq!(proposals[0].payload["item_id"], "n1");
    }

    #[test]
    fn keeps_code_fences_inside_a_proposal() {
        let raw = "Prêt.\n```brain-proposal\n{\"kind\":\"insert_snippet\",\"payload\":{\"item_id\":\"n1\",\"snippet\":\"## Test\\n```js\\nlet a;\\n```\"}}\n```\nFin.";
        let (clean, proposals) = parse_cli_proposals(raw);
        assert_eq!(clean, "Prêt.\n\nFin.");
        assert_eq!(proposals[0].payload["snippet"], "## Test\n```js\nlet a;\n```");
    }

    #[test]
    fn leaves_an_unreadable_proposal_in_the_answer() {
        let raw = "Prêt.\n```brain-proposal\n{\"kind\": oups}\n```\nFin.";
        let (clean, proposals) = parse_cli_proposals(raw);
        assert!(proposals.is_empty());
        assert_eq!(clean, raw);
    }

    #[test]
    fn chat_agent_can_propose_changes_but_coach_cannot() {
        let chat = proposal_instructions("chat");
        for kind in ["insert_snippet", "edit_note", "create_note", "create_board"] {
            assert!(chat.contains(kind));
        }
        let (_, examples) = parse_cli_proposals(chat);
        assert_eq!(examples.len(), 4);
        assert!(proposal_instructions("coach").is_empty());
    }

    #[test]
    fn redacteur_can_add_to_a_note_without_rewriting_it() {
        let (_, examples) = parse_cli_proposals(proposal_instructions("redacteur"));
        let kinds: Vec<&str> = examples.iter().map(|p| p.kind.as_str()).collect();
        assert_eq!(kinds, ["edit_note", "insert_snippet"]);
    }

    fn sh(script: &str) -> Command {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", script]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd
    }

    #[tokio::test]
    async fn streams_the_answer_of_a_cli() {
        let line = r#"{"type":"stream_event","event":{"delta":{"text":"Bonjour"}}}"#;
        let deltas = std::sync::Mutex::new(Vec::new());
        let on_event = |event| {
            if let AgentEvent::Delta { text } = event {
                deltas.lock().unwrap().push(text);
            }
        };
        let answer = stream_cli_answer(sh(&format!("echo '{line}'; echo '{line}'")), "claude", &on_event).await;
        assert_eq!(answer.unwrap(), "BonjourBonjour");
        assert_eq!(*deltas.lock().unwrap(), ["Bonjour", "Bonjour"]);

        let silent = stream_cli_answer(sh("echo 'quota atteint' >&2"), "claude", &|_| {}).await;
        assert_eq!(silent.unwrap_err().to_string(), "quota atteint");
    }

    #[tokio::test]
    async fn stopping_the_chat_kills_the_cli() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let run = tokio::spawn(async move {
            let on_event = move |event| {
                if let AgentEvent::Delta { text } = event {
                    sender.send(text).unwrap();
                }
            };
            let script = r#"printf '{"type":"stream_event","event":{"delta":{"text":"%s"}}}\n' $$; exec sleep 60"#;
            stream_cli_answer(sh(script), "claude", &on_event).await
        });
        let pid = loop {
            match receiver.try_recv() {
                Ok(pid) => break pid,
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
            }
        };
        let alive = || Command::new("kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap().success();
        assert!(alive());
        run.abort();
        assert!(run.await.unwrap_err().is_cancelled());
        for _ in 0..200 {
            if !alive() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the CLI is still running");
    }
}
