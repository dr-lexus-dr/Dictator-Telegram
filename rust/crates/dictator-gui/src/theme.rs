use eframe::egui::{self, Color32, CornerRadius, Stroke, Style, Visuals};

/// Apple HIG-compliant color & material palette combining TelegramMessenger/Dictator's
/// signature Mono Dark / Mono Light / Color themes with Apple's WCAG 4.5:1+ contrast
/// tokens and Liquid Glass chrome highlights.
#[derive(Debug, Clone, Copy)]
pub struct DictatorPalette {
    pub is_dark: bool,
    pub monochrome: bool,
    pub reduce_motion: bool,

    // Content layer surfaces (opaque, never Liquid Glass)
    pub grouped_bg: Color32,
    pub sidebar_bg: Color32,
    pub card: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,

    // Typography (WCAG AA >= 4.5:1 verified on card & grouped_bg)
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,

    // Semantic accents & interactive controls
    pub accent: Color32,
    pub accent_text: Color32,
    pub destructive_fill: Color32,
    pub border: Color32,
    pub hero_border: Color32,
    pub hero_status_fill: Color32,
    pub switch_on: Color32,
    pub switch_off: Color32,
    pub segment_selection: Color32,

    // Functional floating chrome layer (Liquid Glass approximation)
    pub glass_fill: Color32,
    pub glass_highlight: Color32,
    pub scrim: Color32,
    pub shadow: Color32,

    // Section & semantic status hues (Apple HIG System Colors)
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
    pub fn build(is_dark: bool, monochrome: bool, reduce_motion: bool) -> Self {
        let mint = if is_dark {
            Color32::from_rgb(0x30, 0xD1, 0x58)
        } else {
            Color32::from_rgb(0x28, 0xA7, 0x45)
        };
        let amber = if is_dark {
            Color32::from_rgb(0xFF, 0x9F, 0x0A)
        } else {
            Color32::from_rgb(0xD9, 0x77, 0x06)
        };
        let rose = if is_dark {
            Color32::from_rgb(0xFF, 0x45, 0x3A)
        } else {
            Color32::from_rgb(0xDE, 0x33, 0x2A)
        };
        let violet = if is_dark {
            Color32::from_rgb(0xA7, 0x8B, 0xFA)
        } else {
            Color32::from_rgb(0x7C, 0x3A, 0xED)
        };
        let telegram = if is_dark {
            Color32::from_rgb(0x0A, 0x84, 0xFF)
        } else {
            Color32::from_rgb(0x00, 0x71, 0xEC)
        };
        let dictation = if is_dark {
            Color32::from_rgb(0xFF, 0x7A, 0x45)
        } else {
            Color32::from_rgb(0xE0, 0x5A, 0x2B)
        };
        let computer = if is_dark {
            Color32::from_rgb(0x40, 0xC8, 0xE0)
        } else {
            Color32::from_rgb(0x0E, 0x8A, 0xA8)
        };
        let memory = if is_dark {
            Color32::from_rgb(0xFF, 0x64, 0x82)
        } else {
            Color32::from_rgb(0xD6, 0x33, 0x6C)
        };

        if is_dark {
            let accent = if monochrome {
                Color32::WHITE
            } else {
                Color32::from_rgb(0x09, 0x74, 0xDF)
            };
            let accent_text = if monochrome {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            Self {
                is_dark: true,
                monochrome,
                reduce_motion,
                grouped_bg: Color32::from_rgb(0x00, 0x00, 0x00),
                sidebar_bg: Color32::from_rgb(0x0C, 0x0C, 0x0E),
                card: Color32::from_rgb(0x1C, 0x1C, 0x1E),
                surface: Color32::from_rgb(0x2C, 0x2C, 0x2E),
                surface_hover: Color32::from_rgb(0x3A, 0x3A, 0x3C),
                text: Color32::WHITE,
                secondary: Color32::from_rgb(0xAE, 0xAE, 0xB2),
                muted: Color32::from_rgb(0x8E, 0x8E, 0x93),
                accent,
                accent_text,
                destructive_fill: Color32::from_rgb(0xD8, 0x3B, 0x31),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                hero_border: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                hero_status_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                switch_on: if monochrome {
                    Color32::from_rgb(0xE5, 0xE5, 0xEA)
                } else {
                    mint
                },
                switch_off: Color32::from_rgb(0x3A, 0x3A, 0x3C),
                segment_selection: Color32::from_rgb(0x48, 0x48, 0x4A),
                glass_fill: Color32::from_rgba_unmultiplied(28, 28, 31, 240),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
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
            let accent = if monochrome {
                Color32::from_rgb(0x11, 0x11, 0x13)
            } else {
                Color32::from_rgb(0x00, 0x71, 0xEC)
            };
            let accent_text = Color32::WHITE;
            Self {
                is_dark: false,
                monochrome,
                reduce_motion,
                grouped_bg: Color32::from_rgb(0xF2, 0xF2, 0xF7),
                sidebar_bg: Color32::from_rgb(0xE9, 0xE9, 0xEF),
                card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface: Color32::from_rgb(0xEC, 0xEC, 0xF2),
                surface_hover: Color32::from_rgb(0xDF, 0xDF, 0xE7),
                text: Color32::from_rgb(0x00, 0x00, 0x00),
                secondary: Color32::from_rgb(0x54, 0x54, 0x5A),
                muted: Color32::from_rgb(0x6E, 0x6E, 0x73),
                accent,
                accent_text,
                destructive_fill: Color32::from_rgb(0xDE, 0x33, 0x2A),
                border: Color32::from_rgba_unmultiplied(60, 60, 67, 30),
                hero_border: Color32::from_rgba_unmultiplied(0, 0, 0, 20),
                hero_status_fill: Color32::from_rgba_unmultiplied(0, 0, 0, 14),
                switch_on: if monochrome {
                    Color32::from_rgb(0x11, 0x11, 0x13)
                } else {
                    Color32::from_rgb(0x34, 0xC7, 0x59)
                },
                switch_off: Color32::from_rgb(0xC8, 0xC8, 0xD0),
                segment_selection: Color32::WHITE,
                glass_fill: Color32::from_rgba_unmultiplied(252, 252, 255, 242),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 36),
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
                with_alpha(self.accent_text, 34)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 62)
            }
        } else if self.monochrome {
            with_alpha(self.text, if self.is_dark { 28 } else { 20 })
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

pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const PAGE_MAX_WIDTH: f32 = 740.0;
pub const PAGE_INSET: f32 = 20.0;
pub const CARD_RADIUS: f32 = 12.0;
pub const HERO_RADIUS: f32 = 20.0;
pub const SHEET_RADIUS: f32 = 18.0;
pub const ROW_PAD_H: f32 = 16.0;
pub const ROW_MIN_H: f32 = 44.0;
pub const ICON_TILE_SIZE: f32 = 26.0;
