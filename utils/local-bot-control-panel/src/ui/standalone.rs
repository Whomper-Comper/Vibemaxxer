//! The window used when the panel runs on its own.

use super::*;

/// Standalone `eframe::App` wrapper for running Local Bot Control Panel on its own.
pub struct StandaloneBotPanelApp {
    panel: BotPanelState,
    confirm_close: bool,
    allow_close: bool,
}

impl StandaloneBotPanelApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config_path: PathBuf,
        library_root: Option<PathBuf>,
    ) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        Self {
            panel: BotPanelState::new(config_path, library_root),
            confirm_close: false,
            allow_close: false,
        }
    }
}

impl eframe::App for StandaloneBotPanelApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.panel.poll(ctx);

        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.panel.running_local_count() > 0
        {
            self.confirm_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("standalone_bot_top")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("LOCAL BOT CONTROL PANEL")
                            .strong()
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("// WINDOWS LOCAL + ORACLE SSH")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
            });

        egui::Panel::bottom("standalone_bot_bottom")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let running = self.panel.running_local_count();
                    ui.label(
                        RichText::new(format!("● {running} local bot(s) running"))
                            .size(11.0)
                            .color(if running > 0 {
                                ACCENT_OK_TEXT
                            } else {
                                TEXT_MUTED
                            }),
                    );
                    ui.label(RichText::new(" | ").color(BORDER_CONTROL));
                    ui.label(
                        RichText::new(format!("{} saved bot(s)", self.panel.store.bots.len()))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
            });

        let ctx = ui.ctx().clone();
        self.panel.show_embedded(ui, &ctx);

        if self.confirm_close {
            egui::Window::new("Local Bots Still Running")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label(format!(
                        "{} local bot(s) are still running.",
                        self.panel.running_local_count()
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            RichText::new("Stop All & Quit").color(Color32::WHITE),
                        )
                        .fill(ACCENT_STOP);
                        if ui.add(btn).clicked() {
                            self.panel.stop_all_local();
                            self.confirm_close = false;
                            self.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_close = false;
                        }
                    });
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.panel.stop_all_local();
    }
}

pub fn make_search_id() -> Id {
    Id::unique("bot_panel_search")
}
