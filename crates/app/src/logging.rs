use chrono::Local;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

const LOG_MAX_BYTES: u64 = 512 * 1024;
static LOG_FILE: OnceLock<PathBuf> = OnceLock::new();

/// Keeps crashes and interface errors on the device, for a diagnosis after the fact.
pub(crate) fn log_line(message: &str) {
    let Some(path) = LOG_FILE.get() else {
        return;
    };
    if std::fs::metadata(path).is_ok_and(|m| m.len() > LOG_MAX_BYTES) {
        let _ = std::fs::rename(path, path.with_extension("old.log"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {message}", Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

#[tauri::command(async)]
pub(crate) fn log_error(message: String) {
    log_line(&format!("interface: {}", message.chars().take(4_000).collect::<String>()));
}

pub(crate) fn start_log(dir: PathBuf) {
    if std::fs::create_dir_all(&dir).is_err() || LOG_FILE.set(dir.join("brain.log")).is_err() {
        return;
    }
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_line(&info.to_string());
        default_hook(info);
    }));
}
