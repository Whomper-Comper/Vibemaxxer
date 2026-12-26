//! The shared theme plus the accents only this app uses.

use eframe::egui::Color32;

pub use gui_theme::*;

pub const ACCENT_PLAY: Color32 = ACCENT_OK;
pub const ACCENT_PLAY_HOVER: Color32 = Color32::from_rgb(21, 128, 61); // #15803d
pub const ACCENT_PIN: Color32 = Color32::from_rgb(234, 179, 8); // #eab308
