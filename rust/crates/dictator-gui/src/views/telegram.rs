use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, secondary_button,
    section_caption, section_note, segmented_control, settings_card, settings_page, settings_row,
    settings_switch,
};
use dictator_core::paths;
use dictator_core::telegram::PairingManager;
use eframe::egui::{self, FontId};

/// 1-to-1 reproduction of `telegram.loom`:
/// Settings & Activity tabs, Remote Control Bot token/pairing/groups,
/// Agent Permissions (Full Access, Approval Mode, Blocked Chats, Always Allowed).
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Telegram,
            palette.telegram,
            "Telegram",
            lang.t(
                "Control Dictator from your phone via your own Telegram bot and manage what actions it may run.",
                "Управляйте Dictator с телефона через собственного Telegram-бота и настраивайте его права.",
            ),
        );

        let tabs = [
            lang.t("Settings", "Настройки"),
            lang.t("Activity", "Активность"),
        ];
        segmented_control(ui, palette, "telegram_tabs", &tabs, &mut state.telegram_tab);
        ui.add_space(10.0);

        if state.telegram_tab == 1 {
            show_telegram_activity(ui, state, palette);
            return;
        }

        let has_token = state.has_telegram_token();
        let (owner_id, pair_code) = state.pairing_info();

        // ─── REMOTE CONTROL BOT CARD ───
        section_caption(
            ui,
            palette,
            lang.t("Remote control bot", "Бот удалённого управления"),
        );
        settings_card(ui, palette, |ui| {
            let mut bot_enabled = state.config.telegram.enabled;
            let status_sub = if state.daemon_bot_running {
                lang.t("Connected and listening", "Подключён и слушает сообщения")
            } else if has_token {
                lang.t(
                    "Token configured — start Dictator to connect",
                    "Токен задан — запустите Dictator",
                )
            } else {
                lang.t(
                    "Paste a token from @BotFather below",
                    "Вставьте токен от @BotFather ниже",
                )
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Telegram, palette.telegram)),
                lang.t(
                    "Reach Dictator from your phone",
                    "Доступ к Dictator с телефона",
                ),
                status_sub,
                |ui| {
                    if settings_switch(ui, palette, &mut bot_enabled) {
                        state.config.telegram.enabled = bot_enabled;
                        state.save_config();
                    }
                },
            );

            if has_token {
                row_divider(ui, palette, 52.0);
                let token_src = state
                    .config
                    .telegram
                    .token_source()
                    .unwrap_or_else(|| "configured".to_string());
                settings_row(
                    ui,
                    palette,
                    None,
                    lang.t("Bot token", "Токен бота"),
                    &format!("•••••••• ({token_src})"),
                    |ui| {
                        if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true)
                            .clicked()
                        {
                            state.config.telegram.bot_token = None;
                            state.save_config();
                            state.show_toast(
                                lang.t("Bot token removed from config", "Токен удалён"),
                            );
                        }
                    },
                );

                row_divider(ui, palette, 52.0);
                if let Some(owner) = owner_id {
                    settings_row(
                        ui,
                        palette,
                        None,
                        &format!(
                            "{} {owner}",
                            lang.t("Paired owner ID:", "Привязанный владелец:")
                        ),
                        lang.t(
                            "Only this Telegram account can talk to your bot",
                            "Только этот аккаунт Telegram может управлять ботом",
                        ),
                        |ui| {
                            if destructive_button(ui, palette, lang.t("Unpair", "Отвязать"), true)
                                .clicked()
                            {
                                state.config.telegram.owner_id = None;
                                let _ = std::fs::remove_file(paths::state_file());
                                state.save_config();
                                state.show_toast(lang.t("Owner unpaired", "Владелец отвязан"));
                            }
                        },
                    );
                } else if let Some(code) = pair_code {
                    let cmd = format!("/pair {code}");
                    settings_row(
                        ui,
                        palette,
                        None,
                        &format!("{}: {cmd}", lang.t("Send to your bot", "Отправьте боту")),
                        lang.t(
                            "Send this one-time command in a private chat with your bot",
                            "Отправьте эту одноразовую команду в личном чате с ботом",
                        ),
                        |ui| {
                            if secondary_button(ui, palette, lang.t("Copy", "Копировать"), true)
                                .clicked()
                            {
                                let _ = crate::platform::copy_to_clipboard(&cmd);
                                state.show_toast(
                                    lang.t("Pairing command copied", "Команда скопирована"),
                                );
                            }
                        },
                    );
                } else {
                    settings_row(
                        ui,
                        palette,
                        None,
                        lang.t("Not paired yet", "Ещё не привязан"),
                        lang.t(
                            "Generate a one-time pairing code and send it to your bot",
                            "Создайте одноразовый код и отправьте его боту",
                        ),
                        |ui| {
                            if primary_button(ui, palette, lang.t("Pair", "Привязать"), true)
                                .clicked()
                            {
                                if let Ok(mut pm) = PairingManager::load(
                                    paths::state_file(),
                                    None,
                                    state.config.telegram.pairing_ttl_secs,
                                ) {
                                    if let Ok(code) =
                                        pm.start_pairing(chrono::Utc::now().timestamp())
                                    {
                                        state.show_toast(format!("Send /pair {code} to your bot"));
                                    }
                                }
                            }
                        },
                    );
                }

                row_divider(ui, palette, 52.0);
                let mut allow_groups = state.config.telegram.allow_groups;
                settings_row(
                    ui,
                    palette,
                    None,
                    lang.t("Allow group chats", "Разрешить групповые чаты"),
                    lang.t(
                        "Off by default — only private chat with the paired owner",
                        "По умолчанию выкл — только личный чат с владельцем",
                    ),
                    |ui| {
                        if settings_switch(ui, palette, &mut allow_groups) {
                            state.config.telegram.allow_groups = allow_groups;
                            state.save_config();
                        }
                    },
                );
            } else {
                row_divider(ui, palette, 52.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 52,
                        right: 14,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.tg_token_draft)
                                    .password(true)
                                    .hint_text(
                                        lang.t(
                                            "Bot token from @BotFather",
                                            "Токен бота от @BotFather",
                                        ),
                                    )
                                    .desired_width((ui.available_width() - 90.0).max(160.0)),
                            );
                            if primary_button(
                                ui,
                                palette,
                                lang.t("Save", "Сохранить"),
                                !state.tg_token_draft.trim().is_empty(),
                            )
                            .clicked()
                            {
                                state.config.telegram.bot_token =
                                    Some(state.tg_token_draft.trim().to_string());
                                state.tg_token_draft.clear();
                                state.save_config();
                                state.show_toast(lang.t("Bot token saved", "Токен бота сохранён"));
                            }
                        });
                    });
            }
        });
        section_note(
            ui,
            palette,
            lang.t(
                "Create a bot with @BotFather (/newbot), paste its token here, press Start, and send /pair <code>.",
                "Создайте бота через @BotFather (/newbot), вставьте токен сюда, нажмите Запустить и отправьте /pair <код>.",
            ),
        );

        // ─── AGENT PERMISSIONS CARD ───
        section_caption(ui, palette, lang.t("Agent Permissions", "Права агента"));
        settings_card(ui, palette, |ui| {
            let mut full_access = state.runtime.policy.full_access();
            settings_row(
                ui,
                palette,
                Some((IconKind::Shield, palette.amber)),
                lang.t("Full Access", "Полный доступ"),
                lang.t(
                    "Allow tool calls without inline approval cards (deny rules still apply)",
                    "Разрешить инструменты без кнопок подтверждения (правила deny сохраняются)",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut full_access) {
                        let _ = state.runtime.policy.set_full_access(full_access);
                        state.config.security.full_access = full_access;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut mode_idx = match state.runtime.policy.mode().as_str() {
                "auto" => 1,
                "readonly" => 2,
                _ => 0,
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Sliders, palette.telegram)),
                lang.t("Approval mode", "Режим подтверждений"),
                lang.t(
                    "Ask before risky actions, Auto, or Read-only",
                    "Спрашивать, Авто или Только чтение",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "tg_mode_seg",
                        &[
                            lang.t("Ask", "Спрашивать"),
                            lang.t("Auto", "Авто"),
                            lang.t("Read-only", "Чтение"),
                        ],
                        &mut mode_idx,
                    ) {
                        let m = match mode_idx {
                            1 => "auto",
                            2 => "readonly",
                            _ => "ask",
                        };
                        let _ = state.runtime.policy.set_mode(m);
                        state.config.security.approval_mode = m.to_string();
                        state.save_config();
                    }
                },
            );
        });

        // ─── BLOCKED CHATS CARD ───
        section_caption(ui, palette, lang.t("Blocked chats", "Заблокированные чаты"));
        let mut remove_chat: Option<usize> = None;
        settings_card(ui, palette, |ui| {
            for (i, chat) in state.config.telegram.blocked_chats.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 14.0);
                }
                settings_row(ui, palette, None, chat, "", |ui| {
                    if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true).clicked()
                    {
                        remove_chat = Some(i);
                    }
                });
            }
            if !state.config.telegram.blocked_chats.is_empty() {
                row_divider(ui, palette, 14.0);
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.tg_block_chat_draft)
                                .hint_text(lang.t("@username or chat ID", "@username или ID чата"))
                                .desired_width((ui.available_width() - 90.0).max(160.0)),
                        );
                        if secondary_button(
                            ui,
                            palette,
                            lang.t("Block", "Блокировать"),
                            !state.tg_block_chat_draft.trim().is_empty(),
                        )
                        .clicked()
                        {
                            let c = state.tg_block_chat_draft.trim().to_string();
                            if !state.config.telegram.blocked_chats.contains(&c) {
                                state.config.telegram.blocked_chats.push(c);
                                state.save_config();
                            }
                            state.tg_block_chat_draft.clear();
                        }
                    });
                });
        });
        if let Some(idx) = remove_chat {
            state.config.telegram.blocked_chats.remove(idx);
            state.save_config();
        }
    });
}

fn show_telegram_activity(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let entries: Vec<_> = state
        .runtime
        .journal
        .tail(150)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            e.session
                .as_deref()
                .map(|s| s.starts_with("tg:"))
                .unwrap_or(false)
                || e.actor.as_deref() == Some("telegram")
        })
        .collect();

    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            Some((IconKind::Activity, palette.telegram)),
            lang.t("Telegram Activity Log", "Журнал активности Telegram"),
            &format!("{} {}", entries.len(), lang.t("events", "событий")),
            |ui| {
                if secondary_button(
                    ui,
                    palette,
                    lang.t("Export", "Экспорт"),
                    !entries.is_empty(),
                )
                .clicked()
                {
                    if let Ok(json) = serde_json::to_string_pretty(&entries) {
                        let _ = crate::platform::copy_to_clipboard(&json);
                        state.show_toast(lang.t("Telegram activity copied", "Лог скопирован"));
                    }
                }
            },
        );
    });
    ui.add_space(10.0);

    if entries.is_empty() {
        section_note(
            ui,
            palette,
            lang.t(
                "No Telegram bot activity yet. Send a message to your paired bot to see actions logged here.",
                "Активности Telegram-бота пока нет. Напишите привязанному боту, чтобы увидеть события здесь.",
            ),
        );
    } else {
        settings_card(ui, palette, |ui| {
            for (i, e) in entries.iter().rev().take(40).enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 14.0);
                }
                let title = format!(
                    "{} · {}",
                    e.tool.as_deref().unwrap_or(&e.event),
                    e.decision.as_deref().unwrap_or("ok")
                );
                let sub = format!(
                    "{} · {}",
                    e.ts.get(..19).unwrap_or(&e.ts),
                    e.session.as_deref().unwrap_or("telegram")
                );
                settings_row(ui, palette, None, &title, &sub, |_| {});
            }
        });
    }
    let _ = FontId::default();
}
