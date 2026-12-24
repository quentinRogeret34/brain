//! The voice of the system: `say` on macOS, Speech Dispatcher or eSpeak on Linux.

use crate::state::err;
use std::io::Write;
use std::process::{Child, Command, Stdio};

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
pub(super) fn start(text: &str) -> Result<Child, String> {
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
pub(super) fn start(text: &str) -> Result<Child, String> {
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

pub(super) fn stop(mut speech: Child) {
    let _ = speech.kill();
    let _ = speech.wait();
    // Speech Dispatcher is a daemon: it goes on talking without its client.
    #[cfg(target_os = "linux")]
    let _ = system_command("spd-say").arg("--cancel").status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_best_french_voice() {
        let list = "Amélie              fr_CA    # Bonjour\nJacques             fr_FR    # Bonjour\nThomas              fr_FR    # Bonjour\n";
        assert_eq!(best_french_voice(list).as_deref(), Some("Thomas"));
        let premium = format!("{list}Audrey (Premium)    fr_FR    # Bonjour\n");
        assert_eq!(best_french_voice(&premium).as_deref(), Some("Audrey (Premium)"));
        assert_eq!(best_french_voice("Samantha            en_US    # Hello\n"), None);
    }
}
