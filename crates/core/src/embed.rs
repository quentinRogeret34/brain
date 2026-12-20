use anyhow::{Context, Result, bail};
use serde::Deserialize;

const ENDPOINT: &str = "https://openrouter.ai/api/v1/embeddings";

pub struct OpenRouter {
    client: reqwest::Client,
    api_key: String,
    model: String,
}

#[derive(Deserialize)]
struct Response {
    data: Vec<Datum>,
}

#[derive(Deserialize)]
struct Datum {
    index: usize,
    embedding: Vec<f32>,
}

impl OpenRouter {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            model,
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub async fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let response = self
            .client
            .post(ENDPOINT)
            .bearer_auth(&self.api_key)
            .json(&serde_json::json!({ "model": self.model, "input": inputs }))
            .send()
            .await
            .context("requête OpenRouter impossible")?;
        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            bail!("OpenRouter {status} : {text}");
        }
        let mut parsed: Response = serde_json::from_str(&text)
            .with_context(|| format!("réponse OpenRouter inattendue : {text}"))?;
        if parsed.data.len() != inputs.len() {
            bail!(
                "OpenRouter a renvoyé {} embeddings pour {} textes",
                parsed.data.len(),
                inputs.len()
            );
        }
        parsed.data.sort_by_key(|d| d.index);
        Ok(parsed.data.into_iter().map(|d| d.embedding).collect())
    }
}
