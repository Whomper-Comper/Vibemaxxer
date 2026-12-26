//! Dialogs.

use super::*;

impl BotPanelState {
    pub(super) fn draw_add_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.add_modal.take() else {
            return;
        };
        let mut keep = true;
        let title = if m.duplicate_source_id.is_some() {
            "Duplicate Bot Setup"
        } else {
            "Add Discord Bot"
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .default_width(450.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if m.duplicate_source_id.is_none() {
                    ui.horizontal(|ui| {
                        ui.label("Target:");
                        ui.radio_value(&mut m.target, BotTarget::LocalWindows, "Local Windows");
                        ui.radio_value(&mut m.target, BotTarget::RemoteOracle, "Oracle VM (SSH)");
                    });
                }

                ui.label("Bot Name");
                ui.text_edit_singleline(&mut m.name);

                if m.target == BotTarget::LocalWindows {
                    ui.label("Local Windows Folder");
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut m.local_dir);
                        if ui.button("Browse").clicked()
                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                        {
                            m.local_dir = p.to_string_lossy().to_string();
                            if m.name.trim().is_empty()
                                && let Some(n) = p.file_name()
                            {
                                m.name = n.to_string_lossy().to_string();
                            }
                        }
                    });
                    ui.label("Runtime");
                    egui::ComboBox::from_id_salt("add_bot_rt")
                        .selected_text(m.runtime.label())
                        .show_ui(ui, |ui| {
                            for rt in LocalRuntime::ALL {
                                ui.selectable_value(&mut m.runtime, *rt, rt.label());
                            }
                        });
                }

                ui.label("GitHub Repository URL (optional)");
                ui.text_edit_singleline(&mut m.repo);

                ui.label("Entry File (optional, e.g. dist/index.js)");
                ui.text_edit_singleline(&mut m.entry_file);

                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Create").clicked() {
                        let res = if let Some(src_id) = &m.duplicate_source_id {
                            self.store.duplicate(
                                src_id,
                                &m.name,
                                Some(&m.repo),
                                Some(&m.entry_file),
                            )
                        } else {
                            match m.target {
                                BotTarget::LocalWindows => self.store.add_local(
                                    &m.name,
                                    &m.local_dir,
                                    &m.repo,
                                    m.runtime,
                                    "",
                                    "",
                                    "",
                                    "",
                                ),
                                BotTarget::RemoteOracle => {
                                    self.store.add_remote(&m.name, &m.repo, &m.entry_file)
                                }
                            }
                        };
                        match res {
                            Ok(_) => {
                                self.save_store();
                                self.push_action_line(
                                    format!("✔ Added bot profile '{}'", m.name.trim()),
                                    LogLevel::Success,
                                );
                                keep = false;
                            }
                            Err(e) => m.error = Some(e.to_string()),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.add_modal = Some(m);
        }
    }

    pub(super) fn draw_remove_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.remove_modal.take() else {
            return;
        };
        let mut keep = true;

        egui::Window::new("Remove Bot")
            .collapsible(false)
            .resizable(false)
            .default_width(470.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("{} · {}", m.bot_name, m.folder_display))
                        .monospace()
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                ui.radio_value(
                    &mut m.mode,
                    RemoveMode::ListOnly,
                    "Saved profile only (keep running process and files)",
                );
                if m.target == BotTarget::RemoteOracle {
                    ui.radio_value(
                        &mut m.mode,
                        RemoveMode::StopProcess,
                        "Profile + remove PM2 process (keep server files)",
                    );
                    ui.radio_value(
                        &mut m.mode,
                        RemoveMode::DeleteFiles,
                        "Profile + PM2 process + permanently delete server bot folder",
                    );
                }

                if m.mode == RemoveMode::DeleteFiles {
                    ui.label(
                        RichText::new(
                            "Permanently deletes the entire remote bot folder including .env, databases, and backups.",
                        )
                        .color(ACCENT_ERR),
                    );
                    ui.checkbox(
                        &mut m.confirm_delete_files,
                        "I understand all files in this bot folder will be deleted.",
                    );
                }

                ui.add_space(6.0);
                ui.label(format!(
                    "Type '{}' to confirm removal:",
                    m.confirm_expected
                ));
                ui.text_edit_singleline(&mut m.typed_confirm);

                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }

                let ready = !self.action_busy
                    && m.typed_confirm == m.confirm_expected
                    && (m.mode != RemoveMode::DeleteFiles || m.confirm_delete_files);

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let del_btn = egui::Button::new(
                        RichText::new("Remove Bot").color(Color32::WHITE),
                    )
                    .fill(ACCENT_STOP);
                    if ui.add_enabled(ready, del_btn).clicked() {
                        let current_rev = self
                            .store
                            .removal_revision(&m.bot_id)
                            .unwrap_or_default();
                        if current_rev != m.revision {
                            m.error = Some(
                                "Settings changed since this dialog opened. Close and reopen."
                                    .to_string(),
                            );
                        } else if m.mode == RemoveMode::ListOnly
                            || m.target == BotTarget::LocalWindows
                        {
                            let _ = self.local_mgr.stop(&m.bot_id);
                            match self.store.remove_profile(&m.bot_id) {
                                Ok(()) => {
                                    self.save_store();
                                    self.push_action_line(
                                        format!("✔ Removed profile '{}'", m.bot_name),
                                        LogLevel::Success,
                                    );
                                    keep = false;
                                }
                                Err(e) => m.error = Some(e.to_string()),
                            }
                        } else if let Some(bot) =
                            self.store.bots.iter().find(|b| b.id == m.bot_id).cloned()
                        {
                            let other_dirs: Vec<String> = self
                                .store
                                .bots
                                .iter()
                                .filter(|b| {
                                    b.target == BotTarget::RemoteOracle && b.id != m.bot_id
                                })
                                .map(|b| b.dir.clone())
                                .collect();
                            match build_removal_script(
                                &bot,
                                &other_dirs,
                                m.mode == RemoveMode::DeleteFiles,
                            ) {
                                Ok(script) => {
                                    self.action_busy = true;
                                    self.activity_state = ActivityState::Running;
                                    self.activity_label = format!("Remove {}", bot.name);
                                    self.activity_started = Some(Instant::now());
                                    let server = self.store.server.clone();
                                    let tx = self.bg_tx.clone();
                                    let bid = bot.id.clone();
                                    thread::spawn(move || {
                                        let masks = server.mask_values();
                                        let res = run_ssh_capture(
                                            &server,
                                            &script,
                                            Duration::from_secs(90),
                                            &masks,
                                        )
                                        .and_then(|(code, out)| {
                                            if code == 0 {
                                                Ok(out)
                                            } else {
                                                anyhow::bail!(
                                                    "Remote cleanup failed (exit {code}): {out}"
                                                )
                                            }
                                        })
                                        .map_err(|e| e.to_string());
                                        let _ = tx.send(BgEvent::RemoveCompleted {
                                            bot_id: bid,
                                            res,
                                        });
                                    });
                                }
                                Err(e) => m.error = Some(e.to_string()),
                            }
                        }
                    }
                    if ui.add_enabled(!self.action_busy, egui::Button::new("Cancel")).clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.remove_modal = Some(m);
        }
    }

    pub(super) fn draw_import_modal(&mut self, ctx: &egui::Context) {
        if !self.import_modal {
            return;
        }
        let mut keep = true;
        egui::Window::new("Import Discord Bots")
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Import existing local Discord bots or Oracle VM profiles:")
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(8.0);

                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("Import Local Bots from Project Library"),
                    )
                    .clicked()
                {
                    let root = self
                        .library_root
                        .clone()
                        .unwrap_or_else(default_projects_root);
                    let manifest = root.join(LIBRARY_MANIFEST_FILE);
                    match self.store.import_from_library_manifest(&manifest, &root) {
                        Ok(n) => {
                            self.save_store();
                            self.push_action_line(
                                format!("✔ Imported {n} local Discord bot(s) from library.json"),
                                LogLevel::Success,
                            );
                            keep = false;
                        }
                        Err(e) => {
                            self.push_action_line(format!("✖ Import failed: {e}"), LogLevel::Error);
                        }
                    }
                }

                ui.add_space(4.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("Import from Oracle Bot Control Panel config.json..."),
                    )
                    .clicked()
                    && let Some(picked) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                {
                    match self.store.import_from_oracle_config(&picked) {
                        Ok(n) => {
                            self.save_store();
                            self.push_action_line(
                                format!(
                                    "✔ Imported {n} Oracle VM bot profile(s) from {}",
                                    picked.display()
                                ),
                                LogLevel::Success,
                            );
                            keep = false;
                        }
                        Err(e) => {
                            self.push_action_line(format!("✖ Import failed: {e}"), LogLevel::Error);
                        }
                    }
                }

                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    keep = false;
                }
            });
        self.import_modal = keep;
    }

    pub(super) fn draw_explorer_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.explorer_modal.take() else {
            return;
        };
        let mut keep = true;
        let title = match m.kind {
            ExplorerDialogKind::Mkdir => "New Folder",
            ExplorerDialogKind::NewFile => "New File",
            ExplorerDialogKind::Rename => "Rename / Move",
            ExplorerDialogKind::Delete => "Delete Item",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if m.kind == ExplorerDialogKind::Delete {
                    ui.label(
                        RichText::new(format!("Permanently delete '{}'?", m.target_path))
                            .color(ACCENT_ERR),
                    );
                } else {
                    ui.label(
                        RichText::new(&m.target_path)
                            .monospace()
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                    ui.text_edit_singleline(&mut m.input);
                }
                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Confirm").clicked()
                        && let Some(bot) = self.store.active_bot().cloned()
                    {
                        let target = bot.target;
                        let server = self.store.server.clone();
                        let tx = self.bg_tx.clone();
                        let kind = m.kind;
                        let base = m.target_path.clone();
                        let input = m.input.trim().to_string();
                        if kind != ExplorerDialogKind::Delete && input.is_empty() {
                            m.error = Some("Enter a name.".to_string());
                        } else {
                            self.exp_busy = true;
                            keep = false;
                            let cur_dir = self.exp_path.clone();
                            thread::spawn(move || {
                                let res = match kind {
                                    ExplorerDialogKind::Mkdir => {
                                        let dest = explorer::join_path(target, &base, &input);
                                        explorer::create_dir(&server, &bot, &dest)
                                            .map(|p| format!("Created folder {p}"))
                                    }
                                    ExplorerDialogKind::NewFile => {
                                        let dest = explorer::join_path(target, &base, &input);
                                        explorer::write_file(&server, &bot, &dest, "")
                                            .map(|(p, _)| format!("Created file {p}"))
                                    }
                                    ExplorerDialogKind::Rename => {
                                        let dest = if input.starts_with('/')
                                            || input.contains(":\\")
                                            || input.starts_with("~/")
                                        {
                                            input
                                        } else {
                                            explorer::join_path(target, &cur_dir, &input)
                                        };
                                        explorer::rename_path(&server, &bot, &base, &dest)
                                            .map(|p| format!("Renamed to {p}"))
                                    }
                                    ExplorerDialogKind::Delete => {
                                        explorer::delete_path(&server, &bot, &base)
                                            .map(|()| format!("Deleted {base}"))
                                    }
                                }
                                .map_err(|e| e.to_string());
                                let _ = tx.send(BgEvent::ExplorerMutated(res));
                            });
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.explorer_modal = Some(m);
        }
    }

    pub(super) fn draw_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(m) = self.confirm_modal.take() else {
            return;
        };
        let mut keep = true;
        egui::Window::new(&m.title)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(RichText::new(&m.description).color(TEXT_SECONDARY));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ok_btn = egui::Button::new(RichText::new("Confirm").color(Color32::WHITE))
                        .fill(ACCENT_STOP);
                    if ui.add(ok_btn).clicked() {
                        let act = m.action.clone();
                        let title = m.title.clone();
                        keep = false;
                        self.trigger_action(&act, &title);
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
        if keep {
            self.confirm_modal = Some(m);
        }
    }
}
