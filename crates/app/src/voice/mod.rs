//! Hands-free voice: the microphone, the transcription and the spoken answers.
//!
//! A session keeps the microphone open and cuts the sound into utterances at each pause. The
//! interface follows along with `voice-level`, `voice-speaking`, `voice-heard`, `voice-unheard`,
//! `voice-silent` and `voice-failed`, and mutes the session while Brain talks, since nothing
//! cancels the echo.

mod listening;
mod speaking;
#[cfg(desktop)]
mod system_voice;
#[cfg(desktop)]
mod whisper;

use crate::state::{AppState, CmdResult, err, lock};
use brain_core::Voxtral;
use listening::{SPEECH_RATE, Segmenter, loudness, open_microphone, resample, rms};
use serde::Serialize;
use speaking::Speaker;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// What speech models make up from noise, learnt from subtitles.
const HALLUCINATIONS: &[&str] =
    &["sous-titrage st'", "sous-titrage société radio-canada", "sous-titres réalisés", "amara.org", "merci d'avoir regardé"];

#[derive(Default)]
pub struct Voice {
    session: Mutex<Option<Session>>,
    speaker: Speaker,
    #[cfg(desktop)]
    installing: AtomicBool,
}

struct Session {
    muted: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

#[derive(Serialize)]
pub struct EngineStatus {
    /// "local" or "voxtral", absent until the user picks one.
    engine: Option<String>,
    has_key: bool,
    /// Absent on a phone, which only transcribes a conversation online.
    local: Option<LocalEngine>,
}

#[derive(Serialize)]
struct LocalEngine {
    ready: bool,
    installing: bool,
    bytes: u64,
}

/// Who turns the sound into text.
enum Recognizer {
    #[cfg(desktop)]
    Whisper(whisper_rs::WhisperContext),
    Voxtral(Voxtral),
}

impl Recognizer {
    fn open(app: &AppHandle) -> CmdResult<Self> {
        let state = app.state::<AppState>();
        if let Some(voxtral) = state.voxtral() {
            return Ok(Self::Voxtral(voxtral));
        }
        #[cfg(desktop)]
        return whisper::load_model(&whisper::model_path(app)?).map(Self::Whisper);
        #[cfg(mobile)]
        Err("Active Voxtral pour parler à Brain.".into())
    }

    fn transcribe(&self, audio: &[f32]) -> CmdResult<String> {
        let text = match self {
            #[cfg(desktop)]
            Self::Whisper(model) => whisper::transcribe(model, audio)?,
            Self::Voxtral(voxtral) => {
                tauri::async_runtime::block_on(voxtral.transcribe(audio, SPEECH_RATE as u32)).map_err(err)?
            }
        };
        Ok(clean_transcript(&text))
    }
}

impl Voice {
    /// Waits for the model to be released: exiting while the GPU still holds it aborts the process.
    pub fn close(&self) {
        self.speaker.hush();
        let session = lock(&self.session).take();
        if let Some(session) = session {
            session.stopped.store(true, Ordering::Relaxed);
            let _ = session.thread.join();
        }
    }
}

#[tauri::command]
pub fn voice_engine_status(app: AppHandle, state: State<AppState>) -> CmdResult<EngineStatus> {
    #[cfg(desktop)]
    let local = Some(LocalEngine {
        ready: whisper::model_path(&app)?.exists(),
        installing: app.state::<Voice>().installing.load(Ordering::Relaxed),
        bytes: whisper::MODEL_BYTES,
    });
    #[cfg(mobile)]
    let local = {
        let _ = app;
        None
    };
    Ok(EngineStatus { engine: state.voice_engine(), has_key: state.has_key(), local })
}

#[cfg(desktop)]
#[tauri::command]
pub async fn voice_engine_install(app: AppHandle, voice: State<'_, Voice>) -> CmdResult<()> {
    if voice.installing.swap(true, Ordering::Relaxed) {
        return Err("Le téléchargement est déjà en cours.".into());
    }
    let result = whisper::install(&app).await;
    voice.installing.store(false, Ordering::Relaxed);
    result
}

/// Returns once the transcription is ready and the microphone is open.
#[tauri::command]
pub async fn voice_session_start(app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let voice = app.state::<Voice>();
        voice.close();
        let muted = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let (ready, opened) = mpsc::channel();
        let thread = {
            let (app, muted, stopped) = (app.clone(), Arc::clone(&muted), Arc::clone(&stopped));
            std::thread::spawn(move || {
                let result = run_session(&app, &muted, &stopped, &ready);
                #[cfg(target_os = "ios")]
                crate::ios_voice::release_audio();
                if let Err(error) = result
                    && ready.send(Err(error.clone())).is_err()
                    && !stopped.load(Ordering::Relaxed)
                {
                    let _ = app.emit_to("main", "voice-failed", error);
                }
            })
        };
        *lock(&voice.session) = Some(Session { muted, stopped, thread });
        opened.recv().map_err(|_| "Le mode vocal s'est arrêté.".to_string())?
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn voice_session_mute(voice: State<Voice>, muted: bool) {
    if let Some(session) = lock(&voice.session).as_ref() {
        session.muted.store(muted, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn voice_session_stop(app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Voice>().close()).await.map_err(err)
}

fn run_session(
    app: &AppHandle,
    muted: &AtomicBool,
    stopped: &Arc<AtomicBool>,
    ready: &mpsc::Sender<CmdResult<()>>,
) -> CmdResult<()> {
    let recognizer = Recognizer::open(app)?;
    #[cfg(target_os = "ios")]
    crate::ios_voice::open_conversation()?;
    let (samples, incoming) = mpsc::channel();
    let (stream, rate) = open_microphone(samples)?;
    let (utterances, to_transcribe) = mpsc::channel::<Vec<f32>>();
    let transcriber = {
        let (app, stopped) = (app.clone(), Arc::clone(stopped));
        std::thread::spawn(move || {
            for audio in to_transcribe {
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let heard = recognizer.transcribe(&audio);
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let _ = match heard {
                    Ok(text) => app.emit_to("main", "voice-heard", text),
                    Err(error) => app.emit_to("main", "voice-unheard", error),
                };
            }
        })
    };
    let _ = ready.send(Ok(()));

    let mut segmenter = Segmenter::new(rate);
    let mut speaking = false;
    let mut silent_samples = 0;
    let result = loop {
        if stopped.load(Ordering::Relaxed) {
            break Ok(());
        }
        let chunk = match incoming.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(chunk)) => chunk,
            Ok(Err(error)) => break Err(error),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break Err("Le micro s'est arrêté.".into()),
        };
        // macOS hands out pure zeros instead of an error while the microphone is not allowed.
        if silent_samples < 3 * rate {
            silent_samples = if chunk.iter().all(|s| *s == 0.0) { silent_samples + chunk.len() } else { 0 };
            if silent_samples >= 3 * rate {
                let _ = app.emit_to("main", "voice-silent", ());
            }
        }
        if muted.load(Ordering::Relaxed) {
            segmenter.reset();
            speaking = false;
            continue;
        }
        let _ = app.emit_to("main", "voice-level", loudness(rms(&chunk)));
        for utterance in segmenter.push(&chunk) {
            let _ = utterances.send(resample(&utterance, rate));
        }
        if speaking != segmenter.is_speaking() {
            speaking = !speaking;
            let _ = app.emit_to("main", "voice-speaking", speaking);
        }
    };
    drop(stream);
    drop(utterances);
    let _ = transcriber.join();
    result
}

/// Empty when nothing was really said.
fn clean_transcript(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    let made_up = HALLUCINATIONS.iter().any(|h| lower.contains(h));
    if made_up || !text.chars().any(char::is_alphanumeric) { String::new() } else { text }
}

/// Gets the voice of a sentence ready while the ones before it are being said.
#[tauri::command]
pub async fn voice_prepare(state: State<'_, AppState>, voice: State<'_, Voice>, text: String) -> CmdResult<()> {
    match state.voxtral() {
        Some(voxtral) => voice.speaker.prepare(&voxtral, &text).await.map(|_| ()),
        None => Ok(()),
    }
}

/// Says `text` and returns once it is said or hushed.
#[tauri::command]
pub async fn voice_speak(app: AppHandle, state: State<'_, AppState>, voice: State<'_, Voice>, text: String) -> CmdResult<()> {
    let turn = voice.speaker.take_turn();
    let sound = match state.voxtral() {
        Some(voxtral) => Some(voice.speaker.prepare(&voxtral, &text).await?),
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || app.state::<Voice>().speaker.say(turn, &text, sound)).await.map_err(err)?
}

#[tauri::command(async)]
pub fn voice_hush(voice: State<Voice>) {
    voice.speaker.hush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_what_speech_models_make_up() {
        assert_eq!(clean_transcript(" Sous-titrage ST' 501"), "");
        assert_eq!(clean_transcript(" ... "), "");
        assert_eq!(clean_transcript(" Note que  Paul arrive. "), "Note que Paul arrive.");
    }
}
