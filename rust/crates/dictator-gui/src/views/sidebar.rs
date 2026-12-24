use crate::icons::{paint_glyph, paint_icon_tile, IconKind};
use crate::state::{search_settings, AppState, Section};
use crate::theme::{with_alpha, DictatorPalette, SIDEBAR_WIDTH};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// 1-to-1 reproduction of `settings_sidebar.loom`:
/// 220px wide, top SearchField (`text@0.07`), grouped sections with animated sliding
/// selection pill, and bottom 52px rounded-14px animated Status Card with pulsing dot.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    ui.set_min_width(SIDEBAR_WIDTH);
    ui.set_max_width(SIDEBAR_WIDTH);
    ui.spacing_mut().item_spacing = Vec2::ZERO;

    // Top search bar (matching `SearchField` margin top: 14, h: 10, height: 30)
    ui.add_space(14.0);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 0))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(with_alpha(palette.text, 18))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        paint_glyph(ui.painter(), icon_r, IconKind::Search, palette.secondary);
                        ui.add_space(4.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(
                                    egui::RichText::new(lang.t("Search", "Поиск"))
                                        .color(palette.secondary),
                                )
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        );
                        if !state.search_query.is_empty()
                            && ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("×").color(palette.secondary),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                        {
                            state.search_query.clear();
                        }
                        let _ = resp;
                    });
                });
        });
    ui.add_space(10.0);

    // Reserve 70px at the bottom for the status card
    let scroll_h = (ui.available_height() - 72.0).max(120.0);

    egui::ScrollArea::vertical()
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(SIDEBAR_WIDTH);
            let query = state.search_query.trim().to_string();
            if !query.is_empty() {
                let results = search_settings(&query, lang);
                if results.is_empty() {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(lang.t("No settings match", "Ничего не найдено"))
                                .font(FontId::proportional(12.0))
                                .color(palette.secondary),
                        );
                    });
                } else {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(10, 2))
                        .show(ui, |ui| {
                            for item in results {
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(SIDEBAR_WIDTH - 20.0, 40.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(8),
                                        with_alpha(palette.text, 15),
                                    );
                                }
                                let icon_rect = Rect::from_center_size(
                                    Pos2::new(rect.left() + 19.0, rect.center().y),
                                    Vec2::splat(22.0),
                                );
                                paint_icon_tile(
                                    ui.painter(),
                                    icon_rect,
                                    item.section.icon(),
                                    item.section.accent_color(palette),
                                    palette,
                                    false,
                                );
                                ui.painter().text(
                                    Pos2::new(rect.left() + 38.0, rect.center().y - 6.5),
                                    egui::Align2::LEFT_CENTER,
                                    item.title,
                                    FontId::proportional(12.5),
                                    palette.text,
                                );
                                ui.painter().text(
                                    Pos2::new(rect.left() + 38.0, rect.center().y + 7.5),
                                    egui::Align2::LEFT_CENTER,
                                    item.subtitle,
                                    FontId::proportional(10.5),
                                    palette.secondary,
                                );
                                if resp.clicked() {
                                    state.section = item.section;
                                    state.search_query.clear();
                                }
                            }
                        });
                }
                return;
            }

            // Regular grouped navigation list with smooth animated selection pill
            let groups = Section::groups(lang);
            let row_w = SIDEBAR_WIDTH - 20.0;
            let row_h = 34.0;
            let group_h = 28.0;

            // Compute total height and target Y of the active section
            let mut total_h = 0.0_f32;
            let mut target_y = 0.0_f32;
            for (title, items) in &groups {
                if title.is_some() {
                    total_h += group_h;
                }
                for sec in items {
                    if *sec == state.section {
                        target_y = total_h;
                    }
                    total_h += row_h;
                }
            }

            let anim_y = ui.ctx().animate_value_with_time(
                ui.make_persistent_id("dictator_sidebar_selection_y"),
                target_y,
                0.18,
            );

            let (list_rect, _) =
                ui.allocate_exact_size(Vec2::new(SIDEBAR_WIDTH, total_h + 6.0), Sense::hover());
            let origin = Pos2::new(list_rect.left() + 10.0, list_rect.top());

            // Draw sliding selection capsule first
            let sel_rect = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + anim_y + 2.0),
                Vec2::new(row_w, 30.0),
            );
            ui.painter()
                .rect_filled(sel_rect, CornerRadius::same(10), palette.accent);

            let mut cursor_y = 0.0_f32;
            for (title, items) in groups {
                if let Some(group_title) = title {
                    ui.painter().text(
                        Pos2::new(origin.x + 8.0, origin.y + cursor_y + group_h - 8.0),
                        egui::Align2::LEFT_BOTTOM,
                        group_title,
                        FontId::proportional(11.5),
                        palette.secondary,
                    );
                    cursor_y += group_h;
                }
                for sec in items {
                    let row_rect = Rect::from_min_size(
                        Pos2::new(origin.x, origin.y + cursor_y + 2.0),
                        Vec2::new(row_w, 30.0),
                    );
                    let resp = ui.interact(
                        row_rect,
                        ui.make_persistent_id(("sidebar_row", sec)),
                        Sense::click(),
                    );
                    let selected = state.section == sec;
                    if !selected && resp.hovered() {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::same(10),
                            with_alpha(palette.text, 15),
                        );
                    }
                    let icon_rect = Rect::from_center_size(
                        Pos2::new(row_rect.left() + 19.0, row_rect.center().y),
                        Vec2::splat(22.0),
                    );
                    paint_icon_tile(
                        ui.painter(),
                        icon_rect,
                        sec.icon(),
                        sec.accent_color(palette),
                        palette,
                        selected,
                    );
                    let label_col = if selected {
                        palette.accent_text
                    } else {
                        palette.text
                    };
                    ui.painter().text(
                        Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        sec.title(lang),
                        FontId::proportional(13.0),
                        label_col,
                    );

                    // Optional badge pill (e.g. pending approval on Assistant, or recording on Dictation)
                    let badge = match sec {
                        Section::Assistant if state.pending_approval.is_some() => Some("1"),
                        Section::Dictation if state.recorder.is_some() => Some("●"),
                        _ => None,
                    };
                    if let Some(badge_text) = badge {
                        let b_rect = Rect::from_center_size(
                            Pos2::new(row_rect.right() - 16.0, row_rect.center().y),
                            Vec2::new(18.0, 18.0),
                        );
                        let (b_bg, b_fg) = if selected {
                            (palette.accent_text, palette.accent)
                        } else {
                            (palette.rose, Color32::WHITE)
                        };
                        ui.painter()
                            .rect_filled(b_rect, CornerRadius::same(9), b_bg);
                        ui.painter().text(
                            b_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            badge_text,
                            FontId::proportional(10.5),
                            b_fg,
                        );
                    }

                    if resp.clicked() {
                        state.section = sec;
                    }
                    cursor_y += row_h;
                }
            }
        });

    // Bottom Status Card (exact 52px tall, 14px radius, `text@0.06` fill, pulsing dot, circular Play/Stop)
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(10.0);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 0))
            .show(ui, |ui| {
                let card_w = SIDEBAR_WIDTH - 20.0;
                let (rect, card_resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, 52.0), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(14),
                    with_alpha(palette.text, if card_resp.hovered() { 22 } else { 15 }),
                );

                // Status dot + pulsing halo when active
                let (dot_color, status_title, status_sub) = if state.daemon_running {
                    (
                        palette.mint,
                        lang.t("Running", "Запущен"),
                        if state.daemon_bot_running {
                            lang.t("Telegram + Core active", "Telegram и ядро активны")
                        } else {
                            lang.t("Core services active", "Сервисы активны")
                        },
                    )
                } else if state.daemon_last_error.is_some() {
                    (
                        palette.rose,
                        lang.t("Needs attention", "Требует внимания"),
                        lang.t("Check configuration", "Проверьте настройки"),
                    )
                } else if state.has_model_ready() {
                    (
                        palette.amber,
                        lang.t("Ready", "Готов"),
                        lang.t("Click ▶ to start", "Нажмите ▶ для запуска"),
                    )
                } else {
                    (
                        palette.secondary,
                        lang.t("Not set up", "Не настроен"),
                        lang.t("Add API key in Model", "Добавьте ключ в Модель"),
                    )
                };

                let dot_center = Pos2::new(rect.left() + 16.0, rect.top() + 18.0);
                if state.daemon_running {
                    let t = ui.input(|i| i.time) as f32;
                    let phase = (t * 0.9).fract();
                    let halo_r = 4.0 + phase * 7.0;
                    let halo_a = ((1.0 - phase) * 120.0) as u8;
                    ui.painter()
                        .circle_filled(dot_center, halo_r, with_alpha(dot_color, halo_a));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(40));
                }
                ui.painter().circle_filled(dot_center, 4.0, dot_color);

                ui.painter().text(
                    Pos2::new(rect.left() + 26.0, rect.top() + 18.0),
                    egui::Align2::LEFT_CENTER,
                    status_title,
                    FontId::proportional(12.5),
                    palette.text,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 26.0, rect.top() + 35.0),
                    egui::Align2::LEFT_CENTER,
                    status_sub,
                    FontId::proportional(11.0),
                    palette.secondary,
                );

                // Right circular 28x28 action button
                let btn_rect = Rect::from_center_size(
                    Pos2::new(rect.right() - 22.0, rect.center().y),
                    Vec2::splat(28.0),
                );
                let btn_resp = ui.interact(
                    btn_rect,
                    ui.make_persistent_id("sidebar_status_action_btn"),
                    Sense::click(),
                );
                ui.painter().circle_filled(
                    btn_rect.center(),
                    14.0,
                    with_alpha(palette.text, if btn_resp.hovered() { 34 } else { 20 }),
                );
                ui.painter().circle_stroke(
                    btn_rect.center(),
                    14.0,
                    Stroke::new(1.0_f32, palette.hero_border),
                );
                let sym = if state.daemon_running {
                    IconKind::Stop
                } else {
                    IconKind::Play
                };
                paint_glyph(ui.painter(), btn_rect.shrink(8.0), sym, palette.accent);

                if btn_resp.clicked() {
                    if state.daemon_running {
                        state.backend.stop_daemon();
                    } else {
                        state.backend.start_daemon(state.config.clone());
                    }
                } else if card_resp.clicked() {
                    state.section = Section::Home;
                }
            });
    });
}
