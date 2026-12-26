//! The bot list, the selected bot's form and the server settings.

use super::*;

impl BotPanelState {
    pub(super) fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("bot_panel_sidebar")
            .resizable(true)
            .default_size(305.0)
            .size_range(240.0..=440.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Header + save state
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("BOT FLEET")
                                    .size(11.5)
                                    .strong()
                                    .color(TEXT_SECONDARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                let sc = if self.save_error {
                                    ACCENT_ERR
                                } else if self.config_dirty {
                                    ACCENT_WARN_TEXT
                                } else {
                                    TEXT_MUTED
                                };
                                let st = if self.config_dirty {
                                    "Unsaved edits"
                                } else {
                                    self.save_status.as_str()
                                };
                                ui.label(RichText::new(st).size(10.5).color(sc));
                            });
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!self.action_busy, egui::Button::new("+ ADD BOT"))
                                .clicked()
                            {
                                self.add_modal = Some(AddBotModal {
                                    target: BotTarget::LocalWindows,
                                    name: String::new(),
                                    local_dir: String::new(),
                                    repo: String::new(),
                                    entry_file: String::new(),
                                    runtime: LocalRuntime::Auto,
                                    duplicate_source_id: None,
                                    error: None,
                                });
                            }
                            let has_bot = self.store.active_bot().is_some();
                            if ui
                                .add_enabled(!self.action_busy && has_bot, egui::Button::new("DUP"))
                                .on_hover_text("Duplicate selected bot setup")
                                .clicked()
                                && let Some(src) = self.store.active_bot().cloned()
                            {
                                self.add_modal = Some(AddBotModal {
                                    target: src.target,
                                    name: format!("{} copy", src.name),
                                    local_dir: String::new(),
                                    repo: src.repo,
                                    entry_file: src.entry_file,
                                    runtime: src.runtime,
                                    duplicate_source_id: Some(src.id),
                                    error: None,
                                });
                            }
                            if ui
                                .add_enabled(
                                    !self.action_busy && has_bot,
                                    egui::Button::new(RichText::new("REMOVE").color(ACCENT_ERR)),
                                )
                                .clicked()
                                && let Some(bot) = self.store.active_bot().cloned()
                            {
                                if self.config_dirty {
                                    self.save_store();
                                }
                                let rev = self.store.removal_revision(&bot.id).unwrap_or_default();
                                let folder = match bot.target {
                                    BotTarget::LocalWindows => bot.local_dir.clone(),
                                    BotTarget::RemoteOracle => bot.dir.clone(),
                                };
                                self.remove_modal = Some(RemoveBotModal {
                                    confirm_expected: bot.confirm_token(),
                                    bot_id: bot.id,
                                    bot_name: bot.name,
                                    target: bot.target,
                                    folder_display: folder,
                                    revision: rev,
                                    mode: RemoveMode::ListOnly,
                                    typed_confirm: String::new(),
                                    confirm_delete_files: false,
                                    error: None,
                                });
                            }
                            if ui
                                .add_enabled(!self.action_busy, egui::Button::new("IMPORT"))
                                .on_hover_text(
                                    "Import bots from library.json or Oracle config.json",
                                )
                                .clicked()
                            {
                                self.import_modal = true;
                            }
                        });

                        ui.add_space(6.0);
                        // Target filter & quick mode switcher (ALL | LOCAL | ORACLE SSH)
                        let total_cnt = self.store.bots.len();
                        let local_cnt = self
                            .store
                            .bots
                            .iter()
                            .filter(|b| b.target == BotTarget::LocalWindows)
                            .count();
                        let remote_cnt = self
                            .store
                            .bots
                            .iter()
                            .filter(|b| b.target == BotTarget::RemoteOracle)
                            .count();
                        ui.horizontal(|ui| {
                            for (flt, lbl) in [
                                (TargetFilter::All, format!("ALL ({total_cnt})")),
                                (TargetFilter::Local, format!("LOCAL ({local_cnt})")),
                                (TargetFilter::Remote, format!("ORACLE SSH ({remote_cnt})")),
                            ] {
                                let active = self.target_filter == flt;
                                let btn = egui::Button::new(
                                    RichText::new(lbl).size(10.5).strong().color(if active {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    }),
                                )
                                .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                                .stroke(Stroke::new(
                                    1.0,
                                    if active {
                                        TEXT_PRIMARY
                                    } else {
                                        BORDER_HAIRLINE
                                    },
                                ))
                                .corner_radius(CornerRadius::same(2));
                                if ui.add(btn).clicked() {
                                    self.target_filter = flt;
                                    // Auto-select first matching bot if current bot doesn't match filter
                                    let matches_active =
                                        self.store.active_bot().is_some_and(|b| match flt {
                                            TargetFilter::All => true,
                                            TargetFilter::Local => {
                                                b.target == BotTarget::LocalWindows
                                            }
                                            TargetFilter::Remote => {
                                                b.target == BotTarget::RemoteOracle
                                            }
                                        });
                                    if !matches_active
                                        && let Some(first_id) = self
                                            .store
                                            .bots
                                            .iter()
                                            .find(|b| match flt {
                                                TargetFilter::All => true,
                                                TargetFilter::Local => {
                                                    b.target == BotTarget::LocalWindows
                                                }
                                                TargetFilter::Remote => {
                                                    b.target == BotTarget::RemoteOracle
                                                }
                                            })
                                            .map(|b| b.id.clone())
                                    {
                                        self.select_bot(&first_id);
                                    }
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bot_search)
                                .desired_width(ui.available_width())
                                .hint_text("Filter bots by name, folder, PM2 app..."),
                        );
                        ui.add_space(4.0);

                        // Fleet list
                        let q = self.bot_search.trim().to_ascii_lowercase();
                        let bots_snap: Vec<BotProfile> = self.store.bots.clone();
                        let active_id = self.store.active_bot_id.clone();

                        if bots_snap.is_empty() {
                            ui.label(
                                RichText::new("No bots saved. Click + ADD BOT or IMPORT.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            for b in &bots_snap {
                                match self.target_filter {
                                    TargetFilter::All => {}
                                    TargetFilter::Local if b.target != BotTarget::LocalWindows => {
                                        continue;
                                    }
                                    TargetFilter::Remote if b.target != BotTarget::RemoteOracle => {
                                        continue;
                                    }
                                    _ => {}
                                }
                                if !q.is_empty()
                                    && !b.name.to_ascii_lowercase().contains(&q)
                                    && !b.app.to_ascii_lowercase().contains(&q)
                                    && !b.local_dir.to_ascii_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let selected = b.id == active_id;
                                let is_online = match b.target {
                                    BotTarget::LocalWindows => self.local_mgr.is_running(&b.id),
                                    BotTarget::RemoteOracle => self
                                        .remote_status
                                        .as_ref()
                                        .and_then(|s| s.apps.iter().find(|a| a.name == b.app))
                                        .map(|a| a.status == "online")
                                        .unwrap_or(false),
                                };
                                let dot_color = if is_online {
                                    ACCENT_OK_TEXT
                                } else {
                                    TEXT_MUTED
                                };

                                let row = egui::Frame::new()
                                    .fill(if selected { BG_ACTIVE } else { BG_SURFACE })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if selected {
                                            BORDER_FOCUS
                                        } else {
                                            BORDER_HAIRLINE
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(egui::Margin::symmetric(8, 5));

                                let resp = row
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(if is_online {
                                                    "●"
                                                } else {
                                                    "○"
                                                })
                                                .size(10.0)
                                                .color(dot_color),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&b.name)
                                                        .size(12.0)
                                                        .strong()
                                                        .color(if selected {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_SECONDARY
                                                        }),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let tc = match b.target {
                                                        BotTarget::LocalWindows => ACCENT_LOCAL,
                                                        BotTarget::RemoteOracle => ACCENT_REMOTE,
                                                    };
                                                    badge(ui, b.target.short_badge(), tc);
                                                },
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.clicked() {
                                    self.select_bot(&b.id);
                                }
                            }
                        }

                        // Selected bot configuration form
                        if let Some(bot) = self.store.active_bot_mut() {
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("SELECTED BOT CONFIG")
                                    .size(11.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );

                            let mut changed = false;

                            ui.label(RichText::new("Display Name").size(11.0).color(TEXT_MUTED));
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.name)
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.label(RichText::new("Target Mode").size(11.0).color(TEXT_MUTED));
                            let cur_target = bot.target;
                            let mut switch_req: Option<BotTarget> = None;
                            ui.horizontal(|ui| {
                                for (tgt, lbl, col) in [
                                    (BotTarget::LocalWindows, "LOCAL WINDOWS", ACCENT_LOCAL),
                                    (BotTarget::RemoteOracle, "ORACLE SSH", ACCENT_REMOTE),
                                ] {
                                    let active = cur_target == tgt;
                                    let btn = egui::Button::new(
                                        RichText::new(lbl).size(10.5).strong().color(if active {
                                            col
                                        } else {
                                            TEXT_MUTED
                                        }),
                                    )
                                    .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active { col } else { BORDER_HAIRLINE },
                                    ))
                                    .corner_radius(CornerRadius::same(2));
                                    if ui.add_enabled(!self.action_busy, btn).clicked()
                                        && cur_target != tgt
                                    {
                                        switch_req = Some(tgt);
                                    }
                                }
                            });

                            match bot.target {
                                BotTarget::LocalWindows => {
                                    ui.label(
                                        RichText::new("Windows Bot Folder")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add_enabled(
                                                !self.action_busy,
                                                egui::TextEdit::singleline(&mut bot.local_dir)
                                                    .desired_width(ui.available_width() - 62.0),
                                            )
                                            .changed();
                                        if ui.small_button("Browse").clicked()
                                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                                        {
                                            bot.local_dir = p.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    });

                                    ui.label(RichText::new("Runtime").size(11.0).color(TEXT_MUTED));
                                    egui::ComboBox::from_id_salt("bot_local_runtime")
                                        .selected_text(bot.runtime.label())
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            for rt in LocalRuntime::ALL {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut bot.runtime,
                                                        *rt,
                                                        rt.label(),
                                                    )
                                                    .changed();
                                            }
                                        });

                                    ui.label(
                                        RichText::new("Start Command (optional override)")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.start_cmd)
                                                .hint_text("Auto (e.g. ant, npm.cmd, python)")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();

                                    ui.label(
                                        RichText::new("Start Args").size(11.0).color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.start_args)
                                                .hint_text("e.g. run start")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();
                                }
                                BotTarget::RemoteOracle => {
                                    ui.label(
                                        RichText::new("Remote Linux Install Folder")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.dir)
                                                .hint_text("/home/opc/bots/my-bot")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();

                                    ui.label(
                                        RichText::new("PM2 App Name").size(11.0).color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.app)
                                                .hint_text("my-bot")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();
                                }
                            }

                            ui.label(
                                RichText::new("Git Repository URL")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.repo)
                                        .hint_text("https://github.com/org/bot.git")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.label(RichText::new("Git Branch").size(11.0).color(TEXT_MUTED));
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.branch)
                                        .hint_text("main")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            // Collapsible build & local file overrides
                            ui.add_space(6.0);
                            let adv_label = if self.show_advanced_section {
                                "▾ Build, Slash Commands & .env"
                            } else {
                                "▸ Build, Slash Commands & .env"
                            };
                            if ui.small_button(adv_label).clicked() {
                                self.show_advanced_section = !self.show_advanced_section;
                            }
                            if self.show_advanced_section {
                                ui.label(
                                    RichText::new("Build Command").size(11.0).color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.build_cmd)
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Slash Command Sync")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.cmd_sync_cmd)
                                            .hint_text("e.g. npm run deploy")
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Entry File (optional)")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.entry_file)
                                            .hint_text("e.g. dist/index.js")
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Local .env Path (optional)")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.horizontal(|ui| {
                                    let field = match bot.target {
                                        BotTarget::LocalWindows => &mut bot.env_file,
                                        BotTarget::RemoteOracle => &mut bot.local_env,
                                    };
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(field)
                                                .desired_width(ui.available_width() - 62.0),
                                        )
                                        .changed();
                                    if ui.small_button("Pick").clicked()
                                        && let Some(p) = rfd::FileDialog::new().pick_file()
                                    {
                                        *field = p.to_string_lossy().to_string();
                                        changed = true;
                                    }
                                });

                                if bot.target == BotTarget::RemoteOracle {
                                    ui.label(
                                        RichText::new("Local Source Folder (for Upload Code)")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add_enabled(
                                                !self.action_busy,
                                                egui::TextEdit::singleline(&mut bot.local_bot)
                                                    .desired_width(ui.available_width() - 62.0),
                                            )
                                            .changed();
                                        if ui.small_button("Pick").clicked()
                                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                                        {
                                            bot.local_bot = p.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    });
                                }
                            }

                            if changed {
                                self.config_dirty = true;
                            }
                            if let Some(new_tgt) = switch_req {
                                self.switch_active_bot_target(new_tgt);
                            }
                        }

                        // Shared Oracle SSH Server Section
                        let is_remote_selected = self
                            .store
                            .active_bot()
                            .map(|b| b.target == BotTarget::RemoteOracle)
                            .unwrap_or(false);
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);
                        let ssh_open = self.show_ssh_server_section || is_remote_selected;
                        let ssh_label = if ssh_open {
                            "▾ Oracle VM SSH Server (Shared)"
                        } else {
                            "▸ Oracle VM SSH Server (Shared)"
                        };
                        if ui.small_button(ssh_label).clicked() {
                            self.show_ssh_server_section = !ssh_open;
                        }
                        if ssh_open {
                            let mut srv_changed = false;
                            ui.label(RichText::new("Host / IP").size(11.0).color(TEXT_MUTED));
                            srv_changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut self.store.server.host)
                                        .hint_text("vm.example.com")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("SSH User").size(11.0).color(TEXT_MUTED),
                                    );
                                    srv_changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut self.store.server.user)
                                                .desired_width(140.0),
                                        )
                                        .changed();
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Port").size(11.0).color(TEXT_MUTED));
                                    srv_changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut self.store.server.port)
                                                .desired_width(64.0),
                                        )
                                        .changed();
                                });
                            });

                            ui.label(
                                RichText::new("Private SSH Key File")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.horizontal(|ui| {
                                srv_changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut self.store.server.key)
                                            .desired_width(ui.available_width() - 62.0),
                                    )
                                    .changed();
                                if ui.small_button("Pick").clicked()
                                    && let Some(p) = rfd::FileDialog::new().pick_file()
                                {
                                    self.store.server.key = p.to_string_lossy().to_string();
                                    srv_changed = true;
                                }
                            });

                            ui.label(
                                RichText::new("GitHub PAT (optional, masked)")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            srv_changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut self.store.server.token)
                                        .password(true)
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            if srv_changed {
                                self.config_dirty = true;
                            }

                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.action_busy && !self.store.server.host.is_empty(),
                                        egui::Button::new("Test SSH"),
                                    )
                                    .clicked()
                                {
                                    self.trigger_action("test", "Test SSH Connection");
                                }
                                if ui
                                    .add_enabled(
                                        !self.action_busy && !self.store.server.key.is_empty(),
                                        egui::Button::new("Fix Key Perms"),
                                    )
                                    .on_hover_text(
                                        "Runs icacls to fix Windows OpenSSH key permissions",
                                    )
                                    .clicked()
                                {
                                    self.trigger_action("fixkey", "Fix SSH Key Permissions");
                                }
                            });
                        }

                        ui.add_space(8.0);
                        let save_btn = egui::Button::new(
                            RichText::new(if self.config_dirty {
                                "SAVE CONFIG *"
                            } else {
                                "SAVE CONFIG"
                            })
                            .strong()
                            .color(if self.config_dirty {
                                Color32::BLACK
                            } else {
                                TEXT_PRIMARY
                            }),
                        )
                        .fill(if self.config_dirty {
                            Color32::from_rgb(232, 232, 232)
                        } else {
                            BG_SURFACE
                        })
                        .min_size(Vec2::new(ui.available_width(), 28.0));
                        if ui.add_enabled(!self.action_busy, save_btn).clicked() {
                            self.save_store();
                        }
                    });
            });
    }
}
