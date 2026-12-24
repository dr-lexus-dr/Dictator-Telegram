#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod backend;
mod desktop;
mod i18n;
mod icons;
mod motion;
mod platform;
mod state;
mod theme;
mod tts;
mod views;
mod widgets;

use crate::desktop::{DesktopAction, DesktopIntegration};
use crate::state::{AppState, Section};
use crate::theme::{DictatorPalette, SIDEBAR_WIDTH};
use dictator_core::paths;
use eframe::egui::{self, Color32, FontId, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::Arc;

struct CliArgs {
    config_path: PathBuf,
    section: Option<Section>,
    theme_override: Option<String>,
    open_palette: bool,
    screenshot_path: Option<PathBuf>,
}

struct DictatorApp {
    state: AppState,
    desktop: DesktopIntegration,
    last_theme_key: (String, bool, bool),
    screenshot_path: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_requested: bool,
}

impl DictatorApp {
    fn new(cc: &eframe::CreationContext<'_>, args: CliArgs) -> anyhow::Result<Self> {
        install_cross_platform_fonts(&cc.egui_ctx);
        let mut state = AppState::load(args.config_path)?;
        if let Some(sec) = args.section {
            state.section = sec;
        }
        if let Some(theme) = args.theme_override {
            state.config.ui.theme = theme;
        }
        if args.open_palette {
            state.open_command_palette();
        }
        let desktop = if args.screenshot_path.is_some() {
            DesktopIntegration::disabled()
        } else {
            DesktopIntegration::init(&state.config.dictation.shortcut, state.lang)
        };
        state.global_hotkey_active = desktop.hotkey_active;
        state.global_hotkey_status = desktop.hotkey_status.clone();
        state.tray_active = desktop.tray_active;

        let palette = state.palette();
        palette.apply_to_egui(&cc.egui_ctx);
        let last_theme_key = (
            state.config.ui.theme.clone(),
            state.config.ui.monochrome,
            state.config.ui.reduce_motion,
        );
        Ok(Self {
            state,
            desktop,
            last_theme_key,
            screenshot_path: args.screenshot_path,
            screenshot_frames: 0,
            screenshot_requested: false,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HudAction {
    None,
    StopAndTranscribe,
    Cancel,
}

impl eframe::App for DictatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.state.tick();

        // Handle live shortcut rebinding requested from Dictation view
        if let Some(new_shortcut) = self.state.pending_hotkey_rebind.take() {
            match self.desktop.rebind_shortcut(&new_shortcut) {
                Ok(()) => {
                    self.state.global_hotkey_active = self.desktop.hotkey_active;
                    self.state.global_hotkey_status = self.desktop.hotkey_status.clone();
                    self.state.show_toast(format!(
                        "{}: {new_shortcut}",
                        self.state
                            .lang
                            .t("Global hotkey updated", "Глобальная клавиша обновлена")
                    ));
                }
                Err(err) => {
                    self.state.global_hotkey_active = false;
                    self.state.global_hotkey_status = format!("In-window only ({err})");
                    self.state.show_toast(format!("Hotkey notice: {err}"));
                }
            }
        }

        // Poll OS System Tray & Global Push-to-Talk Hotkey events
        let hold_mode = self.state.config.dictation.mode == "hold";
        for action in self.desktop.poll_events() {
            match action {
                DesktopAction::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                DesktopAction::ToggleDictation => {
                    if self.state.recorder.is_some() {
                        self.state.stop_recording_and_transcribe();
                    } else {
                        let to_chat = self.state.section == Section::Assistant;
                        self.state.start_recording(to_chat);
                    }
                }
                DesktopAction::HotkeyPressed => {
                    if hold_mode {
                        if self.state.recorder.is_none() {
                            let to_chat = self.state.section == Section::Assistant;
                            self.state.start_recording(to_chat);
                        }
                    } else if self.state.recorder.is_some() {
                        self.state.stop_recording_and_transcribe();
                    } else {
                        let to_chat = self.state.section == Section::Assistant;
                        self.state.start_recording(to_chat);
                    }
                }
                DesktopAction::HotkeyReleased => {
                    if hold_mode && self.state.recorder.is_some() {
                        self.state.stop_recording_and_transcribe();
                    }
                }
                DesktopAction::OpenPalette => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.state.open_command_palette();
                }
                DesktopAction::ToggleDaemon => {
                    if self.state.daemon_running {
                        self.state.backend.stop_daemon();
                    } else {
                        self.state.backend.start_daemon(self.state.config.clone());
                    }
                }
                DesktopAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Keep polling global hotkeys & tray responsively even when idle
        if self.desktop.hotkey_active || self.desktop.tray_active {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }

        // Re-apply theme whenever Light/Dark, Monochrome, or Reduce Motion changes
        let theme_key = (
            self.state.config.ui.theme.clone(),
            self.state.config.ui.monochrome,
            self.state.config.ui.reduce_motion,
        );
        if theme_key != self.last_theme_key {
            self.state.palette().apply_to_egui(ctx);
            self.last_theme_key = theme_key;
        }

        // Keyboard-first Pocket Jarvis shortcuts:
        // 1. Ctrl+K -> Toggle Spotlight Command Palette
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            if self.state.command_palette_open {
                self.state.command_palette_open = false;
            } else {
                self.state.open_command_palette();
            }
        }
        // 2. Ctrl+Shift+Space -> Toggle Voice Dictation
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Space)) {
            if self.state.recorder.is_some() {
                self.state.stop_recording_and_transcribe();
            } else {
                let to_chat = self.state.section == Section::Assistant;
                self.state.start_recording(to_chat);
            }
        }
        // 3. Ctrl+1..9 -> Instant section switching
        if !self.state.command_palette_open {
            let num_keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            for (idx, key) in num_keys.iter().enumerate() {
                if ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(*key)) {
                    if let Some(sec) = Section::ALL.get(idx) {
                        self.state.section = *sec;
                    }
                }
            }
            if self.state.recorder.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.state.cancel_recording();
            }
        }

        let palette = self.state.palette();

        // Left Sidebar Panel (`224px` + hairline right border)
        egui::SidePanel::left("dictator_sidebar_panel")
            .exact_width(SIDEBAR_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                views::sidebar::show(ui, &mut self.state, &palette);
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [rect.right_top(), rect.right_bottom()],
                    Stroke::new(1.0_f32, palette.border),
                );
            });

        // Main Content Area (`groupedBackground`)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.grouped_bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| match self.state.section {
                Section::Home => views::home::show(ui, &mut self.state, &palette),
                Section::Assistant => views::assistant::show(ui, &mut self.state, &palette),
                Section::Dictation => views::dictation::show(ui, &mut self.state, &palette),
                Section::Model => views::model::show(ui, &mut self.state, &palette),
                Section::Computer => views::computer::show(ui, &mut self.state, &palette),
                Section::Plugins => views::plugins::show(ui, &mut self.state, &palette),
                Section::Memory => views::memory::show(ui, &mut self.state, &palette),
                Section::Telegram => views::telegram::show(ui, &mut self.state, &palette),
                Section::System => views::system::show(ui, &mut self.state, &palette),
                Section::Secrets => views::secrets::show(ui, &mut self.state, &palette),
                Section::Updates => views::updates::show(ui, &mut self.state, &palette),
            });

        // Pocket Jarvis Liquid Glass Command Palette (`Ctrl+K`)
        views::command_palette::show(ctx, &mut self.state, &palette);

        // Floating Liquid Glass Toast Notification
        if let Some((msg, _)) = self.state.toast.clone() {
            let mut dismiss = false;
            widgets::draw_toast(ctx, &palette, &msg, &mut dismiss);
            if dismiss {
                self.state.toast = None;
            }
        }

        // Interactive Floating Borderless Always-On-Top DotScope Mini-HUD
        let recording = self.state.recorder.is_some();
        let processing = self.state.dictation_processing;
        if recording || processing {
            let samples = self.state.dictation_waveform.clone();
            let elapsed = self
                .state
                .recorder
                .as_ref()
                .map(|r| r.elapsed_ms() as f32 / 1000.0)
                .unwrap_or(0.0);
            let status_label = if recording {
                format!("{elapsed:.1}s")
            } else {
                self.state
                    .lang
                    .t("Transcribing…", "Расшифровка…")
                    .to_string()
            };
            let hud_action = show_floating_dictation_hud(
                ctx,
                &palette,
                &samples,
                recording,
                processing,
                &status_label,
            );
            match hud_action {
                HudAction::StopAndTranscribe => self.state.stop_recording_and_transcribe(),
                HudAction::Cancel => self.state.cancel_recording(),
                HudAction::None => {}
            }
        }

        // Optional automated screenshot capture (`--screenshot <path.png>`)
        if let Some(target_path) = self.screenshot_path.clone() {
            self.screenshot_frames += 1;
            if self.screenshot_frames == 12 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(color_image) = captured {
                let [w, h] = color_image.size;
                let bytes: Vec<u8> = color_image
                    .pixels
                    .iter()
                    .flat_map(|p| p.to_array())
                    .collect();
                if let Some(parent) = target_path.parent() {
                    std::fs::create_dir_all(parent).ok();
                }
                let _ = image::save_buffer(
                    &target_path,
                    &bytes,
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.stop_speaking();
        self.state.backend.stop_daemon();
    }
}

/// Interactive borderless always-on-top Liquid Glass DotScope Mini-HUD.
fn show_floating_dictation_hud(
    ctx: &egui::Context,
    palette: &DictatorPalette,
    samples: &[f32],
    recording: bool,
    processing: bool,
    status_label: &str,
) -> HudAction {
    let mut action = HudAction::None;
    let id = egui::ViewportId::from_hash_of("dictator_floating_dotscope_hud");
    let builder = egui::ViewportBuilder::default()
        .with_title("Dictator HUD")
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_inner_size(Vec2::new(320.0, 66.0));

    ctx.show_viewport_immediate(id, builder, |hud_ctx, _| {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(4)),
            )
            .show(hud_ctx, |ui| {
                let hud_resp = widgets::glass_chrome_frame(20.0, palette)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                            ui.allocate_ui(Vec2::new(158.0, 48.0), |ui| {
                                widgets::dot_scope_visualizer(
                                    ui, palette, samples, recording, processing,
                                );
                            });
                            ui.label(
                                egui::RichText::new(status_label)
                                    .font(FontId::monospace(11.5))
                                    .color(palette.text),
                            );
                            if recording {
                                if widgets::destructive_solid_button(ui, palette, "■", true)
                                    .clicked()
                                {
                                    action = HudAction::StopAndTranscribe;
                                }
                                if widgets::secondary_button(ui, palette, "×", true).clicked() {
                                    action = HudAction::Cancel;
                                }
                            }
                        });
                    });
                widgets::paint_glass_highlight(ui.painter(), hud_resp.response.rect, 20.0, palette);
            });
    });
    action
}

/// Loads native system sans-serif & monospace fonts with full Latin + Cyrillic
/// support on Linux and Windows so typography looks crisp across both platforms.
fn install_cross_platform_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let proportional_candidates: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];

    for path in proportional_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "system_sans".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "system_sans".to_owned());
            break;
        }
    }

    let mono_candidates: &[&str] = &[
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ];

    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "system_mono".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "system_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Generates a crisp 64x64 procedural Dictator icon (monochrome dark squircle + glowing neural ring).
fn build_app_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let nx = (dx / 29.0).abs().powf(4.0);
            let ny = (dy / 29.0).abs().powf(4.0);
            let idx = (y * size + x) * 4;
            if nx + ny <= 1.0 {
                let r = (dx * dx + dy * dy).sqrt();
                let col = if (r - 15.0).abs() < 2.6 || r < 5.5 {
                    Color32::WHITE
                } else if r < 22.0 && ((dx.atan2(dy) * 6.0).sin().abs() > 0.92) && r > 9.0 {
                    Color32::from_rgb(0xA8, 0xA8, 0xB0)
                } else {
                    Color32::from_rgb(0x11, 0x11, 0x14)
                };
                rgba[idx] = col.r();
                rgba[idx + 1] = col.g();
                rgba[idx + 2] = col.b();
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn parse_cli_args() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut config_path = std::env::var("DICTATOR_CONFIG")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(paths::default_config_path);
    let mut section = None;
    let mut theme_override = None;
    let mut open_palette = false;
    let mut screenshot_path = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => {
                if let Some(p) = args.next() {
                    config_path = PathBuf::from(p);
                }
            }
            "--section" => {
                if let Some(s) = args.next() {
                    section = match s.to_ascii_lowercase().as_str() {
                        "home" => Some(Section::Home),
                        "assistant" | "chat" => Some(Section::Assistant),
                        "dictation" => Some(Section::Dictation),
                        "model" => Some(Section::Model),
                        "computer" => Some(Section::Computer),
                        "plugins" => Some(Section::Plugins),
                        "memory" => Some(Section::Memory),
                        "telegram" => Some(Section::Telegram),
                        "system" | "mac" => Some(Section::System),
                        "secrets" => Some(Section::Secrets),
                        "updates" => Some(Section::Updates),
                        _ => None,
                    };
                }
            }
            "--theme" => {
                if let Some(t) = args.next() {
                    theme_override = Some(t.to_ascii_lowercase());
                }
            }
            "--palette" => {
                open_palette = true;
            }
            "--screenshot" => {
                if let Some(p) = args.next() {
                    screenshot_path = Some(PathBuf::from(p));
                }
            }
            _ => {}
        }
    }
    CliArgs {
        config_path,
        section,
        theme_override,
        open_palette,
        screenshot_path,
    }
}

fn main() -> eframe::Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .try_init();

    let args = parse_cli_args();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Dictator")
            .with_inner_size(Vec2::new(1000.0, 700.0))
            .with_min_inner_size(Vec2::new(880.0, 600.0))
            .with_icon(Arc::new(build_app_icon())),
        ..Default::default()
    };

    eframe::run_native(
        "Dictator",
        options,
        Box::new(move |cc| {
            let app = DictatorApp::new(cc, args)
                .map_err(|err| Box::<dyn std::error::Error + Send + Sync>::from(err.to_string()))?;
            Ok(Box::new(app))
        }),
    )
}
