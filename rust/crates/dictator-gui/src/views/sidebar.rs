use crate::icons::{paint_glyph, paint_icon_tile, IconKind};
use crate::motion::spring_step;
use crate::state::{search_settings, AppState, Section};
use crate::theme::{with_alpha, DictatorPalette, SIDEBAR_WIDTH};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// Apple HIG Sidebar (`224px` wide):
/// SearchField with `^K` Command Palette trigger, grouped navigation with
/// interruptible critically-damped spring selection capsule, pointer-down feedback,
/// and Liquid Glass bottom Status Card with pulsing live indicator.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    ui.set_min_width(SIDEBAR_WIDTH);
    ui.set_max_width(SIDEBAR_WIDTH);
    ui.spacing_mut().item_spacing = Vec2::ZERO;

    // Top search bar + `^K` Command Palette pill
    ui.add_space(14.0);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 0))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(palette.card)
                .corner_radius(CornerRadius::same(10))
                .stroke(Stroke::new(1.0_f32, palette.border))
                .inner_margin(egui::Margin::symmetric(9, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        paint_glyph(ui.painter(), icon_r, IconKind::Search, palette.muted);
                        ui.add_space(5.0);
                        let field_w = if state.search_query.is_empty() {
                            (SIDEBAR_WIDTH - 98.0).max(80.0)
                        } else {
                            (SIDEBAR_WIDTH - 80.0).max(80.0)
                        };
                        let _resp = ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text(
                                    egui::RichText::new(lang.t("Search…", "Поиск…"))
                                        .color(palette.muted),
                                )
                                .frame(false)
                                .desired_width(field_w),
                        );
                        if !state.search_query.is_empty() {
                            if ui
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
                        } else {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (pill_r, pill_resp) = ui
                                        .allocate_exact_size(Vec2::new(26.0, 18.0), Sense::click());
                                    let bg = if pill_resp.is_pointer_button_down_on() {
                                        palette.surface_hover
                                    } else if pill_resp.hovered() {
                                        palette.surface_hover
                                    } else {
                                        palette.surface
                                    };
                                    ui.painter().rect_filled(pill_r, CornerRadius::same(5), bg);
                                    ui.painter().rect_stroke(
                                        pill_r,
                                        CornerRadius::same(5),
                                        Stroke::new(1.0_f32, palette.border),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        pill_r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "^K",
                                        FontId::monospace(10.0),
                                        palette.secondary,
                                    );
                                    if pill_resp.clicked() {
                                        state.open_command_palette();
                                    }
                                },
                            );
                        }
                    });
                });
        });
    ui.add_space(10.0);

    // Reserve 78px at the bottom for the status card
    let scroll_h = (ui.available_height() - 78.0).max(120.0);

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
                        .inner_margin(egui::Margin::symmetric(12, 2))
                        .show(ui, |ui| {
                            for item in results {
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(SIDEBAR_WIDTH - 24.0, 42.0),
                                    Sense::click(),
                                );
                                if resp.is_pointer_button_down_on() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(10),
                                        with_alpha(palette.text, 22),
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(10),
                                        with_alpha(palette.text, 12),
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

            // Regular grouped navigation list with smooth tinted spring capsule + left accent indicator
            let groups = Section::groups(lang);
            let row_w = SIDEBAR_WIDTH - 24.0;
            let row_h = 35.0;
            let group_h = 28.0;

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

            let anim_y = spring_step(
                ui.ctx(),
                ui.make_persistent_id("dictator_sidebar_spring_y"),
                target_y,
                0.26,
                1.0,
                palette.reduce_motion,
            );

            let (list_rect, _) =
                ui.allocate_exact_size(Vec2::new(SIDEBAR_WIDTH, total_h + 6.0), Sense::hover());
            let origin = Pos2::new(list_rect.left() + 12.0, list_rect.top());

            // Draw refined tinted spring-gliding selection capsule + crisp left indicator pill
            let sel_rect = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + anim_y + 2.0),
                Vec2::new(row_w, 31.0),
            );
            ui.painter()
                .rect_filled(sel_rect, CornerRadius::same(10), palette.selection_fill());
            ui.painter().rect_stroke(
                sel_rect,
                CornerRadius::same(10),
                Stroke::new(1.0_f32, palette.selection_stroke()),
                egui::StrokeKind::Inside,
            );
            let indicator = Rect::from_min_size(
                Pos2::new(sel_rect.left() + 2.0, sel_rect.center().y - 7.5),
                Vec2::new(3.0, 15.0),
            );
            ui.painter()
                .rect_filled(indicator, CornerRadius::same(2), palette.accent);

            let mut cursor_y = 0.0_f32;
            for (title, items) in groups {
                if let Some(group_title) = title {
                    ui.painter().text(
                        Pos2::new(origin.x + 8.0, origin.y + cursor_y + group_h - 7.0),
                        egui::Align2::LEFT_BOTTOM,
                        group_title.to_uppercase(),
                        FontId::proportional(10.0),
                        palette.muted,
                    );
                    cursor_y += group_h;
                }
                for sec in items {
                    let row_rect = Rect::from_min_size(
                        Pos2::new(origin.x, origin.y + cursor_y + 2.0),
                        Vec2::new(row_w, 31.0),
                    );
                    let resp = ui.interact(
                        row_rect,
                        ui.make_persistent_id(("sidebar_row", sec)),
                        Sense::click(),
                    );
                    let selected = state.section == sec;
                    if !selected && resp.is_pointer_button_down_on() {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::same(10),
                            with_alpha(palette.text, 18),
                        );
                    } else if !selected && resp.hovered() {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::same(10),
                            with_alpha(palette.text, 10),
                        );
                    }
                    let icon_rect = Rect::from_center_size(
                        Pos2::new(row_rect.left() + 22.0, row_rect.center().y),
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
                        palette.text
                    } else if resp.hovered() {
                        palette.text
                    } else {
                        palette.secondary
                    };
                    ui.painter().text(
                        Pos2::new(row_rect.left() + 41.0, row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        sec.title(lang),
                        FontId::proportional(13.0),
                        label_col,
                    );

                    // Live status badge pills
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
                        ui.painter().rect_filled(
                            b_rect,
                            CornerRadius::same(9),
                            palette.destructive_fill,
                        );
                        ui.painter().text(
                            b_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            badge_text,
                            FontId::proportional(10.5),
                            Color32::WHITE,
                        );
                    }

                    if resp.clicked() {
                        state.section = sec;
                    }
                    cursor_y += row_h;
                }
            }
        });

    // Bottom Status Card (clean elevated surface without distracting specular artifact)
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(12.0);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 0))
            .show(ui, |ui| {
                let card_w = SIDEBAR_WIDTH - 24.0;
                let (rect, card_resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, 56.0), Sense::click());
                let fill = if card_resp.is_pointer_button_down_on() {
                    palette.surface_hover
                } else if card_resp.hovered() {
                    palette.surface
                } else {
                    palette.card
                };
                ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(14),
                    Stroke::new(1.0_f32, palette.border),
                    egui::StrokeKind::Inside,
                );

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
                        palette.muted,
                        lang.t("Not set up", "Не настроен"),
                        lang.t("Add API key in Model", "Добавьте ключ в Модель"),
                    )
                };

                let dot_center = Pos2::new(rect.left() + 16.0, rect.top() + 20.0);
                if state.daemon_running && !palette.reduce_motion {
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
                    Pos2::new(rect.left() + 27.0, rect.top() + 20.0),
                    egui::Align2::LEFT_CENTER,
                    status_title,
                    FontId::proportional(12.5),
                    palette.text,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 27.0, rect.top() + 37.0),
                    egui::Align2::LEFT_CENTER,
                    status_sub,
                    FontId::proportional(11.0),
                    palette.secondary,
                );

                // Right circular 30x30 tactile action button
                let btn_rect = Rect::from_center_size(
                    Pos2::new(rect.right() - 22.0, rect.center().y),
                    Vec2::splat(30.0),
                );
                let btn_resp = ui.interact(
                    btn_rect,
                    ui.make_persistent_id("sidebar_status_action_btn"),
                    Sense::click(),
                );
                let btn_r = if btn_resp.is_pointer_button_down_on() {
                    13.8
                } else {
                    15.0
                };
                let btn_bg = if state.daemon_running {
                    with_alpha(palette.rose, if btn_resp.hovered() { 48 } else { 32 })
                } else {
                    with_alpha(palette.accent, if btn_resp.hovered() { 54 } else { 36 })
                };
                let btn_icon_col = if state.daemon_running {
                    palette.rose
                } else {
                    palette.accent
                };
                ui.painter().circle_filled(btn_rect.center(), btn_r, btn_bg);
                ui.painter().circle_stroke(
                    btn_rect.center(),
                    btn_r,
                    Stroke::new(1.0_f32, with_alpha(btn_icon_col, 80)),
                );
                let sym = if state.daemon_running {
                    IconKind::Stop
                } else {
                    IconKind::Play
                };
                paint_glyph(ui.painter(), btn_rect.shrink(9.0), sym, btn_icon_col);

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
