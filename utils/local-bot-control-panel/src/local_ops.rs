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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalBotStatus {
    Stopped,
    Running {
        pid: u32,
        started_at_display: String,
        restarts: u32,
        mem_bytes: Option<u64>,
    },
    Exited {
        code: Option<i32>,
        finished_at: String,
        restarts: u32,
    },
    Failed(String),
}

impl Default for LocalBotStatus {
    fn default() -> Self {
        Self::Stopped
    }
}

struct ManagedLocalBot {
    child: Child,
    job: Option<JobHandle>,
    started_instant: Instant,
    started_at_display: String,
    restarts: u32,
}

pub struct LocalBotManager {
    active: HashMap<String, ManagedLocalBot>,
    statuses: HashMap<String, LocalBotStatus>,
    restart_counts: HashMap<String, u32>,
    buffers: HashMap<String, Arc<Mutex<VecDeque<OutputLine>>>>,
}

impl Default for LocalBotManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalBotManager {
    pub fn new() -> Self {
        Self {
            active: HashMap::new(),
            statuses: HashMap::new(),
            restart_counts: HashMap::new(),
            buffers: HashMap::new(),
        }
    }

    pub fn is_running(&self, bot_id: &str) -> bool {
        self.active.contains_key(bot_id)
    }

    pub fn running_count(&self) -> usize {
        self.active.len()
    }

    pub fn uptime_secs(&self, bot_id: &str) -> Option<u64> {
        self.active
            .get(bot_id)
            .map(|p| p.started_instant.elapsed().as_secs())
    }

    pub fn status(&self, bot_id: &str) -> LocalBotStatus {
        self.statuses.get(bot_id).cloned().unwrap_or_default()
    }

    pub fn copy_logs(&self, bot_id: &str) -> Vec<OutputLine> {
        self.buffers
            .get(bot_id)
            .and_then(|b| b.lock().ok().map(|q| q.iter().cloned().collect()))
            .unwrap_or_default()
    }

    pub fn clear_logs(&mut self, bot_id: &str) {
        if let Some(buf) = self.buffers.get(bot_id)
            && let Ok(mut q) = buf.lock()
        {
            q.clear();
        }
    }

    pub fn push_log(&mut self, bot_id: &str, text: impl Into<String>, level: LogLevel) {
        let buf = self.ensure_buffer(bot_id);
        push_output_line(&buf, text.into(), level);
    }

    pub fn poll_all(&mut self) -> bool {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        let mut changed = false;

        for id in ids {
            let mut exited = None;
            let mut pid_mem = None;

            if let Some(proc) = self.active.get_mut(&id) {
                match proc.child.try_wait() {
                    Ok(Some(st)) => exited = Some(Ok(st.code())),
                    Ok(None) => {
                        let pid = proc.child.id();
                        pid_mem = Some((
                            pid,
                            proc.started_at_display.clone(),
                            proc.restarts,
                            process_memory_bytes(pid),
                        ));
                    }
                    Err(e) => exited = Some(Err(e.to_string())),
                }
            }

            if let Some((pid, started_at_display, restarts, mem_bytes)) = pid_mem {
                self.statuses.insert(
                    id.clone(),
                    LocalBotStatus::Running {
                        pid,
                        started_at_display,
                        restarts,
                        mem_bytes,
                    },
                );
            }

            if let Some(res) = exited {
                changed = true;
                let proc = self.active.remove(&id);
                let restarts = proc.as_ref().map(|p| p.restarts).unwrap_or(0);
                drop(proc);
                let finished_at = now_hms();
                match res {
                    Ok(code) => {
                        self.push_log(
                            &id,
                            format!("[local] Bot process exited (code: {:?})", code),
                            if code == Some(0) {
                                LogLevel::Normal
                            } else {
                                LogLevel::Warn
                            },
                        );
                        self.statuses.insert(
                            id,
                            LocalBotStatus::Exited {
                                code,
                                finished_at,
                                restarts,
                            },
                        );
                    }
                    Err(e) => {
                        self.push_log(&id, format!("[local] Wait error: {e}"), LogLevel::Error);
                        self.statuses.insert(id, LocalBotStatus::Failed(e));
                    }
                }
            }
        }
        changed
    }

    pub fn start(&mut self, bot: &BotProfile, masks: &[String]) -> Result<()> {
        if bot.target != BotTarget::LocalWindows {
            bail!(
                "'{}' is configured as a remote Oracle bot, not local.",
                bot.name
            );
        }
        if self.is_running(&bot.id) {
            bail!("'{}' is already running.", bot.name);
        }
        let dir = bot.resolved_local_dir();
        if !dir.is_dir() {
            bail!("Local bot folder does not exist: {}", dir.display());
        }

        let (cmd_str, args) = resolve_local_start_command(bot, &dir)?;
        let buf = self.ensure_buffer(&bot.id);
        push_output_line(
            &buf,
            format!(
                "▶ [{}] Starting local bot: {} {} (cwd: {})",
                bot.name,
                cmd_str,
                args.join(" "),
                dir.display()
            ),
            LogLevel::Header,
        );

        let mut cmd = Command::new(&cmd_str);
        cmd.args(&args)
            .current_dir(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut cmd);

        let mut child = cmd
            .spawn()
            .with_context(|| format!("Failed to spawn '{}' in {}", cmd_str, dir.display()))?;
        let pid = child.id();

        let job = match create_kill_on_close_job() {
            Ok(j) => {
                #[cfg(windows)]
                if let Err(e) = j.assign_process(child.as_raw_handle()) {
                    push_output_line(
                        &buf,
                        format!("[local] Warning: Job assignment failed: {e}"),
                        LogLevel::Warn,
                    );
                }
                Some(j)
            }
            Err(e) => {
                push_output_line(
                    &buf,
                    format!("[local] Warning: Job object creation failed: {e}"),
                    LogLevel::Warn,
                );
                None
            }
        };

        let mask_vec = masks.to_vec();
        if let Some(stdout) = child.stdout.take() {
            spawn_masked_reader(stdout, buf.clone(), mask_vec.clone(), false);
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_masked_reader(stderr, buf.clone(), mask_vec, true);
        }

        let restarts = *self.restart_counts.get(&bot.id).unwrap_or(&0);
        let started_at_display = now_hms();
        self.statuses.insert(
            bot.id.clone(),
            LocalBotStatus::Running {
                pid,
                started_at_display: started_at_display.clone(),
                restarts,
                mem_bytes: process_memory_bytes(pid),
            },
        );
        self.active.insert(
            bot.id.clone(),
            ManagedLocalBot {
                child,
                job,
                started_instant: Instant::now(),
                started_at_display,
                restarts,
            },
        );
        Ok(())
    }

    pub fn stop(&mut self, bot_id: &str) -> Result<()> {
        let Some(mut proc) = self.active.remove(bot_id) else {
            return Ok(());
        };
        self.push_log(
            bot_id,
            "[local] Stopping bot process tree...",
            LogLevel::Header,
        );
        if let Some(job) = &proc.job {
            let _ = job.terminate(1);
        }
        let _ = proc.child.kill();
        let _ = proc.child.wait();
        let restarts = proc.restarts;
        self.statuses.insert(
            bot_id.to_string(),
            LocalBotStatus::Exited {
                code: Some(1),
                finished_at: now_hms(),
                restarts,
            },
        );
        self.push_log(bot_id, "✔ Bot stopped.", LogLevel::Success);
        Ok(())
    }

    pub fn restart(&mut self, bot: &BotProfile, masks: &[String]) -> Result<()> {
        let was_running = self.is_running(&bot.id);
        if was_running {
            self.stop(&bot.id)?;
        }
        let count = self.restart_counts.entry(bot.id.clone()).or_insert(0);
        if was_running {
            *count += 1;
        }
        self.start(bot, masks)
    }

    pub fn stop_others(&mut self, keep_id: &str) {
        let ids: Vec<String> = self
            .active
            .keys()
            .filter(|id| id.as_str() != keep_id)
            .cloned()
            .collect();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    pub fn stop_all(&mut self) {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    fn ensure_buffer(&mut self, bot_id: &str) -> Arc<Mutex<VecDeque<OutputLine>>> {
        self.buffers
            .entry(bot_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(VecDeque::with_capacity(512))))
            .clone()
    }
}

/// Resolves the command and arguments used to launch a local Windows Discord bot.
pub fn resolve_local_start_command(bot: &BotProfile, dir: &Path) -> Result<(String, Vec<String>)> {
    if !bot.start_cmd.trim().is_empty() {
        let cmd = resolve_relative_executable(bot.start_cmd.trim(), dir);
        return Ok((cmd, split_shell_args(&bot.start_args)));
    }

    let detected_rt = match bot.runtime {
        LocalRuntime::Auto => detect_local_runtime(dir),
        other => other,
    };

    if !bot.entry_file.trim().is_empty() {
        let entry = bot.entry_file.trim().to_string();
        return match detected_rt {
            LocalRuntime::Ant => Ok(("ant".to_string(), vec![entry])),
            LocalRuntime::Python => Ok((find_python_exe(dir), vec![entry])),
            _ => Ok(("node".to_string(), vec![entry])),
        };
    }

    match detected_rt {
        LocalRuntime::Ant => {
            let script = pick_package_script(dir, &["start", "dev"]);
            if let Some(s) = script {
                Ok(("ant".to_string(), vec!["run".to_string(), s]))
            } else {
                bail!("No start/dev script in package.json; set Start Command or Entry File.");
            }
        }
        LocalRuntime::NodePnpm => {
            let script = pick_package_script(dir, &["start", "dev"]).unwrap_or("start".to_string());
            Ok(("pnpm.cmd".to_string(), vec!["run".to_string(), script]))
        }
        LocalRuntime::NodeNpm => {
            let script = pick_package_script(dir, &["start", "dev"]).unwrap_or("start".to_string());
            Ok(("npm.cmd".to_string(), vec!["run".to_string(), script]))
        }
        LocalRuntime::Python => {
            let py = find_python_exe(dir);
            for candidate in ["bot.py", "main.py", "app.py", "src/bot.py", "src/main.py"] {
                if dir.join(candidate).is_file() {
                    return Ok((py, vec![candidate.to_string()]));
                }
            }
            if dir.join("start.ps1").is_file() {
                return Ok((
                    "powershell.exe".to_string(),
                    vec![
                        "-NoProfile".into(),
                        "-ExecutionPolicy".into(),
                        "Bypass".into(),
                        "-File".into(),
                        "start.ps1".into(),
                    ],
                ));
            }
            bail!("Could not find Python entry script; set Start Command or Entry File.");
        }
        LocalRuntime::RustCargo => {
            Ok(("cargo".to_string(), vec!["run".into(), "--release".into()]))
        }
        LocalRuntime::Auto | LocalRuntime::Custom => {
            if dir.join("Start-Discord-Bot.cmd").is_file() {
                return Ok((
                    "cmd.exe".to_string(),
                    vec!["/c".into(), "Start-Discord-Bot.cmd".into()],
                ));
            }
            if dir.join("discord-bot").join("Cargo.toml").is_file() {
                return Ok((
                    "cargo".to_string(),
                    vec![
                        "run".into(),
                        "--release".into(),
                        "--manifest-path".into(),
                        "discord-bot/Cargo.toml".into(),
                    ],
                ));
            }
            if dir.join("start.ps1").is_file() {
                return Ok((
                    "powershell.exe".to_string(),
                    vec![
                        "-NoProfile".into(),
                        "-ExecutionPolicy".into(),
                        "Bypass".into(),
                        "-File".into(),
                        "start.ps1".into(),
                    ],
                ));
            }
            bail!("Could not auto-detect how to start this bot. Set Start Command in the sidebar.");
        }
    }
}

pub fn detect_local_runtime(dir: &Path) -> LocalRuntime {
    if dir.join("ant.lock").is_file() {
        LocalRuntime::Ant
    } else if dir.join("pnpm-lock.yaml").is_file() {
        LocalRuntime::NodePnpm
    } else if dir.join("package.json").is_file() {
        LocalRuntime::NodeNpm
    } else if dir.join("Cargo.toml").is_file() {
        LocalRuntime::RustCargo
    } else if dir.join("pyproject.toml").is_file()
        || dir.join("requirements.txt").is_file()
        || dir.join("bot.py").is_file()
        || dir.join("main.py").is_file()
    {
        LocalRuntime::Python
    } else {
        LocalRuntime::Custom
    }
}

fn find_python_exe(dir: &Path) -> String {
    let venv = dir.join(".venv").join("Scripts").join("python.exe");
    if venv.is_file() {
        return venv.to_string_lossy().to_string();
    }
    let venv2 = dir.join("venv").join("Scripts").join("python.exe");
    if venv2.is_file() {
        return venv2.to_string_lossy().to_string();
    }
    "python".to_string()
}

fn pick_package_script(dir: &Path, candidates: &[&str]) -> Option<String> {
    let raw = fs::read_to_string(dir.join("package.json")).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    let scripts = val.get("scripts")?.as_object()?;
    for c in candidates {
        if scripts.contains_key(*c) {
            return Some((*c).to_string());
        }
    }
    None
}

fn resolve_relative_executable(cmd: &str, dir: &Path) -> String {
    let p = Path::new(cmd);
    if p.is_absolute() || (!cmd.contains('\\') && !cmd.contains('/')) {
        return cmd.to_string();
    }
    let candidate = dir.join(p);
    if candidate.exists() {
        candidate.to_string_lossy().to_string()
    } else {
        cmd.to_string()
    }
}

/// Runs a local Windows bot action (deploy, git, slash command sync, backup, env keys, custom)
/// streaming output lines via `emit`. Returns process exit code (0 = success).
pub fn run_local_action(
    bot: &BotProfile,
    action: &str,
    custom_cmd: &str,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    mut emit: impl FnMut(String, LogLevel),
) -> i32 {
    let dir = bot.resolved_local_dir();

    match action {
        "envshow" => {
            let env_path = bot.resolved_local_env();
            if !env_path.is_file() {
                emit(
                    format!("✖ .env file not found at {}", env_path.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            match fs::read_to_string(&env_path) {
                Ok(content) => {
                    emit(
                        format!("• Keys in {}:", env_path.display()),
                        LogLevel::Header,
                    );
                    for line in content.lines() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() || trimmed.starts_with('#') {
                            emit(line.to_string(), LogLevel::Normal);
                        } else if let Some((k, _)) = line.split_once('=') {
                            emit(format!("{k}=***"), LogLevel::Normal);
                        } else {
                            emit(line.to_string(), LogLevel::Normal);
                        }
                    }
                    emit("✔ Done".to_string(), LogLevel::Success);
                    0
                }
                Err(e) => {
                    emit(format!("✖ Could not read .env: {e}"), LogLevel::Error);
                    1
                }
            }
        }
        "backup" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            let backup_dir = dir.join("backups");
            if let Err(e) = fs::create_dir_all(&backup_dir) {
                emit(
                    format!("✖ Could not create backups folder: {e}"),
                    LogLevel::Error,
                );
                return 1;
            }
            let ts = Local::now().format("%Y%m%d-%H%M%S").to_string();
            let mut copied = 0usize;
            if let Ok(rd) = fs::read_dir(&dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if !p.is_file() {
                        continue;
                    }
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if matches!(ext.as_str(), "db" | "sqlite" | "sqlite3") {
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("data");
                        let dest = backup_dir.join(format!("{stem}-{ts}.{ext}"));
                        match fs::copy(&p, &dest) {
                            Ok(bytes) => {
                                emit(
                                    format!("• Saved {} ({} bytes)", dest.display(), bytes),
                                    LogLevel::Success,
                                );
                                copied += 1;
                            }
                            Err(e) => {
                                emit(
                                    format!("✖ Failed copying {}: {e}", p.display()),
                                    LogLevel::Error,
                                );
                                return 1;
                            }
                        }
                    }
                }
            }
            if copied == 0 {
                emit(
                    "⚠ No top-level *.db / *.sqlite files found in bot folder.".to_string(),
                    LogLevel::Warn,
                );
            }
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "sysinfo" => {
            emit("• Local Windows Host Info:".to_string(), LogLevel::Header);
            if let Some((used, total)) = host_memory_mb() {
                emit(format!("RAM: {used} / {total} MB"), LogLevel::Normal);
            }
            for (tool, arg) in [
                ("git", "--version"),
                ("ant", "--version"),
                ("node", "-v"),
                ("npm.cmd", "-v"),
                ("python", "--version"),
                ("cargo", "--version"),
            ] {
                let ver = Command::new(tool)
                    .arg(arg)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| {
                        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                        if s.is_empty() {
                            String::from_utf8_lossy(&o.stderr).trim().to_string()
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| "not installed".to_string());
                emit(format!("{tool}: {ver}"), LogLevel::Normal);
            }
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "prepare" => {
            if bot.local_dir.trim().is_empty() {
                emit(
                    "✖ Set the local bot folder in the sidebar first.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            if !bot.repo.is_empty() && !dir.join(".git").exists() {
                if dir.is_dir() && dir.read_dir().ok().and_then(|mut r| r.next()).is_some() {
                    emit(
                        "✖ Folder already contains files. Use Clone / Update Repo or pick an empty folder."
                            .to_string(),
                        LogLevel::Error,
                    );
                    return 1;
                }
                if let Some(parent) = dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let code = run_streamed_cmd(
                    "git",
                    &[
                        "clone",
                        "-b",
                        &bot.branch,
                        &bot.repo,
                        &dir.to_string_lossy(),
                    ],
                    dir.parent().unwrap_or_else(|| Path::new(".")),
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if code != 0 {
                    emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
                    return code;
                }
            } else if let Err(e) = fs::create_dir_all(&dir) {
                emit(format!("✖ Could not create folder: {e}"), LogLevel::Error);
                return 1;
            }
            let env_path = bot.resolved_local_env();
            if !env_path.exists() {
                let example = dir.join(".env.example");
                let res = if example.is_file() {
                    fs::copy(&example, &env_path).map(|_| ())
                } else {
                    fs::write(
                        &env_path,
                        "# Add the environment variables required by this bot.\n",
                    )
                };
                if let Err(e) = res {
                    emit(format!("✖ Could not create .env: {e}"), LogLevel::Error);
                    return 1;
                }
                emit(
                    format!(
                        "• Created {}; fill in bot credentials before starting.",
                        env_path.display()
                    ),
                    LogLevel::Normal,
                );
            }
            let _ = fs::create_dir_all(dir.join("backups"));
            emit(
                format!("✔ Bot folder ready: {}", dir.display()),
                LogLevel::Success,
            );
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "gitstatus" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            let c1 = run_streamed_cmd(
                "git",
                &["remote", "-v"],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let c2 = run_streamed_cmd(
                "git",
                &["status", "-sb"],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let c3 = run_streamed_cmd(
                "git",
                &["log", "-5", "--format=%h %ar %s"],
                &dir,
                masks,
                cancel,
                &mut emit,
            );
            let code = if c1 != 0 {
                c1
            } else if c2 != 0 {
                c2
            } else {
                c3
            };
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "clone" => {
            if bot.repo.is_empty() {
                emit(
                    "✖ Set Repository URL in the sidebar first.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            let code = if dir.join(".git").exists() {
                emit(
                    "• Repo exists, fetching and fast-forwarding...".to_string(),
                    LogLevel::Normal,
                );
                let c1 = run_streamed_cmd(
                    "git",
                    &["fetch", "origin", &bot.branch],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if c1 != 0 {
                    c1
                } else {
                    let _ = run_streamed_cmd(
                        "git",
                        &["checkout", &bot.branch],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    );
                    run_streamed_cmd(
                        "git",
                        &["pull", "--ff-only", "origin", &bot.branch],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    )
                }
            } else {
                if let Some(parent) = dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                run_streamed_cmd(
                    "git",
                    &[
                        "clone",
                        "-b",
                        &bot.branch,
                        &bot.repo,
                        &dir.to_string_lossy(),
                    ],
                    dir.parent().unwrap_or_else(|| Path::new(".")),
                    masks,
                    cancel.clone(),
                    &mut emit,
                )
            };
            if code == 0 {
                let _ = run_streamed_cmd(
                    "git",
                    &["log", "-3", "--format=%h %ar %s"],
                    &dir,
                    masks,
                    cancel,
                    &mut emit,
                );
                emit("✔ Done".to_string(), LogLevel::Success);
            } else {
                emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
            }
            code
        }
        "resetrepo" => {
            if !dir.join(".git").exists() {
                emit(
                    "✖ No .git repository in local bot folder.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            let remote_ref = format!("origin/{}", bot.branch);
            let code = run_streamed_cmd(
                "git",
                &["fetch", "origin", &bot.branch],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let code = if code == 0 {
                run_streamed_cmd(
                    "git",
                    &["reset", "--hard", &remote_ref],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                )
            } else {
                code
            };
            let code = if code == 0 {
                run_streamed_cmd(
                    "git",
                    &[
                        "clean", "-fd", "-e", ".env", "-e", "*.db*", "-e", "backups/",
                    ],
                    &dir,
                    masks,
                    cancel,
                    &mut emit,
                )
            } else {
                code
            };
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "cmds" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            if bot.cmd_sync_cmd.trim().is_empty() {
                emit(
                    "⚠ No command sync script configured for this bot.".to_string(),
                    LogLevel::Warn,
                );
                emit("✔ Done".to_string(), LogLevel::Success);
                return 0;
            }
            let code = run_powershell_line(&bot.cmd_sync_cmd, &dir, masks, cancel, &mut emit);
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "deploy" | "redeploy" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            if action == "deploy" && dir.join(".git").exists() {
                emit("• Pulling latest branch...".to_string(), LogLevel::Header);
                let code = run_streamed_cmd(
                    "git",
                    &["pull", "--ff-only", "origin", &bot.branch],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if code != 0 {
                    emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
                    return code;
                }
            }

            let rt = if bot.runtime == LocalRuntime::Auto {
                detect_local_runtime(&dir)
            } else {
                bot.runtime
            };

            emit("• Installing dependencies...".to_string(), LogLevel::Header);
            let dep_code = match rt {
                LocalRuntime::Ant => {
                    run_streamed_cmd("ant", &["install"], &dir, masks, cancel.clone(), &mut emit)
                }
                LocalRuntime::NodePnpm => run_streamed_cmd(
                    "pnpm.cmd",
                    &["install"],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                ),
                LocalRuntime::NodeNpm if dir.join("package.json").is_file() => {
                    if dir.join("package-lock.json").is_file() {
                        run_streamed_cmd(
                            "npm.cmd",
                            &["ci", "--include=dev", "--no-audit", "--no-fund"],
                            &dir,
                            masks,
                            cancel.clone(),
                            &mut emit,
                        )
                    } else {
                        run_streamed_cmd(
                            "npm.cmd",
                            &["install", "--include=dev", "--no-audit", "--no-fund"],
                            &dir,
                            masks,
                            cancel.clone(),
                            &mut emit,
                        )
                    }
                }
                LocalRuntime::Python if dir.join("requirements.txt").is_file() => {
                    let py = find_python_exe(&dir);
                    run_streamed_cmd(
                        &py,
                        &["-m", "pip", "install", "-r", "requirements.txt"],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    )
                }
                _ => {
                    emit(
                        "• No package install step required for this runtime.".to_string(),
                        LogLevel::Normal,
                    );
                    0
                }
            };
            if dep_code != 0 {
                emit(format!("✖ Failed (exit {dep_code})"), LogLevel::Error);
                return dep_code;
            }

            if !bot.build_cmd.trim().is_empty() {
                emit("• Building...".to_string(), LogLevel::Header);
                let b_code =
                    run_powershell_line(&bot.build_cmd, &dir, masks, cancel.clone(), &mut emit);
                if b_code != 0 {
                    emit(format!("✖ Failed (exit {b_code})"), LogLevel::Error);
                    return b_code;
                }
            }

            if !bot.cmd_sync_cmd.trim().is_empty() {
                emit("• Syncing slash commands...".to_string(), LogLevel::Header);
                let s_code = run_powershell_line(&bot.cmd_sync_cmd, &dir, masks, cancel, &mut emit);
                if s_code != 0 {
                    emit(format!("✖ Failed (exit {s_code})"), LogLevel::Error);
                    return s_code;
                }
            }

            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "custom" => {
            if custom_cmd.trim().is_empty() {
                emit("✖ Type a command first.".to_string(), LogLevel::Error);
                return 1;
            }
            let cwd = if dir.is_dir() {
                dir.as_path()
            } else {
                Path::new(".")
            };
            let code = run_powershell_line(custom_cmd, cwd, masks, cancel, &mut emit);
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        _ => {
            emit(
                format!("✖ Action '{action}' is not supported for Local Windows bots."),
                LogLevel::Error,
            );
            1
        }
    }
}

pub fn run_powershell_line(
    command_line: &str,
    cwd: &Path,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    emit: &mut impl FnMut(String, LogLevel),
) -> i32 {
    run_streamed_cmd(
        "powershell.exe",
        &["-NoProfile", "-Command", command_line],
        cwd,
        masks,
        cancel,
        emit,
    )
}

pub fn run_streamed_cmd(
    program: &str,
    args: &[&str],
    cwd: &Path,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    emit: &mut impl FnMut(String, LogLevel),
) -> i32 {
    if cancel.load(Ordering::Relaxed) {
        emit("■ Cancelled".to_string(), LogLevel::Warn);
        return 1;
    }

    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            emit(format!("✖ Failed to run '{program}': {e}"), LogLevel::Error);
            return 1;
        }
    };

    let job = create_kill_on_close_job().ok();
    #[cfg(windows)]
    if let Some(ref j) = job {
        let _ = j.assign_process(child.as_raw_handle());
    }

    let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
    if let Some(out) = child.stdout.take() {
        let tx_o = tx.clone();
        let m = masks.to_vec();
        thread::spawn(move || read_pipe_to_channel(out, tx_o, m, false));
    }
    if let Some(err) = child.stderr.take() {
        let tx_e = tx.clone();
        let m = masks.to_vec();
        thread::spawn(move || read_pipe_to_channel(err, tx_e, m, true));
    }
    drop(tx);

    loop {
        while let Ok((line, is_err)) = rx.try_recv() {
            let level = classify_line(&line, is_err);
            emit(line, level);
        }
        if cancel.load(Ordering::Relaxed) {
            if let Some(ref j) = job {
                let _ = j.terminate(1);
            }
            let _ = child.kill();
            let _ = child.wait();
            emit("■ Cancelled".to_string(), LogLevel::Warn);
            return 1;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                while let Ok((line, is_err)) = rx.recv() {
                    let level = classify_line(&line, is_err);
                    emit(line, level);
                }
                return status.code().unwrap_or(1);
            }
            Ok(None) => thread::sleep(std::time::Duration::from_millis(30)),
            Err(e) => {
                emit(format!("✖ Process wait failed: {e}"), LogLevel::Error);
                return 1;
            }
        }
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

fn read_pipe_to_channel<R: std::io::Read>(
    reader: R,
    tx: std::sync::mpsc::Sender<(String, bool)>,
    masks: Vec<String>,
    is_err: bool,
) {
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
                if tx.send((masked, is_err)).is_err() {
                    break;
                }
            }
        }
    }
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
