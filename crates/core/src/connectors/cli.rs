use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What a command line tool prints when it succeeds before `timeout`. It never waits for an answer from the user.
pub(super) fn run_cli(bin: &Path, args: &[&str], envs: &[(&str, &str)], timeout: Duration) -> Option<String> {
    let mut child = Command::new(bin)
        .args(args)
        .envs(envs.iter().copied())
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let output = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return output.join().ok(),
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_tool_that_fails_or_hangs_gives_nothing() {
        let run = |script: &str| run_cli(Path::new("/bin/sh"), &["-c", script], &[("WHO", "brain")], Duration::from_millis(500));
        assert_eq!(run("echo $WHO").as_deref(), Some("brain\n"));
        assert_eq!(run("echo lost; exit 1"), None);
        let start = Instant::now();
        assert_eq!(run("exec sleep 5"), None);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
