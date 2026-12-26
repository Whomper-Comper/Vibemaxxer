use crate::config::{BotProfile, BotTarget, LocalRuntime};
use crate::win_job::{JobHandle, create_kill_on_close_job, host_memory_mb, process_memory_bytes};
use anyhow::{Context, Result, bail};
use chrono::Local;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Instant;
use toolkit_core::process::hide_window;
use toolkit_core::text::strip_ansi;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

mod actions;
mod manager;
mod runtime;

pub use actions::{run_local_action, run_powershell_line, run_streamed_cmd};
pub use manager::{LocalBotManager, LocalBotStatus};
use runtime::find_python_exe;
pub use runtime::{detect_local_runtime, resolve_local_start_command};

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub const MAX_LOG_LINES: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Normal,
    Success,
    Warn,
    Error,
    Header,
}

#[derive(Debug, Clone)]
pub struct OutputLine {
    pub timestamp: String,
    pub text: String,
    pub level: LogLevel,
}

pub fn open_folder(dir: &Path) -> Result<()> {
    Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .with_context(|| format!("Failed to open Explorer for {}", dir.display()))?;
    Ok(())
}

pub fn open_terminal(dir: &Path) -> Result<()> {
    let mut cmd = Command::new("powershell.exe");
    cmd.arg("-NoExit").current_dir(dir);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NEW_CONSOLE);
    cmd.spawn()
        .with_context(|| format!("Failed to open PowerShell in {}", dir.display()))?;
    Ok(())
}

pub fn mask_secrets(text: &str, masks: &[String]) -> String {
    let mut s = strip_ansi(text);
    for m in masks {
        if !m.is_empty() {
            s = s.replace(m, "***");
        }
    }
    s
}

pub fn classify_line(text: &str, is_stderr: bool) -> LogLevel {
    let lc = text.to_ascii_lowercase();
    if lc.contains("✖")
        || lc.contains("error")
        || lc.contains("fatal")
        || lc.contains("denied")
        || lc.contains("err!")
        || lc.contains("exception")
        || lc.contains("timed out")
        || lc.contains("failed")
    {
        LogLevel::Error
    } else if lc.contains("⚠") || lc.contains("warn") {
        LogLevel::Warn
    } else if lc.contains("✔") || lc.contains("success") || lc.contains("online") {
        LogLevel::Success
    } else if is_stderr {
        LogLevel::Warn
    } else {
        LogLevel::Normal
    }
}

pub fn split_shell_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn spawn_masked_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    buf: Arc<Mutex<VecDeque<OutputLine>>>,
    masks: Vec<String>,
    is_err: bool,
) {
    thread::spawn(move || {
        let mut br = BufReader::new(reader);
        let mut raw = Vec::with_capacity(256);
        loop {
            raw.clear();
            match br.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&raw)
                        .trim_end_matches(['\r', '\n'])
                        .to_string();
                    let masked = mask_secrets(&text, &masks);
                    let level = classify_line(&masked, is_err);
                    push_output_line(&buf, masked, level);
                }
            }
        }
    });
}

fn push_output_line(buf: &Arc<Mutex<VecDeque<OutputLine>>>, text: String, level: LogLevel) {
    if let Ok(mut q) = buf.lock() {
        if q.len() >= MAX_LOG_LINES {
            q.pop_front();
        }
        q.push_back(OutputLine {
            timestamp: now_hms(),
            text,
            level,
        });
    }
}

pub fn now_hms() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

pub fn format_duration_secs(secs: u64) -> String {
    let mins = secs / 60;
    let hours = mins / 60;
    let days = hours / 24;
    if days > 0 {
        format!("{days}d {}h", hours % 24)
    } else if hours > 0 {
        format!("{hours}h {}m", mins % 60)
    } else if mins > 0 {
        format!("{mins}m {}s", secs % 60)
    } else {
        format!("{secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BotStore;
    use tempfile::tempdir;

    #[test]
    fn masks_secrets_and_strips_ansi() {
        let raw = "\x1b[32mCloning https://secret_tok@github.com/org/repo\x1b[0m";
        let masked = mask_secrets(raw, &["secret_tok".to_string()]);
        assert_eq!(masked, "Cloning https://***@github.com/org/repo");
    }

    #[test]
    fn backup_and_envshow_work_locally() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("bot.db"), b"sqlite-bytes").unwrap();
        fs::write(
            dir.path().join(".env"),
            "DISCORD_TOKEN=supersecret\nGUILD_ID=12345\n# comment\n",
        )
        .unwrap();

        let mut store = BotStore::default();
        store
            .add_local(
                "Test Bot",
                &dir.path().to_string_lossy(),
                "",
                LocalRuntime::Auto,
                "",
                "",
                "",
                "",
            )
            .unwrap();
        let bot = store.bots[0].clone();

        let mut lines = Vec::new();
        let code = run_local_action(
            &bot,
            "envshow",
            "",
            &[],
            Arc::new(AtomicBool::new(false)),
            |l, _| lines.push(l),
        );
        assert_eq!(code, 0);
        assert!(lines.iter().any(|l| l == "DISCORD_TOKEN=***"));
        assert!(!lines.iter().any(|l| l.contains("supersecret")));

        let mut blines = Vec::new();
        let bcode = run_local_action(
            &bot,
            "backup",
            "",
            &[],
            Arc::new(AtomicBool::new(false)),
            |l, _| blines.push(l),
        );
        assert_eq!(bcode, 0);
        let backups: Vec<_> = fs::read_dir(dir.path().join("backups"))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(backups.len(), 1);
    }

    #[test]
    fn local_bot_manager_starts_and_stops_cleanly() {
        let dir = tempdir().unwrap();
        let mut store = BotStore::default();
        let id = store
            .add_local(
                "Echo Bot",
                &dir.path().to_string_lossy(),
                "",
                LocalRuntime::Custom,
                "powershell.exe",
                "-NoProfile -Command \"Write-Output 'BOT_READY'; Start-Sleep -Seconds 30\"",
                "",
                "",
            )
            .unwrap();
        let bot = store.bots[0].clone();

        let mut mgr = LocalBotManager::new();
        mgr.start(&bot, &[]).unwrap();
        assert!(mgr.is_running(&id));
        thread::sleep(std::time::Duration::from_millis(400));
        mgr.poll_all();
        assert!(mgr.is_running(&id));

        mgr.stop(&id).unwrap();
        assert!(!mgr.is_running(&id));
    }
}
