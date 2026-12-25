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
            Color32::from_rgb(0x34, 0xD3, 0x99)
        } else {
            Color32::from_rgb(0x10, 0xB9, 0x81)
        };
        let amber = if is_dark {
            Color32::from_rgb(0xFB, 0xBF, 0x24)
        } else {
            Color32::from_rgb(0xD9, 0x77, 0x06)
        };
        let rose = if is_dark {
            Color32::from_rgb(0xFB, 0x71, 0x85)
        } else {
            Color32::from_rgb(0xE1, 0x1D, 0x48)
        };
        let violet = if is_dark {
            Color32::from_rgb(0xA7, 0x8B, 0xFA)
        } else {
            Color32::from_rgb(0x7C, 0x3A, 0xED)
        };
        let telegram = if is_dark {
            Color32::from_rgb(0x38, 0xBD, 0xF8)
        } else {
            Color32::from_rgb(0x02, 0x84, 0xC7)
        };
        let dictation = if is_dark {
            Color32::from_rgb(0xFB, 0x92, 0x3C)
        } else {
            Color32::from_rgb(0xEA, 0x58, 0x0C)
        };
        let computer = if is_dark {
            Color32::from_rgb(0x22, 0xD3, 0xEE)
        } else {
            Color32::from_rgb(0x08, 0x91, 0xB2)
        };
        let memory = if is_dark {
            Color32::from_rgb(0xF4, 0x72, 0xB6)
        } else {
            Color32::from_rgb(0xDB, 0x27, 0x77)
        };

        if is_dark {
            let accent = if monochrome {
                Color32::from_rgb(0xF1, 0xF5, 0xF9)
            } else {
                Color32::from_rgb(0x3B, 0x82, 0xF6)
            };
            let accent_text = if monochrome {
                Color32::from_rgb(0x0B, 0x0D, 0x12)
            } else {
                Color32::WHITE
            };
            Self {
                is_dark: true,
                monochrome,
                reduce_motion,
                grouped_bg: Color32::from_rgb(0x0B, 0x0D, 0x12),
                sidebar_bg: Color32::from_rgb(0x0F, 0x12, 0x19),
                card: Color32::from_rgb(0x15, 0x19, 0x23),
                surface: Color32::from_rgb(0x1D, 0x23, 0x30),
                surface_hover: Color32::from_rgb(0x26, 0x2E, 0x3F),
                text: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                secondary: Color32::from_rgb(0x94, 0xA3, 0xB8),
                muted: Color32::from_rgb(0x64, 0x74, 0x8B),
                accent,
                accent_text,
                destructive_fill: Color32::from_rgb(0xE1, 0x1D, 0x48),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                hero_border: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                hero_status_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                switch_on: if monochrome {
                    Color32::from_rgb(0xE2, 0xE8, 0xF0)
                } else {
                    mint
                },
                switch_off: Color32::from_rgb(0x2D, 0x35, 0x48),
                segment_selection: Color32::from_rgb(0x2B, 0x34, 0x48),
                glass_fill: Color32::from_rgba_unmultiplied(21, 25, 35, 244),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                scrim: Color32::from_rgba_unmultiplied(4, 6, 12, 165),
                shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 145),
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
                Color32::from_rgb(0x0F, 0x17, 0x2A)
            } else {
                Color32::from_rgb(0x25, 0x63, 0xEB)
            };
            let accent_text = Color32::WHITE;
            Self {
                is_dark: false,
                monochrome,
                reduce_motion,
                grouped_bg: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                sidebar_bg: Color32::from_rgb(0xEB, 0xEE, 0xF5),
                card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface: Color32::from_rgb(0xEE, 0xF1, 0xF7),
                surface_hover: Color32::from_rgb(0xE2, 0xE7, 0xF0),
                text: Color32::from_rgb(0x0F, 0x17, 0x2A),
                secondary: Color32::from_rgb(0x47, 0x55, 0x69),
                muted: Color32::from_rgb(0x64, 0x74, 0x8B),
                accent,
                accent_text,
                destructive_fill: Color32::from_rgb(0xE1, 0x1D, 0x48),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                hero_border: Color32::from_rgba_unmultiplied(15, 23, 42, 24),
                hero_status_fill: Color32::from_rgba_unmultiplied(15, 23, 42, 10),
                switch_on: if monochrome {
                    Color32::from_rgb(0x0F, 0x17, 0x2A)
                } else {
                    Color32::from_rgb(0x10, 0xB9, 0x81)
                },
                switch_off: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                segment_selection: Color32::WHITE,
                glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 246),
                glass_highlight: Color32::from_rgba_unmultiplied(255, 255, 255, 220),
                scrim: Color32::from_rgba_unmultiplied(15, 23, 42, 92),
                shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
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

    /// Subtle ambient drop shadow for content cards (crisp lift in light mode, soft depth in dark).
    pub fn card_shadow(&self) -> egui::Shadow {
        if self.is_dark {
            egui::Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 64),
            }
        } else {
            egui::Shadow {
                offset: [0, 2],
                blur: 10,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 14),
            }
        }
    }

    /// Refined translucent selection fill for sidebar capsules and command palette rows.
    pub fn selection_fill(&self) -> Color32 {
        if self.monochrome {
            with_alpha(self.text, if self.is_dark { 26 } else { 18 })
        } else {
            with_alpha(self.accent, if self.is_dark { 42 } else { 26 })
        }
    }

    /// Crisp border for active selection capsules.
    pub fn selection_stroke(&self) -> Color32 {
        if self.monochrome {
            with_alpha(self.text, if self.is_dark { 42 } else { 32 })
        } else {
            with_alpha(self.accent, if self.is_dark { 115 } else { 85 })
        }
    }

    pub fn tile_bg(&self, color: Color32, selected: bool) -> Color32 {
        if selected {
            if self.monochrome {
                with_alpha(self.text, if self.is_dark { 36 } else { 24 })
            } else {
                with_alpha(color, if self.is_dark { 220 } else { 235 })
            }
        } else if self.monochrome {
            with_alpha(self.text, if self.is_dark { 22 } else { 16 })
        } else {
            with_alpha(color, if self.is_dark { 40 } else { 30 })
        }
    }

    pub fn tile_ink_for(&self, color: Color32, selected: bool) -> Color32 {
        if selected {
            if self.monochrome {
                self.text
            } else {
                Color32::WHITE
            }
        } else if self.monochrome {
            self.text
        } else {
            color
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
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(9);
        visuals.widgets.hovered.bg_fill = self.surface_hover;
        visuals.widgets.hovered.weak_bg_fill = self.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.hero_border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(9);
        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.accent_text);
        visuals.widgets.active.corner_radius = CornerRadius::same(9);
        visuals.window_corner_radius = CornerRadius::same(14);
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

pub const SIDEBAR_WIDTH: f32 = 236.0;
pub const PAGE_MAX_WIDTH: f32 = 780.0;
pub const PAGE_INSET: f32 = 24.0;
pub const CARD_RADIUS: f32 = 14.0;
pub const HERO_RADIUS: f32 = 20.0;
pub const SHEET_RADIUS: f32 = 18.0;
pub const ROW_PAD_H: f32 = 16.0;
pub const ROW_MIN_H: f32 = 46.0;
pub const ICON_TILE_SIZE: f32 = 28.0;
