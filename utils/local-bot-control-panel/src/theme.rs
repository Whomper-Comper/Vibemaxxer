//! The shared theme plus the accents only this app uses.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub use gui_theme::*;

pub const ACCENT_OK_TEXT: Color32 = Color32::from_rgb(110, 231, 160); // #6ee7a0
pub const ACCENT_WARN_TEXT: Color32 = Color32::from_rgb(224, 184, 107);
pub const ACCENT_LOCAL: Color32 = ACCENT_OK_TEXT;
pub const ACCENT_REMOTE: Color32 = ACCENT_SYS;

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_CONTROL))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.0).strong().color(color));
        });
}
