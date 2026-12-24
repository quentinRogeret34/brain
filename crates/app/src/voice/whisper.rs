//! Transcription on this machine with whisper.cpp.

use super::listening::SPEECH_RATE;
use crate::state::err;
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

struct Model {
    file: &'static str,
    bytes: u64,
    sha256: &'static str,
}

/// Apple GPUs run the large model faster than speech; a Linux CPU needs the small one.
#[cfg(target_os = "macos")]
const MODEL: Model = Model {
    file: "ggml-large-v3-turbo-q5_0.bin",
    bytes: 574_041_195,
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
};
#[cfg(not(target_os = "macos"))]
const MODEL: Model = Model {
    file: "ggml-small-q5_1.bin",
    bytes: 190_085_487,
    sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
};
const MODEL_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

const NO_SPEECH_LIMIT: f32 = 0.6;

#[derive(Serialize, Clone)]
struct InstallProgress {
    done: u64,
    total: u64,
}

pub(super) const MODEL_BYTES: u64 = MODEL.bytes;

pub(super) fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(err)?.join("models").join(MODEL.file))
}

pub(super) async fn install(app: &AppHandle) -> Result<(), String> {
    let path = model_path(app)?;
    let partial = path.with_extension("part");
    std::fs::create_dir_all(path.parent().ok_or("Dossier introuvable.")?).map_err(err)?;
    let offline = |_| "Téléchargement interrompu. Vérifie ta connexion et réessaie.".to_string();
    let response = reqwest::get(format!("{MODEL_BASE_URL}/{}", MODEL.file))
        .await
        .and_then(|r| r.error_for_status())
        .map_err(offline)?;

    let mut file = std::fs::File::create(&partial).map_err(err)?;
    let mut hash = Sha256::new();
    let mut done = 0u64;
    let mut shown = 0;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(offline)?;
        file.write_all(&chunk).map_err(err)?;
        hash.update(&chunk);
        done += chunk.len() as u64;
        let percent = done * 100 / MODEL.bytes;
        if percent != shown {
            shown = percent;
            let _ = app.emit_to("main", "voice-install", InstallProgress { done, total: MODEL.bytes });
        }
    }
    file.sync_all().map_err(err)?;
    if hex::encode(hash.finalize()) != MODEL.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err("Le fichier téléchargé est incomplet. Réessaie.".into());
    }
    std::fs::rename(&partial, &path).map_err(err)
}

pub(super) fn load_model(path: &Path) -> Result<WhisperContext, String> {
    whisper_rs::install_logging_hooks();
    WhisperContext::new_with_params(path, WhisperContextParameters::default())
        .map_err(|e| format!("Le modèle vocal ne se charge pas : {e}"))
}

pub(super) fn transcribe(model: &WhisperContext, audio: &[f32]) -> Result<String, String> {
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("fr"));
    params.set_no_context(true);
    params.set_suppress_nst(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    params.set_n_threads(threads.clamp(1, 8) as i32);

    // Whisper returns nothing below one second of sound.
    let mut audio = audio.to_vec();
    audio.resize(audio.len().max(SPEECH_RATE) + SPEECH_RATE / 4, 0.0);
    let mut state = model.create_state().map_err(err)?;
    state.full(params, &audio).map_err(err)?;
    let text: String = state
        .as_iter()
        .filter(|segment| segment.no_speech_probability() < NO_SPEECH_LIMIT)
        .map(|segment| segment.to_string())
        .collect();
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::super::listening::{Segmenter, resample};
    use super::*;

    /// Needs the model: `BRAIN_VOICE_MODEL=ggml.bin BRAIN_VOICE_AUDIO=speech.f32 cargo test -- --ignored`,
    /// with raw 48 kHz mono samples.
    #[test]
    #[ignore]
    fn transcribes_recorded_speech() {
        let read = |name: &str| std::env::var(name).unwrap();
        let bytes = std::fs::read(read("BRAIN_VOICE_AUDIO")).unwrap();
        let samples: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let model = load_model(Path::new(&read("BRAIN_VOICE_MODEL"))).unwrap();
        let mut segmenter = Segmenter::new(48_000);
        for utterance in segmenter.push(&samples) {
            let started = std::time::Instant::now();
            let text = transcribe(&model, &resample(&utterance, 48_000)).unwrap();
            println!("{:?} for {:.1}s: {text}", started.elapsed(), utterance.len() as f32 / 48_000.0);
        }
    }
}
