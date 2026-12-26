//! The top and bottom bars.

use super::*;

impl LibraryApp {
    pub(super) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PROJECT LIBRARY")
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Unified Workspace Switcher (Library | Bot Panel)
                    let lib_active = self.view == WorkspaceView::Library;
                    let lib_running = self.procs.running_count();
                    let lib_label = if lib_running > 0 {
                        format!("LIBRARY ({lib_running})")
                    } else {
                        "LIBRARY".to_string()
                    };
                    let lib_btn =
                        egui::Button::new(RichText::new(lib_label).size(11.0).strong().color(
                            if lib_active {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            },
                        ))
                        .fill(if lib_active { BG_ACTIVE } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0,
                            if lib_active {
                                TEXT_PRIMARY
                            } else {
                                BORDER_HAIRLINE
                            },
                        ))
                        .corner_radius(CornerRadius::same(2));
                    if ui.add(lib_btn).clicked() {
                        self.view = WorkspaceView::Library;
                    }

                    #[cfg(feature = "bot-panel")]
                    {
                        let bots_active = self.view == WorkspaceView::BotPanel;
                        let bots_running = self.bot_panel.running_local_count();
                        let bots_label = if bots_running > 0 {
                            format!("BOT PANEL ({bots_running})")
                        } else {
                            "BOT PANEL".to_string()
                        };
                        let bots_btn =
                            egui::Button::new(RichText::new(bots_label).size(11.0).strong().color(
                                if bots_active {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                },
                            ))
                            .fill(if bots_active { BG_ACTIVE } else { BG_SURFACE })
                            .stroke(Stroke::new(
                                1.0,
                                if bots_active {
                                    TEXT_PRIMARY
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(2));
                        if ui
                            .add(bots_btn)
                            .on_hover_text("Manage local Windows & Oracle VM Discord bots")
                            .clicked()
                        {
                            self.view = WorkspaceView::BotPanel;
                        }
                    }

                    if self.view == WorkspaceView::Library {
                        ui.add_space(10.0);

                        let search_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search)
                                .id(Id::unique("library_search_input"))
                                .desired_width(210.0)
                                .hint_text("Search apps, tags, runtime  (/)"),
                        );
                        if self.focus_search {
                            search_resp.request_focus();
                            self.focus_search = false;
                        }
                        if !self.search.is_empty() && ui.small_button("×").clicked() {
                            self.search.clear();
                        }

                        ui.add_space(6.0);
                        for (f, label) in [
                            (LibraryFilter::All, "ALL"),
                            (LibraryFilter::Running, "RUNNING"),
                            (LibraryFilter::Pinned, "PINNED"),
                            (LibraryFilter::Archive, "ARCHIVE"),
                        ] {
                            let active = self.filter == f;
                            let btn = egui::Button::new(
                                RichText::new(label).size(11.0).color(if active {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                }),
                            )
                            .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                            .stroke(Stroke::new(
                                1.0,
                                if active {
                                    BORDER_FOCUS
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(2));
                            if ui.add(btn).clicked() {
                                self.filter = f;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("SETTINGS").clicked() {
                                self.settings_modal = Some(self.manifest.settings.clone());
                            }
                            if ui.button("+ ADD").clicked() {
                                self.open_new_modal();
                            }
                            if ui
                                .button("SYNC")
                                .on_hover_text("Scan folders and sync library.json (F5)")
                                .clicked()
                            {
                                self.run_sync(false);
                            }
                        });
                    } else {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("SETTINGS").clicked() {
                                self.settings_modal = Some(self.manifest.settings.clone());
                            }
                        });
                    }
                });
            });
    }

    pub(super) fn draw_bottom_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let apps_running = self.procs.running_count();
                    #[cfg(feature = "bot-panel")]
                    let bots_running = self.bot_panel.running_local_count();
                    #[cfg(not(feature = "bot-panel"))]
                    let bots_running = 0usize;

                    let total = self.manifest.entries.iter().filter(|e| !e.archived).count();
                    let status_color = if apps_running + bots_running > 0 {
                        ACCENT_PLAY
                    } else {
                        TEXT_MUTED
                    };
                    let status_text = if cfg!(feature = "bot-panel") {
                        format!("● {apps_running} apps · {bots_running} bots running")
                    } else {
                        format!("● {apps_running} running")
                    };
                    ui.label(RichText::new(status_text).size(11.5).color(status_color));
                    ui.label(RichText::new(" | ").size(11.5).color(BORDER_CONTROL));
                    ui.label(
                        RichText::new(format!("{total} active projects"))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                    );

                    if let Some((msg, is_err, when)) = &self.banner_message
                        && when.elapsed() < Duration::from_secs(6)
                    {
                        ui.label(RichText::new(" | ").size(11.5).color(BORDER_CONTROL));
                        ui.label(RichText::new(msg).size(11.5).color(if *is_err {
                            ACCENT_ERR
                        } else {
                            ACCENT_SYS
                        }));
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let hint = if self.view == WorkspaceView::Library {
                            "/ Search  ·  ↑↓ Navigate  ·  Enter Play/Stop  ·  F5 Sync"
                        } else {
                            "Unified Local Windows + Oracle SSH Bot Control Panel"
                        };
                        ui.label(RichText::new(hint).size(11.0).color(TEXT_MUTED));
                    });
                });
            });
    }
}
