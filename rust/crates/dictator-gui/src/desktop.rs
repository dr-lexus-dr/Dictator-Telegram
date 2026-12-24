use crate::i18n::Lang;
use anyhow::{anyhow, bail, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopAction {
    ShowWindow,
    ToggleDictation,
    HotkeyPressed,
    HotkeyReleased,
    OpenPalette,
    ToggleDaemon,
    Quit,
}

/// Manages OS-native System Tray (`tray-icon` via pure-Rust `ksni` on Linux & Win32 on Windows)
/// and Global OS-wide Push-to-Talk Hotkeys (`global-hotkey` via X11/Win32).
///
/// Fails gracefully in headless or restricted Wayland environments without crashing the app.
pub struct DesktopIntegration {
    hotkey_manager: Option<GlobalHotKeyManager>,
    registered_hotkey: Option<HotKey>,
    pub hotkey_active: bool,
    pub hotkey_status: String,

    _tray: Option<TrayIcon>,
    pub tray_active: bool,
    menu_show: Option<MenuId>,
    menu_dictate: Option<MenuId>,
    menu_palette: Option<MenuId>,
    menu_daemon: Option<MenuId>,
    menu_quit: Option<MenuId>,
}

impl DesktopIntegration {
    pub fn disabled() -> Self {
        Self {
            hotkey_manager: None,
            registered_hotkey: None,
            hotkey_active: false,
            hotkey_status: "Global OS-wide Push-to-Talk (X11 / Windows)".to_string(),
            _tray: None,
            tray_active: false,
            menu_show: None,
            menu_dictate: None,
            menu_palette: None,
            menu_daemon: None,
            menu_quit: None,
        }
    }

    pub fn init(shortcut: &str, lang: Lang) -> Self {
        let mut me = Self::disabled();
        me.init_hotkey(shortcut);
        me.init_tray(lang);
        me
    }

    fn init_hotkey(&mut self, shortcut: &str) {
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                self.hotkey_manager = Some(manager);
                if let Err(err) = self.rebind_shortcut(shortcut) {
                    self.hotkey_active = false;
                    self.hotkey_status = format!("In-window only ({err})");
                }
            }
            Err(err) => {
                tracing::warn!("GlobalHotKeyManager unavailable: {err}");
                self.hotkey_active = false;
                self.hotkey_status = "In-window shortcut only (OS restricted global grab)".into();
            }
        }
    }

    pub fn rebind_shortcut(&mut self, shortcut: &str) -> Result<()> {
        let parsed = parse_shortcut(shortcut)?;
        let Some(manager) = self.hotkey_manager.as_mut() else {
            bail!("OS global hotkey manager unavailable");
        };
        if let Some(prev) = self.registered_hotkey.take() {
            let _ = manager.unregister(prev);
        }
        manager
            .register(parsed)
            .map_err(|err| anyhow!("could not register global hotkey '{shortcut}': {err}"))?;
        self.registered_hotkey = Some(parsed);
        self.hotkey_active = true;
        self.hotkey_status = format!("Global OS-wide active ({shortcut})");
        Ok(())
    }

    fn init_tray(&mut self, lang: Lang) {
        let menu = Menu::new();
        let show_item = MenuItem::new(lang.t("Show Dictator", "Показать Dictator"), true, None);
        let dictate_item = MenuItem::new(
            lang.t("Start / Stop Dictation", "Начать / остановить диктовку"),
            true,
            None,
        );
        let palette_item = MenuItem::new(
            lang.t(
                "Pocket Jarvis Palette (Ctrl+K)",
                "Палитра Джарвиса (Ctrl+K)",
            ),
            true,
            None,
        );
        let daemon_item = MenuItem::new(
            lang.t("Start / Stop Agent Daemon", "Запустить / остановить демон"),
            true,
            None,
        );
        let quit_item = MenuItem::new(lang.t("Quit Dictator", "Выйти из Dictator"), true, None);

        let _ = menu.append(&show_item);
        let _ = menu.append(&dictate_item);
        let _ = menu.append(&palette_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&daemon_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let icon = build_tray_icon();
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Dictator — Pocket Jarvis");
        if let Ok(ic) = icon {
            builder = builder.with_icon(ic);
        }

        match builder.build() {
            Ok(tray) => {
                self.menu_show = Some(show_item.id().clone());
                self.menu_dictate = Some(dictate_item.id().clone());
                self.menu_palette = Some(palette_item.id().clone());
                self.menu_daemon = Some(daemon_item.id().clone());
                self.menu_quit = Some(quit_item.id().clone());
                self._tray = Some(tray);
                self.tray_active = true;
            }
            Err(err) => {
                tracing::warn!("System tray unavailable: {err}");
                self.tray_active = false;
            }
        }
    }

    /// Polls global OS hotkey events and system tray click/menu events without blocking.
    pub fn poll_events(&self) -> Vec<DesktopAction> {
        let mut actions = Vec::new();

        // 1. Global OS-wide hotkey events
        if let Some(hk) = self.registered_hotkey {
            let rx = GlobalHotKeyEvent::receiver();
            while let Ok(ev) = rx.try_recv() {
                if ev.id == hk.id() {
                    match ev.state {
                        HotKeyState::Pressed => actions.push(DesktopAction::HotkeyPressed),
                        HotKeyState::Released => actions.push(DesktopAction::HotkeyReleased),
                    }
                }
            }
        }

        // 2. System tray menu events
        if self.tray_active {
            let menu_rx = MenuEvent::receiver();
            while let Ok(ev) = menu_rx.try_recv() {
                if self.menu_show.as_ref() == Some(&ev.id) {
                    actions.push(DesktopAction::ShowWindow);
                } else if self.menu_dictate.as_ref() == Some(&ev.id) {
                    actions.push(DesktopAction::ToggleDictation);
                } else if self.menu_palette.as_ref() == Some(&ev.id) {
                    actions.push(DesktopAction::OpenPalette);
                } else if self.menu_daemon.as_ref() == Some(&ev.id) {
                    actions.push(DesktopAction::ToggleDaemon);
                } else if self.menu_quit.as_ref() == Some(&ev.id) {
                    actions.push(DesktopAction::Quit);
                }
            }

            let tray_rx = TrayIconEvent::receiver();
            while let Ok(ev) = tray_rx.try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                } = ev
                {
                    actions.push(DesktopAction::ShowWindow);
                }
            }
        }

        actions
    }
}

/// Curated cross-platform global dictation shortcuts supported on both Linux & Windows.
pub const PRESET_SHORTCUTS: &[&str] = &[
    "Ctrl+Shift+Space",
    "Alt+Space",
    "Ctrl+Alt+D",
    "Ctrl+Shift+D",
    "F9",
    "F8",
];

/// Parses a human-readable shortcut string (e.g. `"Ctrl+Shift+Space"`, `"Alt+Space"`, `"F9"`)
/// into a `global_hotkey::hotkey::HotKey`.
pub fn parse_shortcut(raw: &str) -> Result<HotKey> {
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;

    for token in raw.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" | "option" => mods |= Modifiers::ALT,
            "super" | "meta" | "win" | "cmd" => mods |= Modifiers::META,
            "space" => code = Some(Code::Space),
            "enter" | "return" => code = Some(Code::Enter),
            "tab" => code = Some(Code::Tab),
            "f1" => code = Some(Code::F1),
            "f2" => code = Some(Code::F2),
            "f3" => code = Some(Code::F3),
            "f4" => code = Some(Code::F4),
            "f5" => code = Some(Code::F5),
            "f6" => code = Some(Code::F6),
            "f7" => code = Some(Code::F7),
            "f8" => code = Some(Code::F8),
            "f9" => code = Some(Code::F9),
            "f10" => code = Some(Code::F10),
            "f11" => code = Some(Code::F11),
            "f12" => code = Some(Code::F12),
            "a" => code = Some(Code::KeyA),
            "b" => code = Some(Code::KeyB),
            "c" => code = Some(Code::KeyC),
            "d" => code = Some(Code::KeyD),
            "e" => code = Some(Code::KeyE),
            "f" => code = Some(Code::KeyF),
            "g" => code = Some(Code::KeyG),
            "h" => code = Some(Code::KeyH),
            "i" => code = Some(Code::KeyI),
            "j" => code = Some(Code::KeyJ),
            "k" => code = Some(Code::KeyK),
            "l" => code = Some(Code::KeyL),
            "m" => code = Some(Code::KeyM),
            "n" => code = Some(Code::KeyN),
            "o" => code = Some(Code::KeyO),
            "p" => code = Some(Code::KeyP),
            "q" => code = Some(Code::KeyQ),
            "r" => code = Some(Code::KeyR),
            "s" => code = Some(Code::KeyS),
            "t" => code = Some(Code::KeyT),
            "u" => code = Some(Code::KeyU),
            "v" => code = Some(Code::KeyV),
            "w" => code = Some(Code::KeyW),
            "x" => code = Some(Code::KeyX),
            "y" => code = Some(Code::KeyY),
            "z" => code = Some(Code::KeyZ),
            other => bail!("unsupported key '{other}' in shortcut '{raw}'"),
        }
    }

    let key_code = code.ok_or_else(|| anyhow!("shortcut '{raw}' is missing a main key"))?;
    let mods_opt = (!mods.is_empty()).then_some(mods);
    Ok(HotKey::new(mods_opt, key_code))
}

fn build_tray_icon() -> Result<Icon> {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let nx = (dx / 14.5).abs().powf(4.0);
            let ny = (dy / 14.5).abs().powf(4.0);
            let idx = (y * size + x) * 4;
            if nx + ny <= 1.0 {
                let r = (dx * dx + dy * dy).sqrt();
                let (cr, cg, cb) = if (r - 7.5).abs() < 1.5 || r < 2.8 {
                    (255u8, 255u8, 255u8)
                } else {
                    (20u8, 20u8, 24u8)
                };
                rgba[idx] = cr;
                rgba[idx + 1] = cg;
                rgba[idx + 2] = cb;
                rgba[idx + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).map_err(|e| anyhow!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cross_platform_shortcuts() {
        for s in PRESET_SHORTCUTS {
            assert!(parse_shortcut(s).is_ok(), "failed to parse preset {s}");
        }
        assert!(parse_shortcut("Ctrl+Shift").is_err());
        assert!(parse_shortcut("").is_err());
    }
}
