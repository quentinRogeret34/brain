use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::Url;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const GOOGLE_DRIVE_APPDATA_SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
pub const GOOGLE_DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive";
// Fixed so the redirect URI can be registered on a "Web application" OAuth client,
// which, unlike a "Desktop" client, rejects loopback URIs with an arbitrary port.
pub const GOOGLE_LOOPBACK_PORT: u16 = 47813;
const CALLBACK_PATH: &str = "/oauth2/callback";

pub struct GoogleAuthRequest {
    listener: TcpListener,
    verifier: String,
    state: String,
    pub redirect_uri: String,
    pub auth_url: String,
}

#[derive(Debug, Deserialize)]
pub struct GoogleTokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
}

impl GoogleAuthRequest {
    pub fn new(client_id: &str, scopes: &[&str]) -> Result<Self> {
        Self::with_port(client_id, scopes, GOOGLE_LOOPBACK_PORT)
    }

    fn with_port(client_id: &str, scopes: &[&str], port: u16) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port)).with_context(|| {
            format!("port {port} déjà utilisé : une autre connexion Google est peut-être en cours")
        })?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();

        let verifier = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = uuid::Uuid::new_v4().simple().to_string();
        let redirect_uri = format!("http://127.0.0.1:{port}{CALLBACK_PATH}");
        let scope = scopes.join(" ");

        let auth_url = Url::parse_with_params(
            AUTH_URL,
            &[
                ("client_id", client_id),
                ("redirect_uri", redirect_uri.as_str()),
                ("response_type", "code"),
                ("scope", scope.as_str()),
                ("code_challenge", challenge.as_str()),
                ("code_challenge_method", "S256"),
                ("state", state.as_str()),
                ("access_type", "offline"),
                // Google only returns a refresh token on the first consent unless asked again.
                ("prompt", "consent"),
            ],
        )?
        .to_string();

        Ok(Self {
            listener,
            verifier,
            state,
            redirect_uri,
            auth_url,
        })
    }

    pub fn wait_for_code(&self, timeout: Duration) -> Result<String> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(result) = self.handle_callback(stream)? {
                        return result;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        bail!("Connexion Google expirée : aucune réponse du navigateur");
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    fn handle_callback(&self, mut stream: TcpStream) -> Result<Option<Result<String>>> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let request = String::from_utf8_lossy(&buf[..n]);
        let target = request
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .unwrap_or("/");

        let url = Url::parse(&format!("http://127.0.0.1{target}"))?;
        if url.path() != CALLBACK_PATH {
            respond(&mut stream, "404 Not Found", "Page introuvable.");
            return Ok(None);
        }

        let param = |key: &str| {
            url.query_pairs()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.into_owned())
        };

        if param("state").as_deref() != Some(self.state.as_str()) {
            respond(&mut stream, "400 Bad Request", "Réponse Google invalide, relance la connexion depuis Brain.");
            return Ok(Some(Err(anyhow::anyhow!("réponse OAuth Google invalide (state)"))));
        }
        if let Some(error) = param("error") {
            respond(&mut stream, "200 OK", "Connexion annulée. Tu peux fermer cet onglet.");
            return Ok(Some(Err(anyhow::anyhow!("connexion Google refusée : {error}"))));
        }
        match param("code") {
            Some(code) => {
                respond(
                    &mut stream,
                    "200 OK",
                    "Brain est connecté à Google Drive. Tu peux fermer cet onglet et revenir dans l'app.",
                );
                Ok(Some(Ok(code)))
            }
            None => {
                respond(&mut stream, "400 Bad Request", "Code d'autorisation manquant.");
                Ok(Some(Err(anyhow::anyhow!("réponse OAuth Google sans code"))))
            }
        }
    }

    pub async fn exchange(
        &self,
        client: &reqwest::Client,
        client_id: &str,
        client_secret: &str,
        code: &str,
    ) -> Result<GoogleTokens> {
        let response = client
            .post(TOKEN_URL)
            .form(&[
                ("code", code),
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("grant_type", "authorization_code"),
                ("code_verifier", self.verifier.as_str()),
            ])
            .send()
            .await
            .context("échange du code Google impossible")?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!("Échec de l'échange OAuth Google ({status}) : {text}");
        }
        serde_json::from_str(&text).context("réponse OAuth Google inattendue")
    }
}

fn respond(stream: &mut TcpStream, status: &str, message: &str) {
    let body = format!(
        "<!DOCTYPE html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>Brain</title></head>\
         <body style=\"font-family:-apple-system,system-ui,sans-serif;display:grid;place-items:center;\
         min-height:90vh;margin:0;background:#efede9;color:#1c1a17\">\
         <p style=\"font-size:17px;max-width:420px;text-align:center;line-height:1.5\">{message}</p></body></html>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(url: &str, key: &str) -> Option<String> {
        Url::parse(url)
            .ok()?
            .query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    }

    #[test]
    fn auth_url_carries_pkce_and_offline_access() {
        let req = GoogleAuthRequest::with_port("client-123", &[GOOGLE_DRIVE_APPDATA_SCOPE], 0).unwrap();
        let url = &req.auth_url;
        assert_eq!(query(url, "client_id").as_deref(), Some("client-123"));
        assert_eq!(query(url, "code_challenge_method").as_deref(), Some("S256"));
        assert_eq!(query(url, "access_type").as_deref(), Some("offline"));
        assert_eq!(query(url, "scope").as_deref(), Some(GOOGLE_DRIVE_APPDATA_SCOPE));
        assert_eq!(query(url, "redirect_uri").as_deref(), Some(req.redirect_uri.as_str()));
        let expected = URL_SAFE_NO_PAD.encode(Sha256::digest(req.verifier.as_bytes()));
        assert_eq!(query(url, "code_challenge"), Some(expected));
    }

    #[test]
    fn callback_returns_code_and_rejects_bad_state() {
        let req = GoogleAuthRequest::with_port("client-123", &[GOOGLE_DRIVE_APPDATA_SCOPE], 0).unwrap();
        let addr = req.listener.local_addr().unwrap();

        let send = |path: String| {
            std::thread::spawn(move || {
                let mut s = TcpStream::connect(addr).unwrap();
                write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
                let mut out = String::new();
                let _ = s.read_to_string(&mut out);
                out
            })
        };

        let bad = send(format!("{CALLBACK_PATH}?code=abc&state=wrong"));
        assert!(req.wait_for_code(Duration::from_secs(5)).is_err());
        assert!(bad.join().unwrap().starts_with("HTTP/1.1 400"));

        let good = send(format!("{CALLBACK_PATH}?code=abc&state={}", req.state));
        assert_eq!(req.wait_for_code(Duration::from_secs(5)).unwrap(), "abc");
        assert!(good.join().unwrap().starts_with("HTTP/1.1 200"));
    }
}
