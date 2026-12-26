//! The file explorer and text editor.

use super::*;

impl BotPanelState {
    pub(super) fn draw_explorer_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let disabled = self.exp_busy || self.action_busy;
        let target = bot.target;

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());

            // Navigation toolbar
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!disabled, egui::Button::new("BOT FOLDER"))
                    .clicked()
                {
                    let p = match target {
                        BotTarget::LocalWindows => bot.local_dir.clone(),
                        BotTarget::RemoteOracle => bot.dir.clone(),
                    };
                    self.trigger_explorer_list(p);
                }
                if ui.add_enabled(!disabled, egui::Button::new("HOME")).clicked() {
                    let h = if self.exp_home.is_empty() {
                        match target {
                            BotTarget::LocalWindows => std::env::var("USERPROFILE").unwrap_or_default(),
                            BotTarget::RemoteOracle => "~".to_string(),
                        }
                    } else {
                        self.exp_home.clone()
                    };
                    self.trigger_explorer_list(h);
                }
                if ui.add_enabled(!disabled, egui::Button::new("UP")).clicked() {
                    let up = explorer::parent_path(target, &self.exp_path);
                    self.trigger_explorer_list(up);
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("REFRESH"))
                    .clicked()
                {
                    self.trigger_explorer_list(self.exp_path.clone());
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("+ FOLDER"))
                    .clicked()
                {
                    self.explorer_modal = Some(ExplorerModal {
                        kind: ExplorerDialogKind::Mkdir,
                        target_path: self.exp_path.clone(),
                        input: String::new(),
                        error: None,
                    });
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("+ FILE"))
                    .clicked()
                {
                    self.explorer_modal = Some(ExplorerModal {
                        kind: ExplorerDialogKind::NewFile,
                        target_path: self.exp_path.clone(),
                        input: String::new(),
                        error: None,
                    });
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("UPLOAD FILE"))
                    .clicked()
                    && let Some(picked) = rfd::FileDialog::new().pick_file()
                {
                    self.exp_busy = true;
                    self.exp_status = format!("Uploading {}...", picked.display());
                    let server = self.store.server.clone();
                    let bot_c = bot.clone();
                    let dest_dir = self.exp_path.clone();
                    let tx = self.bg_tx.clone();
                    thread::spawn(move || {
                        let res = explorer::upload_local_file(&server, &bot_c, &picked, &dest_dir)
                            .map(|p| format!("Uploaded to {p}"))
                            .map_err(|e| e.to_string());
                        let _ = tx.send(BgEvent::ExplorerMutated(res));
                    });
                }
            });

            // Path bar + filter
            ui.horizontal(|ui| {
                let path_resp = ui.add_enabled(
                    !disabled,
                    egui::TextEdit::singleline(&mut self.exp_path)
                        .desired_width((ui.available_width() - 290.0).max(160.0))
                        .font(egui::TextStyle::Monospace),
                );
                if ui.add_enabled(!disabled, egui::Button::new("GO")).clicked()
                    || (path_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.trigger_explorer_list(self.exp_path.clone());
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.exp_filter)
                        .desired_width(130.0)
                        .hint_text("Filter files..."),
                );
                ui.checkbox(&mut self.exp_show_hidden, "Hidden");
            });

            // Status strip
            ui.label(
                RichText::new(&self.exp_status)
                    .size(11.0)
                    .color(if self.exp_status_err {
                        ACCENT_ERR
                    } else {
                        TEXT_MUTED
                    }),
            );
            ui.separator();

            // Filtered & sorted entries
            let q = self.exp_filter.trim().to_ascii_lowercase();
            let mut entries: Vec<FileEntry> = self
                .exp_entries
                .iter()
                .filter(|e| self.exp_show_hidden || !e.name.starts_with('.'))
                .filter(|e| q.is_empty() || e.name.to_ascii_lowercase().contains(&q))
                .cloned()
                .collect();
            entries.sort_by(|a, b| {
                let ad = if a.kind == EntryKind::Dir { 0 } else { 1 };
                let bd = if b.kind == EntryKind::Dir { 0 } else { 1 };
                let ord = ad.cmp(&bd).then_with(|| match self.exp_sort_by {
                    "size" => a.size.cmp(&b.size),
                    "mtime" => a.mtime_secs.cmp(&b.mtime_secs),
                    _ => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                });
                if self.exp_sort_asc { ord } else { ord.reverse() }
            });

            let editing = self.exp_open_file.is_some();
            let avail_w = ui.available_width();
            let avail_h = ui.available_height().max(180.0);

            ui.horizontal_top(|ui| {
                // Left: File table
                let list_w = if editing { (avail_w * 0.48).max(260.0) } else { avail_w };
                ui.allocate_ui(Vec2::new(list_w, avail_h), |ui| {
                    egui::Frame::new()
                        .fill(BG_CANVAS)
                        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("explorer_table_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if entries.is_empty() {
                                        ui.label(
                                            RichText::new("No items to display.")
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                        return;
                                    }
                                    for item in &entries {
                                        let full = explorer::join_path(target, &self.exp_path, &item.name);
                                        let is_open = self
                                            .exp_open_file
                                            .as_ref()
                                            .map(|f| f.path == full)
                                            .unwrap_or(false);
                                        egui::Frame::new()
                                            .fill(if is_open { BG_ACTIVE } else { Color32::TRANSPARENT })
                                            .inner_margin(egui::Margin::symmetric(4, 3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    let (tag, col) = match item.kind {
                                                        EntryKind::Dir => ("DIR", TEXT_PRIMARY),
                                                        EntryKind::File => ("FILE", TEXT_SECONDARY),
                                                        EntryKind::BrokenLink => ("BAD", ACCENT_ERR),
                                                        EntryKind::Other => ("OTH", TEXT_MUTED),
                                                    };
                                                    badge(ui, tag, col);

                                                    let name_btn = ui.add(
                                                        egui::Button::new(
                                                            RichText::new(&item.name)
                                                                .size(12.0)
                                                                .color(TEXT_PRIMARY),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE),
                                                    );
                                                    if name_btn.clicked() && !disabled {
                                                        match item.kind {
                                                            EntryKind::Dir => {
                                                                self.trigger_explorer_list(full.clone());
                                                            }
                                                            EntryKind::File => {
                                                                self.trigger_explorer_open(full.clone());
                                                            }
                                                            _ => {}
                                                        }
                                                    }

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            if ui
                                                                .add_enabled(
                                                                    !disabled,
                                                                    egui::Button::new(
                                                                        RichText::new("Del")
                                                                            .size(10.5)
                                                                            .color(ACCENT_ERR),
                                                                    ),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.explorer_modal =
                                                                    Some(ExplorerModal {
                                                                        kind: ExplorerDialogKind::Delete,
                                                                        target_path: full.clone(),
                                                                        input: String::new(),
                                                                        error: None,
                                                                    });
                                                            }
                                                            if ui
                                                                .add_enabled(
                                                                    !disabled,
                                                                    egui::Button::new(
                                                                        RichText::new("Ren").size(10.5),
                                                                    ),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.explorer_modal =
                                                                    Some(ExplorerModal {
                                                                        kind: ExplorerDialogKind::Rename,
                                                                        target_path: full.clone(),
                                                                        input: item.name.clone(),
                                                                        error: None,
                                                                    });
                                                            }
                                                            if target == BotTarget::RemoteOracle
                                                                && item.kind == EntryKind::File
                                                                && ui
                                                                    .add_enabled(
                                                                        !disabled,
                                                                        egui::Button::new(
                                                                            RichText::new("DL").size(10.5),
                                                                        ),
                                                                    )
                                                                    .clicked()
                                                                && let Some(save_to) =
                                                                    rfd::FileDialog::new()
                                                                        .set_file_name(&item.name)
                                                                        .save_file()
                                                            {
                                                                self.exp_busy = true;
                                                                self.exp_status =
                                                                    format!("Downloading {}...", item.name);
                                                                let server = self.store.server.clone();
                                                                let tx = self.bg_tx.clone();
                                                                let rp = full.clone();
                                                                thread::spawn(move || {
                                                                    let res =
                                                                        explorer::download_remote_file(
                                                                            &server, &rp, &save_to,
                                                                        )
                                                                        .map(|sz| {
                                                                            format!(
                                                                                "Downloaded {} ({})",
                                                                                save_to.display(),
                                                                                explorer::format_bytes(
                                                                                    sz as u64
                                                                                )
                                                                            )
                                                                        })
                                                                        .map_err(|e| e.to_string());
                                                                    let _ = tx.send(
                                                                        BgEvent::ExplorerMutated(res),
                                                                    );
                                                                });
                                                            }
                                                            if item.kind == EntryKind::File {
                                                                ui.label(
                                                                    RichText::new(
                                                                        explorer::format_bytes(
                                                                            item.size,
                                                                        ),
                                                                    )
                                                                    .monospace()
                                                                    .size(10.5)
                                                                    .color(TEXT_MUTED),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    }
                                });
                        });
                });

                // Right: Inline text editor
                if let Some(open) = self.exp_open_file.clone() {
                    let dirty = !open.binary && self.exp_editor_buf != open.content;
                    let ed_w = (avail_w - list_w - 8.0).max(240.0);
                    ui.allocate_ui(Vec2::new(ed_w, avail_h), |ui| {
                        egui::Frame::new()
                            .fill(BG_CANVAS)
                            .stroke(Stroke::new(1.0, BORDER_CONTROL))
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&open.name)
                                                .monospace()
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        )
                                        .truncate(),
                                    );
                                    if dirty {
                                        badge(ui, "UNSAVED", ACCENT_WARN_TEXT);
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if ui.small_button("Close").clicked() {
                                                self.exp_open_file = None;
                                                self.exp_editor_buf.clear();
                                            }
                                            if !open.binary
                                                && ui
                                                    .add_enabled(
                                                        !disabled && dirty,
                                                        egui::Button::new("Save"),
                                                    )
                                                    .clicked()
                                            {
                                                self.trigger_explorer_save();
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                                if open.binary {
                                    ui.label(
                                        RichText::new(format!(
                                            "Binary file ({}) cannot be edited as text.",
                                            explorer::format_bytes(open.size as u64)
                                        ))
                                        .color(TEXT_MUTED),
                                    );
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("explorer_editor_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::TextEdit::multiline(&mut self.exp_editor_buf)
                                                    .font(egui::TextStyle::Monospace)
                                                    .desired_width(ui.available_width())
                                                    .desired_rows(20),
                                            );
                                        });
                                }
                            });
                    });
                }
            });
        });
    }
}
