use crate::icons::{draw_icon_tile, paint_glyph, IconKind};
use crate::motion::{spring_enter, spring_step};
use crate::theme::{
    with_alpha, DictatorPalette, CARD_RADIUS, ICON_TILE_SIZE, PAGE_INSET, PAGE_MAX_WIDTH,
    ROW_MIN_H, ROW_PAD_H, SIDEBAR_WIDTH,
};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2,
};
use std::f32::consts::TAU;

/// Returns an Apple Liquid Glass `egui::Frame` ONLY for floating functional layers
/// (Command Palette, Floating DotScope HUD, Toast) so egui paints the translucent
/// surface and elevation shadow BEHIND child content.
pub fn glass_chrome_frame(radius: f32, palette: &DictatorPalette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.glass_fill)
        .corner_radius(CornerRadius::same(radius.round() as u8))
        .stroke(Stroke::new(1.0_f32, palette.hero_border))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: palette.shadow,
        })
}

/// Paints the 1px luminous Liquid Glass top specular edge highlight onto an
/// already-rendered floating chrome rect.
pub fn paint_glass_highlight(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    palette: &DictatorPalette,
) {
    let inset = radius.clamp(8.0, rect.width() * 0.35);
    painter.line_segment(
        [
            Pos2::new(rect.left() + inset, rect.top() + 1.0),
            Pos2::new(rect.right() - inset, rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, palette.glass_highlight),
    );
}

/// Centered scrollable `SettingsPage` matching Apple HIG inset grouped layout.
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
                        ui.add_space(32.0);
                    },
                );
            });
        });
    let _ = palette;
}

/// `PageHeader` with crisp optical hierarchy (34px icon tile + 24px bold title + 13px subtitle).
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
        draw_icon_tile(ui, icon, accent_color, palette, 34.0, false);
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(title)
                .font(FontId::proportional(24.0))
                .strong()
                .color(palette.text),
        );
    });
    if !subtitle.is_empty() {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(subtitle)
                .font(FontId::proportional(13.0))
                .color(palette.secondary),
        );
    }
    ui.add_space(18.0);
}

pub fn section_caption(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    ui.add_space(22.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(text)
                .font(FontId::proportional(12.5))
                .strong()
                .color(palette.secondary),
        );
    });
    ui.add_space(8.0);
}

pub fn section_note(ui: &mut egui::Ui, palette: &DictatorPalette, text: &str) {
    ui.add_space(7.0);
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

/// Content-layer grouped card (`14px` radius, opaque `palette.card`, subtle hairline + ambient shadow).
pub fn settings_card(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(palette.card)
        .corner_radius(CornerRadius::same(CARD_RADIUS as u8))
        .stroke(Stroke::new(1.0_f32, palette.border))
        .shadow(palette.card_shadow())
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add_contents(ui);
        });
}

/// Compact clickable KPI / telemetry card for dashboard grids.
#[allow(clippy::too_many_arguments)]
pub fn stat_card(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    width: f32,
    icon: IconKind,
    accent: Color32,
    label: &str,
    value: &str,
    detail: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 76.0), Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        palette.surface_hover
    } else if resp.hovered() {
        palette.surface
    } else {
        palette.card
    };
    let border = if resp.hovered() {
        palette.hero_border
    } else {
        palette.border
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CARD_RADIUS as u8), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(CARD_RADIUS as u8),
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let tile = Rect::from_min_size(
        Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
        Vec2::splat(24.0),
    );
    crate::icons::paint_icon_tile(ui.painter(), tile, icon, accent, palette, false);

    ui.painter().text(
        Pos2::new(rect.left() + 44.0, rect.top() + 24.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        palette.secondary,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 24.0),
        egui::Align2::LEFT_CENTER,
        value,
        FontId::proportional(17.0),
        palette.text,
    );
    if !detail.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - 12.0, rect.bottom() - 22.0),
            egui::Align2::RIGHT_CENTER,
            detail,
            FontId::monospace(10.5),
            palette.muted,
        );
    }
    resp.clicked()
}

/// Hairline `RowDivider` inset 54px (after icon) or 16px (no icon).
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

/// `SettingsRow`: 44px min height, 26px icon tile, title/subtitle, right-aligned accessory.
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
                            .font(FontId::proportional(13.5))
                            .color(palette.text),
                    );
                }
                if !subtitle.is_empty() {
                    ui.label(
                        egui::RichText::new(subtitle)
                            .font(FontId::proportional(12.0))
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

/// Clickable drill-down row with zero-latency pointer-down highlight + chevron.
pub fn clickable_row(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    icon: Option<(IconKind, Color32)>,
    title: &str,
    subtitle: &str,
    right_value: &str,
) -> bool {
    let avail_w = ui.available_width();
    let row_h = if subtitle.is_empty() { 44.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());

    // Zero-latency tactile highlight on pointer-down (Apple HIG / Emil Kowalski §1)
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(4.0, 2.0)),
            CornerRadius::same(8),
            with_alpha(palette.text, if palette.is_dark { 22 } else { 16 }),
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(4.0, 2.0)),
            CornerRadius::same(8),
            with_alpha(palette.text, if palette.is_dark { 12 } else { 9 }),
        );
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
            FontId::proportional(13.5),
            palette.text,
        );
    } else {
        ui.painter().text(
            Pos2::new(x, rect.center().y - 8.5),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.5),
            palette.text,
        );
        ui.painter().text(
            Pos2::new(x, rect.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(12.0),
            palette.secondary,
        );
    }
    // Right value + chevron
    let chev_x = rect.right() - ROW_PAD_H - 4.0;
    let cy = rect.center().y;
    let chev_stroke = Stroke::new(1.5_f32, palette.muted);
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
    resp.clicked()
}

/// Real spring-physics Apple pill switch (`UISwitch` / macOS toggle) with
/// pointer-down thumb elongation and interruptible critically-damped motion.
pub fn settings_switch(ui: &mut egui::Ui, palette: &DictatorPalette, value: &mut bool) -> bool {
    let desired = Vec2::new(40.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }

    let target = if *value { 1.0 } else { 0.0 };
    let anim = spring_step(
        ui.ctx(),
        resp.id.with("sw_pos"),
        target,
        0.24,
        0.92,
        palette.reduce_motion,
    )
    .clamp(0.0, 1.0);

    let press_target = if resp.is_pointer_button_down_on() {
        1.0
    } else {
        0.0
    };
    let press = spring_step(
        ui.ctx(),
        resp.id.with("sw_press"),
        press_target,
        0.14,
        1.0,
        palette.reduce_motion,
    )
    .clamp(0.0, 1.0);

    let bg = lerp_color(palette.switch_off, palette.switch_on, anim);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), bg);

    // Subtle thumb elongation on pointer-down (authentic iOS/macOS feel)
    let thumb_h = 18.0;
    let thumb_w = thumb_h + press * 4.5;
    let min_x = rect.left() + 3.0;
    let max_x = rect.right() - 3.0 - thumb_w;
    let thumb_x = egui::lerp(min_x..=max_x, anim);
    let thumb_rect = Rect::from_min_size(
        Pos2::new(thumb_x, rect.center().y - thumb_h * 0.5),
        Vec2::new(thumb_w, thumb_h),
    );
    let thumb_color = if *value && palette.is_dark && palette.monochrome {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    // Tiny shadow under thumb for physical lift
    painter.rect_filled(
        thumb_rect.translate(Vec2::new(0.0, 1.0)),
        CornerRadius::same(9),
        Color32::from_rgba_unmultiplied(0, 0, 0, 42),
    );
    painter.rect_filled(thumb_rect, CornerRadius::same(9), thumb_color);
    changed
}

/// Real interruptible-spring segmented control (`NSSegmentedControl` / iOS pill tabs).
pub fn segmented_control(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    id_salt: &str,
    labels: &[&str],
    selected: &mut usize,
) -> bool {
    let mut changed = false;
    let height = 30.0;
    let pad = 3.0;
    let mut widths: Vec<f32> = Vec::with_capacity(labels.len());
    for label in labels {
        let galley = ui.painter().layout_no_wrap(
            (*label).to_string(),
            FontId::proportional(12.5),
            palette.text,
        );
        widths.push((galley.size().x + 24.0).max(66.0));
    }
    let total_w: f32 = widths.iter().sum::<f32>() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(15), palette.surface);

    let sel_idx = (*selected).min(labels.len().saturating_sub(1));
    let mut target_x = rect.left() + pad;
    for w in widths.iter().take(sel_idx) {
        target_x += *w;
    }
    let target_w = widths.get(sel_idx).copied().unwrap_or(66.0);

    let anim_x = spring_step(
        ui.ctx(),
        ui.make_persistent_id((id_salt, "spring_x")),
        target_x,
        0.26,
        1.0,
        palette.reduce_motion,
    );
    let anim_w = spring_step(
        ui.ctx(),
        ui.make_persistent_id((id_salt, "spring_w")),
        target_w,
        0.26,
        1.0,
        palette.reduce_motion,
    );

    let pill_rect = Rect::from_min_size(
        Pos2::new(anim_x, rect.top() + pad),
        Vec2::new(anim_w, height - pad * 2.0),
    );
    // Subtle lift shadow under active segment pill
    ui.painter().rect_filled(
        pill_rect.translate(Vec2::new(0.0, 1.0)),
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(0, 0, 0, if palette.is_dark { 55 } else { 22 }),
    );
    ui.painter()
        .rect_filled(pill_rect, CornerRadius::same(12), palette.segment_selection);
    ui.painter().rect_stroke(
        pill_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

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
        } else if resp.hovered() {
            blend_toward(palette.secondary, palette.text, 0.35)
        } else {
            palette.secondary
        };
        ui.painter().text(
            slot.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.5),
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
    pill_button(
        ui,
        palette,
        label,
        palette.accent,
        palette.accent_text,
        enabled,
        true,
    )
}

pub fn secondary_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(
        ui,
        palette,
        label,
        palette.surface,
        palette.text,
        enabled,
        false,
    )
}

pub fn destructive_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(
        ui,
        palette,
        label,
        palette.surface,
        palette.rose,
        enabled,
        false,
    )
}

/// Prominent WCAG 4.5:1+ destructive button (`--red-fill` + white label) for critical actions.
pub fn destructive_solid_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button(
        ui,
        palette,
        label,
        palette.destructive_fill,
        Color32::WHITE,
        enabled,
        true,
    )
}

fn pill_button(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    label: &str,
    bg: Color32,
    fg: Color32,
    enabled: bool,
    prominent: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.5), fg);
    let desired = Vec2::new((galley.size().x + 30.0).max(64.0), 30.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    // Zero-latency tactile pointer-down compression (0.965 scale)
    let pressed = enabled && resp.is_pointer_button_down_on();
    let scale = spring_step(
        ui.ctx(),
        resp.id.with("btn_scale"),
        if pressed { 0.965 } else { 1.0 },
        0.14,
        1.0,
        palette.reduce_motion,
    );
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);

    let alpha = if enabled { 255 } else { 115 };
    let fill = if pressed {
        blend_toward(bg, fg, 0.16)
    } else if enabled && resp.hovered() {
        blend_toward(bg, fg, 0.08)
    } else {
        bg
    };

    let radius = (draw_rect.height() * 0.5).round() as u8;
    ui.painter().rect_filled(
        draw_rect,
        CornerRadius::same(radius),
        with_alpha(fill, alpha),
    );
    if prominent && enabled {
        ui.painter().rect_stroke(
            draw_rect,
            CornerRadius::same(radius),
            Stroke::new(
                1.0_f32,
                with_alpha(Color32::WHITE, if palette.is_dark { 36 } else { 52 }),
            ),
            egui::StrokeKind::Inside,
        );
    } else if !prominent && enabled {
        ui.painter().rect_stroke(
            draw_rect,
            CornerRadius::same(radius),
            Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        draw_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        with_alpha(fg, alpha),
    );
    resp
}

/// `StepperPill` (`−  value  +`) with tactile pointer-down press feedback.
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
    let (rect, _) = ui.allocate_exact_size(Vec2::new(104.0, 28.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(14), palette.surface);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    let left_rect = Rect::from_min_size(rect.min, Vec2::new(32.0, 28.0));
    let right_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 32.0, rect.top()),
        Vec2::new(32.0, 28.0),
    );

    let can_dec = *value > min;
    let can_inc = *value < max;

    let dec_resp = ui.interact(
        left_rect,
        ui.make_persistent_id((id_salt, "dec")),
        Sense::click(),
    );
    if can_dec && dec_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            left_rect,
            CornerRadius::same(14),
            with_alpha(palette.text, 22),
        );
    }
    if can_dec && dec_resp.clicked() {
        *value = value.saturating_sub(step).max(min);
        changed = true;
    }

    let inc_resp = ui.interact(
        right_rect,
        ui.make_persistent_id((id_salt, "inc")),
        Sense::click(),
    );
    if can_inc && inc_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            right_rect,
            CornerRadius::same(14),
            with_alpha(palette.text, 22),
        );
    }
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

/// `UsageMeter` (`[bar] 18%` inside right-to-left settings_row accessory).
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
            .layout_no_wrap(text.to_string(), FontId::monospace(11.5), palette.text);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 16.0, 24.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), palette.surface);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::monospace(11.5),
        palette.text,
    );
}

/// Interactive draggable 3D-projected neural particle sphere (`home-hero-brain`)
/// with real velocity handoff + smooth momentum decay on flick release (Apple HIG Motion),
/// subtle synaptic links, and full `reduce_motion` support!
pub fn neural_brain_hero(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    active: bool,
    busy: bool,
    spin_offset: &mut Vec2,
    spin_velocity: &mut Vec2,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::click_and_drag());
    let dt = ui.input(|i| i.stable_dt).clamp(0.004, 0.05);
    let mut triggered_tip = false;

    if resp.dragged() {
        let delta = resp.drag_delta() * 0.024;
        *spin_offset += delta;
        // Track instantaneous angular velocity for smooth momentum handoff on release
        *spin_velocity = delta / dt;
    } else if !palette.reduce_motion {
        // Exponential viscous momentum decay (Apple scroll/orb deceleration feel)
        *spin_offset += *spin_velocity * dt;
        let decay = (-4.2 * dt).exp();
        *spin_velocity *= decay;
        if spin_velocity.length() < 0.01 {
            *spin_velocity = Vec2::ZERO;
        }
    } else {
        *spin_velocity = Vec2::ZERO;
    }

    if resp.drag_stopped() && resp.drag_delta().length() >= 0.0 {
        triggered_tip = true;
    }
    if resp.clicked() {
        triggered_tip = true;
    }

    let t = if palette.reduce_motion {
        0.0
    } else {
        ui.input(|i| i.time) as f32
    };
    let speed = if busy {
        1.75
    } else if active {
        0.58
    } else {
        0.22
    };
    let yaw = t * speed + spin_offset.x;
    let pitch = 0.35 + (t * 0.3).sin() * 0.14 + spin_offset.y;

    let painter = ui.painter();
    let center = rect.center();
    let press_scale = if resp.is_pointer_button_down_on() {
        0.96
    } else {
        1.0
    };
    let radius = (35.0
        + if busy {
            (t * 5.0).sin() * 2.2
        } else {
            (t * 1.7).sin() * 1.0
        })
        * press_scale;

    // Layered dual ambient holographic halo
    let orb_accent = if palette.monochrome {
        palette.text
    } else if active {
        palette.telegram
    } else {
        palette.accent
    };
    painter.circle_filled(
        center,
        radius + 14.0,
        with_alpha(orb_accent, if palette.is_dark { 16 } else { 12 }),
    );
    painter.circle_filled(
        center,
        radius + 7.0,
        with_alpha(orb_accent, if palette.is_dark { 26 } else { 18 }),
    );
    painter.circle_stroke(
        center,
        radius + 10.0,
        Stroke::new(
            1.0_f32,
            with_alpha(orb_accent, if palette.is_dark { 56 } else { 36 }),
        ),
    );

    // Fibonacci sphere of 72 glowing neural dust particles
    let n = 72usize;
    let golden = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut pts: Vec<(f32, Pos2, f32)> = Vec::with_capacity(n);
    for i in 0..n {
        let fi = i as f32 + 0.5;
        let phi = (1.0 - 2.0 * fi / n as f32).acos();
        let theta = TAU * fi / golden;
        let x0 = phi.sin() * theta.cos();
        let y0 = phi.cos();
        let z0 = phi.sin() * theta.sin();

        let x1 = x0 * yaw.cos() - z0 * yaw.sin();
        let z1 = x0 * yaw.sin() + z0 * yaw.cos();
        let y2 = y0 * pitch.cos() - z1 * pitch.sin();
        let z2 = y0 * pitch.sin() + z1 * pitch.cos();

        let p = Pos2::new(center.x + x1 * radius, center.y + y2 * radius);
        let depth = (z2 + 1.0) * 0.5;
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

    // Subtle synaptic connections between nearest front-hemisphere nodes
    let front: Vec<Pos2> = pts
        .iter()
        .filter(|(_, _, d)| *d > 0.68)
        .map(|(_, p, _)| *p)
        .collect();
    for i in 0..front.len() {
        for j in (i + 1)..front.len() {
            let d = front[i].distance(front[j]);
            if d < 15.5 {
                let a = ((1.0 - d / 15.5) * 38.0) as u8;
                painter.line_segment(
                    [front[i], front[j]],
                    Stroke::new(0.8_f32, with_alpha(base_ink, a)),
                );
            }
        }
    }

    for (_, p, depth) in pts {
        let dot_r = 1.15 + depth * 2.05;
        let alpha = (42.0 + depth * 210.0).clamp(35.0, 255.0) as u8;
        painter.circle_filled(p, dot_r, with_alpha(base_ink, alpha));
    }

    if !palette.reduce_motion || spin_velocity.length() > 0.01 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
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
    let w = ui.available_width().min(440.0);
    let h = 58.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(29), palette.surface);
    painter.rect_stroke(
        rect,
        CornerRadius::same(29),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    let t = if palette.reduce_motion {
        0.0
    } else {
        ui.input(|i| i.time) as f32
    };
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
                    125
                }
            } else {
                28
            };
            let dot_r = if lit && (recording || processing) {
                2.3
            } else {
                1.7
            };
            painter.circle_filled(Pos2::new(x, y), dot_r, with_alpha(active_col, alpha));
        }
    }

    if (recording || processing) && !palette.reduce_motion {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(25));
    }
}

/// Spring-animated Liquid Glass floating pill toast (`SettingsToastView`).
pub fn draw_toast(
    ctx: &egui::Context,
    palette: &DictatorPalette,
    message: &str,
    on_dismiss: &mut bool,
) {
    let slide = spring_enter(
        ctx,
        egui::Id::new(("toast_enter", message)),
        24.0,
        0.0,
        0.30,
        1.0,
        palette.reduce_motion,
    );
    let screen = ctx.screen_rect();
    let max_w = (screen.width() - SIDEBAR_WIDTH - 60.0).clamp(240.0, 520.0);
    let area_pos = Pos2::new(
        (screen.left() + SIDEBAR_WIDTH + screen.right()) * 0.5 - max_w * 0.5,
        screen.bottom() - 66.0 + slide,
    );
    egui::Area::new(egui::Id::new("dictator_floating_toast"))
        .fixed_pos(area_pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let resp = glass_chrome_frame(22.0, palette)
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
            paint_glass_highlight(ui.painter(), resp.response.rect, 22.0, palette);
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
