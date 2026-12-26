//! Starts background work and applies its results.

use super::*;

impl BotPanelState {
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.local_mgr.poll_all();

        let mut received_any = false;
        while let Ok(ev) = self.bg_rx.try_recv() {
            received_any = true;
            match ev {
                BgEvent::ActionLine(text, level) => self.push_action_line(text, level),
                BgEvent::ActionDone {
                    code,
                    cancelled,
                    action,
                    bot_id,
                    restart_local_after,
                } => {
                    self.action_busy = false;
                    self.action_cancel = None;
                    if let Some(started) = self.activity_started.take() {
                        self.activity_elapsed_final = Some(started.elapsed().as_secs());
                    }
                    self.activity_state = if cancelled {
                        ActivityState::Cancelled
                    } else if code == 0 {
                        ActivityState::Success
                    } else {
                        ActivityState::Failed
                    };

                    if code == 0
                        && restart_local_after
                        && let Some(bot) = self.store.bots.iter().find(|b| b.id == bot_id).cloned()
                    {
                        let masks = self.store.server.mask_values();
                        if let Err(e) = self.local_mgr.restart(&bot, &masks) {
                            self.push_action_line(
                                format!("✖ Restart after deploy failed: {e}"),
                                LogLevel::Error,
                            );
                        } else {
                            self.push_action_line(
                                format!("✔ Restarted local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                    }

                    if matches!(
                        action.as_str(),
                        "start"
                            | "stop"
                            | "restart"
                            | "deploy"
                            | "redeploy"
                            | "solo"
                            | "code"
                            | "setup"
                    ) && self
                        .store
                        .active_bot()
                        .map(|b| b.target == BotTarget::RemoteOracle)
                        .unwrap_or(false)
                    {
                        self.trigger_remote_status();
                    }
                }
                BgEvent::RemoteStatus(snap) => {
                    self.remote_status_busy = false;
                    self.remote_status_checked_at = Some(now_hms());
                    self.remote_status = Some(snap);
                }
                BgEvent::ExplorerListed(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(listing) => {
                            let count = listing.entries.len();
                            self.exp_path = listing.path.clone();
                            self.exp_home = listing.home;
                            self.exp_entries = listing.entries;
                            self.exp_loaded_for = self.store.active_bot_id.clone();
                            self.exp_status = format!("Loaded {} ({count} items)", self.exp_path);
                            self.exp_status_err = false;
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                            self.push_action_line(format!("✖ Explorer: {e}"), LogLevel::Error);
                        }
                    }
                }
                BgEvent::ExplorerRead(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(file) => {
                            self.exp_status = format!(
                                "Opened {} ({})",
                                file.path,
                                explorer::format_bytes(file.size as u64)
                            );
                            self.exp_status_err = false;
                            self.exp_editor_buf = file.content.clone();
                            self.exp_open_file = Some(file);
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                        }
                    }
                }
                BgEvent::ExplorerSaved(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok((saved_path, size)) => {
                            if let Some(open) = &mut self.exp_open_file {
                                open.content = self.exp_editor_buf.clone();
                                open.size = size;
                            }
                            self.exp_status = format!(
                                "Saved {} ({})",
                                saved_path,
                                explorer::format_bytes(size as u64)
                            );
                            self.exp_status_err = false;
                            self.push_action_line(
                                format!("✔ Saved {saved_path}"),
                                LogLevel::Success,
                            );
                            self.trigger_explorer_list(self.exp_path.clone());
                        }
                        Err(e) => {
                            self.exp_status = e;
                            self.exp_status_err = true;
                        }
                    }
                }
                BgEvent::ExplorerMutated(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(msg) => {
                            self.exp_status = msg.clone();
                            self.exp_status_err = false;
                            self.push_action_line(format!("✔ {msg}"), LogLevel::Success);
                            self.trigger_explorer_list(self.exp_path.clone());
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                            self.push_action_line(format!("✖ Explorer: {e}"), LogLevel::Error);
                        }
                    }
                }
                BgEvent::RemoveCompleted { bot_id, res } => {
                    self.action_busy = false;
                    if let Some(started) = self.activity_started.take() {
                        self.activity_elapsed_final = Some(started.elapsed().as_secs());
                    }
                    match res {
                        Ok(out) => {
                            for l in out.lines() {
                                self.push_action_line(l.to_string(), LogLevel::Normal);
                            }
                            if let Err(e) = self.store.remove_profile(&bot_id) {
                                self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                                self.activity_state = ActivityState::Failed;
                            } else {
                                self.save_store();
                                self.remove_modal = None;
                                self.activity_state = ActivityState::Success;
                                self.push_action_line(
                                    "✔ Removed bot profile.".to_string(),
                                    LogLevel::Success,
                                );
                            }
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            if let Some(m) = &mut self.remove_modal {
                                m.error = Some(e.clone());
                            }
                            self.push_action_line(format!("✖ Remove failed: {e}"), LogLevel::Error);
                        }
                    }
                }
            }
        }

        // Auto-refresh remote Oracle status every 30s when a remote bot is selected and idle
        if self.auto_refresh_remote
            && !self.action_busy
            && !self.remote_status_busy
            && self.last_remote_poll.elapsed() >= Duration::from_secs(30)
            && !self.store.server.host.trim().is_empty()
            && self
                .store
                .active_bot()
                .map(|b| b.target == BotTarget::RemoteOracle)
                .unwrap_or(false)
        {
            self.trigger_remote_status();
        }

        if received_any || self.action_busy || self.local_mgr.running_count() > 0 {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        self.maybe_hot_reload_config();
    }

    pub(super) fn trigger_remote_status(&mut self) {
        if self.remote_status_busy || self.store.server.host.trim().is_empty() {
            return;
        }
        self.remote_status_busy = true;
        self.last_remote_poll = Instant::now();
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let snap = fetch_remote_status(&server);
            let _ = tx.send(BgEvent::RemoteStatus(snap));
        });
    }

    pub(super) fn trigger_action(&mut self, action: &str, label: &str) {
        if self.action_busy {
            return;
        }
        if self.config_dirty {
            self.save_store();
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            self.push_action_line("✖ Select or add a bot first.".to_string(), LogLevel::Error);
            return;
        };

        // Fast-path local lifecycle actions handled directly by LocalBotManager
        if bot.target == BotTarget::LocalWindows {
            let masks = self.store.server.mask_values();
            match action {
                "start" => {
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.start(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Start · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Started local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_label = format!("Start · {}", bot.name);
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                "stop" => {
                    let _ = self.local_mgr.stop(&bot.id);
                    self.activity_label = format!("Stop · {}", bot.name);
                    self.activity_state = ActivityState::Success;
                    self.push_action_line(
                        format!("✔ Stopped local bot '{}'", bot.name),
                        LogLevel::Success,
                    );
                    return;
                }
                "restart" => {
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.restart(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Restart · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Restarted local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                "solo" => {
                    self.local_mgr.stop_others(&bot.id);
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.restart(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Solo Start · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Stopped other local bots and started '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        // Background streamed action (local deploy/git/custom OR any remote Oracle SSH action)
        let cancel = Arc::new(AtomicBool::new(false));
        self.action_cancel = Some(cancel.clone());
        self.action_busy = true;
        self.console_mode = ConsoleMode::ActionOutput;
        self.activity_state = ActivityState::Running;
        self.activity_label = format!("{label} · {}", bot.name);
        self.activity_started = Some(Instant::now());
        self.activity_elapsed_final = None;
        self.push_action_line(
            format!("▶ [{}] {label}   {}", bot.name, now_hms()),
            LogLevel::Header,
        );

        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        let action_owned = action.to_string();
        let custom_cmd = self.custom_cmd.clone();
        let params = RemoteActionParams {
            log_lines: self.remote_log_lines,
            log_filter: self.remote_log_filter.clone(),
            log_errors_only: self.remote_log_err_only,
            custom_cmd: custom_cmd.clone(),
            other_apps: self
                .store
                .bots
                .iter()
                .filter(|b| b.target == BotTarget::RemoteOracle && b.id != bot.id)
                .map(|b| b.app.clone())
                .collect(),
        };
        let restart_local_after =
            bot.target == BotTarget::LocalWindows && matches!(action, "deploy" | "redeploy");

        // Stop local bot before deploy/redeploy so build files aren't locked on Windows
        if restart_local_after && self.local_mgr.is_running(&bot.id) {
            let _ = self.local_mgr.stop(&bot.id);
        }

        thread::spawn(move || {
            let masks = server.mask_values();
            let code = match bot.target {
                BotTarget::LocalWindows => run_local_action(
                    &bot,
                    &action_owned,
                    &custom_cmd,
                    &masks,
                    cancel.clone(),
                    |line, lvl| {
                        let _ = tx.send(BgEvent::ActionLine(line, lvl));
                    },
                ),
                BotTarget::RemoteOracle => run_remote_action(
                    &server,
                    &bot,
                    &action_owned,
                    &params,
                    cancel.clone(),
                    |line, lvl| {
                        let _ = tx.send(BgEvent::ActionLine(line, lvl));
                    },
                ),
            };
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = tx.send(BgEvent::ActionDone {
                code,
                cancelled,
                action: action_owned,
                bot_id: bot.id,
                restart_local_after,
            });
        });
    }

    pub(super) fn trigger_explorer_list(&mut self, path: String) {
        if self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        if bot.target == BotTarget::RemoteOracle && self.store.server.host.trim().is_empty() {
            self.exp_status = "Set the Oracle VM host / IP in the sidebar first.".to_string();
            self.exp_status_err = true;
            return;
        }
        self.exp_busy = true;
        self.exp_status = format!(
            "Loading {}...",
            if path.is_empty() { "bot folder" } else { &path }
        );
        self.exp_status_err = false;
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res = explorer::list_dir(&server, &bot, &path).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerListed(res));
        });
    }

    pub(super) fn trigger_explorer_open(&mut self, full_path: String) {
        if self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        self.exp_busy = true;
        self.exp_status = format!("Opening {full_path}...");
        self.exp_status_err = false;
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res = explorer::read_file(&server, &bot, &full_path).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerRead(res));
        });
    }

    pub(super) fn trigger_explorer_save(&mut self) {
        let Some(open) = &self.exp_open_file else {
            return;
        };
        if open.binary || self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        self.exp_busy = true;
        let path = open.path.clone();
        let content = self.exp_editor_buf.clone();
        self.exp_status = format!("Saving {path}...");
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res =
                explorer::write_file(&server, &bot, &path, &content).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerSaved(res));
        });
    }
}
