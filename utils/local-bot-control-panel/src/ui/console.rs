//! The console below the tabs.

use super::*;

impl BotPanelState {
    pub(super) fn draw_console_panel(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;

        // Custom command bar
        ui.horizontal(|ui| {
            let cmd_resp = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut self.custom_cmd)
                    .desired_width((ui.available_width() - 108.0).max(160.0))
                    .font(egui::TextStyle::Monospace)
                    .hint_text(if is_local {
                        "Run PowerShell command in local bot folder..."
                    } else {
                        "Run custom bash command on Oracle VM..."
                    }),
            );
            if ui
                .add_enabled(
                    !busy && !self.custom_cmd.trim().is_empty(),
                    egui::Button::new("RUN CMD"),
                )
                .clicked()
                || (cmd_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !self.custom_cmd.trim().is_empty())
            {
                self.trigger_action("custom", "Custom Command");
            }
        });

        ui.add_space(4.0);

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());

            ui.horizontal_wrapped(|ui| {
                if is_local {
                    for (mode, label) in [
                        (ConsoleMode::BotLiveLogs, "BOT LIVE LOGS"),
                        (ConsoleMode::ActionOutput, "ACTION OUTPUT"),
                    ] {
                        let active = self.console_mode == mode;
                        let btn = egui::Button::new(
                            RichText::new(label).size(10.5).strong().color(if active {
                                TEXT_PRIMARY
                            } else {
                                TEXT_MUTED
                            }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_SURFACE });
                        if ui.add(btn).clicked() {
                            self.console_mode = mode;
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("ACTION & SSH OUTPUT")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                }

                ui.add(
                    egui::TextEdit::singleline(&mut self.output_search)
                        .desired_width(150.0)
                        .hint_text("Search output..."),
                );
                ui.checkbox(&mut self.output_errors_only, "Errors");
                ui.checkbox(&mut self.output_follow, "Follow");

                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("CLEAR").clicked() {
                        if is_local && self.console_mode == ConsoleMode::BotLiveLogs {
                            self.local_mgr.clear_logs(&bot.id);
                        } else {
                            self.action_output.clear();
                        }
                    }
                    if ui.small_button("SAVE").clicked()
                        && let Some(dest) = rfd::FileDialog::new()
                            .set_file_name("bot-panel-output.txt")
                            .save_file()
                    {
                        let lines = self.visible_console_lines(bot, true);
                        let txt = lines
                            .iter()
                            .map(|l| format!("[{}] {}", l.timestamp, l.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let _ = fs::write(dest, txt);
                    }
                    if ui.small_button("COPY").clicked() {
                        let lines = self.visible_console_lines(bot, true);
                        let txt = lines
                            .iter()
                            .map(|l| format!("[{}] {}", l.timestamp, l.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(txt);
                    }
                });
            });

            ui.add_space(4.0);
            let lines = self.visible_console_lines(bot, false);
            egui::Frame::new()
                .fill(BG_CANVAS)
                .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bot_console_scroll")
                        .auto_shrink([false, false])
                        .stick_to_bottom(self.output_follow)
                        .show(ui, |ui| {
                            if lines.is_empty() {
                                ui.label(
                                    RichText::new("No output yet.")
                                        .monospace()
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                                return;
                            }
                            for line in &lines {
                                let col = match line.level {
                                    LogLevel::Normal => TEXT_PRIMARY,
                                    LogLevel::Success => ACCENT_OK_TEXT,
                                    LogLevel::Warn => ACCENT_WARN_TEXT,
                                    LogLevel::Error => ACCENT_ERR,
                                    LogLevel::Header => ACCENT_SYS,
                                };
                                ui.label(
                                    RichText::new(format!("[{}] {}", line.timestamp, line.text))
                                        .monospace()
                                        .size(11.5)
                                        .color(col),
                                );
                            }
                        });
                });
        });
    }

    pub(super) fn visible_console_lines(
        &self,
        bot: &BotProfile,
        unfiltered: bool,
    ) -> Vec<OutputLine> {
        let source: Vec<OutputLine> = if bot.target == BotTarget::LocalWindows
            && self.console_mode == ConsoleMode::BotLiveLogs
        {
            self.local_mgr.copy_logs(&bot.id)
        } else {
            self.action_output.iter().cloned().collect()
        };
        if unfiltered {
            return source;
        }
        let q = self.output_search.trim().to_ascii_lowercase();
        source
            .into_iter()
            .filter(|l| !self.output_errors_only || l.level == LogLevel::Error)
            .filter(|l| q.is_empty() || l.text.to_ascii_lowercase().contains(&q))
            .collect()
    }
}
