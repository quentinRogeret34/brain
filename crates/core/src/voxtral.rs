//! Voxtral, the voice models of Mistral, reached with the OpenRouter key.

use crate::agent::DEFAULT_BASE_URL;
use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const HEARING_MODEL: &str = "mistralai/voxtral-mini-transcribe-3-1";
const SPEAKING_MODEL: &str = "mistralai/voxtral-mini-tts-3-1";
const VOICE: &str = "fr_marie_neutral";
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct Voxtral {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
}

#[derive(Deserialize)]
struct Transcription {
    text: String,
}

impl Voxtral {
    pub fn new(client: reqwest::Client, api_key: String) -> Self {
        Self { client, api_key, base_url: DEFAULT_BASE_URL.into() }
    }

    /// Writes down French speech, given as mono samples.
    pub async fn transcribe(&self, samples: &[f32], rate: u32) -> Result<String> {
        let body = json!({
            "model": HEARING_MODEL,
            "language": "fr",
            "input_audio": { "data": STANDARD.encode(wav(samples, rate)), "format": "wav" },
        });
        let answer = self.post("audio/transcriptions", body).await?;
        let transcription: Transcription = answer.json().await.context("réponse de Voxtral inattendue")?;
        Ok(transcription.text)
    }

    /// Says `text` in French. Returns an MP3 file: the raw formats differ between OpenRouter and Mistral.
    pub async fn speak(&self, text: &str) -> Result<Vec<u8>> {
        let body = json!({ "model": SPEAKING_MODEL, "voice": VOICE, "input": text, "response_format": "mp3" });
        let answer = self.post("audio/speech", body).await?;
        Ok(answer.bytes().await.context("la réponse de Voxtral s'est interrompue")?.to_vec())
    }

    async fn post(&self, path: &str, mut body: Value) -> Result<reqwest::Response> {
        // Only the providers that keep neither the sound nor the text.
        body["provider"] = json!({ "zdr": true });
        let response = self
            .client
            .post(format!("{}/{path}", self.base_url))
            .bearer_auth(&self.api_key)
            .timeout(TIMEOUT)
            .json(&body)
            .send()
            .await
            .context("Voxtral est injoignable, vérifie ta connexion")?;
        let status = response.status();
        match status.as_u16() {
            _ if status.is_success() => Ok(response),
            401 | 403 => bail!("OpenRouter refuse ta clé, vérifie-la dans Réglages > IA & Modèles"),
            402 => bail!("ton crédit OpenRouter est épuisé"),
            429 => bail!("trop de demandes à OpenRouter, réessaie dans un instant"),
            _ => {
                let text = response.text().await.unwrap_or_default();
                bail!("Voxtral a répondu {status} : {}", text.chars().take(200).collect::<String>())
            }
        }
    }
}

/// A WAV file of 16-bit mono sound.
fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes()));
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers one request, and hands over the path and the JSON it received.
    fn server(status: &str, answer: &'static str) -> (String, std::thread::JoinHandle<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
        let received = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            let body = loop {
                let read = stream.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&request).into_owned();
                if let Some((_, body)) = text.split_once("\r\n\r\n")
                    && let Ok(json) = serde_json::from_str::<Value>(body)
                {
                    break json;
                }
            };
            stream.write_all(format!("{head}{answer}").as_bytes()).unwrap();
            let path = String::from_utf8_lossy(&request).split(' ').nth(1).unwrap().to_string();
            (path, body)
        });
        (url, received)
    }

    fn voxtral(base_url: String) -> Voxtral {
        Voxtral { client: reqwest::Client::new(), api_key: "key".into(), base_url }
    }

    #[tokio::test]
    async fn sends_the_sound_as_a_wav_file() {
        let (url, received) = server("200 OK", r#"{"text":" Bonjour. ","usage":{}}"#);
        assert_eq!(voxtral(url).transcribe(&[0.0, 1.0, -1.0], 16_000).await.unwrap(), " Bonjour. ");
        let (path, body) = received.join().unwrap();
        assert_eq!((path.as_str(), body["language"].as_str()), ("/audio/transcriptions", Some("fr")));
        assert_eq!(body["provider"]["zdr"], true);
        let file = STANDARD.decode(body["input_audio"]["data"].as_str().unwrap()).unwrap();
        assert_eq!((&file[..4], &file[8..16], file.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 50));
        assert_eq!(file[44..], [0, 0, 0xff, 0x7f, 0x01, 0x80]);
    }

    #[tokio::test]
    async fn asks_for_a_french_voice_and_explains_failures() {
        let (url, received) = server("200 OK", "mp3");
        assert_eq!(voxtral(url).speak("Salut").await.unwrap(), b"mp3");
        let (path, body) = received.join().unwrap();
        assert_eq!((path.as_str(), body["voice"].as_str()), ("/audio/speech", Some("fr_marie_neutral")));

        let (url, _received) = server("402 Payment Required", "{}");
        assert!(voxtral(url).speak("Salut").await.unwrap_err().to_string().contains("crédit"));
    }
}
