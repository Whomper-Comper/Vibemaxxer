//! The main area: header, metric cards and the control and repository tabs.

use super::*;

impl BotPanelState {
    pub(super) fn draw_workspace(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                let Some(bot) = self.store.active_bot().cloned() else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No Discord bot profile selected.")
                                    .size(16.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(
                                    "Click '+ ADD BOT' or 'IMPORT' in the sidebar to add local Windows or Oracle VM bots.",
                                )
                                .size(12.0)
                                .color(TEXT_MUTED),
                            );
                        });
                    });
                    return;
                };

                // Header row
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&bot.name)
                                    .size(19.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            let tc = match bot.target {
                                BotTarget::LocalWindows => ACCENT_LOCAL,
                                BotTarget::RemoteOracle => ACCENT_REMOTE,
                            };
                            badge(ui, bot.target.label(), tc);

                            let (switch_lbl, next_target) = match bot.target {
                                BotTarget::LocalWindows => {
                                    ("⇄ SWITCH TO ORACLE SSH", BotTarget::RemoteOracle)
                                }
                                BotTarget::RemoteOracle => {
                                    ("⇄ SWITCH TO LOCAL", BotTarget::LocalWindows)
                                }
                            };
                            let switch_btn = egui::Button::new(
                                RichText::new(switch_lbl)
                                    .size(10.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, BORDER_CONTROL))
                            .corner_radius(CornerRadius::same(2));
                            if ui
                                .add_enabled(!self.action_busy, switch_btn)
                                .on_hover_text("Toggle this bot between Local Windows and Oracle VM SSH mode")
                                .clicked()
                            {
                                self.switch_active_bot_target(next_target);
                            }
                        });
                        ui.label(
                            RichText::new(bot.subtitle())
                                .monospace()
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        match bot.target {
                            BotTarget::LocalWindows => {
                                let dir = bot.resolved_local_dir();
                                if ui
                                    .add_enabled(dir.is_dir(), egui::Button::new("FOLDER"))
                                    .clicked()
                                {
                                    let _ = open_folder(&dir);
                                }
                                if ui
                                    .add_enabled(dir.is_dir(), egui::Button::new("TERMINAL"))
                                    .clicked()
                                {
                                    let _ = open_terminal(&dir);
                                }
                            }
                            BotTarget::RemoteOracle => {
                                ui.checkbox(&mut self.auto_refresh_remote, "Auto 30s");
                                if ui
                                    .add_enabled(
                                        !self.remote_status_busy
                                            && !self.store.server.host.is_empty(),
                                        egui::Button::new(if self.remote_status_busy {
                                            "CHECKING..."
                                        } else {
                                            "REFRESH"
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.trigger_remote_status();
                                }
                            }
                        }
                    });
                });

                ui.add_space(6.0);

                // Activity bar
                let border_accent = match self.activity_state {
                    ActivityState::Idle => TEXT_MUTED,
                    ActivityState::Running => TEXT_PRIMARY,
                    ActivityState::Success => ACCENT_OK_TEXT,
                    ActivityState::Failed => ACCENT_ERR,
                    ActivityState::Cancelled => ACCENT_WARN_TEXT,
                };
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, border_accent))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let state_suffix = match self.activity_state {
                                ActivityState::Idle => "",
                                ActivityState::Running => " · Running",
                                ActivityState::Success => " · Completed",
                                ActivityState::Failed => " · Failed",
                                ActivityState::Cancelled => " · Cancelled",
                            };
                            ui.label(
                                RichText::new(format!("{}{}", self.activity_label, state_suffix))
                                    .size(12.0)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if self.action_busy
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("CANCEL").color(ACCENT_ERR),
                                            ),
                                        )
                                        .clicked()
                                    && let Some(c) = &self.action_cancel
                                {
                                    c.store(true, Ordering::Relaxed);
                                }
                                let elapsed = self
                                    .activity_started
                                    .map(|s| s.elapsed().as_secs())
                                    .or(self.activity_elapsed_final);
                                if let Some(secs) = elapsed {
                                    ui.label(
                                        RichText::new(format_duration_secs(secs))
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    );
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // Metric cards row
                self.draw_metric_cards(ui, &bot);

                ui.add_space(6.0);

                // Workspace tabs
                ui.horizontal(|ui| {
                    for (t, label) in [
                        (WorkspaceTab::Control, "CONTROL"),
                        (WorkspaceTab::FileExplorer, "FILE EXPLORER"),
                        (WorkspaceTab::RepoServer, "REPO & SERVER"),
                    ] {
                        let active = self.tab == t;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(11.5)
                                .strong()
                                .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_PANEL })
                        .stroke(Stroke::new(
                            1.0,
                            if active {
                                TEXT_PRIMARY
                            } else {
                                BORDER_HAIRLINE
                            },
                        ))
                        .corner_radius(CornerRadius::same(2))
                        .min_size(Vec2::new(110.0, 26.0));
                        if ui.add(btn).clicked() {
                            self.tab = t;
                            if t == WorkspaceTab::FileExplorer
                                && self.exp_loaded_for != bot.id
                            {
                                let start_dir = match bot.target {
                                    BotTarget::LocalWindows => bot.local_dir.clone(),
                                    BotTarget::RemoteOracle => bot.dir.clone(),
                                };
                                self.trigger_explorer_list(start_dir);
                            }
                        }
                    }
                });

                ui.add_space(6.0);

                match self.tab {
                    WorkspaceTab::Control => {
                        self.draw_control_tab(ui, &bot);
                        ui.add_space(6.0);
                        self.draw_console_panel(ui, &bot);
                    }
                    WorkspaceTab::FileExplorer => {
                        self.draw_explorer_tab(ui, &bot);
                    }
                    WorkspaceTab::RepoServer => {
                        self.draw_repo_server_tab(ui, &bot);
                        ui.add_space(6.0);
                        self.draw_console_panel(ui, &bot);
                    }
                }
            });
    }

    pub(super) fn draw_metric_cards(&self, ui: &mut egui::Ui, bot: &BotProfile) {
        let cards: Vec<(&str, String, Color32)> = match bot.target {
            BotTarget::LocalWindows => {
                let st = self.local_mgr.status(&bot.id);
                let (state_txt, state_col, pid_txt, mem_txt, rs_txt) = match st {
                    LocalBotStatus::Stopped => (
                        "Stopped".to_string(),
                        TEXT_SECONDARY,
                        "-".to_string(),
                        "-".to_string(),
                        "0".to_string(),
                    ),
                    LocalBotStatus::Running {
                        pid,
                        restarts,
                        mem_bytes,
                        ..
                    } => (
                        "Online".to_string(),
                        ACCENT_OK_TEXT,
                        format!("PID {pid}"),
                        mem_bytes
                            .map(explorer::format_bytes)
                            .unwrap_or_else(|| "-".to_string()),
                        restarts.to_string(),
                    ),
                    LocalBotStatus::Exited { code, restarts, .. } => (
                        format!(
                            "Exited ({})",
                            code.map(|c| c.to_string()).unwrap_or_else(|| "sig".into())
                        ),
                        ACCENT_WARN_TEXT,
                        "-".to_string(),
                        "-".to_string(),
                        restarts.to_string(),
                    ),
                    LocalBotStatus::Failed(_) => (
                        "Error".to_string(),
                        ACCENT_ERR,
                        "-".to_string(),
                        "-".to_string(),
                        "-".to_string(),
                    ),
                };
                let up_txt = self
                    .local_mgr
                    .uptime_secs(&bot.id)
                    .map(format_duration_secs)
                    .unwrap_or_else(|| "-".to_string());
                let host_ram = host_memory_mb()
                    .map(|(u, t)| format!("{:.1}/{:.1} GB", u as f64 / 1024.0, t as f64 / 1024.0))
                    .unwrap_or_else(|| "-".to_string());
                vec![
                    ("BOT", state_txt, state_col),
                    ("UPTIME", up_txt, TEXT_PRIMARY),
                    ("MEMORY", mem_txt, TEXT_PRIMARY),
                    ("PROCESS", pid_txt, TEXT_PRIMARY),
                    ("RESTARTS", rs_txt, TEXT_PRIMARY),
                    ("HOST RAM", host_ram, TEXT_PRIMARY),
                ]
            }
            BotTarget::RemoteOracle => {
                let snap = self.remote_status.as_ref();
                if let Some(s) = snap {
                    if let Some(err) = &s.error {
                        vec![
                            ("BOT", "Unreachable".to_string(), ACCENT_ERR),
                            ("STATUS", err.chars().take(36).collect(), ACCENT_ERR),
                            ("LOAD", "-".to_string(), TEXT_MUTED),
                            ("RAM", "-".to_string(), TEXT_MUTED),
                            ("DISK", "-".to_string(), TEXT_MUTED),
                        ]
                    } else {
                        let app = s.apps.iter().find(|a| a.name == bot.app);
                        let (st_txt, st_col) = match app {
                            Some(a) if a.status == "online" => {
                                ("online".to_string(), ACCENT_OK_TEXT)
                            }
                            Some(a) => (a.status.clone(), ACCENT_WARN_TEXT),
                            None => ("Not started".to_string(), ACCENT_WARN_TEXT),
                        };
                        let mem = app
                            .map(|a| format!("{} MB", a.mem_bytes / 1_048_576))
                            .unwrap_or_else(|| "-".to_string());
                        let cpu = app
                            .map(|a| format!("{:.0}%", a.cpu_pct))
                            .unwrap_or_else(|| "-".to_string());
                        let rs = app
                            .map(|a| a.restarts.to_string())
                            .unwrap_or_else(|| "-".to_string());
                        vec![
                            ("BOT", st_txt, st_col),
                            ("BOT RAM", mem, TEXT_PRIMARY),
                            ("BOT CPU", cpu, TEXT_PRIMARY),
                            ("RESTARTS", rs, TEXT_PRIMARY),
                            ("VM RAM", s.mem.clone(), TEXT_PRIMARY),
                            ("VM DISK", s.disk.clone(), TEXT_PRIMARY),
                        ]
                    }
                } else {
                    vec![
                        ("BOT", "Unchecked".to_string(), TEXT_MUTED),
                        ("BOT RAM", "-".to_string(), TEXT_MUTED),
                        ("BOT CPU", "-".to_string(), TEXT_MUTED),
                        ("RESTARTS", "-".to_string(), TEXT_MUTED),
                        ("VM RAM", "-".to_string(), TEXT_MUTED),
                        ("VM DISK", "-".to_string(), TEXT_MUTED),
                    ]
                }
            }
        };

        let n = cards.len() as f32;
        let card_w = ((ui.available_width() - 6.0 * (n - 1.0)) / n).max(95.0);
        ui.horizontal_wrapped(|ui| {
            for (label, val, col) in cards {
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 18.0);
                        ui.label(RichText::new(label).size(9.5).color(TEXT_MUTED));
                        ui.add(
                            egui::Label::new(RichText::new(val).size(13.0).strong().color(col))
                                .truncate(),
                        );
                    });
            }
        });
    }

    pub(super) fn draw_control_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;
        let local_running = is_local && self.local_mgr.is_running(&bot.id);

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("BOT LIFECYCLE")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                let start_btn =
                    egui::Button::new(RichText::new("▶ START").strong().color(Color32::WHITE))
                        .fill(ACCENT_OK);
                if ui.add_enabled(!busy && !local_running, start_btn).clicked() {
                    self.trigger_action("start", "Start Bot");
                }

                let stop_btn =
                    egui::Button::new(RichText::new("■ STOP").strong().color(Color32::WHITE))
                        .fill(ACCENT_STOP);
                if ui
                    .add_enabled(!busy && (!is_local || local_running), stop_btn)
                    .clicked()
                {
                    self.trigger_action("stop", "Stop Bot");
                }

                if ui
                    .add_enabled(!busy, egui::Button::new("↻ RESTART"))
                    .clicked()
                {
                    self.trigger_action("restart", "Restart Bot");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("STOP OTHERS & START"))
                    .clicked()
                {
                    self.trigger_action("solo", "Stop Others & Start");
                }
                if !is_local
                    && ui
                        .add_enabled(!busy, egui::Button::new("PM2 STATUS"))
                        .clicked()
                {
                    self.trigger_action("status", "PM2 Status");
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new("DEPLOY & ENV")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("PULL & DEPLOY"))
                    .clicked()
                {
                    self.trigger_action("deploy", "Pull & Deploy");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("DEPLOY CURRENT FILES"))
                    .clicked()
                {
                    self.trigger_action("redeploy", "Deploy Current Files");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SYNC SLASH COMMANDS"))
                    .clicked()
                {
                    self.trigger_action("cmds", "Sync Slash Commands");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SHOW .ENV KEYS"))
                    .clicked()
                {
                    self.trigger_action("envshow", "Show .env Keys");
                }
                if !is_local {
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPLOAD .ENV"))
                        .clicked()
                    {
                        self.trigger_action("env", "Upload .env");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPLOAD CODE & DEPLOY"))
                        .clicked()
                    {
                        self.trigger_action("code", "Upload Code & Deploy");
                    }
                }
            });

            if !is_local {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("REMOTE PM2 LOGS")
                        .size(10.5)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("remote_log_lines")
                        .selected_text(format!("{} lines", self.remote_log_lines))
                        .width(92.0)
                        .show_ui(ui, |ui| {
                            for n in [100u32, 200, 500, 1000, 3000] {
                                ui.selectable_value(
                                    &mut self.remote_log_lines,
                                    n,
                                    format!("{n} lines"),
                                );
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remote_log_filter)
                            .desired_width(170.0)
                            .hint_text("Filter remote log text"),
                    );
                    ui.checkbox(&mut self.remote_log_err_only, "Errors only");
                    if ui
                        .add_enabled(!busy, egui::Button::new("FETCH LOGS"))
                        .clicked()
                    {
                        self.trigger_action("logs", "Fetch PM2 Logs");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("FOLLOW LIVE"))
                        .clicked()
                    {
                        self.trigger_action("follow", "Follow Live Logs");
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new("FLUSH LOGS").color(ACCENT_ERR)),
                        )
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Flush Remote Logs".to_string(),
                            description: format!("Delete PM2 logs for '{}'?", bot.name),
                            action: "flush".to_string(),
                        });
                    }
                });
            }
        });
    }

    pub(super) fn draw_repo_server_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("REPOSITORY").size(10.5).strong().color(TEXT_MUTED));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("CLONE / UPDATE REPO"))
                    .clicked()
                {
                    self.trigger_action("clone", "Clone / Update Repo");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("PREPARE BOT FILES"))
                    .clicked()
                {
                    self.trigger_action("prepare", "Prepare Bot Files");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("REPO STATUS"))
                    .clicked()
                {
                    self.trigger_action("gitstatus", "Repo Status");
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(RichText::new("RESET TO REMOTE").color(ACCENT_ERR)),
                    )
                    .clicked()
                {
                    self.confirm_modal = Some(ConfirmActionModal {
                        title: "Reset Repository to Remote".to_string(),
                        description: "Discard uncommitted changes and clean untracked files (keeping .env, *.db*, and backups/)?".to_string(),
                        action: "resetrepo".to_string(),
                    });
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(if is_local {
                    "LOCAL MAINTENANCE"
                } else {
                    "ORACLE VM SERVER (ARM64 & x64)"
                })
                .size(10.5)
                .strong()
                .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("BACK UP DATABASE"))
                    .clicked()
                {
                    self.trigger_action("backup", "Back Up Database");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SYSTEM INFO"))
                    .clicked()
                {
                    self.trigger_action("sysinfo", "System Info");
                }
                if !is_local {
                    if ui
                        .add_enabled(!busy, egui::Button::new("INITIAL SETUP"))
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Run Initial VM Setup".to_string(),
                            description: "Installs system packages, Node 22 LTS (ARM64/x64 verified), PM2, and swap on the Oracle VM.".to_string(),
                            action: "setup".to_string(),
                        });
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPDATE OS"))
                        .clicked()
                    {
                        self.trigger_action("sysupdate", "Update OS Packages");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPDATE NPM & PM2"))
                        .clicked()
                    {
                        self.trigger_action("npmupdate", "Update npm & PM2");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("PREPARE MEMORY (SWAP)"))
                        .clicked()
                    {
                        self.trigger_action("memory", "Prepare 2 GiB Swap");
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new("REBOOT SERVER").color(ACCENT_ERR)),
                        )
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Reboot Oracle VM".to_string(),
                            description: "Reboot the entire server? Every running bot on the VM will disconnect.".to_string(),
                            action: "reboot".to_string(),
                        });
                    }
                }
            });
        });
    }
}
