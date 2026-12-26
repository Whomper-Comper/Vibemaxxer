//! Starts, watches and stops the local bots.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LocalBotStatus {
    #[default]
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

pub(super) struct ManagedLocalBot {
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
