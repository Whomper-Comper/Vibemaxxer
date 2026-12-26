//! The selected project: details, actions and log.

use super::*;

impl LibraryApp {
    pub(super) fn draw_central_detail(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                let Some(sel_id) = self.selected_id.clone() else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Select an app or project from the library.")
                                .color(TEXT_MUTED),
                        );
                    });
                    return;
                };

                let Some(entry_idx) = self.manifest.entries.iter().position(|e| e.id == sel_id)
                else {
                    ui.label(RichText::new("Selected item no longer exists.").color(TEXT_MUTED));
                    return;
                };

                let entry = self.manifest.entries[entry_idx].clone();
                let is_running = self.procs.is_running(&entry.id);
                let proc_status = self.procs.status(&entry.id);
                let app_dir = entry.resolve_dir(&self.root_dir);
                let group_label = self.manifest.group_label(&entry.group);
                let branch = self.branch_cache.get(&entry.id).cloned().flatten();

                // Header card
                card_frame(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&entry.name)
                                        .size(20.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                badge(ui, &group_label, TEXT_SECONDARY);
                                if !entry.runtime.is_empty() {
                                    badge(ui, &entry.runtime, ACCENT_SYS);
                                }
                                if let Some(br) = &branch {
                                    badge(ui, &format!("git:{br}"), TEXT_SECONDARY);
                                }
                                if entry.missing {
                                    badge(ui, "MISSING ON DISK", ACCENT_ERR);
                                }
                            });
                            if !entry.description.is_empty() {
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(&entry.description)
                                        .size(12.5)
                                        .color(TEXT_SECONDARY),
                                );
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                            if ui.button("EDIT").clicked() {
                                self.open_edit_modal(&entry);
                            }
                            let pin_label = if entry.pinned {
                                "★ PINNED"
                            } else {
                                "☆ PIN"
                            };
                            if ui.button(pin_label).clicked() {
                                self.manifest.entries[entry_idx].pinned = !entry.pinned;
                                self.save_manifest();
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Steam-style Action Bar
                    ui.horizontal_wrapped(|ui| {
                        let active_profile = entry.active_profile().cloned();
                        let is_folder_only = active_profile
                            .as_ref()
                            .map(|p| p.mode == LaunchMode::OpenFolder)
                            .unwrap_or(true);

                        if is_running {
                            let stop_btn = egui::Button::new(
                                RichText::new("■  STOP")
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_STOP)
                            .stroke(Stroke::new(1.0, ACCENT_STOP_HOVER))
                            .corner_radius(CornerRadius::same(2))
                            .min_size(Vec2::new(112.0, 32.0));
                            if ui.add(stop_btn).clicked() {
                                self.stop_selected();
                            }
                            if ui
                                .add_sized([92.0, 32.0], egui::Button::new("↻ RESTART"))
                                .clicked()
                            {
                                self.restart_selected();
                            }
                        } else {
                            let play_label = if is_folder_only {
                                "▸  OPEN"
                            } else {
                                "▶  PLAY"
                            };
                            let play_btn = egui::Button::new(
                                RichText::new(play_label)
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_PLAY)
                            .stroke(Stroke::new(1.0, ACCENT_PLAY_HOVER))
                            .corner_radius(CornerRadius::same(2))
                            .min_size(Vec2::new(112.0, 32.0));
                            if ui.add_enabled(!entry.missing, play_btn).clicked() {
                                self.launch_selected();
                            }
                        }

                        // Profile selector
                        if !entry.profiles.is_empty() {
                            let mut sel_prof = entry
                                .default_profile
                                .min(entry.profiles.len().saturating_sub(1));
                            let cur_name = entry.profiles[sel_prof].name.clone();
                            egui::ComboBox::from_id_salt("profile_select")
                                .selected_text(cur_name)
                                .height(200.0)
                                .show_ui(ui, |ui| {
                                    for (i, p) in entry.profiles.iter().enumerate() {
                                        if ui.selectable_value(&mut sel_prof, i, &p.name).changed()
                                        {
                                            self.manifest.entries[entry_idx].default_profile = i;
                                            self.save_manifest();
                                        }
                                    }
                                });
                        }

                        if let Some(prof) = &active_profile
                            && let Some(url) = &prof.url
                            && !url.trim().is_empty()
                            && ui
                                .add_sized([96.0, 32.0], egui::Button::new("OPEN UI"))
                                .on_hover_text(format!("Open {url} in Firefox"))
                                .clicked()
                            && let Err(e) =
                                open_url_in_browser(url, &self.manifest.settings.browser_exe)
                        {
                            self.set_banner(format!("Browser launch failed: {e}"), true);
                        }

                        if ui
                            .add_enabled(
                                app_dir.is_dir(),
                                egui::Button::new("TERMINAL").min_size(Vec2::new(88.0, 32.0)),
                            )
                            .clicked()
                            && let Err(e) = open_terminal(&app_dir)
                        {
                            self.set_banner(format!("Terminal failed: {e}"), true);
                        }

                        if ui
                            .add_enabled(
                                app_dir.is_dir(),
                                egui::Button::new("FOLDER").min_size(Vec2::new(80.0, 32.0)),
                            )
                            .clicked()
                            && let Err(e) = open_folder(&app_dir)
                        {
                            self.set_banner(format!("Explorer failed: {e}"), true);
                        }

                        #[cfg(feature = "bot-panel")]
                        {
                            let is_bot_entry = (entry.group == "discord"
                                || entry.tags.iter().any(|t| {
                                    t.eq_ignore_ascii_case("discord")
                                        || t.eq_ignore_ascii_case("bot")
                                }))
                                && !entry.runtime.to_ascii_lowercase().contains("extension");
                            if is_bot_entry
                                && ui
                                    .add(
                                        egui::Button::new("OPEN IN BOT PANEL")
                                            .min_size(Vec2::new(136.0, 32.0)),
                                    )
                                    .on_hover_text(
                                        "Manage this Discord bot in the embedded Bot Control Panel",
                                    )
                                    .clicked()
                            {
                                let _ = self.bot_panel.select_or_import_library_bot(&entry.id);
                                self.view = WorkspaceView::BotPanel;
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // Metadata & status row
                    ui.horizontal_wrapped(|ui| {
                        if let Some(prof) = entry.active_profile() {
                            ui.label(
                                RichText::new(format!("CMD: {}", profile_summary(prof)))
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.label(RichText::new("  |  ").color(BORDER_CONTROL));
                        }
                        ui.label(
                            RichText::new(format!("PATH: {}", app_dir.display()))
                                .monospace()
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                        if ui.small_button("COPY PATH").clicked() {
                            ui.ctx().copy_text(app_dir.to_string_lossy().to_string());
                            self.set_banner("Copied project path", false);
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let status_str = match &proc_status {
                            ProcessStatus::Idle => "STATUS: IDLE".to_string(),
                            ProcessStatus::Running {
                                pid,
                                started_at,
                                profile_name,
                            } => format!(
                                "STATUS: RUNNING ({profile_name}) · PID {pid} · since {started_at}"
                            ),
                            ProcessStatus::Exited { code, finished_at } => format!(
                                "STATUS: EXITED (code {}) at {finished_at}",
                                code.map(|c| c.to_string())
                                    .unwrap_or_else(|| "signal".to_string())
                            ),
                            ProcessStatus::Failed(e) => format!("STATUS: ERROR ({e})"),
                        };
                        let st_color = match &proc_status {
                            ProcessStatus::Running { .. } => ACCENT_PLAY,
                            ProcessStatus::Failed(_) => ACCENT_ERR,
                            _ => TEXT_SECONDARY,
                        };
                        ui.label(RichText::new(status_str).size(11.5).color(st_color));
                        ui.label(RichText::new("  |  ").color(BORDER_CONTROL));
                        ui.label(
                            RichText::new(format!("RUNS: {}", entry.stats.run_count))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        if let Some(last) = &entry.stats.last_run_at {
                            ui.label(
                                RichText::new(format!("  |  LAST: {last}"))
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });

                ui.add_space(10.0);

                // Embedded Console Output Card
                card_frame(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(ui.available_height());

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("CONSOLE OUTPUT")
                                .size(11.5)
                                .strong()
                                .color(TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("CLEAR").clicked() {
                                self.procs.clear_logs(&entry.id);
                            }
                            if ui.small_button("COPY LOGS").clicked() {
                                let lines = self.procs.copy_logs(&entry.id);
                                let text = lines
                                    .iter()
                                    .map(|l| format!("[{}] {}", l.timestamp, l.text))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ui.ctx().copy_text(text);
                                self.set_banner("Copied console logs", false);
                            }
                            ui.checkbox(&mut self.console_errors_only, "Errors only");
                        });
                    });

                    ui.add_space(6.0);

                    let logs = self.procs.copy_logs(&entry.id);
                    egui::Frame::new()
                        .fill(BG_CANVAS)
                        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    let mut any = false;
                                    for line in &logs {
                                        if self.console_errors_only
                                            && line.stream != LogStream::Stderr
                                        {
                                            continue;
                                        }
                                        any = true;
                                        let color = match line.stream {
                                            LogStream::Stdout => TEXT_PRIMARY,
                                            LogStream::Stderr => ACCENT_ERR,
                                            LogStream::System => ACCENT_SYS,
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "[{}] {}",
                                                line.timestamp, line.text
                                            ))
                                            .monospace()
                                            .size(11.5)
                                            .color(color),
                                        );
                                    }
                                    if !any {
                                        ui.label(
                                            RichText::new(
                                                "No console output yet. Press ▶ PLAY to start.",
                                            )
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                        );
                                    }
                                });
                        });
                });
            });
    }
}
