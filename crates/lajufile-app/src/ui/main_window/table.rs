#[cfg(test)]
use std::path::Path;
use std::time::Duration;

use egui::{Align, Color32, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, Vec2};
use lajufile_core::store::{Download, DownloadStatus};

use super::super::{Action, SortOrder, format::*};
use super::Palette;

pub(super) fn draw_table(
    ui: &mut egui::Ui,
    visible: &[&Download],
    speeds: &std::collections::HashMap<i64, u64>,
    selected: &std::collections::HashSet<i64>,
    _sort_order: &mut SortOrder,
    (lang, palette): (&str, &Palette),
    actions: &mut Vec<Action>,
) {
    let mods = ui.input(|i| i.modifiers);
    let scroll_h = ui.available_height().max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("arc_download_cards")
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (idx, download) in visible.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(10.0);
                }
                let is_selected = selected.contains(&download.id);
                let speed = speeds.get(&download.id).copied().unwrap_or(0);
                draw_download_card(
                    ui,
                    download,
                    speed,
                    is_selected,
                    selected,
                    mods,
                    lang,
                    palette,
                    actions,
                );
            }
            ui.add_space(4.0);
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_download_card(
    ui: &mut egui::Ui,
    download: &Download,
    speed: u64,
    is_selected: bool,
    selected: &std::collections::HashSet<i64>,
    mods: egui::Modifiers,
    lang: &str,
    palette: &Palette,
    actions: &mut Vec<Action>,
) {
    let width = (ui.available_width() - 10.0).max(400.0);
    let card_h = 74.0;
    let is_downloading = download.status == DownloadStatus::Downloading;
    if is_downloading && speed > 0 {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    let bg = if is_selected {
        palette.selected
    } else {
        palette.surface
    };
    let border = if is_selected {
        palette.accent.gamma_multiply(0.6)
    } else {
        palette.border
    };

    let mut actions_left = f32::MAX;
    let frame_res = egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(360.0));
            ui.set_height(card_h - 24.0);

            ui.horizontal_centered(|ui| {
                let t = |en: &str| crate::i18n::translate(lang, en).into_owned();
                let total_w = ui.available_width();
                let actions_w = 208.0_f32.min(total_w * 0.33);
                let progress_w = (total_w * 0.32).clamp(140.0, 280.0);
                let info_w = (total_w - actions_w - progress_w - 28.0).max(140.0);

                // 1. Left: Colorful file-type badge + filename + size/connections subtitle
                ui.allocate_ui_with_layout(
                    Vec2::new(info_w, 50.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        let (badge_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        super::super::icons::paint_download_icon(
                            ui,
                            badge_rect,
                            &download.save_path,
                            &download.file_name,
                            download.category,
                            download.kind == "video",
                            download.status == DownloadStatus::Done,
                        );
                        ui.add_space(12.0);
                        let name_w = (info_w - 54.0).max(80.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_w, 42.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(name_w);
                                ui.set_max_width(name_w);
                                ui.add_space(3.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&download.file_name)
                                            .size(13.0)
                                            .strong()
                                            .color(palette.text),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                                ui.add_space(4.0);
                                let subtitle = build_subtitle(download, lang);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(subtitle).size(11.0).color(palette.muted),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            },
                        );
                    },
                );

                ui.add_space(14.0);

                // 2. Center: Progress bar + % + live speed / status pill + ETA
                ui.allocate_ui_with_layout(
                    Vec2::new(progress_w, 50.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.add_space(7.0);
                        let fraction =
                            progress_fraction(download.size, download.downloaded, download.status);
                        let show_pct = download.status != DownloadStatus::Done;
                        let pct_w = if show_pct { 38.0 } else { 0.0 };
                        let bar_w = (progress_w - pct_w).max(60.0);

                        ui.horizontal(|ui| {
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(bar_w, 14.0), Sense::hover());
                            let track =
                                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_w, 7.0));
                            ui.painter().rect_filled(track, 3.5, palette.track);
                            if fraction > 0.0 {
                                let fill_w = (track.width() * fraction).clamp(7.0, track.width());
                                let fill_rect = Rect::from_min_size(
                                    track.min,
                                    Vec2::new(fill_w, track.height()),
                                );
                                let fill_color = match download.status {
                                    DownloadStatus::Downloading => palette.accent,
                                    DownloadStatus::Done => palette.emerald,
                                    DownloadStatus::Paused | DownloadStatus::Queued => {
                                        palette.faint
                                    }
                                    DownloadStatus::Error => palette.red_bright,
                                };
                                ui.painter().rect_filled(fill_rect, 3.5, fill_color);
                            }
                            if show_pct {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}%",
                                            (fraction * 100.0).round() as u32
                                        ))
                                        .size(11.5)
                                        .strong()
                                        .color(palette.text),
                                    );
                                });
                            }
                        });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.set_width(progress_w);
                            match download.status {
                                DownloadStatus::Downloading => {
                                    let speed_str = if speed > 0 {
                                        format!(
                                            "{}/s",
                                            crate::i18n::format_size_locale(speed, lang)
                                        )
                                    } else {
                                        "Connecting…".to_string()
                                    };
                                    ui.label(
                                        RichText::new(speed_str).size(11.0).color(palette.muted),
                                    );
                                    let eta =
                                        eta_seconds(download.size, download.downloaded, speed);
                                    let eta_str = if eta.is_some() {
                                        format!("{} left", format_eta(eta))
                                    } else {
                                        String::new()
                                    };
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(eta_str).size(11.0).color(palette.muted),
                                        );
                                    });
                                }
                                DownloadStatus::Done => {
                                    let done_lbl = t("Done");
                                    let label = if download.checksum_status.as_deref()
                                        == Some("verified")
                                    {
                                        format!("{done_lbl} ✓")
                                    } else {
                                        done_lbl
                                    };
                                    draw_status_pill(
                                        ui,
                                        &label,
                                        palette.emerald_bright,
                                        palette.emerald.gamma_multiply(0.16),
                                    );
                                }
                                DownloadStatus::Paused => {
                                    draw_status_pill(
                                        ui,
                                        &t("Paused"),
                                        palette.muted,
                                        palette.surface_alt,
                                    );
                                }
                                DownloadStatus::Queued => {
                                    draw_status_pill(
                                        ui,
                                        &t("Queued"),
                                        palette.amber_bright,
                                        palette.amber_bright.gamma_multiply(0.15),
                                    );
                                }
                                DownloadStatus::Error => {
                                    draw_status_pill(
                                        ui,
                                        &t("Failed"),
                                        palette.red_bright,
                                        palette.red_bright.gamma_multiply(0.16),
                                    );
                                }
                            }
                        });
                    },
                );

                ui.add_space(14.0);

                // 3. Right: Clean inline pill action buttons
                let actions_res = ui.allocate_ui_with_layout(
                    Vec2::new(actions_w, 50.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        // Delete button
                        if card_icon_button(ui, CardIcon::Trash, &t("Delete"), palette) {
                            actions.push(Action::ConfirmRemove(
                                vec![download.id],
                                ui.input(|i| i.modifiers.shift),
                            ));
                        }
                        ui.add_space(6.0);
                        // Open Folder button
                        if card_icon_button(ui, CardIcon::Folder, &t("Open folder"), palette) {
                            actions.push(Action::OpenFolder(download.id));
                        }
                        ui.add_space(6.0);
                        // Contextual primary action pill
                        match download.status {
                            DownloadStatus::Downloading | DownloadStatus::Queued => {
                                if card_action_pill(ui, CardIcon::Pause, &t("Pause"), palette) {
                                    actions.push(Action::Pause(download.id));
                                }
                            }
                            DownloadStatus::Paused | DownloadStatus::Error => {
                                if card_action_pill(ui, CardIcon::Play, &t("Resume"), palette) {
                                    actions.push(Action::Resume(download.id));
                                }
                            }
                            DownloadStatus::Done => {
                                if card_action_pill(ui, CardIcon::Open, &t("Open"), palette) {
                                    actions.push(Action::Open(download.id));
                                }
                            }
                        }
                    },
                );
                actions_left = actions_res.response.rect.left();
            });
        });

    // Only register card-level click/context interaction on the non-button region so
    // inline Pause/Resume/Open/Folder/Delete buttons always receive hover & clicks.
    let card_rect = frame_res.response.rect;
    let hit_right = (actions_left - 4.0).clamp(card_rect.left(), card_rect.right());
    let hit_rect = Rect::from_min_max(card_rect.min, egui::pos2(hit_right, card_rect.max.y));
    let response = ui.interact(
        hit_rect,
        ui.make_persistent_id(("arc_card_hit", download.id)),
        Sense::click(),
    );
    if response.clicked() {
        actions.push(Action::SelectRow {
            id: download.id,
            ctrl: mods.ctrl || mods.command,
            shift: mods.shift,
        });
    }
    if response.double_clicked() {
        if download.status == DownloadStatus::Done {
            actions.push(Action::Open(download.id));
        } else {
            actions.push(Action::ShowProgress(download.id));
        }
    }
    response.context_menu(|ui| {
        draw_row_context_menu(ui, download, selected, actions);
    });
}

fn build_subtitle(download: &Download, lang: &str) -> String {
    let size_part = match download.size {
        Some(total) if total > 0 => {
            if download.status == DownloadStatus::Done {
                crate::i18n::format_size_locale(total, lang)
            } else {
                format!(
                    "{} of {}",
                    crate::i18n::format_size_locale(download.downloaded, lang),
                    crate::i18n::format_size_locale(total, lang)
                )
            }
        }
        _ => {
            if download.downloaded > 0 {
                crate::i18n::format_size_locale(download.downloaded, lang)
            } else {
                "—".to_string()
            }
        }
    };
    let tail = match download.status {
        DownloadStatus::Downloading => {
            if download.kind == "video" {
                "Video stream".to_string()
            } else {
                format!("{} connections", download.connections.max(1))
            }
        }
        DownloadStatus::Done => crate::i18n::translate(lang, "Completed").into_owned(),
        DownloadStatus::Paused => crate::i18n::translate(lang, "Paused").into_owned(),
        DownloadStatus::Queued => crate::i18n::translate(lang, "Queued").into_owned(),
        DownloadStatus::Error => download
            .error
            .as_deref()
            .unwrap_or("Error")
            .chars()
            .take(40)
            .collect(),
    };
    format!("{size_part}  •  {tail}")
}

fn draw_status_pill(ui: &mut egui::Ui, label: &str, fg: Color32, bg: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(10.5), fg);
    let rect_size = Vec2::new(galley.size().x + 14.0, 19.0);
    let (rect, _) = ui.allocate_exact_size(rect_size, Sense::hover());
    ui.painter().rect_filled(rect, 9.5, bg);
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
}

#[derive(Clone, Copy)]
enum CardIcon {
    Pause,
    Play,
    Open,
    Folder,
    Trash,
}

fn card_action_pill(ui: &mut egui::Ui, icon: CardIcon, label: &str, palette: &Palette) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(11.5), palette.text);
    let w = 10.0 + 10.0 + 5.0 + galley.size().x + 10.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.hovered() {
        palette.surface_alt
    } else {
        palette.canvas
    };
    let stroke = if response.hovered() {
        palette.accent.gamma_multiply(0.6)
    } else {
        palette.border
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 10.0 + 5.0, rect.center().y),
        Vec2::splat(10.0),
    );
    let icon_color = match icon {
        CardIcon::Pause => palette.amber_bright,
        CardIcon::Play => palette.emerald_bright,
        CardIcon::Open => palette.accent,
        CardIcon::Folder => palette.amber_bright,
        CardIcon::Trash => palette.red_bright,
    };
    paint_card_icon(painter, icon_rect, icon, icon_color);
    painter.galley(
        egui::pos2(
            icon_rect.right() + 5.0,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        palette.text,
    );
    response.clicked()
}

fn card_icon_button(ui: &mut egui::Ui, icon: CardIcon, tooltip: &str, palette: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    let fill = if response.hovered() {
        palette.surface_alt
    } else {
        palette.canvas
    };
    let stroke = if response.hovered() {
        palette.accent.gamma_multiply(0.55)
    } else {
        palette.border
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(11.0));
    let icon_color = match icon {
        CardIcon::Folder => {
            if response.hovered() {
                palette.amber_bright
            } else {
                palette.amber_bright.gamma_multiply(0.82)
            }
        }
        CardIcon::Trash => {
            if response.hovered() {
                palette.red_bright
            } else {
                palette.muted
            }
        }
        _ => palette.muted,
    };
    paint_card_icon(painter, icon_rect, icon, icon_color);
    response.clicked()
}

fn paint_card_icon(painter: &egui::Painter, rect: Rect, icon: CardIcon, color: Color32) {
    let pt = |x: f32, y: f32| {
        egui::pos2(
            rect.left() + (x / 10.0) * rect.width(),
            rect.top() + (y / 10.0) * rect.height(),
        )
    };
    match icon {
        CardIcon::Pause => {
            painter.rect_filled(Rect::from_min_max(pt(1.8, 1.4), pt(3.9, 8.6)), 0.8, color);
            painter.rect_filled(Rect::from_min_max(pt(6.1, 1.4), pt(8.2, 8.6)), 0.8, color);
        }
        CardIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(2.2, 1.2), pt(8.8, 5.0), pt(2.2, 8.8)],
                color,
                Stroke::NONE,
            ));
        }
        CardIcon::Open => {
            painter.line_segment([pt(2.0, 8.0), pt(8.2, 1.8)], Stroke::new(1.3, color));
            painter.line(
                vec![pt(3.8, 1.8), pt(8.2, 1.8), pt(8.2, 6.2)],
                Stroke::new(1.3, color),
            );
        }
        CardIcon::Folder => {
            painter.line(
                vec![
                    pt(1.0, 2.2),
                    pt(4.2, 2.2),
                    pt(5.2, 3.4),
                    pt(9.0, 3.4),
                    pt(9.0, 8.4),
                    pt(1.0, 8.4),
                    pt(1.0, 2.2),
                ],
                Stroke::new(1.2, color),
            );
        }
        CardIcon::Trash => {
            painter.line_segment([pt(1.2, 2.5), pt(8.8, 2.5)], Stroke::new(1.2, color));
            painter.line_segment([pt(3.4, 1.2), pt(6.6, 1.2)], Stroke::new(1.2, color));
            painter.rect_stroke(
                Rect::from_min_max(pt(2.0, 3.5), pt(8.0, 8.8)),
                1.0,
                Stroke::new(1.1, color),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn draw_row_context_menu(
    ui: &mut egui::Ui,
    download: &Download,
    selected: &std::collections::HashSet<i64>,
    actions: &mut Vec<Action>,
) {
    if ui
        .add_enabled(
            download.status == DownloadStatus::Done,
            egui::Button::new("Open"),
        )
        .clicked()
    {
        actions.push(Action::Open(download.id));
        ui.close();
    }
    if ui
        .add_enabled(
            download.status == DownloadStatus::Done,
            egui::Button::new("Open with..."),
        )
        .clicked()
    {
        actions.push(Action::OpenWith(download.id));
        ui.close();
    }
    if ui.button("Open folder").clicked() {
        actions.push(Action::OpenFolder(download.id));
        ui.close();
    }
    if ui.button("Download progress").clicked() {
        actions.push(Action::ShowProgress(download.id));
        ui.close();
    }
    if ui.button("Properties\tAlt+Enter").clicked() {
        actions.push(Action::OpenProperties(download.id));
        ui.close();
    }
    if download.status == DownloadStatus::Done {
        if ui.button("Move / Rename...\tCtrl+M").clicked() {
            actions.push(Action::OpenProperties(download.id));
            ui.close();
        }
        if ui.button("Verify checksum (SHA-256)...").clicked() {
            actions.push(Action::OpenProperties(download.id));
            actions.push(Action::VerifyChecksum(download.id));
            ui.close();
        }
    }
    if ui.button("Copy URL").clicked() {
        actions.push(Action::CopyUrl(download.url.clone()));
        ui.close();
    }
    if ui.button("Copy file path").clicked() {
        actions.push(Action::CopyPath(download.save_path.clone()));
        ui.close();
    }
    ui.separator();
    if ui
        .add_enabled(
            matches!(
                download.status,
                DownloadStatus::Downloading | DownloadStatus::Queued
            ),
            egui::Button::new("Pause"),
        )
        .clicked()
    {
        actions.push(Action::Pause(download.id));
        ui.close();
    }
    if ui
        .add_enabled(
            matches!(
                download.status,
                DownloadStatus::Paused | DownloadStatus::Error
            ),
            egui::Button::new("Resume"),
        )
        .clicked()
    {
        actions.push(Action::Resume(download.id));
        ui.close();
    }
    if download.kind == "http"
        && matches!(
            download.status,
            DownloadStatus::Paused | DownloadStatus::Error
        )
        && ui.button("Refresh link in browser").clicked()
    {
        actions.push(Action::RefreshLink(download.id));
        ui.close();
    }
    if download.status != DownloadStatus::Done && ui.button("Move to top of queue").clicked() {
        actions.push(Action::MoveToTop(download.id));
        ui.close();
    }
    if matches!(
        download.status,
        DownloadStatus::Queued | DownloadStatus::Paused | DownloadStatus::Error
    ) && ui.button("Force start now").clicked()
    {
        actions.push(Action::ForceStart(download.id));
        ui.close();
    }
    if ui
        .add_enabled(
            !matches!(
                download.status,
                DownloadStatus::Downloading | DownloadStatus::Queued
            ),
            egui::Button::new("Redownload"),
        )
        .clicked()
    {
        actions.push(Action::Redownload(download.id));
        ui.close();
    }
    if ui.button("Remove...\tDel").clicked() {
        let ids = if selected.len() > 1 && selected.contains(&download.id) {
            selected.iter().copied().collect()
        } else {
            vec![download.id]
        };
        actions.push(Action::ConfirmRemove(ids, ui.input(|i| i.modifiers.shift)));
        ui.close();
    }
}

pub(super) fn progress_fraction(size: Option<u64>, downloaded: u64, status: DownloadStatus) -> f32 {
    if status == DownloadStatus::Done {
        return 1.0;
    }
    match size {
        Some(total) if total > 0 => (downloaded as f32 / total as f32).clamp(0.0, 1.0),
        _ => 0.0,
    }
}

#[cfg(test)]
pub(super) fn extension_label(file_name: &str) -> String {
    let raw = Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("FILE");
    let upper = raw.to_uppercase();
    let trimmed: String = upper.chars().take(4).collect();
    if trimmed.is_empty() {
        "FILE".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
pub(super) fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
