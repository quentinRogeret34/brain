//! Says the answers, one sentence at a time.

#[cfg(desktop)]
use super::system_voice;
use crate::state::{CmdResult, err, lock};
use brain_core::Voxtral;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::OnceCell;

const POLL: Duration = Duration::from_millis(20);

type Sound = Arc<OnceCell<Vec<u8>>>;

#[derive(Default)]
pub(super) struct Speaker {
    /// Changes at each hush, so that a sentence that was on its way is not said.
    turn: AtomicU64,
    /// The sentences being synthesized, by text.
    sounds: Mutex<HashMap<String, Sound>>,
}

impl Speaker {
    pub(super) fn take_turn(&self) -> u64 {
        self.turn.load(Ordering::SeqCst)
    }

    pub(super) fn hush(&self) {
        self.turn.fetch_add(1, Ordering::SeqCst);
        lock(&self.sounds).clear();
    }

    /// The MP3 file of `text`, synthesized once even when it is asked for again before it is there.
    pub(super) async fn prepare(&self, voxtral: &Voxtral, text: &str) -> CmdResult<Vec<u8>> {
        let sound = Sound::clone(lock(&self.sounds).entry(text.to_string()).or_default());
        sound.get_or_try_init(|| voxtral.speak(text)).await.cloned().map_err(err)
    }

    /// Plays `sound`, or reads `text` with the voice of the system.
    pub(super) fn say(&self, turn: u64, text: &str, sound: Option<Vec<u8>>) -> CmdResult<()> {
        lock(&self.sounds).remove(text);
        let hushed = || self.take_turn() != turn;
        if hushed() {
            return Ok(());
        }
        match sound {
            Some(sound) => play(sound, hushed),
            #[cfg(desktop)]
            None => read_aloud(text, hushed),
            #[cfg(mobile)]
            None => Err("Active Voxtral pour entendre les réponses.".into()),
        }
    }
}

fn play(sound: Vec<u8>, hushed: impl Fn() -> bool) -> CmdResult<()> {
    let mut device = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| format!("Haut-parleur indisponible : {e}"))?;
    device.log_on_drop(false);
    let player = rodio::Player::connect_new(device.mixer());
    player.append(rodio::Decoder::new(Cursor::new(sound)).map_err(|e| format!("La voix reçue est illisible : {e}"))?);
    while !player.empty() && !hushed() {
        std::thread::sleep(POLL);
    }
    Ok(())
}

#[cfg(desktop)]
fn read_aloud(text: &str, hushed: impl Fn() -> bool) -> CmdResult<()> {
    let mut speech = system_voice::start(text)?;
    loop {
        if hushed() {
            system_voice::stop(speech);
            return Ok(());
        }
        if let Some(status) = speech.try_wait().map_err(err)? {
            return if status.success() { Ok(()) } else { Err("La voix du système a échoué.".into()) };
        }
        std::thread::sleep(POLL);
    }
}
