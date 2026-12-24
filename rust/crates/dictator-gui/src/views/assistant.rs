use crate::backend::ApprovalDecision;
use crate::icons::IconKind;
use crate::state::{AppState, Section};
use crate::theme::{with_alpha, DictatorPalette, PAGE_INSET, PAGE_MAX_WIDTH};
use crate::widgets::{
    destructive_button, page_header, primary_button, secondary_button, settings_card,
};
use dictator_core::session::SessionStore;
use eframe::egui::{self, CornerRadius, FontId, Stroke, Vec2};

/// Native built-in AI Assistant chat bringing Telegram's AI Assistant chat experience
/// directly to Linux & Windows desktops (with voice input, tool execution progress,
/// and interactive Allow / Always Allow / Deny approval cards!).
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let avail_w = ui.available_width();
    let content_w = (avail_w - PAGE_INSET * 2.0).clamp(360.0, PAGE_MAX_WIDTH);
    let side = ((avail_w - content_w) * 0.5).max(PAGE_INSET);

    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.allocate_ui_with_layout(
            Vec2::new(content_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                page_header(
                    ui,
                    palette,
                    IconKind::Assistant,
                    palette.violet,
                    lang.t("AI Assistant", "AI-ассистент"),
                    lang.t(
                        "Chat directly with your local tool-using agent. Supports files, web, memory, tasks, MCP, and voice.",
                        "Прямой диалог с агентом. Поддерживает файлы, веб, память, задачи, MCP и голосовой ввод.",
                    ),
                );

                // Session bar
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                    egui::ComboBox::from_id_salt("assistant_session_picker")
                        .selected_text(&state.chat_session)
                        .show_ui(ui, |ui| {
                            for sess in state.chat_sessions_list.clone() {
                                if ui
                                    .selectable_label(state.chat_session == sess, &sess)
                                    .clicked()
                                {
                                    state.chat_session = sess;
                                    state.reload_chat_session();
                                }
                            }
                        });

                    if secondary_button(ui, palette, lang.t("New Chat", "Новый чат"), !state.chat_busy)
                        .clicked()
                    {
                        let id = format!("gui:{}", &uuid::Uuid::new_v4().simple().to_string()[..6]);
                        state.chat_session = id;
                        state.chat_messages.clear();
                        state.reload_chat_session();
                    }
                    if secondary_button(ui, palette, lang.t("Reset", "Очистить"), !state.chat_busy)
                        .clicked()
                    {
                        let path = state.runtime.data_dir.join("sessions.json");
                        if let Ok(mut store) = SessionStore::load(path) {
                            let _ = store.reset_session(&state.chat_session);
                            state.reload_chat_session();
                            state.show_toast(lang.t("Session cleared", "История очищена"));
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge = format!(
                            "{} · {}",
                            state.config.provider.display_name(),
                            state.config.model
                        );
                        ui.label(
                            egui::RichText::new(badge)
                                .font(FontId::monospace(11.5))
                                .color(palette.secondary),
                        );
                    });
                });

                ui.add_space(10.0);

                // Interactive Tool Approval Card (if a risky tool requested confirmation!)
                if let Some((approval, _)) = &state.pending_approval {
                    let tool = approval.tool.clone();
                    let reason = approval.reason.clone();
                    let args = approval.arguments_pretty.clone();
                    let mut chosen: Option<ApprovalDecision> = None;

                    egui::Frame::new()
                        .fill(palette.card)
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.5_f32, palette.amber))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} `{tool}`",
                                    lang.t("Approval required for tool", "Требуется подтверждение инструмента")
                                ))
                                .font(FontId::proportional(13.5))
                                .strong()
                                .color(palette.amber),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(&reason)
                                    .font(FontId::proportional(12.0))
                                    .color(palette.secondary),
                            );
                            ui.add_space(6.0);
                            egui::Frame::new()
                                .fill(palette.surface)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(&args)
                                            .font(FontId::monospace(11.5))
                                            .color(palette.text),
                                    );
                                });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, palette, lang.t("Allow Once", "Разрешить раз"), true)
                                    .clicked()
                                {
                                    chosen = Some(ApprovalDecision::AllowOnce);
                                }
                                if secondary_button(
                                    ui,
                                    palette,
                                    lang.t("Always Allow", "Разрешать всегда"),
                                    true,
                                )
                                .clicked()
                                {
                                    chosen = Some(ApprovalDecision::AllowAlways);
                                }
                                if destructive_button(ui, palette, lang.t("Deny", "Отклонить"), true)
                                    .clicked()
                                {
                                    chosen = Some(ApprovalDecision::Deny);
                                }
                            });
                        });

                    if let Some(decision) = chosen {
                        if let Some((_, tx)) = state.pending_approval.take() {
                            let _ = tx.send(decision);
                        }
                    }
                    ui.add_space(10.0);
                }

                // Messages area
                let composer_h = 84.0;
                let chat_h = (ui.available_height() - composer_h).max(180.0);

                egui::Frame::new()
                    .fill(palette.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, palette.hero_border))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(chat_h);
                        ui.set_max_height(chat_h);

                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if state.chat_messages.is_empty() {
                                    ui.add_space(36.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            egui::RichText::new(lang.t(
                                                "How can Dictator help you today?",
                                                "Чем Dictator может помочь сегодня?",
                                            ))
                                            .font(FontId::proportional(16.0))
                                            .strong()
                                            .color(palette.text),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            egui::RichText::new(lang.t(
                                                "Try one of these prompts or click the mic to dictate:",
                                                "Попробуйте один из примеров или нажмите микрофон для голоса:",
                                            ))
                                            .font(FontId::proportional(12.5))
                                            .color(palette.secondary),
                                        );
                                        ui.add_space(14.0);

                                        let prompts = [
                                            lang.t(
                                                "Summarize my saved memories and open tasks",
                                                "Сделай сводку по моей памяти и открытым задачам",
                                            ),
                                            lang.t(
                                                "List files in my workspace and check git status",
                                                "Покажи файлы в workspace и статус проекта",
                                            ),
                                            lang.t(
                                                "Create a daily morning briefing automation at 09:00 UTC",
                                                "Создай ежедневный утренний брифинг на 09:00 UTC",
                                            ),
                                        ];
                                        for p in prompts {
                                            if secondary_button(ui, palette, p, !state.chat_busy)
                                                .clicked()
                                            {
                                                state.chat_input = p.to_string();
                                            }
                                            ui.add_space(6.0);
                                        }
                                    });
                                } else {
                                    for (role, text) in &state.chat_messages {
                                        let is_user = role == "user";
                                        let is_err = role == "error";
                                        let align = if is_user {
                                            egui::Layout::right_to_left(egui::Align::Min)
                                        } else {
                                            egui::Layout::left_to_right(egui::Align::Min)
                                        };
                                        ui.with_layout(align, |ui| {
                                            let (fill, fg) = if is_user {
                                                (palette.accent, palette.accent_text)
                                            } else if is_err {
                                                (with_alpha(palette.rose, 28), palette.rose)
                                            } else {
                                                (palette.surface, palette.text)
                                            };
                                            egui::Frame::new()
                                                .fill(fill)
                                                .corner_radius(CornerRadius::same(14))
                                                .inner_margin(egui::Margin::symmetric(14, 10))
                                                .show(ui, |ui| {
                                                    ui.set_max_width(content_w * 0.78);
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(text)
                                                                .font(FontId::proportional(13.0))
                                                                .color(fg),
                                                        )
                                                        .selectable(true)
                                                        .wrap(),
                                                    );
                                                });
                                        });
                                        ui.add_space(8.0);
                                    }

                                    if state.chat_busy {
                                        let label = if state.chat_progress.is_empty() {
                                            lang.t("Thinking...", "Думаю...")
                                        } else {
                                            &state.chat_progress
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(
                                                egui::RichText::new(label)
                                                    .font(FontId::proportional(12.0))
                                                    .color(palette.secondary),
                                            );
                                        });
                                    }
                                }
                            });
                    });

                ui.add_space(10.0);

                // Composer bar
                settings_card(ui, palette, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                // Voice dictation button right inside chat
                                let rec_active = state.recorder.is_some();
                                let mic_label = if rec_active {
                                    lang.t("Stop ●", "Стоп ●")
                                } else {
                                    lang.t("Voice", "Голос")
                                };
                                let mic_clicked = if rec_active {
                                    destructive_button(ui, palette, mic_label, true).clicked()
                                } else {
                                    secondary_button(
                                        ui,
                                        palette,
                                        mic_label,
                                        !state.dictation_processing,
                                    )
                                    .clicked()
                                };
                                if mic_clicked {
                                    if rec_active {
                                        state.stop_recording_and_transcribe();
                                    } else {
                                        state.start_recording(true);
                                    }
                                }

                                let input_resp = ui.add(
                                    egui::TextEdit::singleline(&mut state.chat_input)
                                        .hint_text(
                                            egui::RichText::new(lang.t(
                                                "Message Dictator...",
                                                "Напишите сообщение Dictator...",
                                            ))
                                            .color(palette.secondary),
                                        )
                                        .frame(false)
                                        .desired_width((ui.available_width() - 90.0).max(120.0)),
                                );

                                let enter_send = input_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));

                                if state.chat_busy {
                                    if destructive_button(ui, palette, lang.t("Stop", "Стоп"), true)
                                        .clicked()
                                    {
                                        state.backend.cancel_chat();
                                    }
                                } else {
                                    let can_send = !state.chat_input.trim().is_empty();
                                    if primary_button(
                                        ui,
                                        palette,
                                        lang.t("Send", "Отправить"),
                                        can_send,
                                    )
                                    .clicked()
                                        || (enter_send && can_send)
                                    {
                                        if !state.has_model_ready() {
                                            state.show_toast(lang.t(
                                                "Configure an AI provider key in Model first.",
                                                "Сначала настройте ключ AI-провайдера в разделе Модель.",
                                            ));
                                            state.section = Section::Model;
                                        } else {
                                            let prompt = state.chat_input.trim().to_string();
                                            state.chat_input.clear();
                                            state
                                                .chat_messages
                                                .push(("user".to_string(), prompt.clone()));
                                            state.chat_busy = true;
                                            state.chat_progress =
                                                lang.t("Thinking...", "Думаю...").to_string();
                                            state.backend.send_chat(
                                                state.config.clone(),
                                                state.chat_session.clone(),
                                                prompt,
                                            );
                                        }
                                    }
                                }
                            });
                        });
                });
            },
        );
    });
}
