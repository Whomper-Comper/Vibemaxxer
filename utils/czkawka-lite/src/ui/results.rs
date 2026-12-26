//! The result lists.

use super::*;

impl DuplicateCheckerApp {
    pub(super) fn draw_central(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                // Toolbar
                ui.horizontal(|ui| {
                    let filter_edit = egui::TextEdit::singleline(&mut self.filter_text)
                        .hint_text("Filter path or filename (/)...")
                        .desired_width(240.0);
                    let resp = ui.add(filter_edit);
                    if self.focus_filter {
                        resp.request_focus();
                        self.focus_filter = false;
                    }

                    if self.output.is_some() {
                        if self.mode == ScanMode::Duplicates {
                            if ui.button("Keep Oldest").clicked() {
                                self.apply_keep_rule(KeepRule::Oldest);
                            }
                            if ui.button("Keep Newest").clicked() {
                                self.apply_keep_rule(KeepRule::Newest);
                            }
                            if ui.button("Keep Shortest Path").clicked() {
                                self.apply_keep_rule(KeepRule::ShortestPath);
                            }
                        } else if ui.button("Select All").clicked() {
                            self.select_all_tidiness();
                        }
                        if ui.button("Clear Selection").clicked() {
                            self.selected.clear();
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let Some(out) = self.output.clone() else {
                    ui.centered_and_justified(|ui| {
                        let msg = if self.active_scan.is_some() {
                            "Scanning..."
                        } else {
                            "Select folders on the left and press ▶ SCAN."
                        };
                        ui.label(RichText::new(msg).color(TEXT_MUTED));
                    });
                    return;
                };

                let q = self.filter_text.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical()
                    .id_salt("results_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match out.mode {
                        ScanMode::Duplicates => self.draw_duplicates_list(ui, &out, &q),
                        ScanMode::EmptyFolders => self.draw_path_list(
                            ui,
                            &out.empty_folders,
                            &q,
                            "No empty folders found.",
                        ),
                        ScanMode::EmptyFiles => {
                            self.draw_record_list(ui, &out.empty_files, &q, "No empty files found.")
                        }
                        ScanMode::TempFiles => self.draw_record_list(
                            ui,
                            &out.temp_files,
                            &q,
                            "No temp / .bak files found.",
                        ),
                    });
            });
    }

    pub(super) fn draw_duplicates_list(&mut self, ui: &mut egui::Ui, out: &ScanOutput, q: &str) {
        if out.groups.is_empty() {
            ui.label(RichText::new("No duplicate files found.").color(TEXT_MUTED));
            return;
        }

        let mut shown = 0usize;
        for (idx, group) in out.groups.iter().enumerate() {
            if !q.is_empty()
                && !group
                    .files
                    .iter()
                    .any(|f| f.path.to_string_lossy().to_ascii_lowercase().contains(q))
            {
                continue;
            }
            shown += 1;
            let collapsed = self.collapsed_groups.contains(&group.hash);
            let checked_in_group = group
                .files
                .iter()
                .filter(|f| self.selected.contains(&f.path))
                .count();
            let all_selected = checked_in_group == group.files.len();

            card_frame(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let toggle_lbl = if collapsed { "▶" } else { "▼" };
                    if ui.small_button(toggle_lbl).clicked() {
                        if collapsed {
                            self.collapsed_groups.remove(&group.hash);
                        } else {
                            self.collapsed_groups.insert(group.hash.clone());
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "Group #{} • {} files • {} each • {} wasted",
                            idx + 1,
                            group.files.len(),
                            format_bytes(group.size),
                            format_bytes(group.wasted_bytes)
                        ))
                        .strong()
                        .size(12.0)
                        .color(TEXT_PRIMARY),
                    );
                    if all_selected {
                        ui.label(
                            RichText::new("ALL COPIES SELECTED")
                                .size(10.5)
                                .strong()
                                .color(ACCENT_ERR),
                        );
                    } else if checked_in_group > 0 {
                        ui.label(
                            RichText::new(format!(
                                "{checked_in_group}/{} selected",
                                group.files.len()
                            ))
                            .size(10.5)
                            .color(ACCENT_SYS),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let short_hash = &group.hash[..group.hash.len().min(12)];
                        ui.label(
                            RichText::new(format!("blake3:{short_hash}"))
                                .monospace()
                                .size(10.5)
                                .color(TEXT_MUTED),
                        );
                    });
                });

                if !collapsed {
                    ui.add_space(4.0);
                    for rec in &group.files {
                        let mut is_sel = self.selected.contains(&rec.path);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut is_sel, "").changed() {
                                if is_sel {
                                    self.selected.insert(rec.path.clone());
                                } else {
                                    self.selected.remove(&rec.path);
                                }
                            }
                            if ui.small_button("OPEN").clicked() {
                                reveal_in_explorer(&rec.path);
                            }
                            ui.label(
                                RichText::new(format_timestamp(rec.modified_unix))
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(rec.path.to_string_lossy().as_ref())
                                    .size(11.5)
                                    .color(if is_sel { ACCENT_WARN } else { TEXT_PRIMARY }),
                            );
                        });
                    }
                }
            });
            ui.add_space(4.0);
        }

        if shown == 0 {
            ui.label(RichText::new("No groups match your filter.").color(TEXT_MUTED));
        }
    }

    pub(super) fn draw_path_list(
        &mut self,
        ui: &mut egui::Ui,
        paths: &[PathBuf],
        q: &str,
        empty_msg: &str,
    ) {
        if paths.is_empty() {
            ui.label(RichText::new(empty_msg).color(TEXT_MUTED));
            return;
        }
        for path in paths {
            let s = path.to_string_lossy();
            if !q.is_empty() && !s.to_ascii_lowercase().contains(q) {
                continue;
            }
            let mut is_sel = self.selected.contains(path);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut is_sel, "").changed() {
                    if is_sel {
                        self.selected.insert(path.clone());
                    } else {
                        self.selected.remove(path);
                    }
                }
                if ui.small_button("OPEN").clicked() {
                    reveal_in_explorer(path);
                }
                ui.label(RichText::new(s.as_ref()).size(11.5).color(TEXT_PRIMARY));
            });
        }
    }

    pub(super) fn draw_record_list(
        &mut self,
        ui: &mut egui::Ui,
        records: &[crate::model::FileRecord],
        q: &str,
        empty_msg: &str,
    ) {
        if records.is_empty() {
            ui.label(RichText::new(empty_msg).color(TEXT_MUTED));
            return;
        }
        for rec in records {
            let s = rec.path.to_string_lossy();
            if !q.is_empty() && !s.to_ascii_lowercase().contains(q) {
                continue;
            }
            let mut is_sel = self.selected.contains(&rec.path);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut is_sel, "").changed() {
                    if is_sel {
                        self.selected.insert(rec.path.clone());
                    } else {
                        self.selected.remove(&rec.path);
                    }
                }
                if ui.small_button("OPEN").clicked() {
                    reveal_in_explorer(&rec.path);
                }
                ui.label(
                    RichText::new(format!("{:>9}", format_bytes(rec.size)))
                        .monospace()
                        .size(11.0)
                        .color(ACCENT_SYS),
                );
                ui.label(
                    RichText::new(format_timestamp(rec.modified_unix))
                        .monospace()
                        .size(11.0)
                        .color(TEXT_SECONDARY),
                );
                ui.label(RichText::new(s.as_ref()).size(11.5).color(TEXT_PRIMARY));
            });
        }
    }
}
