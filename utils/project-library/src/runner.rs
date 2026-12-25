use crate::model::{AppEntry, LaunchMode, LaunchProfile};
use crate::win_job::{JobHandle, create_kill_on_close_job};
use anyhow::{Context, Result};
use chrono::Local;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

const MAX_LOG_LINES: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub timestamp: String,
    pub stream: LogStream,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessStatus {
    Idle,
    Running {
        pid: u32,
        started_at: String,
        profile_name: String,
    },
    Exited {
        code: Option<i32>,
        finished_at: String,
    },
    Failed(String),
}

impl Default for ProcessStatus {
    fn default() -> Self {
        Self::Idle
    }
}

#[derive(Debug, Default)]
pub struct AppRuntimeView {
    pub status: ProcessStatus,
    pub logs: VecDeque<LogLine>,
}

struct ManagedProcess {
    child: Child,
    job: Option<JobHandle>,
    profile_name: String,
    started_at: String,
}

pub struct ProcessManager {
    active: HashMap<String, ManagedProcess>,
    buffers: HashMap<String, Arc<Mutex<VecDeque<LogLine>>>>,
    statuses: HashMap<String, ProcessStatus>,
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            active: HashMap::new(),
            buffers: HashMap::new(),
            statuses: HashMap::new(),
        }
    }

    pub fn is_running(&self, app_id: &str) -> bool {
        self.active.contains_key(app_id)
    }

    pub fn running_count(&self) -> usize {
        self.active.len()
    }

    pub fn status(&self, app_id: &str) -> ProcessStatus {
        self.statuses.get(app_id).cloned().unwrap_or_default()
    }

    pub fn copy_logs(&self, app_id: &str) -> Vec<LogLine> {
        self.buffers
            .get(app_id)
            .and_then(|b| b.lock().ok().map(|q| q.iter().cloned().collect()))
            .unwrap_or_default()
    }

    pub fn clear_logs(&mut self, app_id: &str) {
        if let Some(buf) = self.buffers.get(app_id)
            && let Ok(mut q) = buf.lock()
        {
            q.clear();
        }
    }

    pub fn push_system_log(&mut self, app_id: &str, text: impl Into<String>) {
        let buf = self.ensure_buffer(app_id);
        push_line(&buf, LogStream::System, text.into());
    }

    /// Polls active child processes, updating statuses when any process exits.
    pub fn poll_all(&mut self) -> bool {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        let mut any_changed = false;

        for id in ids {
            let exited = if let Some(proc) = self.active.get_mut(&id) {
                match proc.child.try_wait() {
                    Ok(Some(status)) => Some(Ok(status.code())),
                    Ok(None) => None,
                    Err(e) => Some(Err(e.to_string())),
                }
            } else {
                None
            };

            if let Some(res) = exited {
                any_changed = true;
                let proc = self.active.remove(&id);
                drop(proc);
                let finished_at = now_hms();
                match res {
                    Ok(code) => {
                        self.push_system_log(
                            &id,
                            format!("[launcher] Process exited (code: {:?})", code),
                        );
                        self.statuses.insert(
                            id,
                            ProcessStatus::Exited {
                                code,
                                finished_at,
                            },
                        );
                    }
                    Err(err) => {
                        self.push_system_log(&id, format!("[launcher] Wait error: {err}"));
                        self.statuses.insert(id, ProcessStatus::Failed(err));
                    }
                }
            }
        }

        any_changed
    }

    pub fn launch(&mut self, app: &AppEntry, profile_idx: usize, root_dir: &Path) -> Result<()> {
        let profile = app
            .profiles
            .get(profile_idx)
            .or_else(|| app.active_profile())
            .cloned()
            .context("App has no launch profiles")?;

        let app_dir = app.resolve_dir(root_dir);
        if !app_dir.is_dir() {
            anyhow::bail!("Project directory does not exist: {}", app_dir.display());
        }

        if profile.mode == LaunchMode::OpenFolder {
            open_folder(&app_dir)?;
            self.push_system_log(
                &app.id,
                format!("[launcher] Opened folder {}", app_dir.display()),
            );
            return Ok(());
        }

        if self.is_running(&app.id) {
            anyhow::bail!("'{}' is already running", app.name);
        }

        let cwd = app.resolve_cwd(root_dir, &profile);
        if !cwd.is_dir() {
            anyhow::bail!("Working directory does not exist: {}", cwd.display());
        }

        let resolved_cmd = resolve_command(&profile.command, &cwd, &app_dir);
        let buf = self.ensure_buffer(&app.id);
        push_line(
            &buf,
            LogStream::System,
            format!(
                "[launcher] Starting '{}' ({}) in {}",
                profile.name,
                format_cmdline(&resolved_cmd, &profile.args),
                cwd.display()
            ),
        );

        let mut cmd = Command::new(&resolved_cmd);
        cmd.args(&profile.args).current_dir(&cwd);
        for (k, v) in &profile.env {
            cmd.env(k, v);
        }

        match profile.mode {
            LaunchMode::Console => {
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            LaunchMode::GuiWindow => {
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
            }
            LaunchMode::OpenFolder => unreachable!(),
        }

        let mut child = cmd.spawn().with_context(|| {
            format!(
                "Failed to spawn '{}' in {}",
                resolved_cmd,
                cwd.display()
            )
        })?;
        let pid = child.id();

        let job = match create_kill_on_close_job() {
            Ok(j) => {
                #[cfg(windows)]
                if let Err(e) = j.assign_process(child.as_raw_handle()) {
                    push_line(
                        &buf,
                        LogStream::System,
                        format!("[launcher] Warning: Job assignment failed: {e}"),
                    );
                }
                Some(j)
            }
            Err(e) => {
                push_line(
                    &buf,
                    LogStream::System,
                    format!("[launcher] Warning: CreateJobObject failed: {e}"),
                );
                None
            }
        };

        if let Some(stdout) = child.stdout.take() {
            spawn_pipe_reader(stdout, buf.clone(), LogStream::Stdout);
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_pipe_reader(stderr, buf.clone(), LogStream::Stderr);
        }

        let started_at = now_hms();
        self.statuses.insert(
            app.id.clone(),
            ProcessStatus::Running {
                pid,
                started_at: started_at.clone(),
                profile_name: profile.name.clone(),
            },
        );
        self.active.insert(
            app.id.clone(),
            ManagedProcess {
                child,
                job,
                profile_name: profile.name,
                started_at,
            },
        );

        Ok(())
    }

    pub fn stop(&mut self, app_id: &str) -> Result<()> {
        let Some(mut proc) = self.active.remove(app_id) else {
            return Ok(());
        };
        self.push_system_log(
            app_id,
            format!("[launcher] Stopping '{}'...", proc.profile_name),
        );
        if let Some(job) = &proc.job {
            let _ = job.terminate(1);
        }
        let _ = proc.child.kill();
        let _ = proc.child.wait();
        self.statuses.insert(
            app_id.to_string(),
            ProcessStatus::Exited {
                code: Some(1),
                finished_at: now_hms(),
            },
        );
        self.push_system_log(app_id, "[launcher] Process stopped.");
        Ok(())
    }

    pub fn stop_all(&mut self) {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    pub fn running_profile_name(&self, app_id: &str) -> Option<&str> {
        self.active.get(app_id).map(|p| p.profile_name.as_str())
    }

    pub fn started_at(&self, app_id: &str) -> Option<&str> {
        self.active.get(app_id).map(|p| p.started_at.as_str())
    }

    fn ensure_buffer(&mut self, app_id: &str) -> Arc<Mutex<VecDeque<LogLine>>> {
        self.buffers
            .entry(app_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(VecDeque::with_capacity(512))))
            .clone()
    }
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

pub fn open_url_in_browser(url: &str, browser_exe: &str) -> Result<()> {
    let browser_path = Path::new(browser_exe);
    if !browser_exe.trim().is_empty() && browser_path.is_file() {
        Command::new(browser_path)
            .arg(url)
            .spawn()
            .with_context(|| format!("Failed to launch browser {} for {}", browser_exe, url))?;
    } else {
        Command::new("cmd.exe")
            .args(["/c", "start", "", url])
            .spawn()
            .with_context(|| format!("Failed to open URL {}", url))?;
    }
    Ok(())
}

pub fn profile_summary(profile: &LaunchProfile) -> String {
    if profile.mode == LaunchMode::OpenFolder {
        return "Opens project folder in Windows Explorer".to_string();
    }
    format_cmdline(&profile.command, &profile.args)
}

fn resolve_command(command: &str, cwd: &Path, app_dir: &Path) -> String {
    let p = Path::new(command);
    if p.is_absolute() || (!command.contains('\\') && !command.contains('/')) {
        return command.to_string();
    }
    let from_cwd = cwd.join(p);
    if from_cwd.exists() {
        return from_cwd.to_string_lossy().to_string();
    }
    let from_app = app_dir.join(p);
    if from_app.exists() {
        return from_app.to_string_lossy().to_string();
    }
    command.to_string()
}

fn format_cmdline(cmd: &str, args: &[String]) -> String {
    if args.is_empty() {
        cmd.to_string()
    } else {
        format!("{cmd} {}", args.join(" "))
    }
}

fn spawn_pipe_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    buf: Arc<Mutex<VecDeque<LogLine>>>,
    stream: LogStream,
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
                    push_line(&buf, stream, text);
                }
            }
        }
    });
}

fn push_line(buf: &Arc<Mutex<VecDeque<LogLine>>>, stream: LogStream, text: String) {
    if let Ok(mut q) = buf.lock() {
        if q.len() >= MAX_LOG_LINES {
            q.pop_front();
        }
        q.push_back(LogLine {
            timestamp: now_hms(),
            stream,
            text,
        });
    }
}

fn now_hms() -> String {
    Local::now().format("%H:%M:%S").to_string()
}
