use crate::mcp_client::Clients;
use crate::secrets;
use brain_core::{DEFAULT_BASE_URL, Item, OpenRouter, Store, SyncClient, Voxtral, pick_auto_backend};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub(crate) const DEFAULT_MODEL: &str = "openai/text-embedding-3-small";
pub(crate) const DEFAULT_CHAT_MODEL: &str = "anthropic/claude-sonnet-4";
pub(crate) const DEFAULT_CHAT_BACKEND: &str = "auto";
pub(crate) const MODEL_SETTING: &str = "embedding_model";
pub(crate) const CHAT_BACKEND_SETTING: &str = "chat_backend";
pub(crate) const CHAT_MODEL_SETTING: &str = "chat_model";
pub(crate) const CHAT_CLI_MODEL_SETTING: &str = "chat_cli_model";
pub(crate) const CHAT_BASE_URL_SETTING: &str = "chat_base_url";
/// "local" or "voxtral". The interface writes it as a preference.
const VOICE_ENGINE_SETTING: &str = "pref.voice_engine";
const DEVICE_ID_SETTING: &str = "device_id";
const EMBED_BATCH: usize = 32;

pub(crate) struct AppState {
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) api_key: Mutex<Option<String>>,
    pub(crate) mcp: Arc<Clients>,
    pub(crate) sync: SyncClient,
    pub(crate) http: reqwest::Client,
    pub(crate) chat_tasks: Mutex<HashMap<String, tauri::async_runtime::JoinHandle<()>>>,
}

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// A panic while the lock was held must not make every later command fail: SQLite rolled its transaction back.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub(crate) fn new(store: Arc<Mutex<Store>>) -> Self {
        Self {
            store,
            api_key: Mutex::new(secrets::keyring_entry().and_then(|e| e.get_password()).ok()),
            mcp: Arc::new(Clients::default()),
            sync: SyncClient::new(),
            http: reqwest::Client::new(),
            chat_tasks: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    fn setting_or(&self, key: &str, default: &str) -> String {
        self.store()
            .setting(key)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    pub(crate) fn model(&self) -> String {
        self.setting_or(MODEL_SETTING, DEFAULT_MODEL)
    }

    pub(crate) fn chat_backend(&self) -> String {
        self.setting_or(CHAT_BACKEND_SETTING, DEFAULT_CHAT_BACKEND)
    }

    pub(crate) fn chat_model(&self) -> String {
        self.setting_or(CHAT_MODEL_SETTING, DEFAULT_CHAT_MODEL)
    }

    pub(crate) fn chat_cli_model(&self) -> String {
        self.setting_or(CHAT_CLI_MODEL_SETTING, "")
    }

    pub(crate) fn chat_base_url(&self) -> String {
        self.setting_or(CHAT_BASE_URL_SETTING, DEFAULT_BASE_URL)
    }

    pub(crate) fn has_key(&self) -> bool {
        lock(&self.api_key).as_deref().is_some_and(|key| !key.is_empty())
    }

    pub(crate) fn voice_engine(&self) -> Option<String> {
        self.store().setting(VOICE_ENGINE_SETTING).ok().flatten()
    }

    /// The voice that understands and answers, once the user agreed to send the sound to Mistral.
    pub(crate) fn voxtral(&self) -> Option<Voxtral> {
        if self.voice_engine().as_deref() != Some("voxtral") {
            return None;
        }
        let key = lock(&self.api_key).clone().filter(|key| !key.is_empty())?;
        Some(Voxtral::new(self.http.clone(), key))
    }

    /// The chat server runs on this machine, so it needs no key.
    pub(crate) fn has_local_api(&self) -> bool {
        let url = self.chat_base_url();
        url.contains("localhost") || url.contains("127.0.0.1")
    }

    /// The backend that answers, once "auto" is resolved. A phone has no command line tools.
    pub(crate) fn effective_backend(&self) -> String {
        if cfg!(mobile) {
            return "api".to_string();
        }
        match self.chat_backend().as_str() {
            "auto" => pick_auto_backend(self.has_key(), self.has_local_api()),
            configured => configured.to_string(),
        }
    }

    pub(crate) fn device_id(&self) -> CmdResult<String> {
        let store = self.store();
        if let Some(id) = store.setting(DEVICE_ID_SETTING).map_err(err)?
            && !id.trim().is_empty()
        {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        store.set_setting(DEVICE_ID_SETTING, &id).map_err(err)?;
        Ok(id)
    }

    pub(crate) fn embedder(&self) -> Option<OpenRouter> {
        let key = lock(&self.api_key).clone()?;
        Some(OpenRouter::new(key, self.model()))
    }

    pub(crate) async fn embed_items(&self, embedder: &OpenRouter, items: Vec<Item>) -> CmdResult<usize> {
        let items: Vec<Item> = items
            .into_iter()
            .filter(|i| !i.private && !i.embedding_text().is_empty())
            .collect();
        for chunk in items.chunks(EMBED_BATCH) {
            let texts: Vec<String> = chunk.iter().map(Item::embedding_text).collect();
            let vectors = embedder.embed(&texts).await.map_err(err)?;
            let store = self.store();
            for (item, vector) in chunk.iter().zip(vectors) {
                store
                    .set_embedding(&item.id, item.updated_at, embedder.model(), &vector)
                    .map_err(err)?;
            }
        }
        Ok(items.len())
    }
}
