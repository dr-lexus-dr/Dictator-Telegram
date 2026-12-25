use crate::icons::{paint_glyph, paint_icon_tile, IconKind};
use crate::motion::{spring_enter, spring_reset};
use crate::state::{AppState, Section};
use crate::theme::{with_alpha, DictatorPalette, SHEET_RADIUS};
use crate::widgets::{glass_chrome_frame, paint_glass_highlight};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

#[derive(Clone)]
enum PaletteAction {
    AskJarvis(String),
    Briefing,
    AskClipboard,
    ToggleDictation,
    ToggleDaemon,
    ToggleVoiceReplies,
    ToggleTheme,
    ToggleReduceMotion,
    NewChat,
    OpenWorkspace,
    GoSection(Section),
}

struct PaletteEntry {
    title: String,
    subtitle: String,
    shortcut: &'static str,
    icon: IconKind,
    accent: Color32,
    action: PaletteAction,
}

/// Spotlight-style Liquid Glass Pocket Jarvis Command Palette (`Ctrl+K`).
/// Features dimming scrim, critically-damped spring entrance, full keyboard
/// navigation (↑/↓/Enter/Esc), instant section + action search, and direct
/// inline "Ask Jarvis" fallback.
pub fn show(ctx: &egui::Context, state: &mut AppState, palette: &DictatorPalette) {
    let id_anim = egui::Id::new("jarvis_palette_enter");
    if !state.command_palette_open {
        spring_reset(ctx, id_anim);
        return;
    }

    let lang = state.lang;
    let progress = spring_enter(ctx, id_anim, 0.0, 1.0, 0.28, 1.0, palette.reduce_motion);
    let progress = progress.clamp(0.0, 1.0);

    let screen = ctx.screen_rect();

    // 1. Dimming backdrop scrim (clicking outside dismisses the sheet)
    egui::Area::new(egui::Id::new("jarvis_palette_scrim"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let scrim_alpha = (palette.scrim.a() as f32 * progress) as u8;
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                with_alpha(palette.scrim, scrim_alpha),
            );
            if resp.clicked() {
                state.command_palette_open = false;
            }
        });

    // Build filtered entries
    let query = state.command_palette_query.trim().to_string();
    let q_low = query.to_lowercase();
    let mut entries: Vec<PaletteEntry> = Vec::new();

    if !query.is_empty() {
        entries.push(PaletteEntry {
            title: format!("{}: \"{query}\"", lang.t("Ask Jarvis", "Спросить Джарвиса")),
            subtitle: lang
                .t(
                    "Send directly to AI Assistant with tools & memory",
                    "Отправить напрямую в AI-ассистент с инструментами и памятью",
                )
                .to_string(),
            shortcut: "Enter",
            icon: IconKind::Sparkles,
            accent: palette.violet,
            action: PaletteAction::AskJarvis(query.clone()),
        });
    }

    let quick_actions: Vec<PaletteEntry> = vec![
        PaletteEntry {
            title: lang
                .t("Generate Morning Briefing", "Сформировать сводку Jarvis")
                .to_string(),
            subtitle: lang
                .t(
                    "Summarize open tasks, automations, memories & system load",
                    "Сводка задач, автоматизаций, памяти и нагрузки системы",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Sparkles,
            accent: palette.violet,
            action: PaletteAction::Briefing,
        },
        PaletteEntry {
            title: lang
                .t("Ask Jarvis About Clipboard", "Спросить про буфер обмена")
                .to_string(),
            subtitle: lang
                .t(
                    "Attach copied text or code straight to AI Assistant",
                    "Прикрепить скопированный текст или код к запросу AI",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Assistant,
            accent: palette.telegram,
            action: PaletteAction::AskClipboard,
        },
        PaletteEntry {
            title: if state.recorder.is_some() {
                lang.t("Stop & Transcribe Voice", "Остановить и расшифровать голос")
                    .to_string()
            } else {
                lang.t("Start Voice Dictation", "Начать голосовую диктовку")
                    .to_string()
            },
            subtitle: lang
                .t(
                    "Live DotScope capture with Whisper & AI cleanup",
                    "Запись с DotScope, Whisper и AI-очисткой",
                )
                .to_string(),
            shortcut: "Ctrl+Shift+Space",
            icon: IconKind::Waveform,
            accent: palette.dictation,
            action: PaletteAction::ToggleDictation,
        },
        PaletteEntry {
            title: if state.daemon_running {
                lang.t("Stop Agent Daemon", "Остановить демон агента")
                    .to_string()
            } else {
                lang.t("Start Agent Daemon", "Запустить демон агента")
                    .to_string()
            },
            subtitle: lang
                .t(
                    "Telegram bot, HTTP API & background scheduler",
                    "Telegram-бот, HTTP API и фоновый планировщик",
                )
                .to_string(),
            shortcut: "",
            icon: if state.daemon_running {
                IconKind::Stop
            } else {
                IconKind::Play
            },
            accent: palette.mint,
            action: PaletteAction::ToggleDaemon,
        },
        PaletteEntry {
            title: if state.config.ui.voice_replies {
                lang.t("Mute Jarvis Voice Replies", "Выключить голосовые ответы")
                    .to_string()
            } else {
                lang.t(
                    "Enable Jarvis Voice Replies (TTS)",
                    "Включить голосовые ответы (TTS)",
                )
                .to_string()
            },
            subtitle: lang
                .t(
                    "Speak assistant responses aloud via OS speech or OpenAI TTS",
                    "Озвучивать ответы ассистента через синтез ОС или OpenAI TTS",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Mic,
            accent: palette.dictation,
            action: PaletteAction::ToggleVoiceReplies,
        },
        PaletteEntry {
            title: lang.t("New AI Chat Session", "Новый чат с AI").to_string(),
            subtitle: lang
                .t(
                    "Start a fresh conversation in AI Assistant",
                    "Начать новый диалог в AI-ассистенте",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Assistant,
            accent: palette.violet,
            action: PaletteAction::NewChat,
        },
        PaletteEntry {
            title: lang
                .t(
                    "Toggle Dark / Light Appearance",
                    "Переключить тёмную / светлую тему",
                )
                .to_string(),
            subtitle: lang
                .t(
                    "Switch between Apple-craft Dark and Light palettes",
                    "Переключение между тёмной и светлой палитрой",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Sun,
            accent: palette.amber,
            action: PaletteAction::ToggleTheme,
        },
        PaletteEntry {
            title: lang
                .t("Toggle Reduce Motion", "Переключить уменьшение анимации")
                .to_string(),
            subtitle: lang
                .t(
                    "Accessibility setting: calm instant transitions without springs",
                    "Доступность: спокойные переходы без пружинной анимации",
                )
                .to_string(),
            shortcut: "",
            icon: IconKind::Sliders,
            accent: palette.secondary,
            action: PaletteAction::ToggleReduceMotion,
        },
        PaletteEntry {
            title: lang
                .t("Open Workspace Folder", "Открыть папку Workspace")
                .to_string(),
            subtitle: state.runtime.workspace_dir.display().to_string(),
            shortcut: "",
            icon: IconKind::Folder,
            accent: palette.computer,
            action: PaletteAction::OpenWorkspace,
        },
    ];

    for item in quick_actions {
        if q_low.is_empty()
            || item.title.to_lowercase().contains(&q_low)
            || item.subtitle.to_lowercase().contains(&q_low)
        {
            entries.push(item);
        }
    }

    for (idx, sec) in Section::ALL.iter().enumerate() {
        let title = sec.title(lang);
        let sub = lang.t("Navigate to section", "Перейти в раздел");
        if q_low.is_empty() || title.to_lowercase().contains(&q_low) {
            let shortcut = match idx {
                0 => "Ctrl+1",
                1 => "Ctrl+2",
                2 => "Ctrl+3",
                3 => "Ctrl+4",
                4 => "Ctrl+5",
                5 => "Ctrl+6",
                6 => "Ctrl+7",
                7 => "Ctrl+8",
                8 => "Ctrl+9",
                _ => "",
            };
            entries.push(PaletteEntry {
                title: title.to_string(),
                subtitle: sub.to_string(),
                shortcut,
                icon: sec.icon(),
                accent: sec.accent_color(palette),
                action: PaletteAction::GoSection(*sec),
            });
        }
    }

    if entries.is_empty() {
        state.command_palette_index = 0;
    } else if state.command_palette_index >= entries.len() {
        state.command_palette_index = entries.len() - 1;
    }

    // Keyboard navigation
    let mut execute_idx: Option<usize> = None;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.command_palette_open = false;
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !entries.is_empty() {
        state.command_palette_index = (state.command_palette_index + 1) % entries.len();
    }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !entries.is_empty() {
        state.command_palette_index = if state.command_palette_index == 0 {
            entries.len() - 1
        } else {
            state.command_palette_index - 1
        };
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !entries.is_empty() {
        execute_idx = Some(state.command_palette_index);
    }

    // 2. Centered Liquid Glass Spotlight sheet
    let panel_w = (screen.width() - 80.0).clamp(360.0, 560.0);
    let y_offset = (1.0 - progress) * -14.0;
    let panel_pos = Pos2::new(
        screen.center().x - panel_w * 0.5,
        screen.top() + 86.0 + y_offset,
    );

    egui::Area::new(egui::Id::new("jarvis_command_palette"))
        .fixed_pos(panel_pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let panel_resp = glass_chrome_frame(SHEET_RADIUS, palette)
                .inner_margin(egui::Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_width(panel_w);
                    ui.set_max_width(panel_w);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // Top search input bar
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (icon_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                paint_glyph(
                                    ui.painter(),
                                    icon_r,
                                    IconKind::Search,
                                    palette.secondary,
                                );
                                ui.add_space(10.0);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut state.command_palette_query)
                                        .font(FontId::proportional(15.5))
                                        .hint_text(
                                            egui::RichText::new(lang.t(
                                                "Ask Jarvis or jump to any command…",
                                                "Спросите Джарвиса или выберите команду…",
                                            ))
                                            .color(palette.secondary),
                                        )
                                        .frame(false)
                                        .desired_width((panel_w - 110.0).max(160.0)),
                                );
                                if state.command_palette_just_opened {
                                    resp.request_focus();
                                    state.command_palette_just_opened = false;
                                }
                                if resp.changed() {
                                    state.command_palette_index = 0;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        crate::widgets::keycap_pill(ui, palette, "ESC");
                                    },
                                );
                            });
                        });

                    // Hairline divider
                    let (div_r, _) =
                        ui.allocate_exact_size(Vec2::new(panel_w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(div_r.left(), div_r.center().y),
                            Pos2::new(div_r.right(), div_r.center().y),
                        ],
                        Stroke::new(1.0_f32, palette.border),
                    );

                    // Results list
                    egui::ScrollArea::vertical()
                        .max_height(340.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    for (idx, entry) in entries.iter().take(12).enumerate() {
                                        let is_selected = idx == state.command_palette_index;
                                        let (row_r, resp) = ui.allocate_exact_size(
                                            Vec2::new(panel_w - 16.0, 46.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            state.command_palette_index = idx;
                                        }
                                        if is_selected {
                                            ui.painter().rect_filled(
                                                row_r,
                                                CornerRadius::same(11),
                                                palette.selection_fill(),
                                            );
                                            ui.painter().rect_stroke(
                                                row_r,
                                                CornerRadius::same(11),
                                                Stroke::new(1.0_f32, palette.selection_stroke()),
                                                egui::StrokeKind::Inside,
                                            );
                                            let bar = Rect::from_min_size(
                                                Pos2::new(
                                                    row_r.left() + 2.0,
                                                    row_r.center().y - 9.0,
                                                ),
                                                Vec2::new(3.0, 18.0),
                                            );
                                            ui.painter().rect_filled(
                                                bar,
                                                CornerRadius::same(2),
                                                palette.accent,
                                            );
                                        } else if resp.is_pointer_button_down_on() {
                                            ui.painter().rect_filled(
                                                row_r,
                                                CornerRadius::same(11),
                                                with_alpha(palette.text, 18),
                                            );
                                        }

                                        let tile_r = Rect::from_center_size(
                                            Pos2::new(row_r.left() + 25.0, row_r.center().y),
                                            Vec2::splat(26.0),
                                        );
                                        paint_icon_tile(
                                            ui.painter(),
                                            tile_r,
                                            entry.icon,
                                            entry.accent,
                                            palette,
                                            is_selected,
                                        );

                                        ui.painter().text(
                                            Pos2::new(row_r.left() + 48.0, row_r.center().y - 7.5),
                                            egui::Align2::LEFT_CENTER,
                                            &entry.title,
                                            FontId::proportional(13.0),
                                            palette.text,
                                        );
                                        ui.painter().text(
                                            Pos2::new(row_r.left() + 48.0, row_r.center().y + 8.5),
                                            egui::Align2::LEFT_CENTER,
                                            &entry.subtitle,
                                            FontId::proportional(11.0),
                                            palette.secondary,
                                        );

                                        if !entry.shortcut.is_empty() {
                                            let g = ui.painter().layout_no_wrap(
                                                entry.shortcut.to_string(),
                                                FontId::monospace(10.5),
                                                palette.secondary,
                                            );
                                            let pill_w = g.size().x + 14.0;
                                            let pill_r = Rect::from_min_size(
                                                Pos2::new(
                                                    row_r.right() - 10.0 - pill_w,
                                                    row_r.center().y - 10.0,
                                                ),
                                                Vec2::new(pill_w, 20.0),
                                            );
                                            ui.painter().rect_filled(
                                                pill_r,
                                                CornerRadius::same(6),
                                                palette.surface,
                                            );
                                            ui.painter().rect_stroke(
                                                pill_r,
                                                CornerRadius::same(6),
                                                Stroke::new(1.0_f32, palette.border),
                                                egui::StrokeKind::Inside,
                                            );
                                            ui.painter().text(
                                                pill_r.center(),
                                                egui::Align2::CENTER_CENTER,
                                                entry.shortcut,
                                                FontId::monospace(10.5),
                                                palette.secondary,
                                            );
                                        }

                                        if resp.clicked() {
                                            execute_idx = Some(idx);
                                        }
                                    }
                                });
                        });

                    // Subtle footer hint bar
                    let (div2, _) = ui.allocate_exact_size(Vec2::new(panel_w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(div2.left(), div2.center().y),
                            Pos2::new(div2.right(), div2.center().y),
                        ],
                        Stroke::new(1.0_f32, palette.border),
                    );
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(lang.t(
                                        "Up/Down Navigate · Enter Run · Esc Close",
                                        "Стрелки Выбор · Enter Выполнить · Esc Закрыть",
                                    ))
                                    .font(FontId::proportional(11.0))
                                    .color(palette.secondary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new("Pocket Jarvis · Dictator")
                                                .font(FontId::monospace(10.5))
                                                .color(palette.muted),
                                        );
                                    },
                                );
                            });
                        });
                });

            paint_glass_highlight(
                ui.painter(),
                panel_resp.response.rect,
                SHEET_RADIUS,
                palette,
            );
        });

    if let Some(idx) = execute_idx {
        if let Some(chosen) = entries.get(idx) {
            let action = chosen.action.clone();
            state.command_palette_open = false;
            state.command_palette_query.clear();
            match action {
                PaletteAction::AskJarvis(prompt) => state.submit_chat_prompt(prompt),
                PaletteAction::Briefing => {
                    state.section = Section::Home;
                    state.trigger_briefing();
                }
                PaletteAction::AskClipboard => state.ask_about_clipboard(),
                PaletteAction::ToggleDictation => {
                    if state.recorder.is_some() {
                        state.stop_recording_and_transcribe();
                    } else {
                        let to_chat = state.section == Section::Assistant;
                        state.start_recording(to_chat);
                    }
                }
                PaletteAction::ToggleDaemon => {
                    if state.daemon_running {
                        state.backend.stop_daemon();
                    } else {
                        state.backend.start_daemon(state.config.clone());
                    }
                }
                PaletteAction::ToggleVoiceReplies => {
                    state.config.ui.voice_replies = !state.config.ui.voice_replies;
                    state.save_config();
                    state.show_toast(if state.config.ui.voice_replies {
                        lang.t("Jarvis voice replies enabled", "Голосовые ответы включены")
                    } else {
                        lang.t("Jarvis voice replies muted", "Голосовые ответы выключены")
                    });
                }
                PaletteAction::ToggleTheme => {
                    state.config.ui.theme = if state.config.ui.theme == "light" {
                        "dark".to_string()
                    } else {
                        "light".to_string()
                    };
                    state.save_config();
                }
                PaletteAction::ToggleReduceMotion => {
                    state.config.ui.reduce_motion = !state.config.ui.reduce_motion;
                    state.save_config();
                }
                PaletteAction::NewChat => {
                    state.section = Section::Assistant;
                    let id = format!("gui:{}", &uuid::Uuid::new_v4().simple().to_string()[..6]);
                    state.chat_session = id;
                    state.chat_messages.clear();
                    state.chat_live_tools.clear();
                    state.reload_chat_session();
                }
                PaletteAction::OpenWorkspace => {
                    let _ = crate::platform::open_folder(&state.runtime.workspace_dir);
                }
                PaletteAction::GoSection(sec) => {
                    state.section = sec;
                }
            }
        }
    }
}
