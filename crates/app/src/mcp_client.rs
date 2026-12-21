//! Minimal MCP client: connects Brain to external MCP servers over stdio or Streamable HTTP.

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
#[cfg(desktop)]
use std::io::{BufRead, BufReader, Write};
#[cfg(desktop)]
use std::process::{Child, ChildStdin, Command, Stdio};
#[cfg(desktop)]
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PROTOCOL_VERSION: &str = "2025-06-18";
const TIMEOUT: Duration = Duration::from_secs(60);
const KEYRING_SERVICE: &str = "brain";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub command: String,
    pub args: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Secrets {
    pub env: Vec<(String, String)>,
    pub token: Option<String>,
}

impl Secrets {
    fn entry(id: &str) -> keyring::Result<keyring::Entry> {
        keyring::Entry::new(KEYRING_SERVICE, &format!("mcp:{id}"))
    }

    pub fn load(id: &str) -> Secrets {
        Self::entry(id)
            .and_then(|e| e.get_password())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, id: &str) -> Result<()> {
        Self::entry(id)?.set_password(&serde_json::to_string(self)?)?;
        Ok(())
    }

    pub fn delete(id: &str) {
        if let Ok(entry) = Self::entry(id) {
            let _ = entry.delete_credential();
        }
    }
}

enum Transport {
    #[cfg(desktop)]
    Stdio {
        child: Child,
        stdin: ChildStdin,
        lines: Receiver<String>,
    },
    Http {
        client: reqwest::blocking::Client,
        url: String,
        token: Option<String>,
        session: Option<String>,
    },
}

pub struct Connection {
    transport: Transport,
    next_id: u64,
}

impl Drop for Connection {
    fn drop(&mut self) {
        #[cfg(desktop)]
        if let Transport::Stdio { child, .. } = &mut self.transport {
            let _ = child.kill();
        }
    }
}

/// GUI apps on macOS start with a bare PATH, which hides npx, uvx, docker...
#[cfg(desktop)]
fn extended_path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut parts: Vec<String> = std::env::var("PATH").unwrap_or_default().split(':').map(String::from).collect();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
        parts.push(extra.into());
    }
    for extra in [".cargo/bin", ".local/bin", ".bun/bin", ".deno/bin", ".volta/bin"] {
        parts.push(format!("{home}/{extra}"));
    }
    parts.dedup();
    parts.join(":")
}

impl Connection {
    pub fn open(config: &ServerConfig, secrets: &Secrets) -> Result<Connection> {
        let transport = match config.transport.as_str() {
            "stdio" => {
                #[cfg(mobile)]
                {
                    bail!("Les serveurs MCP locaux (stdio) ne sont pas pris en charge sur iOS. Utilise un serveur MCP HTTP.");
                }
                #[cfg(desktop)]
                {
                    if config.command.trim().is_empty() {
                        bail!("commande manquante");
                    }
                    let mut child = Command::new(config.command.trim())
                        .args(&config.args)
                        .envs(secrets.env.iter().cloned())
                        .env("PATH", extended_path())
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                        .with_context(|| format!("impossible de lancer « {} »", config.command))?;
                    let stdin = child.stdin.take().context("stdin indisponible")?;
                    let stdout = child.stdout.take().context("stdout indisponible")?;
                    let (sender, lines) = channel();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if sender.send(line).is_err() {
                                break;
                            }
                        }
                    });
                    Transport::Stdio { child, stdin, lines }
                }
            }
            "http" => {
                if config.url.trim().is_empty() {
                    bail!("URL manquante");
                }
                Transport::Http {
                    client: reqwest::blocking::Client::builder().timeout(TIMEOUT).build()?,
                    url: config.url.trim().into(),
                    token: secrets.token.clone().filter(|t| !t.is_empty()),
                    session: None,
                }
            }
            other => bail!("transport inconnu : {other}"),
        };
        let mut connection = Connection { transport, next_id: 0 };
        connection.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "brain", "version": env!("CARGO_PKG_VERSION") }
            }),
        )?;
        connection.notify("notifications/initialized")?;
        Ok(connection)
    }

    fn notify(&mut self, method: &str) -> Result<()> {
        let message = json!({ "jsonrpc": "2.0", "method": method });
        match &mut self.transport {
            #[cfg(desktop)]
            Transport::Stdio { stdin, .. } => {
                writeln!(stdin, "{message}")?;
                stdin.flush()?;
            }
            Transport::Http { client, url, token, session } => {
                let mut request = client
                    .post(url.as_str())
                    .header("Accept", "application/json, text/event-stream")
                    .header("MCP-Protocol-Version", PROTOCOL_VERSION)
                    .json(&message);
                if let Some(token) = token {
                    request = request.bearer_auth(token);
                }
                if let Some(session) = session {
                    request = request.header("Mcp-Session-Id", session.as_str());
                }
                request.send()?;
            }
        }
        Ok(())
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let response = match &mut self.transport {
            #[cfg(desktop)]
            Transport::Stdio { stdin, lines, .. } => {
                writeln!(stdin, "{message}")?;
                stdin.flush()?;
                loop {
                    let line = match lines.recv_timeout(TIMEOUT) {
                        Ok(line) => line,
                        Err(RecvTimeoutError::Timeout) => bail!("le serveur ne répond pas"),
                        Err(RecvTimeoutError::Disconnected) => bail!("le serveur s'est arrêté"),
                    };
                    let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
                    if value.get("id") == Some(&json!(id)) && value.get("method").is_none() {
                        break value;
                    }
                    // Requests from the server (sampling, roots...) are not supported: answer so it does not wait.
                    if let (Some(request_id), Some(_)) = (value.get("id"), value.get("method")) {
                        let refusal = json!({ "jsonrpc": "2.0", "id": request_id, "error": { "code": -32601, "message": "non pris en charge" } });
                        writeln!(stdin, "{refusal}")?;
                        stdin.flush()?;
                    }
                }
            }
            Transport::Http { client, url, token, session } => {
                let mut request = client
                    .post(url.as_str())
                    .header("Accept", "application/json, text/event-stream")
                    .header("MCP-Protocol-Version", PROTOCOL_VERSION)
                    .json(&message);
                if let Some(token) = token {
                    request = request.bearer_auth(token);
                }
                if let Some(session) = session.as_ref() {
                    request = request.header("Mcp-Session-Id", session.as_str());
                }
                let reply = request.send()?;
                let status = reply.status();
                if let Some(value) = reply.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
                    *session = Some(value.to_string());
                }
                let is_stream = reply
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.starts_with("text/event-stream"));
                let body = reply.text()?;
                if !status.is_success() {
                    bail!("HTTP {status} : {}", body.chars().take(300).collect::<String>());
                }
                if is_stream {
                    body.split("\n\n")
                        .filter_map(|event| {
                            let data: Vec<&str> = event.lines().filter_map(|l| l.strip_prefix("data:")).map(str::trim).collect();
                            serde_json::from_str::<Value>(&data.join("\n")).ok()
                        })
                        .find(|value| value.get("id") == Some(&json!(id)))
                        .context("réponse introuvable dans le flux SSE")?
                } else {
                    serde_json::from_str(&body).context("réponse JSON invalide")?
                }
            }
        };
        if let Some(error) = response.get("error") {
            bail!("{}", error["message"].as_str().unwrap_or("erreur du serveur"));
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }

    pub fn list_tools(&mut self) -> Result<Vec<Value>> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let params = cursor.as_ref().map(|c| json!({ "cursor": c })).unwrap_or_else(|| json!({}));
            let page = self.request("tools/list", params)?;
            tools.extend(page["tools"].as_array().cloned().unwrap_or_default());
            cursor = page["nextCursor"].as_str().map(String::from);
            if cursor.is_none() {
                return Ok(tools);
            }
        }
    }
}

#[derive(Default)]
pub struct Clients {
    connections: Mutex<HashMap<String, Arc<Mutex<Connection>>>>,
}

impl Clients {
    fn connection(&self, config: &ServerConfig) -> Result<Arc<Mutex<Connection>>> {
        if let Some(existing) = self.connections.lock().unwrap().get(&config.id) {
            return Ok(existing.clone());
        }
        let connection = Arc::new(Mutex::new(Connection::open(config, &Secrets::load(&config.id))?));
        self.connections
            .lock()
            .unwrap()
            .insert(config.id.clone(), connection.clone());
        Ok(connection)
    }

    pub fn forget(&self, id: &str) {
        self.connections.lock().unwrap().remove(id);
    }

    /// Runs `work` on the server's connection; a failed connection is dropped so the next call reconnects.
    pub fn with<T>(&self, config: &ServerConfig, work: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let connection = self.connection(config)?;
        let mut guard = connection.lock().map_err(|_| anyhow!("connexion indisponible"))?;
        let result = work(&mut guard);
        drop(guard);
        if result.is_err() {
            self.forget(&config.id);
        }
        result
    }
}

/// Turns a tools/call result into Markdown text for a note.
pub fn result_to_markdown(result: &Value) -> String {
    let parts: Vec<String> = result["content"]
        .as_array()
        .map(|content| {
            content
                .iter()
                .map(|part| match part["type"].as_str() {
                    Some("text") => part["text"].as_str().unwrap_or("").to_string(),
                    Some("resource") => part["resource"]["text"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| format!("[ressource : {}]", part["resource"]["uri"].as_str().unwrap_or("?"))),
                    Some("resource_link") => format!("[{}]({})", part["name"].as_str().unwrap_or("lien"), part["uri"].as_str().unwrap_or("")),
                    Some(other) => format!("[contenu {other} non affiché]"),
                    None => String::new(),
                })
                .collect()
        })
        .unwrap_or_default();
    if parts.is_empty()
        && let Some(structured) = result.get("structuredContent")
    {
        return format!("```json\n{}\n```", serde_json::to_string_pretty(structured).unwrap_or_default());
    }
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talks_to_the_brain_mcp_server_over_stdio() {
        let binary = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/brain-mcp");
        if !binary.exists() {
            eprintln!("brain-mcp non compilé, test ignoré");
            return;
        }
        let dir = std::env::temp_dir().join(format!("brain-mcp-client-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = ServerConfig {
            id: "test".into(),
            name: "Brain".into(),
            transport: "stdio".into(),
            command: binary.display().to_string(),
            args: Vec::new(),
            url: String::new(),
        };
        let secrets = Secrets { env: vec![("BRAIN_DB".into(), dir.join("brain.db").display().to_string())], token: None };
        let mut connection = Connection::open(&config, &secrets).unwrap();
        let tools = connection.list_tools().unwrap();
        assert!(tools.iter().any(|t| t["name"] == "create_note"));
        let created = connection
            .request("tools/call", json!({ "name": "create_note", "arguments": { "title": "Depuis le client", "body": "corps" } }))
            .unwrap();
        assert!(result_to_markdown(&created).contains("Depuis le client"));
        let failed = connection.request("tools/call", json!({ "name": "read_note", "arguments": { "id": "nope" } })).unwrap();
        assert_eq!(failed["isError"], true);
        drop(connection);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
