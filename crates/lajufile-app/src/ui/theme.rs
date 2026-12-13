use lajufile_core::settings::Theme;

pub fn apply_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = match theme {
        Theme::Light => egui::Visuals::light(),
        Theme::Dark => egui::Visuals::dark(),
    };

    let (window, panel, accent, text, muted, border) = match theme {
        Theme::Light => (
            egui::Color32::from_rgb(0xDF, 0xEC, 0xEF),
            egui::Color32::WHITE,
            egui::Color32::from_rgb(0x0D, 0x94, 0x88),
            egui::Color32::from_rgb(0x0F, 0x1F, 0x26),
            egui::Color32::from_rgb(0x55, 0x71, 0x7E),
            egui::Color32::from_rgb(0xC4, 0xDA, 0xE0),
        ),
        Theme::Dark => (
            egui::Color32::from_rgb(0x0D, 0x20, 0x27),
            egui::Color32::from_rgb(0x11, 0x17, 0x1E),
            egui::Color32::from_rgb(0x2D, 0xD4, 0xBF),
            egui::Color32::from_rgb(0xEF, 0xF6, 0xF8),
            egui::Color32::from_rgb(0x82, 0x9C, 0xA8),
            egui::Color32::from_rgb(0x20, 0x36, 0x3F),
        ),
    };

    visuals.panel_fill = window;
    visuals.window_fill = panel;
    visuals.extreme_bg_color = window;
    visuals.faint_bg_color = panel;
    visuals.override_text_color = Some(text);
    visuals.window_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.inactive.bg_fill = panel;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, muted);
    visuals.widgets.hovered.bg_fill = accent.gamma_multiply(0.18);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, text);
    visuals.selection.bg_fill = accent.gamma_multiply(0.35);
    visuals.selection.stroke = egui::Stroke::new(1.0, accent);
    visuals.hyperlink_color = accent;
    ctx.set_visuals(visuals);
}
