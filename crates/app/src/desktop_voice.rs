//! Hands-free voice on macOS and Linux: microphone, on-device transcription with whisper.cpp, and
//! the system voice for the answers.
//!
//! A session keeps the microphone open and cuts the sound into utterances at each pause. The
//! interface follows along with `voice-level`, `voice-speaking`, `voice-heard`, `voice-silent` and
//! `voice-failed`, and mutes the session while Brain talks, since nothing cancels the echo.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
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

const WHISPER_RATE: usize = 16_000;
const FRAMES_PER_SECOND: usize = 50;
const PRE_ROLL_FRAMES: usize = 15;
const ONSET_FRAMES: usize = 3;
const MIN_VOICED_FRAMES: usize = 10;
const END_SILENCE_FRAMES: usize = 55;
/// Whisper reads windows of 30 seconds.
const MAX_FRAMES: usize = 28 * FRAMES_PER_SECOND;
const MIN_THRESHOLD: f32 = 0.006;
const NO_SPEECH_LIMIT: f32 = 0.6;
/// What Whisper makes up from noise, learnt from subtitles.
const HALLUCINATIONS: &[&str] =
    &["sous-titrage st'", "sous-titrage société radio-canada", "sous-titres réalisés", "amara.org", "merci d'avoir regardé"];

#[derive(Default)]
pub struct Voice {
    session: Mutex<Option<Session>>,
    speech: Mutex<Option<Child>>,
    installing: AtomicBool,
}

struct Session {
    muted: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

#[derive(Serialize)]
pub struct EngineStatus {
    ready: bool,
    installing: bool,
    bytes: u64,
}

#[derive(Serialize, Clone)]
struct InstallProgress {
    done: u64,
    total: u64,
}

impl Voice {
    /// Waits for the model to be released: exiting while the GPU still holds it aborts the process.
    pub fn close(&self) {
        self.hush();
        let session = self.session.lock().unwrap().take();
        if let Some(session) = session {
            session.stopped.store(true, Ordering::Relaxed);
            let _ = session.thread.join();
        }
    }

    fn hush(&self) {
        let child = self.speech.lock().unwrap().take();
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
            // Speech Dispatcher is a daemon: it goes on talking without its client.
            #[cfg(target_os = "linux")]
            let _ = system_command("spd-say").arg("--cancel").status();
        }
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(err)?.join("models").join(MODEL.file))
}

#[tauri::command]
pub fn voice_engine_status(app: AppHandle, voice: State<Voice>) -> Result<EngineStatus, String> {
    Ok(EngineStatus {
        ready: model_path(&app)?.exists(),
        installing: voice.installing.load(Ordering::Relaxed),
        bytes: MODEL.bytes,
    })
}

#[tauri::command]
pub async fn voice_engine_install(app: AppHandle, voice: State<'_, Voice>) -> Result<(), String> {
    if voice.installing.swap(true, Ordering::Relaxed) {
        return Err("Le téléchargement est déjà en cours.".into());
    }
    let result = install(&app).await;
    voice.installing.store(false, Ordering::Relaxed);
    result
}

async fn install(app: &AppHandle) -> Result<(), String> {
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

/// Returns once the model is loaded and the microphone is open.
#[tauri::command]
pub async fn voice_session_start(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let voice = app.state::<Voice>();
        voice.close();
        let muted = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let (ready, opened) = mpsc::channel();
        let thread = {
            let (app, muted, stopped) = (app.clone(), Arc::clone(&muted), Arc::clone(&stopped));
            std::thread::spawn(move || {
                if let Err(error) = run_session(&app, &muted, &stopped, &ready)
                    && ready.send(Err(error.clone())).is_err()
                    && !stopped.load(Ordering::Relaxed)
                {
                    let _ = app.emit_to("main", "voice-failed", error);
                }
            })
        };
        *voice.session.lock().unwrap() = Some(Session { muted, stopped, thread });
        opened.recv().map_err(|_| "Le mode vocal s'est arrêté.".to_string())?
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn voice_session_mute(voice: State<Voice>, muted: bool) {
    if let Some(session) = voice.session.lock().unwrap().as_ref() {
        session.muted.store(muted, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn voice_session_stop(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Voice>().close()).await.map_err(err)
}

fn run_session(
    app: &AppHandle,
    muted: &AtomicBool,
    stopped: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let model = load_model(&model_path(app)?)?;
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
                match transcribe(&model, &audio) {
                    Ok(text) if !stopped.load(Ordering::Relaxed) => {
                        let _ = app.emit_to("main", "voice-heard", text);
                    }
                    Ok(_) => {}
                    Err(error) => eprintln!("transcription failed: {error}"),
                }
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

type Chunk = Result<Vec<f32>, String>;

fn open_microphone(samples: mpsc::Sender<Chunk>) -> Result<(cpal::Stream, usize), String> {
    let unavailable = |e: cpal::Error| format!("Micro indisponible : {e}");
    let device = cpal::default_host().default_input_device().ok_or("Aucun micro disponible.")?;
    let config = device.default_input_config().map_err(unavailable)?;
    let rate = config.sample_rate() as usize;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => input_stream::<f32>(&device, config, samples),
        SampleFormat::I16 => input_stream::<i16>(&device, config, samples),
        SampleFormat::I32 => input_stream::<i32>(&device, config, samples),
        SampleFormat::U8 => input_stream::<u8>(&device, config, samples),
        other => return Err(format!("Format du micro non pris en charge : {other}")),
    }
    .map_err(unavailable)?;
    stream.play().map_err(unavailable)?;
    Ok((stream, rate))
}

fn input_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: mpsc::Sender<Chunk>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let failures = samples.clone();
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mono = data
                .chunks(channels)
                .map(|frame| frame.iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / channels as f32)
                .collect();
            let _ = samples.send(Ok(mono));
        },
        move |error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                let _ = failures.send(Err(format!("Le micro s'est arrêté : {error}")));
            }
        },
        None,
    )
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// Loudness between 0 and 1, for the interface.
fn loudness(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-6).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
}

/// Averages the source samples behind each target one, enough of a low-pass filter for speech.
fn resample(samples: &[f32], rate: usize) -> Vec<f32> {
    let step = rate as f64 / WHISPER_RATE as f64;
    (0..(samples.len() as f64 / step) as usize)
        .map(|i| {
            let from = (i as f64 * step) as usize;
            let to = (((i + 1) as f64 * step) as usize).clamp(from + 1, samples.len().max(from + 1));
            let window = &samples[from..to.min(samples.len())];
            window.iter().sum::<f32>() / window.len().max(1) as f32
        })
        .collect()
}

/// Cuts a stream of sound into utterances, from its loudness compared to the background noise.
struct Segmenter {
    frame_len: usize,
    pending: Vec<f32>,
    noise: f32,
    pre_roll: VecDeque<Vec<f32>>,
    onset: usize,
    utterance: Option<Utterance>,
}

#[derive(Default)]
struct Utterance {
    samples: Vec<f32>,
    frames: usize,
    voiced: usize,
    silence: usize,
}

impl Segmenter {
    fn new(rate: usize) -> Self {
        Self {
            frame_len: rate / FRAMES_PER_SECOND,
            pending: Vec::new(),
            noise: MIN_THRESHOLD / 3.0,
            pre_roll: VecDeque::new(),
            onset: 0,
            utterance: None,
        }
    }

    fn is_speaking(&self) -> bool {
        self.utterance.is_some()
    }

    fn reset(&mut self) {
        self.pending.clear();
        self.pre_roll.clear();
        self.onset = 0;
        self.utterance = None;
    }

    fn push(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / self.frame_len * self.frame_len;
        let ready: Vec<f32> = self.pending.drain(..whole).collect();
        ready.chunks(self.frame_len).filter_map(|frame| self.push_frame(frame)).collect()
    }

    fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let level = rms(frame);
        let threshold = (self.noise * 3.0).max(MIN_THRESHOLD);
        // Rises slowly so that speech is not taken for noise, but a fan that starts ends up ignored.
        self.noise = if level < self.noise { self.noise * 0.9 + level * 0.1 } else { self.noise * 1.001 + 1e-7 };

        if let Some(utterance) = &mut self.utterance {
            utterance.samples.extend_from_slice(frame);
            utterance.frames += 1;
            if level > threshold * 0.7 {
                utterance.voiced += 1;
                utterance.silence = 0;
            } else {
                utterance.silence += 1;
            }
            if utterance.silence < END_SILENCE_FRAMES && utterance.frames < MAX_FRAMES {
                return None;
            }
            return self.utterance.take().filter(|u| u.voiced >= MIN_VOICED_FRAMES).map(|u| u.samples);
        }

        self.pre_roll.push_back(frame.to_vec());
        if self.pre_roll.len() > PRE_ROLL_FRAMES {
            self.pre_roll.pop_front();
        }
        self.onset = if level > threshold { self.onset + 1 } else { 0 };
        if self.onset >= ONSET_FRAMES {
            self.utterance = Some(Utterance {
                samples: self.pre_roll.drain(..).flatten().collect(),
                voiced: self.onset,
                ..Default::default()
            });
            self.onset = 0;
        }
        None
    }
}

fn load_model(path: &std::path::Path) -> Result<WhisperContext, String> {
    whisper_rs::install_logging_hooks();
    WhisperContext::new_with_params(path, WhisperContextParameters::default())
        .map_err(|e| format!("Le modèle vocal ne se charge pas : {e}"))
}

fn transcribe(model: &WhisperContext, audio: &[f32]) -> Result<String, String> {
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
    audio.resize(audio.len().max(WHISPER_RATE) + WHISPER_RATE / 4, 0.0);
    let mut state = model.create_state().map_err(err)?;
    state.full(params, &audio).map_err(err)?;
    let text: String = state
        .as_iter()
        .filter(|segment| segment.no_speech_probability() < NO_SPEECH_LIMIT)
        .map(|segment| segment.to_string())
        .collect();
    Ok(clean_transcript(&text))
}

/// Empty when nothing was really said.
fn clean_transcript(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    let made_up = HALLUCINATIONS.iter().any(|h| lower.contains(h));
    if made_up || !text.chars().any(char::is_alphanumeric) { String::new() } else { text }
}

/// Says `text` and returns once it is said or hushed.
#[tauri::command]
pub async fn voice_speak(app: AppHandle, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let voice = app.state::<Voice>();
        voice.hush();
        *voice.speech.lock().unwrap() = Some(start_speech(&text)?);
        loop {
            {
                let mut speech = voice.speech.lock().unwrap();
                let Some(child) = speech.as_mut() else {
                    return Ok(());
                };
                if let Some(status) = child.try_wait().map_err(err)? {
                    speech.take();
                    return if status.success() { Ok(()) } else { Err("La voix du système a échoué.".into()) };
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    })
    .await
    .map_err(err)?
}

#[tauri::command(async)]
pub fn voice_hush(voice: State<Voice>) {
    voice.hush();
}

fn system_command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    // The AppImage points this at its own libraries, which break the system's programs.
    #[cfg(target_os = "linux")]
    command.env_remove("LD_LIBRARY_PATH");
    command
}

fn speak_from_stdin(mut command: Command, text: &str) -> std::io::Result<Child> {
    let mut child = command.stdin(Stdio::piped()).spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes())?;
    }
    Ok(child)
}

#[cfg(target_os = "macos")]
fn start_speech(text: &str) -> Result<Child, String> {
    static VOICE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let voice = VOICE.get_or_init(|| {
        let list = Command::new("/usr/bin/say").args(["-v", "?"]).output().ok()?;
        best_french_voice(&String::from_utf8_lossy(&list.stdout))
    });
    let mut command = system_command("/usr/bin/say");
    if let Some(voice) = voice {
        command.args(["-v", voice]);
    }
    speak_from_stdin(command, text).map_err(err)
}

/// Picks from `say -v ?`, where a downloaded voice is named like "Audrey (Premium)".
#[cfg(any(target_os = "macos", test))]
fn best_french_voice(list: &str) -> Option<String> {
    let names: Vec<&str> =
        list.lines().filter_map(|line| line.split_once(" fr_FR ")).map(|(name, _)| name.trim()).collect();
    let containing = |part: &str| names.iter().find(|name| name.to_lowercase().contains(part));
    let best = containing("(premium").or_else(|| containing("(enhanced")).or_else(|| containing("thomas"));
    best.or(names.first()).map(|name| name.to_string())
}

#[cfg(not(target_os = "macos"))]
fn start_speech(text: &str) -> Result<Child, String> {
    let mut dispatcher = system_command("spd-say");
    dispatcher.args(["--wait", "--language", "fr", "--", text]);
    if let Ok(child) = dispatcher.spawn() {
        return Ok(child);
    }
    for program in ["espeak-ng", "espeak"] {
        let mut command = system_command(program);
        command.args(["-v", "fr", "--stdin"]);
        if let Ok(child) = speak_from_stdin(command, text) {
            return Ok(child);
        }
    }
    Err("Installe speech-dispatcher ou espeak-ng pour entendre les réponses.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 48_000;

    fn tone(seconds: f32, amplitude: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|i| amplitude * (i as f32 * 0.05).sin()).collect()
    }

    fn cut(parts: &[Vec<f32>]) -> Vec<f32> {
        let mut segmenter = Segmenter::new(RATE);
        parts
            .concat()
            .chunks(512)
            .flat_map(|chunk| segmenter.push(chunk))
            .map(|utterance| utterance.len() as f32 / RATE as f32)
            .collect()
    }

    #[test]
    fn cuts_utterances_at_pauses() {
        let (hush, speech) = (tone(2.0, 0.001), tone(1.5, 0.1));
        let breath = tone(0.5, 0.001);
        let found = cut(&[hush.clone(), speech.clone(), breath, speech.clone(), hush.clone(), speech, hush]);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!((4.0..5.2).contains(&found[0]) && (2.0..3.2).contains(&found[1]), "{found:?}");
    }

    #[test]
    fn ignores_clicks_and_steady_noise() {
        assert!(cut(&[tone(1.0, 0.001), tone(0.08, 0.5), tone(2.0, 0.001)]).is_empty());
        let fan = cut(&[tone(1.0, 0.001), tone(120.0, 0.012)]);
        assert!(fan.len() <= 3, "{fan:?}");
    }

    #[test]
    fn resamples_to_the_rate_of_whisper() {
        assert_eq!(resample(&vec![0.5; 48_000], 48_000).len(), 16_000);
        let upsampled = resample(&vec![0.5; 8_000], 8_000);
        assert!(upsampled.len() == 16_000 && upsampled.iter().all(|s| (*s - 0.5).abs() < 1e-3));
    }

    #[test]
    fn drops_what_whisper_makes_up() {
        assert_eq!(clean_transcript(" Sous-titrage ST' 501"), "");
        assert_eq!(clean_transcript(" ... "), "");
        assert_eq!(clean_transcript(" Note que  Paul arrive. "), "Note que Paul arrive.");
    }

    #[test]
    fn prefers_the_best_french_voice() {
        let list = "Amélie              fr_CA    # Bonjour\nJacques             fr_FR    # Bonjour\nThomas              fr_FR    # Bonjour\n";
        assert_eq!(best_french_voice(list).as_deref(), Some("Thomas"));
        let premium = format!("{list}Audrey (Premium)    fr_FR    # Bonjour\n");
        assert_eq!(best_french_voice(&premium).as_deref(), Some("Audrey (Premium)"));
        assert_eq!(best_french_voice("Samantha            en_US    # Hello\n"), None);
    }

    /// Needs the model: `BRAIN_VOICE_MODEL=ggml.bin BRAIN_VOICE_AUDIO=speech.f32 cargo test -- --ignored`,
    /// with raw 48 kHz mono samples.
    #[test]
    #[ignore]
    fn transcribes_recorded_speech() {
        let read = |name: &str| std::env::var(name).unwrap();
        let bytes = std::fs::read(read("BRAIN_VOICE_AUDIO")).unwrap();
        let samples: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let model = load_model(std::path::Path::new(&read("BRAIN_VOICE_MODEL"))).unwrap();
        let mut segmenter = Segmenter::new(RATE);
        for utterance in segmenter.push(&samples) {
            let started = std::time::Instant::now();
            let text = transcribe(&model, &resample(&utterance, RATE)).unwrap();
            println!("{:?} for {:.1}s: {text}", started.elapsed(), utterance.len() as f32 / RATE as f32);
        }
    }
}
