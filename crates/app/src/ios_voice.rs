//! Dictation with the iOS speech recognizer.
//!
//! The recognizer and the audio engine live on the main thread. The interface follows along with
//! the events `voice-text`, `voice-level` and `voice-end`.

use block2::RcBlock;
use brain_core::Transcript;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_avf_audio::{
    AVAudioEngine, AVAudioPCMBuffer, AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayAndRecord,
    AVAudioSessionCategoryRecord, AVAudioSessionModeDefault, AVAudioSessionModeMeasurement, AVAudioSessionSetActiveOptions,
    AVAudioTime,
};
use objc2_foundation::{NSError, NSLocale, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};
use serde::Serialize;
use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use tauri::{AppHandle, Emitter};

const LOCALE: &str = "fr-FR";
const BUFFER_FRAMES: u32 = 2048;
const LOCAL_ERROR_DOMAIN: &str = "kLSRErrorDomain";
const DICTATION_DISABLED: isize = 201;
const ASSISTANT_ERROR_DOMAIN: &str = "kAFAssistantErrorDomain";
const NO_SPEECH: isize = 1110;

/// iOS can announce the on-device model and then fail to load it.
static LOCAL_MODEL_BROKEN: AtomicBool = AtomicBool::new(false);

struct Session {
    id: u64,
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Option<Retained<SFSpeechRecognitionTask>>,
    transcript: Transcript,
    stopping: bool,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static LAST_ID: RefCell<u64> = const { RefCell::new(0) };
}

#[derive(Serialize, Clone)]
struct VoiceEnd {
    text: String,
    error: Option<String>,
}

/// Blocks until the user answered the permission prompts, so it must not run on the main thread.
#[tauri::command(async)]
pub fn voice_start(app: AppHandle) -> Result<(), String> {
    if !speech_allowed() || !microphone_allowed() {
        return Err("Active le micro et la reconnaissance vocale dans Réglages iOS > Brain.".into());
    }
    on_main(&app.clone(), move || start(app))?
}

/// Stops listening. `voice-end` follows once the last words are recognized.
#[tauri::command(async)]
pub fn voice_stop(app: AppHandle) -> Result<(), String> {
    on_main(&app, || {
        SESSION.with_borrow_mut(|session| {
            if let Some(session) = session.as_mut().filter(|s| !s.stopping) {
                session.stopping = true;
                session.stop_audio();
                unsafe { session.request.endAudio() };
            }
        });
    })
}

#[tauri::command(async)]
pub fn voice_cancel(app: AppHandle) -> Result<(), String> {
    on_main(&app, || {
        if let Some(session) = SESSION.take() {
            session.close();
        }
    })
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    run: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(run());
    })
    .map_err(|e| e.to_string())?;
    receiver.recv().map_err(|e| e.to_string())
}

fn speech_allowed() -> bool {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
        let _ = sender.send(status == SFSpeechRecognizerAuthorizationStatus::Authorized);
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
    receiver.recv().unwrap_or(false)
}

fn microphone_allowed() -> bool {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(move |granted: Bool| {
        let _ = sender.send(granted.as_bool());
    });
    // Its replacement, AVAudioApplication, needs iOS 17 while the app supports iOS 15.
    #[allow(deprecated)]
    unsafe {
        AVAudioSession::sharedInstance().requestRecordPermission(&block)
    };
    receiver.recv().unwrap_or(false)
}

/// Opens the microphone and the loudspeaker together. Blocks until the user answered the permission prompt.
pub(crate) fn open_conversation() -> Result<(), String> {
    if !microphone_allowed() {
        return Err("Active le micro dans Réglages iOS > Brain.".into());
    }
    let (Some(category), Some(mode)) =
        (unsafe { AVAudioSessionCategoryPlayAndRecord }, unsafe { AVAudioSessionModeDefault })
    else {
        return Err("Micro indisponible.".into());
    };
    // Without the first option, iOS plays the voice in the earpiece.
    let options = AVAudioSessionCategoryOptions::DefaultToSpeaker | AVAudioSessionCategoryOptions::AllowBluetoothHFP;
    let audio = unsafe { AVAudioSession::sharedInstance() };
    unsafe {
        audio.setCategory_mode_options_error(category, mode, options).map_err(describe)?;
        audio.setActive_withOptions_error(true, AVAudioSessionSetActiveOptions::empty()).map_err(describe)
    }
}

fn start(app: AppHandle) -> Result<(), String> {
    if let Some(previous) = SESSION.take() {
        previous.close();
    }
    let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(LOCALE));
    let recognizer = unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale) }
        .filter(|r| unsafe { r.isAvailable() })
        .ok_or("La reconnaissance vocale n'est pas disponible pour le moment.")?;

    let audio = unsafe { AVAudioSession::sharedInstance() };
    let (Some(category), Some(mode)) =
        (unsafe { AVAudioSessionCategoryRecord }, unsafe { AVAudioSessionModeMeasurement })
    else {
        return Err("Micro indisponible.".into());
    };
    unsafe {
        audio
            .setCategory_mode_options_error(category, mode, AVAudioSessionCategoryOptions::DuckOthers)
            .map_err(describe)?;
        audio
            .setActive_withOptions_error(true, AVAudioSessionSetActiveOptions::empty())
            .map_err(describe)?;
    }

    let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
    unsafe {
        request.setShouldReportPartialResults(true);
        // Without the on-device model, iOS sends the audio to Apple for recognition.
        request.setRequiresOnDeviceRecognition(
            recognizer.supportsOnDeviceRecognition() && !LOCAL_MODEL_BROKEN.load(Ordering::Relaxed),
        );
        if objc2::available!(ios = 16.0) {
            request.setAddsPunctuation(true);
        }
    }

    let engine = unsafe { AVAudioEngine::new() };
    let input = unsafe { engine.inputNode() };
    let format = unsafe { input.outputFormatForBus(0) };
    // Installing a tap on an input without format raises an exception that would close the app.
    if unsafe { format.sampleRate() } <= 0.0 || unsafe { format.channelCount() } == 0 {
        release_audio();
        return Err("Aucun micro disponible.".into());
    }
    let sink = request.clone();
    let meter = app.clone();
    let tap = RcBlock::new(move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
        let buffer = unsafe { buffer.as_ref() };
        unsafe { sink.appendAudioPCMBuffer(buffer) };
        let _ = meter.emit("voice-level", level(buffer));
    });
    unsafe {
        input.installTapOnBus_bufferSize_format_block(0, BUFFER_FRAMES, Some(&format), RcBlock::as_ptr(&tap));
        engine.prepare();
        if let Err(error) = engine.startAndReturnError() {
            input.removeTapOnBus(0);
            release_audio();
            return Err(describe(error));
        }
    }

    let id = LAST_ID.with_borrow_mut(|last| {
        *last += 1;
        *last
    });
    SESSION.set(Some(Session {
        id,
        engine,
        request: request.clone(),
        task: None,
        transcript: Transcript::default(),
        stopping: false,
    }));
    // The recognizer calls back on the main thread, its default queue.
    let handler = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
        on_result(&app, id, unsafe { result.as_ref() }, unsafe { error.as_ref() });
    });
    let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
    SESSION.with_borrow_mut(|session| {
        if let Some(session) = session.as_mut().filter(|s| s.id == id) {
            session.task = Some(task);
        }
    });
    Ok(())
}

fn on_result(app: &AppHandle, id: u64, result: Option<&SFSpeechRecognitionResult>, error: Option<&NSError>) {
    let ended = SESSION.with_borrow_mut(|slot| {
        // A cancelled session still reports its cancellation.
        let session = slot.as_mut().filter(|s| s.id == id)?;
        let mut last = error.is_some();
        if let Some(result) = result {
            let text = unsafe { result.bestTranscription().formattedString() }.to_string();
            last |= unsafe { result.isFinal() };
            let pause = unsafe { result.speechRecognitionMetadata() }.is_some();
            let _ = app.emit("voice-text", session.transcript.update(&text, pause || last));
        }
        if last { slot.take() } else { None }
    });
    let Some(session) = ended else {
        return;
    };
    let text = session.transcript.text();
    let error = error.filter(|_| text.is_empty());
    let local = unsafe { session.request.requiresOnDeviceRecognition() };
    let retry = local && !session.stopping && error.is_some_and(is_local_model_failure);
    session.close();
    let error = if retry {
        LOCAL_MODEL_BROKEN.store(true, Ordering::Relaxed);
        match start(app.clone()) {
            Ok(()) => return,
            Err(error) => Some(error),
        }
    } else {
        error.and_then(explain)
    };
    let _ = app.emit("voice-end", VoiceEnd { text, error });
}

impl Session {
    fn stop_audio(&self) {
        unsafe {
            self.engine.stop();
            self.engine.inputNode().removeTapOnBus(0);
        }
        release_audio();
    }

    fn close(self) {
        if !self.stopping {
            self.stop_audio();
        }
        if let Some(task) = &self.task {
            unsafe { task.cancel() };
        }
    }
}

/// Lets the music that was playing resume.
pub(crate) fn release_audio() {
    let _ = unsafe {
        AVAudioSession::sharedInstance()
            .setActive_withOptions_error(false, AVAudioSessionSetActiveOptions::NotifyOthersOnDeactivation)
    };
}

/// Loudness between 0 and 1, for the interface.
fn level(buffer: &AVAudioPCMBuffer) -> f32 {
    let channels = unsafe { buffer.floatChannelData() };
    let frames = unsafe { buffer.frameLength() } as usize;
    if channels.is_null() || frames == 0 {
        return 0.0;
    }
    let samples = unsafe { std::slice::from_raw_parts((*channels).as_ptr(), frames) };
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / frames as f32).sqrt();
    ((20.0 * rms.max(1e-6).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
}

fn is_local_model_failure(error: &NSError) -> bool {
    error.domain().to_string() == LOCAL_ERROR_DOMAIN && error.code() != DICTATION_DISABLED
}

/// Silence is no error: the interface has its own message for it.
fn explain(error: &NSError) -> Option<String> {
    match (error.domain().to_string().as_str(), error.code()) {
        (ASSISTANT_ERROR_DOMAIN, NO_SPEECH) => None,
        (LOCAL_ERROR_DOMAIN, DICTATION_DISABLED) => {
            Some("Active la dictée dans Réglages iOS > Général > Clavier.".into())
        }
        _ => Some("La reconnaissance vocale a échoué. Vérifie ta connexion et réessaie.".into()),
    }
}

fn describe(error: Retained<NSError>) -> String {
    error.localizedDescription().to_string()
}
