use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke, Theme, Visuals};

pub const BG_CANVAS: Color32 = Color32::from_rgb(7, 7, 8);       // #070708
pub const BG_PANEL: Color32 = Color32::from_rgb(17, 17, 20);     // #111114
pub const BG_SURFACE: Color32 = Color32::from_rgb(21, 21, 26);   // #15151a
pub const BG_HOVER: Color32 = Color32::from_rgb(28, 28, 34);     // #1c1c22
pub const BG_ACTIVE: Color32 = Color32::from_rgb(32, 32, 40);    // #202028

pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(27, 27, 32); // #1b1b20
pub const BORDER_CONTROL: Color32 = Color32::from_rgb(42, 42, 51);  // #2a2a33
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(90, 90, 110);   // #5a5a6e

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 240, 244);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 154, 166);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(99, 99, 112);

pub const ACCENT_OK: Color32 = Color32::from_rgb(22, 163, 74);       // #16a34a
pub const ACCENT_OK_TEXT: Color32 = Color32::from_rgb(110, 231, 160);// #6ee7a0
pub const ACCENT_STOP: Color32 = Color32::from_rgb(220, 38, 38);     // #dc2626
pub const ACCENT_STOP_HOVER: Color32 = Color32::from_rgb(185, 28, 28);
pub const ACCENT_WARN: Color32 = Color32::from_rgb(217, 119, 6);     // #d97706
pub const ACCENT_WARN_TEXT: Color32 = Color32::from_rgb(224, 184, 107);
pub const ACCENT_ERR: Color32 = Color32::from_rgb(248, 113, 113);    // #f87171
pub const ACCENT_SYS: Color32 = Color32::from_rgb(138, 168, 214);    // #8aa8d6
pub const ACCENT_LOCAL: Color32 = Color32::from_rgb(110, 231, 160);
pub const ACCENT_REMOTE: Color32 = Color32::from_rgb(138, 168, 214);

/// Applies the Rule 15 sleek, flat, square pure-black theme with zero glow.
pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        let mut v = Visuals::dark();
        v.dark_mode = true;
        v.override_text_color = Some(TEXT_PRIMARY);
        v.weak_text_color = Some(TEXT_SECONDARY);
        v.hyperlink_color = ACCENT_SYS;
        v.faint_bg_color = BG_PANEL;
        v.extreme_bg_color = BG_CANVAS;
        v.text_edit_bg_color = Some(BG_SURFACE);
        v.panel_fill = BG_CANVAS;
        v.window_fill = BG_PANEL;
        v.window_stroke = Stroke::new(1.0, BORDER_CONTROL);
        v.window_corner_radius = CornerRadius::same(2);
        v.menu_corner_radius = CornerRadius::same(2);
        v.window_shadow = Shadow::NONE;
        v.popup_shadow = Shadow::NONE;
        v.window_highlight_topmost = false;
        v.button_frame = true;
        v.collapsing_header_frame = false;
        v.indent_has_left_vline = false;
        v.warn_fg_color = ACCENT_WARN;
        v.error_fg_color = ACCENT_ERR;

        v.selection.bg_fill = BG_ACTIVE;
        v.selection.stroke = Stroke::new(1.0, BORDER_FOCUS);
        v.text_cursor.stroke = Stroke::new(1.5, TEXT_PRIMARY);

        let r2 = CornerRadius::same(2);

        v.widgets.noninteractive.bg_fill = BG_PANEL;
        v.widgets.noninteractive.weak_bg_fill = BG_CANVAS;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_HAIRLINE);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
        v.widgets.noninteractive.corner_radius = r2;

        v.widgets.inactive.bg_fill = BG_SURFACE;
        v.widgets.inactive.weak_bg_fill = BG_SURFACE;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_CONTROL);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        v.widgets.inactive.corner_radius = r2;

        v.widgets.hovered.bg_fill = BG_HOVER;
        v.widgets.hovered.weak_bg_fill = BG_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        v.widgets.hovered.corner_radius = r2;
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = BG_ACTIVE;
        v.widgets.active.weak_bg_fill = BG_ACTIVE;
        v.widgets.active.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        v.widgets.active.corner_radius = r2;
        v.widgets.active.expansion = 0.0;

        v.widgets.open.bg_fill = BG_ACTIVE;
        v.widgets.open.weak_bg_fill = BG_ACTIVE;
        v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
        v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        v.widgets.open.corner_radius = r2;

        style.visuals = v;
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(14);
        style.interaction.tooltip_delay = 0.25;
    });
}

pub fn panel_frame(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(egui::Margin::same(10))
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::same(10))
}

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
