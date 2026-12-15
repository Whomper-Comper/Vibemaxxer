use crate::model::{CheckKind, CheckOutcome, CheckSpec, CheckStatus, StackKind};
use crate::safety::forbidden_exe_builder_reason;
use crate::win_job::create_kill_on_close_job;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_CAPTURE_LINES: usize = 2_000;
pub const DEFAULT_MAX_TAIL_LINES: usize = 25;
pub const DEFAULT_MAX_TAIL_BYTES: usize = 2_048;

#[derive(Debug, Clone, Copy)]
pub struct RunOptions {
    pub verbose: bool,
    pub strict: bool,
    pub fail_fast: bool,
    pub max_tail_lines: usize,
    pub max_tail_bytes: usize,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            verbose: false,
            strict: false,
            fail_fast: false,
            max_tail_lines: DEFAULT_MAX_TAIL_LINES,
            max_tail_bytes: DEFAULT_MAX_TAIL_BYTES,
        }
    }
}

pub fn execute_checks(specs: &[CheckSpec], opts: RunOptions) -> Vec<CheckOutcome> {
    let mut outcomes = Vec::with_capacity(specs.len());
    for spec in specs {
        let outcome = execute_single_check(spec, opts);
        let hard_failed = matches!(outcome.status, CheckStatus::Fail | CheckStatus::TimedOut)
            || (opts.strict && outcome.status == CheckStatus::Warn);
        outcomes.push(outcome);
        if opts.fail_fast && hard_failed {
            break;
        }
    }
    outcomes
}

pub fn execute_single_check(spec: &CheckSpec, opts: RunOptions) -> CheckOutcome {
    let started = Instant::now();

    if let Some(reason) = &spec.skip_reason {
        return CheckOutcome {
            id: spec.id.clone(),
            name: spec.name.clone(),
            target: spec.target_rel.clone(),
            stack: spec.stack,
            kind: spec.kind,
            status: CheckStatus::Skipped,
            exit_code: None,
            duration_ms: 0,
            summary: reason.clone(),
            output_tail: Vec::new(),
        };
    }

    // Hard Rule 3 enforcement immediately before spawn (even for custom commands)
    if let Some(reason) = forbidden_exe_builder_reason(&spec.program, &spec.args) {
        return CheckOutcome {
            id: spec.id.clone(),
            name: spec.name.clone(),
            target: spec.target_rel.clone(),
            stack: spec.stack,
            kind: spec.kind,
            status: CheckStatus::Fail,
            exit_code: Some(126),
            duration_ms: 0,
            summary: reason,
            output_tail: Vec::new(),
        };
    }

    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return CheckOutcome {
                id: spec.id.clone(),
                name: spec.name.clone(),
                target: spec.target_rel.clone(),
                stack: spec.stack,
                kind: spec.kind,
                status: CheckStatus::Fail,
                exit_code: None,
                duration_ms: started.elapsed().as_millis() as u64,
                summary: format!("Failed to spawn `{}`: {e}", spec.program),
                output_tail: Vec::new(),
            };
        }
    };

    let job = create_kill_on_close_job().ok();
    #[cfg(windows)]
    if let Some(ref j) = job {
        let _ = j.assign_process(child.as_raw_handle());
    }

    let lines = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(256)));
    let t_out = child
        .stdout
        .take()
        .map(|out| spawn_reader(out, Arc::clone(&lines)));
    let t_err = child
        .stderr
        .take()
        .map(|err| spawn_reader(err, Arc::clone(&lines)));

    let timeout = Duration::from_secs(spec.timeout_secs.max(1));
    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code(),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    timed_out = true;
                    if let Some(ref j) = job {
                        let _ = j.terminate(124);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    break Some(124);
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                if let Some(ref j) = job {
                    let _ = j.terminate(1);
                }
                let _ = child.kill();
                break None;
            }
        }
    };

    // Ensure the Job Object cleans up any stray grandchildren when the command finishes.
    drop(job);

    if timed_out {
        // Give pipe readers a brief grace window without risking an indefinite block
        // if an external descendant somehow kept a stdout/stderr handle open.
        thread::sleep(Duration::from_millis(150));
    } else {
        if let Some(t) = t_out {
            let _ = t.join();
        }
        if let Some(t) = t_err {
            let _ = t.join();
        }
    }

    let all_lines: Vec<String> = lines
        .lock()
        .map(|q| q.iter().cloned().collect())
        .unwrap_or_default();
    let duration_ms = started.elapsed().as_millis() as u64;

    let (status, summary) = classify_outcome(spec, timed_out, exit_code, &all_lines, opts.strict);

    let keep_tail = opts.verbose || status != CheckStatus::Pass;
    let output_tail = if keep_tail {
        compact_tail(&all_lines, opts.max_tail_lines, opts.max_tail_bytes)
    } else {
        Vec::new()
    };

    CheckOutcome {
        id: spec.id.clone(),
        name: spec.name.clone(),
        target: spec.target_rel.clone(),
        stack: spec.stack,
        kind: spec.kind,
        status,
        exit_code,
        duration_ms,
        summary,
        output_tail,
    }
}

fn spawn_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    buf: Arc<Mutex<VecDeque<String>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut br = BufReader::new(reader);
        let mut raw = Vec::with_capacity(256);
        loop {
            raw.clear();
            match br.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&raw)
                        .trim_end_matches(['\r', '\n'])
                        .to_string();
                    let cleaned = strip_ansi(&line);
                    if let Ok(mut q) = buf.lock() {
                        if q.len() >= MAX_CAPTURE_LINES {
                            q.pop_front();
                        }
                        q.push_back(cleaned);
                    }
                }
            }
        }
    })
}

fn classify_outcome(
    spec: &CheckSpec,
    timed_out: bool,
    exit_code: Option<i32>,
    lines: &[String],
    strict: bool,
) -> (CheckStatus, String) {
    if timed_out {
        return (
            CheckStatus::TimedOut,
            format!(
                "Timed out after {}s (process tree terminated)",
                spec.timeout_secs
            ),
        );
    }

    let ok = exit_code == Some(0);
    if !ok {
        let status = if spec.warn_only && !strict {
            CheckStatus::Warn
        } else {
            CheckStatus::Fail
        };
        let summary = summarize_output(spec, lines, false)
            .unwrap_or_else(|| format!("exited with code {:?}", exit_code));
        return (status, summary);
    }

    // Non-strict clippy / lint can exit 0 while still emitting warnings
    if spec.stack == StackKind::Rust && spec.kind == CheckKind::Lint {
        let warn_count = count_rust_warnings(lines);
        if warn_count > 0 {
            return (
                CheckStatus::Warn,
                format!("{warn_count} compiler/clippy warning(s)"),
            );
        }
    }

    let summary = summarize_output(spec, lines, true).unwrap_or_else(|| "ok".to_string());
    (CheckStatus::Pass, summary)
}

fn count_rust_warnings(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("warning:") && !t.contains("generated")
        })
        .count()
}

fn summarize_output(spec: &CheckSpec, lines: &[String], passed: bool) -> Option<String> {
    if !passed && spec.kind == CheckKind::Format {
        return Some("formatting diff found (run cargo fmt)".to_string());
    }

    if spec.stack == StackKind::Rust && spec.kind == CheckKind::Test {
        let mut total_passed = 0usize;
        let mut total_failed = 0usize;
        let mut total_ignored = 0usize;
        let mut saw = false;
        for l in lines {
            if let Some(rest) = l.trim().strip_prefix("test result:") {
                saw = true;
                total_passed += extract_count_before(rest, "passed");
                total_failed += extract_count_before(rest, "failed");
                total_ignored += extract_count_before(rest, "ignored");
            }
        }
        if saw {
            return Some(if total_ignored > 0 {
                format!("{total_passed} passed, {total_failed} failed, {total_ignored} ignored")
            } else {
                format!("{total_passed} passed, {total_failed} failed")
            });
        }
    }

    if !passed {
        for l in lines.iter().rev() {
            let t = l.trim();
            if t.starts_with("error:") || t.starts_with("error[") || t.contains("FAILED") {
                return Some(truncate_chars(t, 140));
            }
        }
    }

    for l in lines.iter().rev() {
        let t = l.trim();
        if !t.is_empty() {
            return Some(truncate_chars(t, 120));
        }
    }
    None
}

fn extract_count_before(text: &str, keyword: &str) -> usize {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for pair in tokens.windows(2) {
        if pair[1].trim_end_matches([';', ',', '.']) == keyword
            && let Ok(n) = pair[0].parse::<usize>()
        {
            return n;
        }
    }
    0
}

pub fn compact_tail(lines: &[String], max_lines: usize, max_bytes: usize) -> Vec<String> {
    if max_lines == 0 || max_bytes == 0 {
        return Vec::new();
    }
    let non_empty: Vec<&String> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
    let mut picked = Vec::new();
    let mut used_bytes = 0usize;

    for line in non_empty.iter().rev() {
        if picked.len() >= max_lines {
            break;
        }
        let clipped = truncate_chars(line, 240);
        if used_bytes + clipped.len() + 1 > max_bytes && !picked.is_empty() {
            break;
        }
        used_bytes += clipped.len() + 1;
        picked.push(clipped);
    }
    picked.reverse();
    picked
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for nc in chars.by_ref() {
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}
