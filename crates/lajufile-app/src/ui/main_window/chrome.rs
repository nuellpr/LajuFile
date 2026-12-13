use egui::{Align, Align2, Color32, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, Vec2};
use lajufile_core::settings::Theme;
use lajufile_core::store::{Category, Download, DownloadStatus};

use super::super::dialogs::lerp_color;
use super::super::{Action, Filter};
use super::Palette;
use crate::app::LajuFileApp;

pub(super) fn draw_menu_bar(
    ui: &mut egui::Ui,
    lang: &str,
    palette: &Palette,
    available_update: Option<&str>,
    actions: &mut Vec<Action>,
) {
    let t = |en: &str| crate::i18n::translate(lang, en).into_owned();
    let rtl = crate::i18n::is_rtl(lang);
    egui::Frame::new()
        .fill(palette.window)
        .inner_margin(Margin::symmetric(14, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(26.0);
            let layout = if rtl {
                Layout::right_to_left(Align::Center)
            } else {
                Layout::left_to_right(Align::Center)
            };
            ui.with_layout(layout, |ui| {
                ui.set_width(ui.available_width());
                ui.menu_button(t("File"), |ui| {
                    if ui.button(t("Add URL...")).clicked() {
                        actions.push(Action::OpenAdd);
                        ui.close();
                    }
                    if ui.button(t("Settings...")).clicked() {
                        actions.push(Action::OpenSettings);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(t("Exit")).clicked() {
                        actions.push(Action::Exit);
                        ui.close();
                    }
                });
                ui.menu_button(t("Tasks"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl+N", t("Add new download...")))
                        .clicked()
                    {
                        actions.push(Action::OpenAdd);
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+B", t("Add batch download...")))
                        .clicked()
                    {
                        actions.push(Action::OpenBatch);
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+F", t("Find download...")))
                        .clicked()
                    {
                        actions.push(Action::FocusSearch);
                        ui.close();
                    }
                    if ui.button(format!("{}\tCtrl+A", t("Select all"))).clicked() {
                        actions.push(Action::SelectAll);
                        ui.close();
                    }
                    if ui.button(t("Export links (.txt)")).clicked() {
                        actions.push(Action::ExportLinks);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(t("Resume all")).clicked() {
                        actions.push(Action::ResumeAll);
                        ui.close();
                    }
                    if ui.button(t("Stop all")).clicked() {
                        actions.push(Action::PauseAll);
                        ui.close();
                    }
                    if ui.button(t("Delete completed")).clicked() {
                        actions.push(Action::RemoveCompleted);
                        ui.close();
                    }
                });
                ui.menu_button(t("View"), |ui| {
                    if ui.button(t("Light")).clicked() {
                        actions.push(Action::SetTheme(Theme::Light));
                        ui.close();
                    }
                    if ui.button(t("Dark")).clicked() {
                        actions.push(Action::SetTheme(Theme::Dark));
                        ui.close();
                    }
                    ui.separator();
                    ui.menu_button(t("Interface size"), |ui| {
                        for pct in [90u32, 100, 115, 125, 150] {
                            if ui.button(format!("{pct}%")).clicked() {
                                actions.push(Action::SetScale(pct));
                                ui.close();
                            }
                        }
                    });
                    if ui.button(t("Language...")).clicked() {
                        actions.push(Action::OpenLanguagePicker);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(t("Floating mini widget")).clicked() {
                        actions.push(Action::ToggleMiniWidget);
                        ui.close();
                    }
                    if ui.button(t("Statistics & Backup...")).clicked() {
                        actions.push(Action::OpenStatsBackup);
                        ui.close();
                    }
                });
                ui.menu_button(t("Help"), |ui| {
                    if ui.button(t("Check for updates...")).clicked() {
                        actions.push(Action::OpenUpdateChecker);
                        ui.close();
                    }
                    if ui.button(t("Browser extension wizard...")).clicked() {
                        actions.push(Action::OpenBrowserWizard);
                        ui.close();
                    }
                    ui.separator();
                    ui.label(concat!("LajuFile ", env!("CARGO_PKG_VERSION")));
                    ui.label("Fast multi-connection download manager");
                });
                let version_layout = if rtl {
                    Layout::left_to_right(Align::Center)
                } else {
                    Layout::right_to_left(Align::Center)
                };
                ui.with_layout(version_layout, |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .size(10.0)
                            .color(palette.faint),
                    );
                    if let Some(tag) = available_update {
                        ui.add_space(8.0);
                        let badge = egui::Button::new(
                            RichText::new(format!("{} {tag}", t("Update available")))
                                .size(10.0)
                                .color(palette.accent_text()),
                        )
                        .fill(palette.accent)
                        .corner_radius(4);
                        if ui.add(badge).clicked() {
                            actions.push(Action::OpenUpdateChecker);
                        }
                    }
                });
            });
        });
}

#[derive(Clone, Copy)]
enum ToolbarIcon {
    Batch,
    Play,
    Pause,
    Clean,
    Gear,
}

#[derive(Clone, Copy)]
enum NavIcon {
    All,
    Unfinished,
    Finished,
}

#[derive(Clone, Copy)]
enum SidebarIcon {
    Nav(NavIcon),
    Category(super::super::icons::IconKey),
}

pub(super) fn draw_floating_actions(
    ui: &mut egui::Ui,
    downloads: &[Download],
    (lang, palette): (&str, &Palette),
    actions: &mut Vec<Action>,
) {
    let has_active = downloads.iter().any(|download| {
        matches!(
            download.status,
            DownloadStatus::Downloading | DownloadStatus::Queued
        )
    });
    let has_paused = downloads.iter().any(|download| {
        matches!(
            download.status,
            DownloadStatus::Paused | DownloadStatus::Error
        )
    });
    let has_completed = downloads
        .iter()
        .any(|download| download.status == DownloadStatus::Done);
    let t = |en: &str| crate::i18n::translate(lang, en).into_owned();

    // Drawn inside a right-to-left layout, so rightmost button comes first.
    if floating_pill_button(ui, ToolbarIcon::Gear, "", true, palette) {
        actions.push(Action::OpenSettings);
    }
    ui.add_space(6.0);
    if has_completed {
        if floating_pill_button(ui, ToolbarIcon::Clean, &t("Clear"), true, palette) {
            actions.push(Action::RemoveCompleted);
        }
        ui.add_space(6.0);
    }
    if floating_pill_button(ui, ToolbarIcon::Play, &t("Resume all"), has_paused, palette) {
        actions.push(Action::ResumeAll);
    }
    ui.add_space(6.0);
    if floating_pill_button(ui, ToolbarIcon::Pause, &t("Stop All"), has_active, palette) {
        actions.push(Action::PauseAll);
    }
    ui.add_space(6.0);
    if floating_pill_button(ui, ToolbarIcon::Batch, &t("Batch"), true, palette) {
        actions.push(Action::OpenBatch);
    }
}

fn floating_pill_button(
    ui: &mut egui::Ui,
    icon: ToolbarIcon,
    label: &str,
    enabled: bool,
    palette: &Palette,
) -> bool {
    let text_color = if enabled { palette.text } else { palette.faint };
    let galley = if label.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(label.to_string(), FontId::proportional(11.5), text_color),
        )
    };
    let width = match &galley {
        Some(g) => 11.0 + 10.0 + 6.0 + g.size().x + 11.0,
        None => 32.0,
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 28.0), sense);
    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let fill = if enabled && response.hovered() {
        palette.surface_alt
    } else {
        palette.surface
    };
    let stroke_color = if enabled && response.hovered() {
        palette.accent.gamma_multiply(0.55)
    } else {
        palette.border
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, stroke_color),
        egui::StrokeKind::Inside,
    );
    let icon_color = if enabled {
        match icon {
            ToolbarIcon::Batch => palette.sky,
            ToolbarIcon::Play => palette.emerald_bright,
            ToolbarIcon::Pause => palette.amber_bright,
            ToolbarIcon::Clean => palette.accent,
            ToolbarIcon::Gear => Color32::from_rgb(0x81, 0x8C, 0xF8),
        }
    } else {
        palette.faint.gamma_multiply(0.55)
    };
    if let Some(g) = galley {
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 11.0 + 5.0, rect.center().y),
            Vec2::splat(10.0),
        );
        paint_toolbar_icon(painter, icon_rect, icon, icon_color);
        painter.galley(
            egui::pos2(icon_rect.right() + 6.0, rect.center().y - g.size().y * 0.5),
            g,
            text_color,
        );
    } else {
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(11.0));
        paint_toolbar_icon(painter, icon_rect, icon, icon_color);
    }
    enabled && response.clicked()
}

fn paint_toolbar_icon(painter: &egui::Painter, rect: Rect, icon: ToolbarIcon, color: Color32) {
    let c = rect.center();
    let pt = |x: f32, y: f32| {
        egui::pos2(
            rect.left() + (x / 10.0) * rect.width(),
            rect.top() + (y / 10.0) * rect.height(),
        )
    };
    match icon {
        ToolbarIcon::Batch => {
            for y in [2.0, 5.0, 8.0] {
                let end = if y > 6.0 { 5.2 } else { 9.0 };
                painter.line_segment([pt(1.0, y), pt(end, y)], Stroke::new(1.3, color));
            }
            painter.line_segment([pt(6.5, 7.8), pt(9.5, 7.8)], Stroke::new(1.3, color));
            painter.line_segment([pt(8.0, 6.3), pt(8.0, 9.3)], Stroke::new(1.3, color));
        }
        ToolbarIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(2.0, 1.2), pt(8.8, 5.0), pt(2.0, 8.8)],
                color,
                Stroke::NONE,
            ));
        }
        ToolbarIcon::Pause => {
            painter.rect_filled(Rect::from_min_max(pt(1.8, 1.2), pt(4.0, 8.8)), 0.8, color);
            painter.rect_filled(Rect::from_min_max(pt(6.0, 1.2), pt(8.2, 8.8)), 0.8, color);
        }
        ToolbarIcon::Clean => {
            painter.line(
                vec![pt(1.0, 5.2), pt(3.2, 7.5), pt(7.8, 2.2)],
                Stroke::new(1.3, color),
            );
            painter.line(vec![pt(4.8, 7.8), pt(9.2, 2.8)], Stroke::new(1.3, color));
        }
        ToolbarIcon::Gear => {
            painter.circle_stroke(c, 2.5, Stroke::new(1.2, color));
            painter.circle_filled(c, 0.9, color);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment([c + dir * 2.8, c + dir * 4.5], Stroke::new(1.2, color));
            }
        }
    }
}

pub(super) fn draw_sidebar(
    ui: &mut egui::Ui,
    app: &mut LajuFileApp,
    downloads: &[Download],
    speeds: &std::collections::HashMap<i64, u64>,
    lang: &str,
    palette: &Palette,
    actions: &mut Vec<Action>,
) -> bool {
    let ctx = ui.ctx().clone();
    let t = |en: &str| crate::i18n::t_ctx(&ctx, en).into_owned();
    let mut speed_card_clicked = false;
    egui::Frame::new()
        .fill(palette.sidebar)
        .inner_margin(Margin {
            left: 14,
            right: 12,
            top: 8,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(206.0);
            let total_h = ui.available_height().max(240.0);
            ui.set_min_height(total_h);

            // Brand header
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                super::super::icons::draw_rounded_graphic(
                    ui,
                    super::super::icons::IconKey::AppLogo,
                    Vec2::splat(26.0),
                    7.0,
                );
                ui.add_space(9.0);
                ui.label(
                    RichText::new("LajuFile")
                        .size(16.0)
                        .strong()
                        .color(palette.text),
                );
            });
            ui.add_space(16.0);

            // Warm coral-peach primary CTA button
            if draw_cta_button(ui, &format!("+  {}", t("Add URL")), palette) {
                actions.push(Action::OpenAdd);
            }
            ui.add_space(14.0);

            // Scrollable category navigation (leaves room for bottom Live Speed mini card)
            let nav_h = (ui.available_height() - 122.0).max(120.0);
            egui::ScrollArea::vertical()
                .id_salt("arc_sidebar_nav")
                .max_height(nav_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let all = downloads.len();
                    let unfinished = downloads
                        .iter()
                        .filter(|download| Filter::Unfinished.matches(download))
                        .count();
                    let finished = downloads
                        .iter()
                        .filter(|download| Filter::Finished.matches(download))
                        .count();

                    if sidebar_row(
                        ui,
                        &t("All downloads"),
                        all,
                        Filter::All,
                        app.filter,
                        Some(SidebarIcon::Nav(NavIcon::All)),
                        palette,
                    ) {
                        app.filter = Filter::All;
                    }
                    ui.add_space(2.0);
                    if sidebar_row(
                        ui,
                        &t("Unfinished"),
                        unfinished,
                        Filter::Unfinished,
                        app.filter,
                        Some(SidebarIcon::Nav(NavIcon::Unfinished)),
                        palette,
                    ) {
                        app.filter = Filter::Unfinished;
                    }
                    ui.add_space(2.0);
                    if sidebar_row(
                        ui,
                        &t("Finished"),
                        finished,
                        Filter::Finished,
                        app.filter,
                        Some(SidebarIcon::Nav(NavIcon::Finished)),
                        palette,
                    ) {
                        app.filter = Filter::Finished;
                    }

                    ui.add_space(10.0);
                    let div = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover())
                        .0;
                    ui.painter()
                        .rect_filled(div, 0.0, palette.border.gamma_multiply(0.65));
                    ui.add_space(8.0);

                    for category in [
                        Category::Video,
                        Category::Compressed,
                        Category::Programs,
                        Category::Documents,
                        Category::Music,
                        Category::Images,
                        Category::Other,
                    ] {
                        let count = downloads
                            .iter()
                            .filter(|download| download.category == category)
                            .count();
                        let filter = Filter::Category(category);
                        if sidebar_row(
                            ui,
                            &t(filter.label()),
                            count,
                            filter,
                            app.filter,
                            Some(SidebarIcon::Category(super::super::icons::category_key(
                                category,
                            ))),
                            palette,
                        ) {
                            app.filter = filter;
                        }
                        ui.add_space(2.0);
                    }
                });

            // Push Live Speed card flush to the bottom of the sidebar
            let remaining = (ui.available_height() - 102.0).max(8.0);
            ui.add_space(remaining);
            if draw_live_speed_card(ui, app, speeds, lang, palette) {
                app.show_speed_popover = !app.show_speed_popover;
                speed_card_clicked = true;
                if app.show_speed_popover {
                    let limit_kbps = app
                        .snapshot
                        .as_ref()
                        .map(|s| s.settings.global_speed_limit_kbps)
                        .unwrap_or(0);
                    app.custom_speed_kbps = limit_kbps.to_string();
                }
            }
        });
    speed_card_clicked
}

fn draw_cta_button(ui: &mut egui::Ui, label: &str, palette: &Palette) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.hovered() {
        lerp_color(palette.cta, Color32::WHITE, 0.12)
    } else {
        palette.cta
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        palette.cta_text,
    );
    response.clicked()
}

fn draw_live_speed_card(
    ui: &mut egui::Ui,
    app: &LajuFileApp,
    speeds: &std::collections::HashMap<i64, u64>,
    lang: &str,
    palette: &Palette,
) -> bool {
    let total_speed: u64 = speeds.values().sum();
    let speed_text = if total_speed > 0 {
        format!("{}/s", crate::i18n::format_size_locale(total_speed, lang))
    } else {
        "0 B/s".to_string()
    };

    // Aggregate recent speed samples aligned from the most recent sample (end)
    // across currently active downloads only, so idle/paused state renders cleanly.
    let mut series: Vec<f32> = Vec::new();
    if total_speed > 0 {
        let active_histories: Vec<&Vec<u64>> = speeds
            .keys()
            .filter_map(|id| app.speed_history.get(id))
            .filter(|v| !v.is_empty())
            .collect();
        let max_len = active_histories
            .iter()
            .map(|v| v.len())
            .max()
            .unwrap_or(0)
            .min(28);
        for offset in (0..max_len).rev() {
            let sum: u64 = active_histories
                .iter()
                .filter_map(|v| {
                    v.len()
                        .checked_sub(1 + offset)
                        .and_then(|idx| v.get(idx).copied())
                })
                .sum();
            series.push(sum as f32);
        }
    }

    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 102.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    let stroke_color = if response.hovered() {
        palette.accent.gamma_multiply(0.65)
    } else {
        palette.border
    };
    painter.rect_filled(rect, 14.0, palette.sidebar_card);
    painter.rect_stroke(
        rect,
        14.0,
        Stroke::new(1.0, stroke_color),
        egui::StrokeKind::Inside,
    );

    painter.text(
        egui::pos2(rect.left() + 14.0, rect.top() + 22.0),
        Align2::LEFT_CENTER,
        speed_text,
        FontId::proportional(18.0),
        palette.text,
    );
    painter.text(
        egui::pos2(rect.left() + 14.0, rect.top() + 41.0),
        Align2::LEFT_CENTER,
        crate::i18n::translate(lang, "Live Speed").as_ref(),
        FontId::proportional(10.5),
        palette.muted,
    );

    // Sparkline graph area at the bottom of the card
    let graph = Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top() + 56.0),
        egui::pos2(rect.right() - 12.0, rect.bottom() - 12.0),
    );
    let peak = series.iter().copied().fold(0.0_f32, f32::max);
    if series.len() >= 2 && peak > 0.0 {
        let step = graph.width() / (series.len() - 1) as f32;
        let pts: Vec<egui::Pos2> = series
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let norm = (val / peak).clamp(0.0, 1.0);
                egui::pos2(
                    graph.left() + i as f32 * step,
                    graph.bottom() - norm * graph.height(),
                )
            })
            .collect();
        // Soft translucent ribbon under the sparkline
        for pair in pts.windows(2) {
            let quad = vec![
                pair[0],
                pair[1],
                egui::pos2(pair[1].x, graph.bottom()),
                egui::pos2(pair[0].x, graph.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(
                quad,
                palette.accent.gamma_multiply(0.14),
                Stroke::NONE,
            ));
        }
        painter.line(pts, Stroke::new(2.0, palette.accent));
    } else {
        // Calm subtle baseline wave when idle
        let y = graph.bottom() - 4.0;
        painter.line_segment(
            [egui::pos2(graph.left(), y), egui::pos2(graph.right(), y)],
            Stroke::new(1.5, palette.accent.gamma_multiply(0.35)),
        );
    }
    response.clicked()
}

fn sidebar_row(
    ui: &mut egui::Ui,
    label: &str,
    count: usize,
    filter: Filter,
    active: Filter,
    icon: Option<SidebarIcon>,
    palette: &Palette,
) -> bool {
    let selected = filter == active;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if selected {
        palette.selected
    } else if response.hovered() {
        palette.sidebar_card.gamma_multiply(0.75)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 9.0, fill);
    if selected {
        ui.painter().rect_stroke(
            rect,
            9.0,
            Stroke::new(1.0, palette.accent.gamma_multiply(0.28)),
            egui::StrokeKind::Inside,
        );
    }
    let mut x = rect.left() + 10.0;
    if let Some(icon) = icon {
        match icon {
            SidebarIcon::Category(key) => {
                let icon_rect = Rect::from_center_size(
                    egui::pos2(x + 10.0, rect.center().y),
                    Vec2::splat(20.0),
                );
                super::super::icons::paint_icon_at(ui, icon_rect, key);
                x += 26.0;
            }
            SidebarIcon::Nav(nav) => {
                let tile_rect = Rect::from_center_size(
                    egui::pos2(x + 10.0, rect.center().y),
                    Vec2::splat(20.0),
                );
                let tile_bg = match nav {
                    NavIcon::All => Color32::from_rgb(0x0D, 0x94, 0x88),
                    NavIcon::Unfinished => Color32::from_rgb(0xF5, 0x9E, 0x0B),
                    NavIcon::Finished => Color32::from_rgb(0x10, 0xB9, 0x81),
                };
                ui.painter().rect_filled(
                    tile_rect,
                    5.5,
                    if selected {
                        tile_bg
                    } else {
                        tile_bg.gamma_multiply(0.85)
                    },
                );
                ui.painter().rect_stroke(
                    tile_rect,
                    5.5,
                    Stroke::new(1.0, Color32::from_white_alpha(32)),
                    egui::StrokeKind::Inside,
                );
                paint_nav_icon(ui.painter(), tile_rect.shrink(4.0), nav, Color32::WHITE);
                x += 26.0;
            }
        }
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        if selected {
            palette.accent
        } else {
            palette.text
        },
    );
    let badge_text = count.to_string();
    let badge_color = if selected {
        palette.accent
    } else {
        palette.muted
    };
    let badge_bg = if selected {
        palette.accent.gamma_multiply(0.14)
    } else {
        palette.surface_alt
    };
    let badge_galley =
        ui.painter()
            .layout_no_wrap(badge_text, FontId::proportional(10.5), badge_color);
    let badge_w = (badge_galley.size().x + 12.0).max(22.0);
    let badge_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 8.0 - badge_w * 0.5, rect.center().y),
        Vec2::new(badge_w, 18.0),
    );
    if selected {
        ui.painter().circle_filled(
            egui::pos2(badge_rect.left() - 8.0, rect.center().y),
            3.0,
            palette.accent,
        );
    }
    ui.painter().rect_filled(badge_rect, 9.0, badge_bg);
    ui.painter().galley(
        egui::pos2(
            badge_rect.center().x - badge_galley.size().x * 0.5,
            badge_rect.center().y - badge_galley.size().y * 0.5,
        ),
        badge_galley,
        badge_color,
    );
    response.clicked()
}

fn paint_nav_icon(painter: &egui::Painter, rect: Rect, icon: NavIcon, color: Color32) {
    let c = rect.center();
    let pt = |x: f32, y: f32| {
        egui::pos2(
            rect.left() + (x / 12.0) * rect.width(),
            rect.top() + (y / 12.0) * rect.height(),
        )
    };
    match icon {
        NavIcon::All => {
            painter.line(
                vec![pt(1.5, 7.0), pt(1.5, 10.2), pt(10.5, 10.2), pt(10.5, 7.0)],
                Stroke::new(1.2, color),
            );
            painter.line_segment([pt(6.0, 1.6), pt(6.0, 7.2)], Stroke::new(1.2, color));
            painter.line(
                vec![pt(3.8, 5.2), pt(6.0, 7.5), pt(8.2, 5.2)],
                Stroke::new(1.2, color),
            );
        }
        NavIcon::Unfinished => {
            painter.circle_stroke(c, 4.6, Stroke::new(1.2, color));
            painter.line(
                vec![pt(6.0, 3.2), pt(6.0, 6.2), pt(8.2, 7.4)],
                Stroke::new(1.2, color),
            );
        }
        NavIcon::Finished => {
            painter.circle_stroke(c, 4.6, Stroke::new(1.2, color));
            painter.line(
                vec![pt(3.5, 6.2), pt(5.3, 8.0), pt(8.6, 4.3)],
                Stroke::new(1.2, color),
            );
        }
    }
}
