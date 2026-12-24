use eframe::egui::{self, Color32, CornerRadius, Stroke, Style, Visuals};

/// Exact color palette ported 1-to-1 from TelegramMessenger/Dictator
/// (`SettingsMono.swift` + `DictatorLoomTheme.swift` + `Section.swift`).
#[derive(Debug, Clone, Copy)]
pub struct DictatorPalette {
    pub is_dark: bool,
    pub monochrome: bool,
    pub grouped_bg: Color32,
    pub sidebar_bg: Color32,
    pub card: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub border: Color32,
    pub hero_border: Color32,
    pub hero_status_fill: Color32,
    pub switch_on: Color32,
    pub switch_off: Color32,
    pub segment_selection: Color32,
    pub mint: Color32,
    pub amber: Color32,
    pub rose: Color32,
    pub violet: Color32,
    pub telegram: Color32,
    pub dictation: Color32,
    pub computer: Color32,
    pub memory: Color32,
}

impl DictatorPalette {
    pub fn build(is_dark: bool, monochrome: bool) -> Self {
        let mint = Color32::from_rgb(0x30, 0xD1, 0x58);
        let amber = Color32::from_rgb(0xFF, 0x9F, 0x0A);
        let rose = Color32::from_rgb(0xFF, 0x45, 0x3A);
        let violet = Color32::from_rgb(0x8B, 0x5C, 0xF6);
        let telegram = Color32::from_rgb(0x29, 0x9E, 0xE8);
        let dictation = Color32::from_rgb(0xFA, 0x73, 0x40);
        let computer = Color32::from_rgb(0x33, 0xAD, 0xC7);
        let memory = Color32::from_rgb(0xED, 0x66, 0x9E);

        if is_dark {
            let accent = if monochrome { Color32::WHITE } else { telegram };
            let accent_text = if monochrome {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            Self {
                is_dark: true,
                monochrome,
                grouped_bg: Color32::from_rgb(0x00, 0x00, 0x00),
                sidebar_bg: Color32::from_rgb(0x0B, 0x0B, 0x0C),
                card: Color32::from_rgb(0x12, 0x12, 0x13),
                surface: Color32::from_rgb(0x1F, 0x1F, 0x21),
                surface_hover: Color32::from_rgb(0x2A, 0x2A, 0x2D),
                text: Color32::WHITE,
                secondary: Color32::from_rgb(0x8A, 0x8A, 0x8E),
                muted: Color32::from_rgb(0x5E, 0x5E, 0x62),
                accent,
                accent_text,
                border: Color32::from_rgb(0x26, 0x26, 0x28),
                hero_border: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                hero_status_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                switch_on: if monochrome {
                    Color32::from_rgb(0x9A, 0x9A, 0x9E)
                } else {
                    telegram
                },
                switch_off: Color32::from_rgb(0x3A, 0x3A, 0x3C),
                segment_selection: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                mint,
                amber,
                rose,
                violet,
                telegram,
                dictation,
                computer,
                memory,
            }
        } else {
            let accent = if monochrome { Color32::BLACK } else { telegram };
            let accent_text = Color32::WHITE;
            Self {
                is_dark: false,
                monochrome,
                grouped_bg: Color32::from_rgb(0xF3, 0xF3, 0xF4),
                sidebar_bg: Color32::from_rgb(0xEB, 0xEB, 0xED),
                card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface: Color32::from_rgb(0xEF, 0xEF, 0xF0),
                surface_hover: Color32::from_rgb(0xE4, 0xE4, 0xE6),
                text: Color32::BLACK,
                secondary: Color32::from_rgb(0x7A, 0x7A, 0x7E),
                muted: Color32::from_rgb(0x9E, 0x9E, 0xA2),
                accent,
                accent_text,
                border: Color32::from_rgb(0xE3, 0xE3, 0xE5),
                hero_border: Color32::from_rgba_unmultiplied(0, 0, 0, 16),
                hero_status_fill: Color32::from_rgba_unmultiplied(0, 0, 0, 15),
                switch_on: if monochrome { Color32::BLACK } else { telegram },
                switch_off: Color32::from_rgb(0xC8, 0xC8, 0xCC),
                segment_selection: Color32::WHITE,
                mint,
                amber,
                rose,
                violet,
                telegram,
                dictation,
                computer,
                memory,
            }
        }
    }

    pub fn tile_bg(&self, color: Color32, selected: bool) -> Color32 {
        if selected {
            if self.monochrome {
                with_alpha(self.accent_text, 32)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 62)
            }
        } else if self.monochrome {
            with_alpha(self.text, 25)
        } else {
            color
        }
    }

    pub fn tile_ink(&self, selected: bool) -> Color32 {
        if selected {
            self.accent_text
        } else if self.monochrome {
            self.text
        } else {
            Color32::WHITE
        }
    }

    pub fn meter_color(&self, color: Color32) -> Color32 {
        if self.monochrome {
            self.text
        } else {
            color
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut style = Style::default();
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = self.grouped_bg;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.surface;
        visuals.faint_bg_color = self.surface;
        visuals.override_text_color = Some(self.text);
        visuals.selection.bg_fill = with_alpha(self.accent, 64);
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.bg_fill = self.surface;
        visuals.widgets.inactive.weak_bg_fill = self.surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::TRANSPARENT);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.bg_fill = self.surface_hover;
        visuals.widgets.hovered.weak_bg_fill = self.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.accent_text);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border);
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        ctx.set_style(style);
    }
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const PAGE_MAX_WIDTH: f32 = 720.0;
pub const PAGE_INSET: f32 = 20.0;
pub const CARD_RADIUS: f32 = 10.0;
pub const HERO_RADIUS: f32 = 18.0;
pub const ROW_PAD_H: f32 = 14.0;
pub const ROW_MIN_H: f32 = 44.0;
pub const ICON_TILE_SIZE: f32 = 26.0;
