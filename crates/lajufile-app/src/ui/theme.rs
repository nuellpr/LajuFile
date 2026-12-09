use lajufile_core::settings::Theme;

pub fn apply_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = match theme {
        Theme::Light => egui::Visuals::light(),
        Theme::Dark => egui::Visuals::dark(),
    };

    let (window, panel, accent, text, muted, border) = match theme {
        Theme::Light => (
            egui::Color32::from_rgb(0xF6, 0xF8, 0xFB),
            egui::Color32::WHITE,
            egui::Color32::from_rgb(0x1D, 0x63, 0xED),
            egui::Color32::from_rgb(0x0F, 0x17, 0x2A),
            egui::Color32::from_rgb(0x64, 0x74, 0x8B),
            egui::Color32::from_rgb(0xDC, 0xE4, 0xEE),
        ),
        Theme::Dark => (
            egui::Color32::from_rgb(0x0B, 0x0F, 0x17),
            egui::Color32::from_rgb(0x13, 0x1B, 0x29),
            egui::Color32::from_rgb(0x3B, 0x82, 0xF6),
            egui::Color32::from_rgb(0xEB, 0xF1, 0xF8),
            egui::Color32::from_rgb(0x8E, 0xA0, 0xB8),
            egui::Color32::from_rgb(0x23, 0x30, 0x44),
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
