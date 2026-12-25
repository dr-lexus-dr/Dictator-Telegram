use crate::theme::DictatorPalette;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;

/// Crisp vector icon identifiers matching `Section.symbol` and `LoomScreens`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Assistant,
    Waveform,
    Cpu,
    Computer,
    Plugins,
    Memory,
    Telegram,
    System,
    Secrets,
    Updates,
    Search,
    Sparkles,
    Shield,
    Terminal,
    Clock,
    Bolt,
    Globe,
    Check,
    Sliders,
    Key,
    Mic,
    Folder,
    Play,
    Stop,
    Ellipsis,
    Activity,
    Power,
    Sun,
    Contrast,
}

/// Draws a rounded-7px Dictator icon tile (26x26 default, or 22x22 in sidebar)
/// with an anti-aliased vector glyph inside.
pub fn draw_icon_tile(
    ui: &mut egui::Ui,
    icon: IconKind,
    accent_color: Color32,
    palette: &DictatorPalette,
    size: f32,
    selected: bool,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon_tile(ui.painter(), rect, icon, accent_color, palette, selected);
    rect
}

pub fn paint_icon_tile(
    painter: &egui::Painter,
    rect: Rect,
    icon: IconKind,
    accent_color: Color32,
    palette: &DictatorPalette,
    selected: bool,
) {
    let radius = (rect.width() * 0.28).round().max(6.0) as u8;
    let bg = palette.tile_bg(accent_color, selected);
    let ink = palette.tile_ink_for(accent_color, selected);
    painter.rect_filled(rect, CornerRadius::same(radius), bg);
    if !selected && !palette.monochrome {
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(
                1.0_f32,
                crate::theme::with_alpha(accent_color, if palette.is_dark { 58 } else { 42 }),
            ),
            egui::StrokeKind::Inside,
        );
    }
    paint_glyph(painter, rect.shrink(rect.width() * 0.22), icon, ink);
}

/// Draws a bare anti-aliased vector glyph into `rect`.
pub fn paint_glyph(painter: &egui::Painter, rect: Rect, icon: IconKind, color: Color32) {
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let r = w.min(h) * 0.5;
    let sw = (w * 0.125).clamp(1.25, 2.2);
    let stroke = Stroke::new(sw, color);

    match icon {
        IconKind::Home => {
            let roof = [
                Pos2::new(rect.left(), c.y - h * 0.04),
                Pos2::new(c.x, rect.top() + h * 0.04),
                Pos2::new(rect.right(), c.y - h * 0.04),
            ];
            painter.line_segment([roof[0], roof[1]], stroke);
            painter.line_segment([roof[1], roof[2]], stroke);
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + w * 0.18, c.y - h * 0.04),
                Pos2::new(rect.right() - w * 0.18, rect.bottom() - h * 0.05),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        IconKind::Assistant => {
            let bubble = Rect::from_min_max(
                Pos2::new(rect.left() + w * 0.05, rect.top() + h * 0.1),
                Pos2::new(rect.right() - w * 0.05, rect.bottom() - h * 0.22),
            );
            painter.rect_stroke(
                bubble,
                CornerRadius::same(4),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left() + w * 0.24, bubble.bottom()),
                    Pos2::new(rect.left() + w * 0.14, rect.bottom() - h * 0.04),
                ],
                stroke,
            );
            painter.circle_filled(
                Pos2::new(c.x - w * 0.18, bubble.center().y),
                sw * 0.65,
                color,
            );
            painter.circle_filled(Pos2::new(c.x, bubble.center().y), sw * 0.65, color);
            painter.circle_filled(
                Pos2::new(c.x + w * 0.18, bubble.center().y),
                sw * 0.65,
                color,
            );
        }
        IconKind::Waveform => {
            let heights = [0.34_f32, 0.72, 1.0, 0.62, 0.34];
            for (i, frac) in heights.iter().enumerate() {
                let x = rect.left() + w * (0.1 + i as f32 * 0.2);
                let hh = h * 0.44 * frac;
                painter.line_segment(
                    [Pos2::new(x, c.y - hh), Pos2::new(x, c.y + hh)],
                    Stroke::new((sw * 1.15).max(1.6), color),
                );
            }
        }
        IconKind::Cpu => {
            let inner = rect.shrink(w * 0.22);
            painter.rect_stroke(
                inner,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_filled(inner.shrink(w * 0.15), CornerRadius::same(1), color);
            for offset in [-0.2_f32, 0.2] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + w * offset, rect.top()),
                        Pos2::new(c.x + w * offset, inner.top()),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + w * offset, inner.bottom()),
                        Pos2::new(c.x + w * offset, rect.bottom()),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(rect.left(), c.y + h * offset),
                        Pos2::new(inner.left(), c.y + h * offset),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(inner.right(), c.y + h * offset),
                        Pos2::new(rect.right(), c.y + h * offset),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Computer => {
            let screen = Rect::from_min_max(
                Pos2::new(rect.left() + w * 0.04, rect.top() + h * 0.1),
                Pos2::new(rect.right() - w * 0.04, rect.bottom() - h * 0.26),
            );
            painter.rect_stroke(
                screen,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, screen.bottom()),
                    Pos2::new(c.x, rect.bottom() - h * 0.08),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.25, rect.bottom() - h * 0.08),
                    Pos2::new(c.x + w * 0.25, rect.bottom() - h * 0.08),
                ],
                stroke,
            );
        }
        IconKind::Plugins => {
            let b = rect.shrink(w * 0.16);
            painter.rect_stroke(b, CornerRadius::same(3), stroke, egui::StrokeKind::Middle);
            painter.circle_filled(Pos2::new(c.x, b.top()), w * 0.13, color);
            painter.circle_filled(Pos2::new(b.right(), c.y), w * 0.13, color);
        }
        IconKind::Memory => {
            painter.circle_stroke(Pos2::new(c.x - w * 0.16, c.y), r * 0.56, stroke);
            painter.circle_stroke(Pos2::new(c.x + w * 0.16, c.y), r * 0.56, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - h * 0.34),
                    Pos2::new(c.x, c.y + h * 0.34),
                ],
                stroke,
            );
        }
        IconKind::Telegram => {
            let tip = Pos2::new(rect.right() - w * 0.05, rect.top() + h * 0.12);
            let left = Pos2::new(rect.left() + w * 0.05, c.y + h * 0.02);
            let bottom = Pos2::new(c.x + w * 0.12, rect.bottom() - h * 0.08);
            let mid = Pos2::new(c.x - w * 0.04, c.y + h * 0.12);
            painter.line_segment([left, tip], stroke);
            painter.line_segment([tip, bottom], stroke);
            painter.line_segment([left, mid], stroke);
            painter.line_segment([mid, bottom], stroke);
            painter.line_segment([mid, tip], Stroke::new(sw * 0.85, color));
        }
        IconKind::System => {
            let win = rect.shrink(w * 0.08);
            painter.rect_stroke(win, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(win.left(), win.top() + h * 0.28),
                    Pos2::new(win.right(), win.top() + h * 0.28),
                ],
                stroke,
            );
        }
        IconKind::Secrets | IconKind::Key => {
            let head = Pos2::new(rect.left() + w * 0.32, c.y);
            painter.circle_stroke(head, r * 0.38, stroke);
            painter.line_segment(
                [
                    Pos2::new(head.x + r * 0.38, c.y),
                    Pos2::new(rect.right() - w * 0.06, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - w * 0.24, c.y),
                    Pos2::new(rect.right() - w * 0.24, c.y + h * 0.22),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - w * 0.08, c.y),
                    Pos2::new(rect.right() - w * 0.08, c.y + h * 0.16),
                ],
                stroke,
            );
        }
        IconKind::Updates => {
            painter.circle_stroke(c, r * 0.86, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.42),
                    Pos2::new(c.x, c.y + r * 0.36),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y + r * 0.08),
                    Pos2::new(c.x, c.y + r * 0.38),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.3, c.y + r * 0.08),
                    Pos2::new(c.x, c.y + r * 0.38),
                ],
                stroke,
            );
        }
        IconKind::Search => {
            let lens = Pos2::new(c.x - w * 0.1, c.y - h * 0.1);
            painter.circle_stroke(lens, r * 0.56, stroke);
            painter.line_segment(
                [
                    Pos2::new(lens.x + r * 0.4, lens.y + r * 0.4),
                    Pos2::new(rect.right() - w * 0.08, rect.bottom() - h * 0.08),
                ],
                stroke,
            );
        }
        IconKind::Sparkles => {
            painter.line_segment(
                [
                    Pos2::new(c.x, rect.top() + h * 0.08),
                    Pos2::new(c.x, rect.bottom() - h * 0.08),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left() + w * 0.08, c.y),
                    Pos2::new(rect.right() - w * 0.08, c.y),
                ],
                stroke,
            );
            let d = r * 0.46;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                Stroke::new(sw * 0.75, color),
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                Stroke::new(sw * 0.75, color),
            );
        }
        IconKind::Shield => {
            let pts = [
                Pos2::new(c.x, rect.top() + h * 0.06),
                Pos2::new(rect.right() - w * 0.12, rect.top() + h * 0.24),
                Pos2::new(rect.right() - w * 0.18, c.y + h * 0.18),
                Pos2::new(c.x, rect.bottom() - h * 0.06),
                Pos2::new(rect.left() + w * 0.18, c.y + h * 0.18),
                Pos2::new(rect.left() + w * 0.12, rect.top() + h * 0.24),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
            }
        }
        IconKind::Terminal => {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + w * 0.12, c.y - h * 0.24),
                    Pos2::new(c.x - w * 0.06, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.06, c.y),
                    Pos2::new(rect.left() + w * 0.12, c.y + h * 0.24),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + w * 0.06, c.y + h * 0.24),
                    Pos2::new(rect.right() - w * 0.08, c.y + h * 0.24),
                ],
                stroke,
            );
        }
        IconKind::Clock => {
            painter.circle_stroke(c, r * 0.84, stroke);
            painter.line_segment([c, Pos2::new(c.x, c.y - r * 0.48)], stroke);
            painter.line_segment([c, Pos2::new(c.x + r * 0.36, c.y + r * 0.14)], stroke);
        }
        IconKind::Bolt => {
            let p1 = Pos2::new(c.x + w * 0.08, rect.top() + h * 0.06);
            let p2 = Pos2::new(rect.left() + w * 0.18, c.y + h * 0.04);
            let p3 = Pos2::new(c.x + w * 0.02, c.y + h * 0.04);
            let p4 = Pos2::new(c.x - w * 0.08, rect.bottom() - h * 0.06);
            let p5 = Pos2::new(rect.right() - w * 0.18, c.y - h * 0.04);
            let p6 = Pos2::new(c.x - w * 0.02, c.y - h * 0.04);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
            painter.line_segment([p3, p4], stroke);
            painter.line_segment([p4, p5], stroke);
            painter.line_segment([p5, p6], stroke);
            painter.line_segment([p6, p1], stroke);
        }
        IconKind::Globe => {
            painter.circle_stroke(c, r * 0.84, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.82, c.y),
                    Pos2::new(c.x + r * 0.82, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.82),
                    Pos2::new(c.x, c.y + r * 0.82),
                ],
                stroke,
            );
        }
        IconKind::Check => {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + w * 0.14, c.y + h * 0.04),
                    Pos2::new(c.x - w * 0.06, rect.bottom() - h * 0.18),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.06, rect.bottom() - h * 0.18),
                    Pos2::new(rect.right() - w * 0.12, rect.top() + h * 0.2),
                ],
                stroke,
            );
        }
        IconKind::Sliders => {
            for (idx, frac) in [0.22_f32, 0.5, 0.78].iter().enumerate() {
                let y = rect.top() + h * frac;
                painter.line_segment(
                    [
                        Pos2::new(rect.left() + w * 0.1, y),
                        Pos2::new(rect.right() - w * 0.1, y),
                    ],
                    stroke,
                );
                let kx = rect.left() + w * if idx == 1 { 0.68 } else { 0.34 };
                painter.circle_filled(Pos2::new(kx, y), sw * 1.15, color);
            }
        }
        IconKind::Mic => {
            let cap = Rect::from_center_size(
                Pos2::new(c.x, c.y - h * 0.12),
                Vec2::new(w * 0.38, h * 0.52),
            );
            painter.rect_stroke(
                cap,
                CornerRadius::same((w * 0.19) as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, cap.bottom() + h * 0.12),
                    Pos2::new(c.x, rect.bottom() - h * 0.06),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.22, rect.bottom() - h * 0.06),
                    Pos2::new(c.x + w * 0.22, rect.bottom() - h * 0.06),
                ],
                stroke,
            );
        }
        IconKind::Folder => {
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + w * 0.08, rect.top() + h * 0.26),
                Pos2::new(rect.right() - w * 0.08, rect.bottom() - h * 0.12),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [
                    Pos2::new(body.left() + w * 0.06, body.top()),
                    Pos2::new(body.left() + w * 0.18, rect.top() + h * 0.14),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(body.left() + w * 0.18, rect.top() + h * 0.14),
                    Pos2::new(c.x, rect.top() + h * 0.14),
                ],
                stroke,
            );
        }
        IconKind::Play => {
            let pts = vec![
                Pos2::new(rect.left() + w * 0.24, rect.top() + h * 0.14),
                Pos2::new(rect.right() - w * 0.12, c.y),
                Pos2::new(rect.left() + w * 0.24, rect.bottom() - h * 0.14),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Stop => {
            painter.rect_filled(rect.shrink(w * 0.22), CornerRadius::same(2), color);
        }
        IconKind::Ellipsis => {
            let dot_r = (w * 0.1).max(1.5);
            painter.circle_filled(Pos2::new(c.x - w * 0.3, c.y), dot_r, color);
            painter.circle_filled(c, dot_r, color);
            painter.circle_filled(Pos2::new(c.x + w * 0.3, c.y), dot_r, color);
        }
        IconKind::Activity => {
            let pts = [
                Pos2::new(rect.left() + w * 0.06, c.y),
                Pos2::new(c.x - w * 0.18, c.y),
                Pos2::new(c.x - w * 0.05, rect.top() + h * 0.16),
                Pos2::new(c.x + w * 0.08, rect.bottom() - h * 0.16),
                Pos2::new(c.x + w * 0.2, c.y),
                Pos2::new(rect.right() - w * 0.06, c.y),
            ];
            for w2 in pts.windows(2) {
                painter.line_segment([w2[0], w2[1]], stroke);
            }
        }
        IconKind::Power => {
            painter.circle_stroke(c, r * 0.72, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x, rect.top() + h * 0.06),
                    Pos2::new(c.x, c.y + h * 0.04),
                ],
                stroke,
            );
        }
        IconKind::Sun => {
            painter.circle_stroke(c, r * 0.42, stroke);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * TAU;
                let p1 = Pos2::new(c.x + a.cos() * r * 0.64, c.y + a.sin() * r * 0.64);
                let p2 = Pos2::new(c.x + a.cos() * r * 0.9, c.y + a.sin() * r * 0.9);
                painter.line_segment([p1, p2], stroke);
            }
        }
        IconKind::Contrast => {
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.circle_filled(Pos2::new(c.x - r * 0.24, c.y), r * 0.32, color);
        }
    }
}
