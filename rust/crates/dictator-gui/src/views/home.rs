use crate::i18n::Lang;
use crate::icons::IconKind;
use crate::state::{AppState, Section, TIPS_EN, TIPS_RU};
use crate::theme::{with_alpha, DictatorPalette, HERO_RADIUS};
use crate::widgets::{
    clickable_row, neural_brain_hero, primary_button, row_divider, secondary_button,
    section_caption, section_note, settings_card, settings_page, settings_row, settings_switch,
    stat_card,
};
use eframe::egui::{self, CornerRadius, FontId, Pos2, Sense, Stroke, Vec2};

/// Apple HIG Home view:
/// Hero card with momentum-driven 3D neural orb, Live Telemetry KPI strip,
/// Pocket Jarvis Mission Control & Daily Briefing, Setup Journey, and Appearance settings.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let model_ready = state.has_model_ready();
    let tg_ready = state.has_telegram_token();
    let (owner_id, _) = state.pairing_info();
    let setup_done = model_ready && (tg_ready || state.daemon_running);

    settings_page(ui, palette, |ui| {
        ui.add_space(20.0);

        // ─── HERO CARD (`home-hero`, concentric 20px radius + ambient shadow) ───
        let hero_resp = egui::Frame::new()
            .fill(palette.card)
            .corner_radius(CornerRadius::same(HERO_RADIUS as u8))
            .stroke(Stroke::new(1.0_f32, palette.hero_border))
            .shadow(palette.card_shadow())
            .inner_margin(egui::Margin {
                left: 14,
                right: 20,
                top: 16,
                bottom: 16,
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(104.0);
                ui.horizontal(|ui| {
                    // Draggable momentum-physics 3D neural brain
                    let triggered = neural_brain_hero(
                        ui,
                        palette,
                        state.daemon_running || model_ready,
                        state.chat_busy || state.dictation_processing || state.briefing_busy,
                        &mut state.brain_spin,
                        &mut state.brain_velocity,
                    );
                    if triggered {
                        if state.tip_visible {
                            state.tip_index = (state.tip_index + 1) % TIPS_EN.len();
                        } else {
                            state.tip_visible = true;
                        }
                    }

                    ui.add_space(14.0);

                    // Title + tinted semantic status badge pill
                    ui.vertical(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            egui::RichText::new("Dictator")
                                .font(FontId::proportional(26.0))
                                .strong()
                                .color(palette.text),
                        );
                        ui.add_space(7.0);

                        let (dot_col, status_label) = if state.daemon_running {
                            (
                                palette.mint,
                                if state.daemon_bot_running {
                                    lang.t(
                                        "Running · Telegram connected",
                                        "Запущен · Telegram подключён",
                                    )
                                } else {
                                    lang.t(
                                        "Running · Local services",
                                        "Запущен · Локальные сервисы",
                                    )
                                },
                            )
                        } else if state.daemon_last_error.is_some() {
                            (palette.rose, lang.t("Needs attention", "Требует внимания"))
                        } else if model_ready {
                            (palette.mint, lang.t("Ready to start", "Готов к запуску"))
                        } else {
                            (
                                palette.amber,
                                lang.t("Setup required", "Требуется настройка"),
                            )
                        };

                        egui::Frame::new()
                            .fill(with_alpha(dot_col, if palette.is_dark { 26 } else { 20 }))
                            .stroke(Stroke::new(
                                1.0_f32,
                                with_alpha(dot_col, if palette.is_dark { 74 } else { 58 }),
                            ))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (dot_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(dot_r.center(), 4.0, dot_col);
                                    ui.add_space(5.0);
                                    ui.label(
                                        egui::RichText::new(status_label)
                                            .font(FontId::proportional(12.0))
                                            .color(palette.text),
                                    );
                                });
                            });
                    });

                    // Right action buttons
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                        if secondary_button(ui, palette, "···", true).clicked() {
                            state.show_hero_more = !state.show_hero_more;
                        }

                        if state.daemon_running {
                            if secondary_button(ui, palette, lang.t("Stop", "Стоп"), true).clicked()
                            {
                                state.backend.stop_daemon();
                            }
                        } else if model_ready {
                            if primary_button(ui, palette, lang.t("Start", "Запустить"), true)
                                .clicked()
                            {
                                state.backend.start_daemon(state.config.clone());
                            }
                        } else if primary_button(ui, palette, lang.t("Set Up", "Настроить"), true)
                            .clicked()
                        {
                            state.section = Section::Model;
                        }
                    });
                });
            });

        // Subtle 1px top specular highlight on Hero Card
        let hr = hero_resp.response.rect;
        ui.painter().line_segment(
            [
                Pos2::new(hr.left() + HERO_RADIUS, hr.top() + 1.0),
                Pos2::new(hr.right() - HERO_RADIUS, hr.top() + 1.0),
            ],
            Stroke::new(1.0_f32, palette.glass_highlight),
        );

        section_note(
            ui,
            palette,
            lang.t(
                "Flick or click the neural orb for a tip · Press Ctrl+K anywhere for Pocket Jarvis.",
                "Закрутите или нажмите сферу для совета · Ctrl+K в любом месте открывает Pocket Jarvis.",
            ),
        );

        // ─── LIVE TELEMETRY KPI STRIP (3 compact interactive metric cards) ───
        ui.add_space(8.0);
        let gap = 10.0;
        let card_w = ((ui.available_width() - gap * 2.0) / 3.0).max(120.0);
        let (vec_count, mem_total, vec_dim) = state.runtime.memory.vector_stats();
        let sb_probe = dictator_core::sandbox::probe_sandbox(&state.config.security.sandbox);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
            let model_short = if state.config.model.chars().count() > 14 {
                format!(
                    "{}…",
                    state.config.model.chars().take(13).collect::<String>()
                )
            } else {
                state.config.model.clone()
            };
            if stat_card(
                ui,
                palette,
                card_w,
                IconKind::Cpu,
                palette.violet,
                lang.t("AI Engine", "AI-модель"),
                &model_short,
                state.config.provider.as_str(),
            ) {
                state.section = Section::Model;
            }
            if stat_card(
                ui,
                palette,
                card_w,
                IconKind::Memory,
                palette.memory,
                lang.t("Deep Memory", "Память"),
                &format!("{mem_total} {}", lang.t("facts", "фактов")),
                &format!("{vec_count}×{vec_dim}d"),
            ) {
                state.section = Section::Memory;
            }
            let sb_accent = if sb_probe.enabled && sb_probe.supported {
                palette.mint
            } else {
                palette.amber
            };
            if stat_card(
                ui,
                palette,
                card_w,
                IconKind::Shield,
                sb_accent,
                lang.t("OS Sandbox", "Песочница"),
                &sb_probe.backend,
                &format!("CPU {:.0}%", state.metrics.cpu_percent),
            ) {
                state.section = Section::System;
            }
        });

        // Quick Hero "More" drawer
        if state.show_hero_more {
            ui.add_space(4.0);
            settings_card(ui, palette, |ui| {
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Folder, palette.telegram)),
                    lang.t("Quick Actions", "Быстрые действия"),
                    lang.t(
                        "Open workspace, diagnostics, or summon Command Palette",
                        "Открыть workspace, диагностику или Command Palette",
                    ),
                    |ui| {
                        if secondary_button(ui, palette, "Ctrl+K", true).clicked() {
                            state.open_command_palette();
                            state.show_hero_more = false;
                        }
                        if secondary_button(ui, palette, "Workspace", true).clicked() {
                            let _ = crate::platform::open_folder(&state.runtime.workspace_dir);
                        }
                        if secondary_button(ui, palette, "Doctor", true).clicked() {
                            state.refresh_doctor();
                            state.section = Section::Updates;
                            state.updates_diag_open = true;
                            state.show_hero_more = false;
                        }
                    },
                );
            });
            ui.add_space(8.0);
        }

        // ─── INTERACTIVE TIP CARD ───
        if state.tip_visible {
            let tips = match lang {
                Lang::En => TIPS_EN,
                Lang::Ru => TIPS_RU,
            };
            let (tip_title, tip_text) = tips[state.tip_index % tips.len()];
            ui.add_space(6.0);
            settings_card(ui, palette, |ui| {
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Sparkles, palette.violet)),
                    tip_title,
                    tip_text,
                    |ui| {
                        if secondary_button(ui, palette, lang.t("Close", "Закрыть"), true).clicked()
                        {
                            state.tip_visible = false;
                        }
                        if secondary_button(ui, palette, lang.t("Next", "Далее"), true).clicked()
                        {
                            state.tip_index = (state.tip_index + 1) % tips.len();
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "{}/{}",
                                (state.tip_index % tips.len()) + 1,
                                tips.len()
                            ))
                            .font(FontId::monospace(11.5))
                            .color(palette.secondary),
                        );
                    },
                );
            });
            ui.add_space(6.0);
        }

        // ─── POCKET JARVIS MISSION CONTROL & DAILY BRIEFING ───
        section_caption(ui, palette, lang.t("Pocket Jarvis", "Карманный Джарвис"));
        settings_card(ui, palette, |ui| {
            let open_tasks = state
                .runtime
                .tasks
                .list(None)
                .into_iter()
                .filter(|t| t.status != "done")
                .count();
            let active_autos = state
                .runtime
                .automations
                .list()
                .iter()
                .filter(|a| a.enabled)
                .count();
            let mem_count = state.runtime.memory.list(500).len();
            let sub = format!(
                "{open_tasks} {} · {active_autos} {} · {mem_count} {} · CPU {:.0}%",
                lang.t("open tasks", "задач"),
                lang.t("automations", "автоматизаций"),
                lang.t("memories", "в памяти"),
                state.metrics.cpu_percent,
            );

            settings_row(
                ui,
                palette,
                Some((IconKind::Sparkles, palette.violet)),
                lang.t(
                    "Command Center & Daily Briefing",
                    "Командный центр и брифинг",
                ),
                &sub,
                |ui| {
                    if secondary_button(ui, palette, "Ctrl+K", true).clicked() {
                        state.open_command_palette();
                    }
                    if secondary_button(ui, palette, lang.t("Clipboard", "Буфер"), true).clicked()
                    {
                        state.ask_about_clipboard();
                    }
                    let brief_lbl = if state.briefing_busy {
                        lang.t("Generating…", "Готовлю…")
                    } else {
                        lang.t("Briefing", "Брифинг")
                    };
                    if primary_button(ui, palette, brief_lbl, !state.briefing_busy).clicked() {
                        state.trigger_briefing();
                    }
                },
            );

            if !state.briefing_text.is_empty() {
                row_divider(ui, palette, 16.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&state.briefing_text)
                                    .font(FontId::proportional(13.0))
                                    .color(palette.text),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                            if state.tts_speaking {
                                if secondary_button(
                                    ui,
                                    palette,
                                    lang.t("Stop Audio", "Стоп звук"),
                                    true,
                                )
                                .clicked()
                                {
                                    state.stop_speaking();
                                }
                            } else if secondary_button(
                                ui,
                                palette,
                                lang.t("Read Aloud", "Озвучить"),
                                true,
                            )
                            .clicked()
                            {
                                let text = state.briefing_text.clone();
                                state.speak_text(&text);
                            }
                            if secondary_button(ui, palette, lang.t("Copy", "Копировать"), true)
                                .clicked()
                            {
                                let _ = crate::platform::copy_to_clipboard(&state.briefing_text);
                                state.show_toast(lang.t("Briefing copied", "Брифинг скопирован"));
                            }
                            if secondary_button(ui, palette, lang.t("Dismiss", "Скрыть"), true)
                                .clicked()
                            {
                                state.briefing_text.clear();
                            }
                        });
                    });
            }
        });

        // ─── SETUP JOURNEY CARD (when not fully configured) ───
        if !setup_done {
            section_caption(ui, palette, lang.t("Get started", "Быстрый старт"));
            section_note(
                ui,
                palette,
                lang.t(
                    "Connect a model provider and (optionally) a Telegram bot. Everything runs locally on your machine.",
                    "Подключите провайдера AI и (опционально) Telegram-бота. Всё работает локально на вашем компьютере.",
                ),
            );
            settings_card(ui, palette, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        journey_step_row(
                            ui,
                            palette,
                            "1",
                            model_ready,
                            lang.t("Choose an AI model", "Выберите AI-модель"),
                            if model_ready {
                                format!(
                                    "{} · {}",
                                    state.config.provider.display_name(),
                                    state.config.model
                                )
                            } else {
                                lang.t(
                                    "Connect OpenAI, OpenRouter, Anthropic, or local Ollama",
                                    "Подключите OpenAI, OpenRouter, Anthropic или локальную Ollama",
                                )
                                .to_string()
                            },
                            |ui| {
                                if !model_ready
                                    && primary_button(
                                        ui,
                                        palette,
                                        lang.t("Configure", "Настроить"),
                                        true,
                                    )
                                    .clicked()
                                {
                                    state.section = Section::Model;
                                }
                            },
                        );

                        journey_rail(ui, palette, model_ready);

                        journey_step_row(
                            ui,
                            palette,
                            "2",
                            tg_ready && owner_id.is_some(),
                            lang.t("Connect Telegram Bot", "Подключите Telegram-бота"),
                            if tg_ready && owner_id.is_some() {
                                format!("Paired (owner ID {})", owner_id.unwrap_or_default())
                            } else if tg_ready {
                                lang.t(
                                    "Token saved — click Start and send /pair <code> to your bot",
                                    "Токен сохранён — нажмите Запустить и отправьте /pair <код>",
                                )
                                .to_string()
                            } else {
                                lang.t(
                                    "Optional: reach Dictator from your phone via @BotFather",
                                    "Опционально: управляйте Dictator с телефона через @BotFather",
                                )
                                .to_string()
                            },
                            |ui| {
                                if (!tg_ready || owner_id.is_none())
                                    && secondary_button(
                                        ui,
                                        palette,
                                        lang.t("Telegram", "Telegram"),
                                        true,
                                    )
                                    .clicked()
                                {
                                    state.section = Section::Telegram;
                                }
                            },
                        );

                        journey_rail(ui, palette, tg_ready);

                        journey_step_row(
                            ui,
                            palette,
                            "3",
                            state.daemon_running,
                            lang.t(
                                "Start chatting or dictating",
                                "Начните общение или диктовку",
                            ),
                            lang.t(
                                "Use built-in AI Assistant chat, Voice Dictation, or Telegram",
                                "Используйте встроенный чат, голосовую диктовку или Telegram",
                            )
                            .to_string(),
                            |ui| {
                                if primary_button(
                                    ui,
                                    palette,
                                    lang.t("Open Assistant", "Открыть чат"),
                                    true,
                                )
                                .clicked()
                                {
                                    state.section = Section::Assistant;
                                }
                            },
                        );
                    });
            });
        }

        // ─── STATUS SUMMARY CARD (`home-stats`) ───
        section_caption(ui, palette, lang.t("Status", "Состояние"));
        settings_card(ui, palette, |ui| {
            let model_val = format!(
                "{} · {}",
                state.config.provider.display_name(),
                state.config.model
            );
            if clickable_row(
                ui,
                palette,
                Some((IconKind::Cpu, palette.mint)),
                lang.t("Model", "Модель"),
                "",
                &model_val,
            ) {
                state.section = Section::Model;
            }
            row_divider(ui, palette, 54.0);

            let tg_val = if state.daemon_bot_running {
                lang.t("Connected", "Подключён").to_string()
            } else if tg_ready {
                lang.t("Configured", "Настроен").to_string()
            } else {
                lang.t("Not set up", "Не настроен").to_string()
            };
            if clickable_row(
                ui,
                palette,
                Some((IconKind::Telegram, palette.telegram)),
                "Telegram",
                "",
                &tg_val,
            ) {
                state.section = Section::Telegram;
            }
            row_divider(ui, palette, 54.0);

            let plugins_val = format!(
                "{} MCP · {} {}",
                state.config.mcp.servers.len(),
                state.runtime.skills.list().len(),
                lang.t("skills", "навыков")
            );
            if clickable_row(
                ui,
                palette,
                Some((IconKind::Plugins, palette.violet)),
                lang.t("Plugins", "Плагины"),
                "",
                &plugins_val,
            ) {
                state.section = Section::Plugins;
            }
            row_divider(ui, palette, 54.0);

            let mem_val = format!(
                "{} {}",
                state.runtime.memory.list(500).len(),
                lang.t("saved", "сохранено")
            );
            if clickable_row(
                ui,
                palette,
                Some((IconKind::Memory, palette.memory)),
                lang.t("Memory", "Память"),
                "",
                &mem_val,
            ) {
                state.section = Section::Memory;
            }
            row_divider(ui, palette, 54.0);

            let sec_val = format!(
                "{}{}",
                state.runtime.policy.mode(),
                if state.runtime.policy.full_access() {
                    " · full"
                } else {
                    ""
                }
            );
            if clickable_row(
                ui,
                palette,
                Some((IconKind::Shield, palette.amber)),
                lang.t("Security Policy", "Безопасность"),
                "",
                &sec_val,
            ) {
                state.section = Section::System;
            }
        });

        // ─── APPEARANCE, VOICE & ACCESSIBILITY CARD ───
        section_caption(
            ui,
            palette,
            lang.t("Appearance & Experience", "Внешний вид и поведение"),
        );
        settings_card(ui, palette, |ui| {
            let mut is_dark = state.config.ui.theme != "light";
            settings_row(
                ui,
                palette,
                Some((IconKind::Sun, palette.amber)),
                lang.t("Dark appearance", "Тёмная тема"),
                lang.t(
                    "Apple HIG Dark & Light contrast-checked palettes",
                    "Тёмная и светлая палитры по стандарту Apple HIG",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut is_dark) {
                        state.config.ui.theme = if is_dark { "dark" } else { "light" }.to_string();
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut mono = state.config.ui.monochrome;
            settings_row(
                ui,
                palette,
                Some((IconKind::Contrast, palette.secondary)),
                lang.t("Monochrome theme", "Монохромный стиль"),
                lang.t(
                    "Signature minimal monochrome aesthetic from Telegram's Dictator",
                    "Фирменный минималистичный монохром из Dictator от Telegram",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut mono) {
                        state.config.ui.monochrome = mono;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut voice_replies = state.config.ui.voice_replies;
            settings_row(
                ui,
                palette,
                Some((IconKind::Mic, palette.dictation)),
                lang.t(
                    "Jarvis voice replies (TTS)",
                    "Голосовые ответы Джарвиса (TTS)",
                ),
                lang.t(
                    "Automatically speak assistant replies and daily briefings aloud",
                    "Автоматически озвучивать ответы ассистента и ежедневные брифинги",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut voice_replies) {
                        state.config.ui.voice_replies = voice_replies;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut reduce_motion = state.config.ui.reduce_motion;
            settings_row(
                ui,
                palette,
                Some((IconKind::Sliders, palette.violet)),
                lang.t("Reduce motion", "Уменьшение движения"),
                lang.t(
                    "Accessibility: replace spring animations and orb rotation with calm static states",
                    "Доступность: отключает пружинную анимацию и постоянное вращение сферы",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut reduce_motion) {
                        state.config.ui.reduce_motion = reduce_motion;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut lang_idx = if state.lang == Lang::Ru { 1 } else { 0 };
            settings_row(
                ui,
                palette,
                Some((IconKind::Globe, palette.telegram)),
                lang.t("Language", "Язык интерфейса"),
                lang.t(
                    "Switch interface between English and Russian",
                    "Переключение языка интерфейса (English / Русский)",
                ),
                |ui| {
                    if crate::widgets::segmented_control(
                        ui,
                        palette,
                        "home_lang_seg",
                        &["English", "Русский"],
                        &mut lang_idx,
                    ) {
                        state.lang = if lang_idx == 1 { Lang::Ru } else { Lang::En };
                        state.config.ui.language = state.lang.code().to_string();
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut login = state.config.ui.open_at_login;
            settings_row(
                ui,
                palette,
                Some((IconKind::Power, palette.mint)),
                lang.t("Open at login", "Запускать при входе в систему"),
                lang.t(
                    "Dictator starts automatically when you log in to your computer",
                    "Dictator автоматически запускается при входе в систему",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut login) {
                        state.config.ui.open_at_login = login;
                        if let Err(err) = crate::platform::set_open_at_login(login) {
                            state.show_toast(format!("Autostart error: {err:#}"));
                        } else {
                            state.save_config();
                        }
                    }
                },
            );
        });
    });
}

fn journey_step_row(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    number: &str,
    done: bool,
    title: &str,
    detail: String,
    action: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);
        let (node_r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
        if done {
            ui.painter()
                .circle_filled(node_r.center(), 14.0, palette.mint);
            crate::icons::paint_glyph(
                ui.painter(),
                node_r.shrink(7.0),
                IconKind::Check,
                palette.card,
            );
        } else {
            ui.painter()
                .circle_filled(node_r.center(), 14.0, palette.surface);
            ui.painter().text(
                node_r.center(),
                egui::Align2::CENTER_CENTER,
                number,
                FontId::proportional(12.5),
                palette.text,
            );
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
            ui.label(
                egui::RichText::new(title)
                    .font(FontId::proportional(14.0))
                    .strong()
                    .color(palette.text),
            );
            ui.label(
                egui::RichText::new(detail)
                    .font(FontId::proportional(12.0))
                    .color(palette.secondary),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            action(ui);
        });
    });
}

fn journey_rail(ui: &mut egui::Ui, palette: &DictatorPalette, filled: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 18.0), Sense::hover());
    let col = if filled { palette.mint } else { palette.border };
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.top() + 2.0),
            Pos2::new(rect.center().x, rect.bottom() - 2.0),
        ],
        Stroke::new(2.0_f32, col),
    );
}
