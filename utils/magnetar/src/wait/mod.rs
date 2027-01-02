//! Waits until something is ready, so that nobody has to write a loop with `sleep`.

pub mod cli;
mod decode;
pub mod exit;
pub mod log;
pub mod scan;
pub mod url;

use crate::ports::tcp::pids_on_port;
use anyhow::Result;
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};

/// Time between two looks at something on this computer.
pub const SHORT_PAUSE: Duration = Duration::from_millis(300);
/// Time between two requests to a server.
pub const LONG_PAUSE: Duration = Duration::from_secs(1);

/// What one look found out. The texts complete the line that is printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Ready(String),
    /// There was nothing to wait for.
    Already(String),
    Failed(String),
    /// Not yet; says how things stand in case the time runs out.
    Waiting(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ready,
    Failed,
    TimedOut,
}

#[derive(Debug, Clone, Serialize)]
pub struct WaitReport {
    pub status: Status,
    pub seconds: u64,
    pub message: String,
}

/// Looks until the answer is there or the time is up. `look` gets the time that is left.
pub fn wait_until(
    timeout: Duration,
    pause: Duration,
    mut look: impl FnMut(Duration) -> Result<State>,
) -> Result<WaitReport> {
    let start = Instant::now();
    let left = || timeout.saturating_sub(start.elapsed());
    loop {
        let state = look(left())?;
        let seconds = (start.elapsed().as_secs_f64().round()) as u64;
        let (status, seconds, message) = match state {
            State::Ready(what) => (
                Status::Ready,
                seconds,
                format!("ready: {what} after {seconds} s"),
            ),
            State::Already(what) => (Status::Ready, seconds, format!("ready: {what}")),
            State::Failed(why) => (
                Status::Failed,
                seconds,
                format!("failed after {seconds} s: {why}"),
            ),
            State::Waiting(why) if left().is_zero() => {
                let seconds = timeout.as_secs();
                (
                    Status::TimedOut,
                    seconds,
                    format!("timed out after {seconds} s: {why}"),
                )
            }
            State::Waiting(_) => {
                std::thread::sleep(pause.min(left()));
                continue;
            }
        };
        return Ok(WaitReport {
            status,
            seconds,
            message,
        });
    }
}

/// Something listens on the port or, with `gone`, nothing does any more.
pub fn look_at_port(port: u16, gone: bool) -> Result<State> {
    let owners = pids_on_port(port)?;
    Ok(match (gone, owners.is_empty()) {
        (false, false) => State::Ready(format!("port {port}")),
        (false, true) => State::Waiting(format!("port {port} is not in use")),
        (true, true) => State::Ready(format!("port {port} is free")),
        (true, false) => {
            let owners: Vec<String> = owners
                .into_iter()
                .map(|pid| match program_name(pid) {
                    Some(name) => format!("{name} (PID {pid})"),
                    None => format!("PID {pid}"),
                })
                .collect();
            State::Waiting(format!(
                "port {port} is still used by {}",
                owners.join(", ")
            ))
        }
    })
}

/// The file or folder exists or, with `gone`, does not any more.
pub fn look_at_file(path: &Path, gone: bool) -> State {
    let shown = path.display();
    // A link counts even if what it points to is missing.
    match (gone, path.symlink_metadata().is_ok()) {
        (false, true) => State::Ready(format!("{shown} exists")),
        (false, false) => State::Waiting(format!("{shown} does not exist")),
        (true, false) => State::Ready(format!("{shown} is gone")),
        (true, true) => State::Waiting(format!("{shown} still exists")),
    }
}

#[cfg(windows)]
fn program_name(pid: u32) -> Option<String> {
    use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

    let process = crate::win::open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let path = crate::win::exe_path(&process)?;
    Some(path.rsplit('/').next()?.to_string())
}

#[cfg(not(windows))]
fn program_name(_pid: u32) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_what_happened_and_after_how_long() {
        let run = |timeout: u64, states: Vec<State>| {
            let mut states = states.into_iter();
            let report = wait_until(
                Duration::from_millis(timeout),
                Duration::from_millis(1),
                |_| Ok(states.next().unwrap_or(State::Waiting("nothing".into()))),
            );
            report.map(|r| (r.status, r.message)).unwrap()
        };
        let waiting = || State::Waiting("not yet".into());
        assert_eq!(
            run(5000, vec![waiting(), State::Ready("port 1".into())]),
            (Status::Ready, "ready: port 1 after 0 s".into())
        );
        assert_eq!(
            run(5000, vec![State::Already("x is not running".into())]),
            (Status::Ready, "ready: x is not running".into())
        );
        assert_eq!(
            run(5000, vec![waiting(), State::Failed("error: x".into())]),
            (Status::Failed, "failed after 0 s: error: x".into())
        );
        assert_eq!(
            run(20, vec![waiting()]),
            (Status::TimedOut, "timed out after 0 s: nothing".into())
        );
    }

    #[test]
    fn it_looks_once_more_when_the_time_is_up() {
        let start = Instant::now();
        let mut last = Duration::MAX;
        let report = wait_until(Duration::from_millis(50), LONG_PAUSE, |left| {
            last = left;
            Ok(State::Waiting("x".into()))
        })
        .unwrap();
        assert_eq!(report.status, Status::TimedOut);
        assert!(last.is_zero());
        assert!(start.elapsed() < LONG_PAUSE, "the pause was not shortened");
    }

    #[test]
    fn a_dangling_or_missing_path_is_told_apart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("with space.txt");
        assert!(matches!(look_at_file(&path, false), State::Waiting(_)));
        assert!(matches!(look_at_file(&path, true), State::Ready(_)));
        std::fs::write(&path, "").unwrap();
        assert!(matches!(look_at_file(&path, false), State::Ready(_)));
        assert!(matches!(look_at_file(&path, true), State::Waiting(_)));
        assert!(matches!(look_at_file(tmp.path(), false), State::Ready(_)));
    }
}
