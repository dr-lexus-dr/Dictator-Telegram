use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    page_header, primary_button, row_divider, secondary_button, section_caption, section_error,
    section_note, settings_card, settings_page, settings_row, settings_switch,
};
use dictator_core::Provider;
use eframe::egui::{self, FontId, Vec2};

/// 1-to-1 reproduction of `model.loom`:
/// Provider accounts (OpenAI, OpenRouter, Anthropic, Ollama) with inline expandable
/// API key / address forms + live Check & Connect, Model picker, Automatic Speed,
/// Internet Access, Run Commands Without Asking, Review Reports, Daily AI Limit.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Cpu,
            palette.mint,
            lang.t("Model", "Модель"),
            lang.t(
                "The AI the agent thinks with, connected accounts, and how it behaves.",
                "AI-модель агента, подключённые провайдеры и правила поведения.",
            ),
        );

        // ─── ACCOUNTS CARD ───
        section_caption(ui, palette, lang.t("Accounts", "Аккаунты и провайдеры"));
        settings_card(ui, palette, |ui| {
            for (i, &prov) in Provider::all().iter().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 52.0);
                }
                let is_active = state.config.provider == prov;
                let expanded = state.expanded_provider == Some(prov);
                let subtitle = if is_active {
                    if prov == Provider::Codex && state.config.resolved_api_key().is_none() {
                        format!(
                            "{} · {}",
                            lang.t("In use", "Активен"),
                            lang.t(
                                "Local Codex CLI (ChatGPT OAuth)",
                                "Локальный Codex CLI (ChatGPT OAuth)"
                            )
                        )
                    } else {
                        format!(
                            "{} · {}",
                            lang.t("In use", "Активен"),
                            state.config.resolved_base_url()
                        )
                    }
                } else if prov == Provider::Codex {
                    lang.t(
                        "Responses API (gpt-5.3-codex) or local `codex login`",
                        "Responses API (gpt-5.3-codex) или локальный `codex login`",
                    )
                    .to_string()
                } else {
                    prov.default_base_url().to_string()
                };

                let icon_col = match prov {
                    Provider::Openai => palette.mint,
                    Provider::Codex => palette.telegram,
                    Provider::Openrouter => palette.violet,
                    Provider::Anthropic => palette.amber,
                    Provider::Ollama => palette.computer,
                };

                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Cpu, icon_col)),
                    prov.display_name(),
                    &subtitle,
                    |ui| {
                        let btn_lbl = if expanded {
                            lang.t("Close", "Закрыть")
                        } else if is_active {
                            lang.t("Configure", "Настроить")
                        } else {
                            lang.t("Use", "Выбрать")
                        };
                        if is_active && !expanded {
                            let (chk_r, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            crate::icons::paint_glyph(
                                ui.painter(),
                                chk_r,
                                IconKind::Check,
                                palette.mint,
                            );
                        }
                        if secondary_button(ui, palette, btn_lbl, true).clicked() {
                            if expanded {
                                state.expanded_provider = None;
                            } else {
                                state.expanded_provider = Some(prov);
                                state.provider_url_draft = if is_active {
                                    state.config.resolved_base_url()
                                } else {
                                    prov.default_base_url().to_string()
                                };
                                state.provider_key_draft = if is_active {
                                    state.config.api_key.clone().unwrap_or_default()
                                } else {
                                    String::new()
                                };
                            }
                        }
                    },
                );

                if expanded {
                    row_divider(ui, palette, 52.0);
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 52,
                            right: 14,
                            top: 10,
                            bottom: 12,
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Base URL:")
                                        .font(FontId::proportional(12.0))
                                        .color(palette.secondary),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.provider_url_draft)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(prov.default_base_url()),
                                );
                            });
                            if prov != Provider::Ollama {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("API Key:")
                                            .font(FontId::proportional(12.0))
                                            .color(palette.secondary),
                                    );
                                    let hint = if prov == Provider::Codex {
                                        lang.t(
                                            "OPENAI_API_KEY (or leave blank to use `codex login` CLI)",
                                            "OPENAI_API_KEY (или оставьте пустым для `codex login`)",
                                        )
                                    } else {
                                        prov.default_api_key_env().unwrap_or("API key")
                                    };
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.provider_key_draft)
                                            .password(true)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(hint),
                                    );
                                });
                            }
                            if prov == Provider::Codex {
                                let status_hint = if dictator_core::llm::codex::has_codex_oauth_file() {
                                    lang.t(
                                        "Local ChatGPT Codex OAuth detected (~/.codex/auth.json) — works without an API key via `codex` CLI.",
                                        "Обнаружен локальный ChatGPT Codex OAuth (~/.codex/auth.json) — работает без API-ключа через `codex` CLI.",
                                    )
                                } else {
                                    lang.t(
                                        "Enter OPENAI_API_KEY for Responses API (`gpt-5.3-codex`), or install `@openai/codex` and run `codex login`.",
                                        "Введите OPENAI_API_KEY для Responses API (`gpt-5.3-codex`) или установите `@openai/codex` и выполните `codex login`.",
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(status_hint)
                                        .font(FontId::proportional(11.5))
                                        .color(palette.secondary),
                                );
                            }
                            ui.horizontal(|ui| {
                                if primary_button(
                                    ui,
                                    palette,
                                    lang.t("Save & Use", "Сохранить и выбрать"),
                                    true,
                                )
                                .clicked()
                                {
                                    state.config.provider = prov;
                                    let url = state.provider_url_draft.trim().to_string();
                                    state.config.base_url =
                                        if url.is_empty() || url == prov.default_base_url() {
                                            None
                                        } else {
                                            Some(url)
                                        };
                                    if !state.provider_key_draft.trim().is_empty() {
                                        state.config.api_key =
                                            Some(state.provider_key_draft.trim().to_string());
                                    }
                                    if !prov
                                        .suggested_models()
                                        .contains(&state.config.model.as_str())
                                    {
                                        if let Some(first) = prov.suggested_models().first() {
                                            state.config.model = (*first).to_string();
                                            state.custom_model_draft = state.config.model.clone();
                                        }
                                    }
                                    state.save_config();
                                    state.expanded_provider = None;
                                    state.show_toast(format!(
                                        "{} {}",
                                        lang.t("Switched provider to", "Провайдер переключён на"),
                                        prov.display_name()
                                    ));
                                }

                                if secondary_button(
                                    ui,
                                    palette,
                                    lang.t("Check Connection", "Проверить связь"),
                                    true,
                                )
                                .clicked()
                                {
                                    let key = if state.provider_key_draft.trim().is_empty() {
                                        state.config.resolved_api_key().unwrap_or_default()
                                    } else {
                                        state.provider_key_draft.trim().to_string()
                                    };
                                    state.backend.check_provider_connection(
                                        prov,
                                        state.provider_url_draft.clone(),
                                        key,
                                    );
                                }
                            });
                        });
                }
            }
        });

        if let Some((ok, msg)) = &state.provider_check_status {
            if *ok {
                section_note(ui, palette, &format!("OK · {msg}"));
            } else {
                section_error(ui, palette, &format!("Error · {msg}"));
            }
        }
        section_note(
            ui,
            palette,
            lang.t(
                "You can also pass keys via environment variables (OPENAI_API_KEY, OPENROUTER_API_KEY, ANTHROPIC_API_KEY).",
                "Ключи также можно передавать через переменные окружения (OPENAI_API_KEY, OPENROUTER_API_KEY, ANTHROPIC_API_KEY).",
            ),
        );

        // ─── MODEL PICKER CARD ───
        section_caption(ui, palette, lang.t("Model", "Выбор модели"));
        settings_card(ui, palette, |ui| {
            let suggested = state.config.provider.suggested_models();
            settings_row(
                ui,
                palette,
                None,
                lang.t("Primary model", "Основная модель"),
                lang.t(
                    "Pick a preset or enter any model ID below",
                    "Выберите модель или введите любой ID ниже",
                ),
                |ui| {
                    egui::ComboBox::from_id_salt("model_preset_picker")
                        .selected_text(&state.config.model)
                        .show_ui(ui, |ui| {
                            for m in suggested {
                                if ui.selectable_label(state.config.model == *m, *m).clicked() {
                                    state.config.model = (*m).to_string();
                                    state.custom_model_draft = (*m).to_string();
                                    state.save_config();
                                }
                            }
                        });
                },
            );
            row_divider(ui, palette, 14.0);
            settings_row(
                ui,
                palette,
                None,
                lang.t("Custom model ID", "Произвольный ID модели"),
                "",
                |ui| {
                    if secondary_button(ui, palette, lang.t("Apply", "Применить"), true).clicked()
                    {
                        let m = state.custom_model_draft.trim().to_string();
                        if !m.is_empty() {
                            state.config.model = m;
                            state.save_config();
                            state.show_toast(lang.t("Model updated", "Модель обновлена"));
                        }
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut state.custom_model_draft)
                            .desired_width(220.0),
                    );
                },
            );
            row_divider(ui, palette, 14.0);
            let mut auto_speed = state.config.ui.auto_speed;
            settings_row(
                ui,
                palette,
                None,
                lang.t("Automatic speed", "Автоматическая скорость"),
                lang.t(
                    "Short questions use faster reasoning while complex tasks use the full model",
                    "Короткие вопросы используют быструю модель, сложные — основную",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut auto_speed) {
                        state.config.ui.auto_speed = auto_speed;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 14.0);
            let mut fast = state.config.ui.fast_model.clone();
            settings_row(
                ui,
                palette,
                None,
                lang.t("Fast model", "Быстрая модель"),
                "",
                |ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut fast).desired_width(200.0));
                    if r.changed() {
                        state.config.ui.fast_model = fast;
                    }
                    if r.lost_focus() {
                        state.save_config();
                    }
                },
            );
        });
        section_note(
            ui,
            palette,
            lang.t(
                "A new model applies immediately on the next message.",
                "Новая модель применяется сразу со следующего сообщения.",
            ),
        );

        // ─── BEHAVIOR CARD ───
        section_caption(ui, palette, lang.t("Behavior", "Поведение"));
        settings_card(ui, palette, |ui| {
            let mut web = state.config.tools.web;
            settings_row(
                ui,
                palette,
                Some((IconKind::Globe, palette.telegram)),
                lang.t("Internet access", "Доступ в интернет"),
                lang.t(
                    "Allow web_fetch and web_search with built-in SSRF protection",
                    "Разрешить web_fetch и web_search со встроенной защитой от SSRF",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut web) {
                        state.config.tools.web = web;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut auto_approve = state.runtime.policy.mode() == "auto";
            settings_row(
                ui,
                palette,
                Some((IconKind::Bolt, palette.amber)),
                lang.t("Run commands without asking", "Выполнять команды без запроса"),
                lang.t(
                    "Off: risky tools wait for your approval. On: auto-approves unless denied by a rule.",
                    "Выкл: рискованные инструменты ждут подтверждения. Вкл: авторазрешение.",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut auto_approve) {
                        let mode = if auto_approve { "auto" } else { "ask" };
                        let _ = state.runtime.policy.set_mode(mode);
                        state.config.security.approval_mode = mode.to_string();
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut review = state.config.ui.review_reports;
            settings_row(
                ui,
                palette,
                Some((IconKind::Check, palette.mint)),
                lang.t("Review background reports", "Проверять фоновые отчёты"),
                lang.t(
                    "Cross-check scheduled automation reports before delivery",
                    "Дополнительная проверка отчётов автоматизаций перед отправкой",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut review) {
                        state.config.ui.review_reports = review;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let limit_label = if state.config.ui.daily_request_limit == 0 {
                lang.t("No limit", "Без лимита").to_string()
            } else {
                format!("{}/day", state.config.ui.daily_request_limit)
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Activity, palette.violet)),
                lang.t("Daily AI requests", "Дневной лимит запросов"),
                lang.t(
                    "Cap daily model calls to control spend",
                    "Ограничение числа запросов в день",
                ),
                |ui| {
                    egui::ComboBox::from_id_salt("daily_limit_cb")
                        .selected_text(&limit_label)
                        .show_ui(ui, |ui| {
                            for (val, text) in [
                                (0u32, lang.t("No limit", "Без лимита")),
                                (50, "50 / day"),
                                (200, "200 / day"),
                                (500, "500 / day"),
                                (1000, "1000 / day"),
                            ] {
                                if ui
                                    .selectable_label(
                                        state.config.ui.daily_request_limit == val,
                                        text,
                                    )
                                    .clicked()
                                {
                                    state.config.ui.daily_request_limit = val;
                                    state.save_config();
                                }
                            }
                        });
                },
            );
        });
    });
}
