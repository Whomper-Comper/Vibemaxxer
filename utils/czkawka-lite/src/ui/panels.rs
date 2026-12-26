//! The bars, the sidebar and the delete dialog.

use super::*;

impl DuplicateCheckerApp {
    pub(super) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("cz_top_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CZKAWKA LITE")
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);

                    let scanning = self.active_scan.is_some();
                    for mode in [
                        ScanMode::Duplicates,
                        ScanMode::EmptyFolders,
                        ScanMode::EmptyFiles,
                        ScanMode::TempFiles,
                    ] {
                        let active = self.mode == mode;
                        let btn = egui::Button::new(
                            RichText::new(mode.label())
                                .size(11.0)
                                .strong()
                                .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0,
                            if active {
                                BORDER_FOCUS
                            } else {
                                BORDER_HAIRLINE
                            },
                        ));
                        if ui.add_enabled(!scanning, btn).clicked() && self.mode != mode {
                            self.mode = mode;
                            self.output = None;
                            self.selected.clear();
                            self.last_progress = None;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let export_btn = egui::Button::new(
                            RichText::new("EXPORT JSON")
                                .size(11.0)
                                .color(TEXT_SECONDARY),
                        );
                        if ui
                            .add_enabled(self.output.is_some() && !scanning, export_btn)
                            .clicked()
                        {
                            self.export_json();
                        }

                        if scanning {
                            let stop_btn = egui::Button::new(
                                RichText::new("■ STOP")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_DEL);
                            if ui.add(stop_btn).clicked() {
                                self.stop_scan();
                            }
                        } else {
                            let scan_btn = egui::Button::new(
                                RichText::new("▶ SCAN")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_SCAN);
                            if ui.add(scan_btn).clicked() {
                                self.start_scan();
                            }
                        }
                    });
                });

                if let Some(scan) = &self.active_scan
                    && let Some(prog) = &self.last_progress
                {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let secs = scan.started.elapsed().as_secs_f32();
                        ui.label(
                            RichText::new(format!(
                                "{} • {} ({secs:.1}s)",
                                prog.stage.label(),
                                prog.message
                            ))
                            .size(11.0)
                            .color(ACCENT_SYS),
                        );
                    });
                    let frac = prog.fraction();
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_height(4.0)
                            .fill(ACCENT_SCAN),
                    );
                }
            });
    }

    pub(super) fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("cz_sidebar")
            .default_size(285.0)
            .min_size(240.0)
            .max_size(380.0)
            .frame(panel_frame(BG_PANEL))
            .show(ui, |ui| {
                let scanning = self.active_scan.is_some();

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SCAN FOLDERS")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(!scanning, egui::Button::new("+ ADD"))
                            .clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                            && !self.config.dirs.contains(&folder)
                        {
                            self.config.dirs.push(folder);
                        }
                    });
                });

                // Quick-add common user folders
                ui.horizontal_wrapped(|ui| {
                    for (label, dir) in [
                        ("Downloads", default_user_dir("Downloads")),
                        ("Documents", default_user_dir("Documents")),
                        ("Desktop", default_user_dir("Desktop")),
                        (
                            "Projects",
                            Some(toolkit_core::projects::projects_dir()).filter(|p| p.is_dir()),
                        ),
                    ] {
                        if let Some(p) = dir {
                            let already = self.config.dirs.contains(&p);
                            let chip = egui::Button::new(
                                RichText::new(format!("+ {label}"))
                                    .size(10.5)
                                    .color(if already { TEXT_MUTED } else { TEXT_SECONDARY }),
                            );
                            if ui.add_enabled(!scanning && !already, chip).clicked() {
                                self.config.dirs.push(p);
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                let mut remove_idx: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .id_salt("folders_list")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        if self.config.dirs.is_empty() {
                            ui.label(
                                RichText::new("No folders added.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                        for (idx, dir) in self.config.dirs.iter().enumerate() {
                            card_frame(10)
                                .inner_margin(egui::Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_enabled(
                                            !scanning,
                                            egui::Button::new(RichText::new("×").size(11.0)),
                                        )
                                        .clicked()
                                        .then(|| remove_idx = Some(idx));
                                        ui.label(
                                            RichText::new(dir.to_string_lossy().as_ref())
                                                .size(11.0)
                                                .color(TEXT_PRIMARY),
                                        );
                                    });
                                });
                        }
                    });
                if let Some(idx) = remove_idx {
                    self.config.dirs.remove(idx);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new("OPTIONS")
                        .size(11.0)
                        .strong()
                        .color(TEXT_SECONDARY),
                );
                if self.mode == ScanMode::Duplicates {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Min size (KiB):")
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_enabled(
                            !scanning,
                            egui::TextEdit::singleline(&mut self.min_size_kib_text)
                                .desired_width(64.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        for (lbl, kib) in [
                            ("1B", "0.001"),
                            ("8K", "8"),
                            ("1M", "1024"),
                            ("10M", "10240"),
                        ] {
                            if ui
                                .add_enabled(
                                    !scanning,
                                    egui::Button::new(RichText::new(lbl).size(10.0)),
                                )
                                .clicked()
                            {
                                self.min_size_kib_text = kib.to_string();
                            }
                        }
                    });
                }

                ui.label(
                    RichText::new("Exclude (comma-separated):")
                        .size(11.0)
                        .color(TEXT_SECONDARY),
                );
                ui.add_enabled(
                    !scanning,
                    egui::TextEdit::singleline(&mut self.excludes_csv)
                        .hint_text("*.log, build, dist")
                        .desired_width(f32::INFINITY),
                );

                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.use_default_excludes,
                        "Dev excludes (.git, node_modules, target, .venv)",
                    ),
                );
                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.use_safe_guard,
                        "Safe guard (.libraryignore, runtime DLLs, My Games .bak)",
                    ),
                );
                if self.mode == ScanMode::Duplicates {
                    ui.add_enabled(
                        !scanning,
                        egui::Checkbox::new(
                            &mut self.config.skip_hardlinks,
                            "Skip NTFS hardlinks (file-id)",
                        ),
                    );
                }
                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.skip_reparse_points,
                        "Skip junctions & symlinks",
                    ),
                );

                if let Some(out) = &self.output {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("SCAN SUMMARY")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                    card_frame(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        stat_row(ui, "Files scanned", &out.stats.files_visited.to_string());
                        stat_row(ui, "Dirs walked", &out.stats.dirs_visited.to_string());
                        stat_row(
                            ui,
                            "Hardlinks skipped",
                            &out.stats.skipped_hardlinks.to_string(),
                        );
                        stat_row(ui, "Excluded", &out.stats.skipped_excluded.to_string());
                        stat_row(ui, "Safe-guarded", &out.stats.skipped_protected.to_string());
                        stat_row(
                            ui,
                            "Duration",
                            &format!("{:.2}s", out.stats.duration_ms as f64 / 1000.0),
                        );
                        if out.mode == ScanMode::Duplicates {
                            stat_row(ui, "Duplicate groups", &out.groups.len().to_string());
                            stat_row(ui, "Reclaimable", &format_bytes(out.total_wasted_bytes()));
                        }
                    });
                }
            });
    }

    pub(super) fn draw_bottom_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("cz_bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err, _)) = &self.banner {
                        ui.label(RichText::new(msg).size(11.5).color(if *is_err {
                            ACCENT_ERR
                        } else {
                            TEXT_SECONDARY
                        }));
                    } else {
                        ui.label(
                            RichText::new(
                                "Safe default: moves deleted items to Windows Recycle Bin.",
                            )
                            .size(11.5)
                            .color(TEXT_MUTED),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let sel_count = self.selected.len();
                        let sel_bytes = self.selected_bytes();

                        let perm_btn =
                            egui::Button::new(RichText::new("PERMANENT DELETE").size(11.0).color(
                                if sel_count > 0 {
                                    ACCENT_ERR
                                } else {
                                    TEXT_MUTED
                                },
                            ));
                        if ui.add_enabled(sel_count > 0, perm_btn).clicked() {
                            self.request_delete(DeleteAction::Permanent);
                        }

                        let bin_btn = egui::Button::new(
                            RichText::new(format!(
                                "MOVE TO RECYCLE BIN ({sel_count} • {})",
                                format_bytes(sel_bytes)
                            ))
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                        )
                        .fill(if sel_count > 0 {
                            ACCENT_DEL
                        } else {
                            BG_SURFACE
                        });
                        if ui.add_enabled(sel_count > 0, bin_btn).clicked() {
                            self.request_delete(DeleteAction::RecycleBin);
                        }
                    });
                });
            });
    }

    pub(super) fn draw_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.pending_modal else {
            return;
        };
        let sel_count = self.selected.len();
        let sel_bytes = self.selected_bytes();
        let mut close = false;

        egui::Window::new("Confirm Deletion")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if modal.all_copies_groups > 0 {
                    ui.label(
                        RichText::new(format!(
                            "WARNING: {} duplicate group(s) have ALL copies selected!",
                            modal.all_copies_groups
                        ))
                        .strong()
                        .color(ACCENT_ERR),
                    );
                    ui.label("Deleting all copies in a group cannot be undone if permanent.");
                    ui.add_space(6.0);
                }

                let action_desc = match modal.action {
                    DeleteAction::RecycleBin => "Move to Windows Recycle Bin",
                    DeleteAction::Permanent => "PERMANENTLY DELETE (bypasses Recycle Bin)",
                };
                ui.label(format!(
                    "{action_desc}: {sel_count} item(s) totaling {}?",
                    format_bytes(sel_bytes)
                ));
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let confirm_btn =
                        egui::Button::new(RichText::new("Confirm Delete").color(Color32::WHITE))
                            .fill(ACCENT_DEL);
                    if ui.add(confirm_btn).clicked() {
                        self.perform_delete(modal.action);
                        close = true;
                    }
                    if modal.all_copies_groups > 0
                        && ui.button("Auto-Keep Oldest Instead").clicked()
                    {
                        self.apply_keep_rule(KeepRule::Oldest);
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if close {
            self.pending_modal = None;
        }
    }
}

pub(super) fn stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .monospace()
                    .size(11.0)
                    .color(TEXT_PRIMARY),
            );
        });
    });
}
