use crate::icons::{draw_icon_tile, paint_glyph, IconKind};
use crate::theme::{
    with_alpha, DictatorPalette, CARD_RADIUS, ICON_TILE_SIZE, PAGE_INSET, PAGE_MAX_WIDTH,
    ROW_MIN_H, ROW_PAD_H,
};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2,
};
use std::f32::consts::TAU;

/// Centered scrollable `SettingsPage` matching `prelude.loom`.
pub fn settings_page(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail = ui.available_width();
            let content_w = (avail - PAGE_INSET * 2.0).clamp(320.0, PAGE_MAX_WIDTH);
            let side = ((avail - content_w) * 0.5).max(PAGE_INSET);
            ui.horizontal(|ui| {
                ui.add_space(side);
                ui.allocate_ui_with_layout(
                    Vec2::new(content_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(content_w);
                        ui.set_max_width(content_w);
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                        add_contents(ui);
                        ui.add_space(28.0);
                    },
                );
            });
        });
    let _ = palette;
}

/// `PageHeader` matching `prelude.loom` (28px icon tile + 22px bold title + 13px secondary subtitle).
pub fn page_header(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    icon: IconKind,
    accent_color: Color32,
    title: &str,
    subtitle: &str,
) {
    ui.add_space(24.0);
    ui.horizontal(|ui| {
        draw_icon_tile(ui, icon, accent_color, palette, 28.0, false);
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(title)
                .font(FontId::proportional(22.0))
                .strong()
                .color(palette.text),
        );
    });
    if !subtitle.is_empty() {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(subtitle)
                .font(FontId::proportional(13.0))
                .color(palette.secondary),
        );
    }
    ui.add_space(14.0);
}

pub fn section_caption(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(text)
                .font(FontId::proportional(13.0))
                .strong()
                .color(palette.text),
        );
    });
    ui.add_space(6.0);
}

pub fn section_note(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(text)
                .font(FontId::proportional(12.0))
                .color(palette.secondary),
        );
    });
    ui.add_space(6.0);
}

pub fn section_error(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(text)
                .font(FontId::proportional(12.0))
                .color(palette.rose),
        );
    });
    ui.add_space(6.0);
}

/// `SettingsCard` matching `prelude.loom` (10px corner radius, card fill, subtle border).
pub fn settings_card(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(palette.card)
        .corner_radius(CornerRadius::same(CARD_RADIUS as u8))
        .stroke(Stroke::new(1.0_f32, palette.hero_border))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add_contents(ui);
        });
}

/// Hairline `RowDivider` inset 52px (after icon) or 14px (no icon).
pub fn row_divider(ui: &mut egui::Ui, palette: &DictatorPalette, inset: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + inset, rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, palette.border),
    );
}

/// `SettingsRow` matching `prelude.loom`: 44px min height, 26px icon tile, title/subtitle, right accessory.
pub fn settings_row(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    icon: Option<(IconKind, Color32)>,
    title: &str,
    subtitle: &str,
    accessory: impl FnOnce(&mut egui::Ui),
) {
    let inner = egui::Margin {
        left: ROW_PAD_H as i8,
        right: ROW_PAD_H as i8,
        top: 10,
        bottom: 10,
    };
    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
        ui.set_min_height(ROW_MIN_H - 20.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);
            if let Some((kind, color)) = icon {
                draw_icon_tile(ui, kind, color, palette, ICON_TILE_SIZE, false);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                let text_max = (ui.available_width() - 180.0).max(160.0);
                ui.set_max_width(text_max);
                if !title.is_empty() {
                    ui.label(
                        egui::RichText::new(title)
                            .font(FontId::proportional(13.0))
                            .color(palette.text),
                    );
                }
                if !subtitle.is_empty() {
                    ui.label(
                        egui::RichText::new(subtitle)
                            .font(FontId::proportional(11.5))
                            .color(palette.secondary),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                accessory(ui);
            });
        });
    });
}

/// Clickable `SettingsRow` (like stat rows or drill-down rows with chevron).
pub fn clickable_row(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    icon: Option<(IconKind, Color32)>,
    title: &str,
    subtitle: &str,
    right_value: &str,
) -> bool {
    let id = ui.make_persistent_id((title, subtitle, right_value));
    let avail_w = ui.available_width();
    let row_h = if subtitle.is_empty() { 44.0 } else { 54.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), with_alpha(palette.text, 10));
    }
    let mut x = rect.left() + ROW_PAD_H;
    if let Some((kind, color)) = icon {
        let tile = Rect::from_center_size(
            Pos2::new(x + ICON_TILE_SIZE * 0.5, rect.center().y),
            Vec2::splat(ICON_TILE_SIZE),
        );
        crate::icons::paint_icon_tile(ui.painter(), tile, kind, color, palette, false);
        x += ICON_TILE_SIZE + 12.0;
    }
    if subtitle.is_empty() {
        ui.painter().text(
            Pos2::new(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            palette.text,
        );
    } else {
        ui.painter().text(
            Pos2::new(x, rect.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            palette.text,
        );
        ui.painter().text(
            Pos2::new(x, rect.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(11.5),
            palette.secondary,
        );
    }
    // Right value + chevron
    let chev_x = rect.right() - ROW_PAD_H - 4.0;
    let cy = rect.center().y;
    let chev_stroke = Stroke::new(1.5_f32, palette.secondary);
    ui.painter().line_segment(
        [Pos2::new(chev_x - 4.0, cy - 4.0), Pos2::new(chev_x, cy)],
        chev_stroke,
    );
    ui.painter().line_segment(
        [Pos2::new(chev_x, cy), Pos2::new(chev_x - 4.0, cy + 4.0)],
        chev_stroke,
    );
    if !right_value.is_empty() {
        ui.painter().text(
            Pos2::new(chev_x - 12.0, cy),
            egui::Align2::RIGHT_CENTER,
            right_value,
            FontId::proportional(12.5),
            palette.secondary,
        );
    }
    let _ = id;
    resp.clicked()
}

/// Smoothly animated macOS/Dictator pill switch (`SettingsSwitch`).
pub fn settings_switch(ui: &mut egui::Ui, palette: &DictatorPalette, value: &mut bool) -> bool {
    let desired = Vec2::new(38.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }
    let anim = ui.ctx().animate_bool_responsive(resp.id, *value);
    let bg = lerp_color(palette.switch_off, palette.switch_on, anim);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(11), bg);
    let thumb_r = 8.5;
    let thumb_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), anim);
    let thumb_color = if *value && palette.is_dark && palette.monochrome {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    painter.circle_filled(Pos2::new(thumb_x, rect.center().y), thumb_r, thumb_color);
    changed
}

/// Pill segmented control (`PageTabs` and `SettingsChoice`).
pub fn segmented_control(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    id_salt: &str,
    labels: &[&str],
    selected: &mut usize,
) -> bool {
    let mut changed = false;
    let height = 28.0;
    let pad = 2.5;
    let mut widths: Vec<f32> = Vec::with_capacity(labels.len());
    for label in labels {
        let galley = ui.painter().layout_no_wrap(
            (*label).to_string(),
            FontId::proportional(12.0),
            palette.text,
        );
        widths.push((galley.size().x + 22.0).max(62.0));
    }
    let total_w: f32 = widths.iter().sum::<f32>() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(14), palette.surface);

    let sel_idx = (*selected).min(labels.len().saturating_sub(1));
    let mut target_x = rect.left() + pad;
    for w in widths.iter().take(sel_idx) {
        target_x += *w;
    }
    let target_w = widths.get(sel_idx).copied().unwrap_or(62.0);
    let anim_x =
        ui.ctx()
            .animate_value_with_time(ui.make_persistent_id((id_salt, "x")), target_x, 0.18);
    let anim_w =
        ui.ctx()
            .animate_value_with_time(ui.make_persistent_id((id_salt, "w")), target_w, 0.18);

    let pill_rect = Rect::from_min_size(
        Pos2::new(anim_x, rect.top() + pad),
        Vec2::new(anim_w, height - pad * 2.0),
    );
    ui.painter()
        .rect_filled(pill_rect, CornerRadius::same(11), palette.segment_selection);

    let mut cur_x = rect.left() + pad;
    for (idx, (label, w)) in labels.iter().zip(widths.iter()).enumerate() {
        let slot = Rect::from_min_size(Pos2::new(cur_x, rect.top()), Vec2::new(*w, height));
        let resp = ui.interact(slot, ui.make_persistent_id((id_salt, idx)), Sense::click());
        if resp.clicked() && *selected != idx {
            *selected = idx;
            changed = true;
        }
        let color = if *selected == idx {
            palette.text
        } else {
            palette.secondary
        };
        ui.painter().text(
            slot.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.0),
            color,
        );
        cur_x += *w;
    }
    changed
}

pub fn primary_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(ui, label, palette.accent, palette.accent_text, enabled)
}

pub fn secondary_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(ui, label, palette.surface, palette.accent, enabled)
}

pub fn destructive_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(ui, label, palette.surface, palette.rose, enabled)
}

fn pill_button(
    ui: &mut egui::Ui,
    label: &str,
    bg: Color32,
    fg: Color32,
    enabled: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.5), fg);
    let desired = Vec2::new((galley.size().x + 28.0).max(58.0), 27.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    let alpha = if enabled { 255 } else { 115 };
    let fill = if enabled && resp.hovered() {
        blend_toward(bg, fg, 0.1)
    } else {
        bg
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(13), with_alpha(fill, alpha));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        with_alpha(fg, alpha),
    );
    resp
}

/// `StepperPill` (`−  value  +`) matching `computer.loom`.
pub fn stepper_pill(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    id_salt: &str,
    value: &mut usize,
    min: usize,
    max: usize,
    step: usize,
) -> bool {
    let mut changed = false;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(100.0, 26.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(13), palette.surface);

    let left_rect = Rect::from_min_size(rect.min, Vec2::new(30.0, 26.0));
    let right_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 30.0, rect.top()),
        Vec2::new(30.0, 26.0),
    );

    let can_dec = *value > min;
    let can_inc = *value < max;

    let dec_resp = ui.interact(
        left_rect,
        ui.make_persistent_id((id_salt, "dec")),
        Sense::click(),
    );
    if can_dec && dec_resp.clicked() {
        *value = value.saturating_sub(step).max(min);
        changed = true;
    }
    let inc_resp = ui.interact(
        right_rect,
        ui.make_persistent_id((id_salt, "inc")),
        Sense::click(),
    );
    if can_inc && inc_resp.clicked() {
        *value = (*value + step).min(max);
        changed = true;
    }

    ui.painter().text(
        left_rect.center(),
        egui::Align2::CENTER_CENTER,
        "−",
        FontId::proportional(14.0),
        if can_dec { palette.text } else { palette.muted },
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        value.to_string(),
        FontId::monospace(12.5),
        palette.text,
    );
    ui.painter().text(
        right_rect.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        FontId::proportional(14.0),
        if can_inc { palette.text } else { palette.muted },
    );
    changed
}

/// `UsageMeter` matching `computer.loom` (100x6 rounded bar + monospaced percent).
pub fn usage_meter(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    fraction: f32,
    percent_label: &str,
    bar_color: Color32,
) {
    ui.label(
        egui::RichText::new(percent_label)
            .font(FontId::monospace(12.0))
            .color(palette.text),
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::new(100.0, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), palette.surface);
    let clamped = fraction.clamp(0.0, 1.0);
    let fill_w = (100.0 * clamped).max(6.0);
    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, 6.0));
    let col = if clamped > 0.9 {
        palette.rose
    } else {
        palette.meter_color(bar_color)
    };
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(3), col);
}

pub fn keycap_pill(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), FontId::monospace(12.0), palette.text);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 18.0, 26.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), palette.surface);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Middle,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::monospace(12.0),
        palette.text,
    );
}

/// Interactive draggable 3D-projected neural particle sphere (`home-hero-brain`),
/// mirroring Dictator's iconic Hero mascot with the drag-for-a-tip easter egg!
pub fn neural_brain_hero(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    active: bool,
    busy: bool,
    spin_offset: &mut Vec2,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::click_and_drag());
    let mut triggered_tip = false;
    if resp.dragged() {
        *spin_offset += resp.drag_delta() * 0.025;
    }
    if resp.drag_stopped() && resp.drag_delta().length() >= 0.0 {
        triggered_tip = true;
    }
    if resp.clicked() {
        triggered_tip = true;
    }

    let t = ui.input(|i| i.time) as f32;
    let speed = if busy {
        1.8
    } else if active {
        0.65
    } else {
        0.25
    };
    let yaw = t * speed + spin_offset.x;
    let pitch = 0.35 + (t * 0.3).sin() * 0.15 + spin_offset.y;

    let painter = ui.painter();
    let center = rect.center();
    let radius = 34.0
        + if busy {
            (t * 5.0).sin() * 2.5
        } else {
            (t * 1.8).sin() * 1.2
        };

    // Subtle outer halo
    let halo_col = if active {
        with_alpha(palette.accent, if palette.is_dark { 20 } else { 14 })
    } else {
        with_alpha(palette.secondary, 16)
    };
    painter.circle_filled(center, radius + 9.0, halo_col);

    // Fibonacci sphere of 64 glowing neural dust particles
    let n = 64usize;
    let golden = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut pts: Vec<(f32, Pos2, f32)> = Vec::with_capacity(n);
    for i in 0..n {
        let fi = i as f32 + 0.5;
        let phi = (1.0 - 2.0 * fi / n as f32).acos();
        let theta = TAU * fi / golden;
        let x0 = phi.sin() * theta.cos();
        let y0 = phi.cos();
        let z0 = phi.sin() * theta.sin();

        // Rotate Y then X
        let x1 = x0 * yaw.cos() - z0 * yaw.sin();
        let z1 = x0 * yaw.sin() + z0 * yaw.cos();
        let y2 = y0 * pitch.cos() - z1 * pitch.sin();
        let z2 = y0 * pitch.sin() + z1 * pitch.cos();

        let p = Pos2::new(center.x + x1 * radius, center.y + y2 * radius);
        let depth = (z2 + 1.0) * 0.5; // 0 back .. 1 front
        pts.push((z2, p, depth));
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));

    let base_ink = if palette.monochrome {
        palette.text
    } else if active {
        palette.telegram
    } else {
        palette.secondary
    };

    for (_, p, depth) in pts {
        let dot_r = 1.2 + depth * 2.0;
        let alpha = (45.0 + depth * 200.0).clamp(35.0, 255.0) as u8;
        painter.circle_filled(p, dot_r, with_alpha(base_ink, alpha));
    }

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    triggered_tip
}

/// Live reactive dot-matrix oscilloscope (`DotScope` from `DotScopeMetalView.swift`).
pub fn dot_scope_visualizer(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    samples: &[f32],
    recording: bool,
    processing: bool,
) {
    let w = ui.available_width().min(420.0);
    let h = 58.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(29), palette.surface);
    painter.rect_stroke(
        rect,
        CornerRadius::same(29),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Middle,
    );

    let t = ui.input(|i| i.time) as f32;
    let cols = 28usize;
    let rows = 5usize;
    let pad_x = 24.0;
    let step_x = (rect.width() - pad_x * 2.0) / (cols - 1) as f32;
    let step_y = 7.5;
    let cy = rect.center().y;

    let active_col = if recording {
        if palette.monochrome {
            palette.text
        } else {
            palette.dictation
        }
    } else if processing {
        if palette.monochrome {
            palette.text
        } else {
            palette.violet
        }
    } else {
        palette.secondary
    };

    for col in 0..cols {
        let x = rect.left() + pad_x + col as f32 * step_x;
        let sample = if recording && !samples.is_empty() {
            let idx = (col * samples.len()) / cols;
            (samples[idx] * 4.5).clamp(0.08, 1.0)
        } else if processing {
            let wave = ((t * 5.0 - col as f32 * 0.35).sin() * 0.5 + 0.5).powf(1.5);
            0.18 + wave * 0.72
        } else {
            0.12 + ((t * 1.4 + col as f32 * 0.25).sin() * 0.5 + 0.5) * 0.1
        };

        for row in 0..rows {
            let dist = (row as f32 - (rows as f32 - 1.0) * 0.5).abs() / ((rows as f32 - 1.0) * 0.5);
            let y = cy + (row as f32 - (rows as f32 - 1.0) * 0.5) * step_y;
            let lit = sample >= dist * 0.92;
            let alpha = if lit {
                if recording || processing {
                    235
                } else {
                    110
                }
            } else {
                26
            };
            let dot_r = if lit && (recording || processing) {
                2.3
            } else {
                1.7
            };
            painter.circle_filled(Pos2::new(x, y), dot_r, with_alpha(active_col, alpha));
        }
    }

    if recording || processing {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(25));
    }
}

/// Floating bottom-center pill toast matching `SettingsToastView` in `SettingsWindow.swift`.
pub fn draw_toast(
    ctx: &egui::Context,
    palette: &DictatorPalette,
    message: &str,
    on_dismiss: &mut bool,
) {
    let screen = ctx.screen_rect();
    let max_w = (screen.width() - 280.0).clamp(220.0, 520.0);
    let area_pos = Pos2::new(
        (screen.left() + 220.0 + screen.right()) * 0.5 - max_w * 0.5,
        screen.bottom() - 62.0,
    );
    egui::Area::new(egui::Id::new("dictator_floating_toast"))
        .fixed_pos(area_pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(palette.card)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(22))
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_max_width(max_w);
                    ui.horizontal(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_glyph(ui.painter(), icon_rect, IconKind::Sparkles, palette.accent);
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(message)
                                .font(FontId::proportional(13.0))
                                .color(palette.text),
                        );
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("×")
                                        .font(FontId::proportional(15.0))
                                        .color(palette.secondary),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            *on_dismiss = true;
                        }
                    });
                });
        });
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

fn blend_toward(base: Color32, target: Color32, amount: f32) -> Color32 {
    lerp_color(base, target, amount)
}
