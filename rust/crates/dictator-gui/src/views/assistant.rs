use crate::backend::{ApprovalDecision, ToolTraceItem, ToolTraceState};
use crate::i18n::Lang;
use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::{with_alpha, DictatorPalette, CARD_RADIUS, PAGE_INSET, PAGE_MAX_WIDTH};
use crate::widgets::{
    destructive_solid_button, page_header, primary_button, secondary_button, settings_card,
};
use dictator_core::session::SessionStore;
use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, Vec2};

/// Pocket Jarvis AI Assistant chat built to Apple HIG Generative AI guidelines:
/// - Transparent live & historical Tool Execution Trace cards
/// - Interactive Allow Once / Always Allow / Deny approval cards
/// - Markdown code-block containers with 1-click Copy
/// - Per-message Copy, Speak (TTS), and Retry controls
/// - One-click Voice input and Clipboard context attachment
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let avail_w = ui.available_width();
    let total_h = ui.available_height();
    let content_w = (avail_w - PAGE_INSET * 2.0).clamp(360.0, PAGE_MAX_WIDTH);
    let side = ((avail_w - content_w) * 0.5).max(PAGE_INSET);

    let mut deferred_speak: Option<String> = None;
    let mut deferred_stop_speak = false;
    let mut deferred_copy: Option<String> = None;
    let mut deferred_retry = false;

    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.allocate_ui_with_layout(
            Vec2::new(content_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);
                ui.set_min_height(total_h);

                page_header(
                    ui,
                    palette,
                    IconKind::Assistant,
                    palette.violet,
                    lang.t("AI Assistant", "AI-ассистент"),
                    lang.t(
                        "Pocket Jarvis with local files, web search, memory, tasks, MCP tools, voice input & spoken replies.",
                        "Карманный Джарвис: файлы, веб-поиск, память, задачи, MCP-инструменты, голос и озвучка ответов.",
                    ),
                );

                // Top session & voice control bar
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
                                    state.chat_live_tools.clear();
                                    state.reload_chat_session();
                                }
                            }
                        });

                    if secondary_button(
                        ui,
                        palette,
                        lang.t("New Chat", "Новый чат"),
                        !state.chat_busy,
                    )
                    .clicked()
                    {
                        let id = format!("gui:{}", &uuid::Uuid::new_v4().simple().to_string()[..6]);
                        state.chat_session = id;
                        state.chat_messages.clear();
                        state.chat_live_tools.clear();
                        state.reload_chat_session();
                    }
                    if secondary_button(
                        ui,
                        palette,
                        lang.t("Reset", "Очистить"),
                        !state.chat_busy,
                    )
                    .clicked()
                    {
                        let path = state.runtime.data_dir.join("sessions.json");
                        if let Ok(mut store) = SessionStore::load(path) {
                            let _ = store.reset_session(&state.chat_session);
                            state.backend.invalidate_shared_core();
                            state.chat_live_tools.clear();
                            state.reload_chat_session();
                            state.show_toast(lang.t("Session cleared", "История очищена"));
                        }
                    }

                    if state.tts_speaking {
                        if destructive_solid_button(
                            ui,
                            palette,
                            lang.t("Stop Audio", "Стоп звук"),
                            true,
                        )
                        .clicked()
                        {
                            deferred_stop_speak = true;
                        }
                    } else {
                        let tts_lbl = if state.config.ui.voice_replies {
                            lang.t("Voice: On", "Озвучка: Вкл")
                        } else {
                            lang.t("Voice: Off", "Озвучка: Выкл")
                        };
                        if secondary_button(ui, palette, tts_lbl, true).clicked() {
                            state.config.ui.voice_replies = !state.config.ui.voice_replies;
                            state.save_config();
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge = format!(
                            "{} · {}",
                            state.config.provider.display_name(),
                            state.config.model
                        );
                        egui::Frame::new()
                            .fill(palette.surface)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (dot_r, _) = ui
                                        .allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                    let dot_c = if state.has_model_ready() {
                                        palette.mint
                                    } else {
                                        palette.amber
                                    };
                                    ui.painter().circle_filled(dot_r.center(), 3.5, dot_c);
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(badge)
                                            .font(FontId::monospace(11.0))
                                            .color(palette.secondary),
                                    );
                                });
                            });
                    });
                });

                ui.add_space(12.0);

                // Interactive Tool Approval Card
                if let Some((approval, _)) = &state.pending_approval {
                    let tool = approval.tool.clone();
                    let reason = approval.reason.clone();
                    let args = approval.arguments_pretty.clone();
                    let mut chosen: Option<ApprovalDecision> = None;

                    egui::Frame::new()
                        .fill(palette.card)
                        .corner_radius(CornerRadius::same(CARD_RADIUS as u8))
                        .stroke(Stroke::new(1.5_f32, palette.amber))
                        .shadow(palette.card_shadow())
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} `{tool}`",
                                    lang.t(
                                        "Approval required for tool",
                                        "Требуется подтверждение инструмента"
                                    )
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
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                if primary_button(
                                    ui,
                                    palette,
                                    lang.t("Allow Once", "Разрешить раз"),
                                    true,
                                )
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
                                if destructive_solid_button(
                                    ui,
                                    palette,
                                    lang.t("Deny", "Отклонить"),
                                    true,
                                )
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

                // Messages transcript card
                let composer_h = 104.0;
                let chat_h = (ui.available_height() - composer_h).max(220.0);

                egui::Frame::new()
                    .fill(palette.card)
                    .corner_radius(CornerRadius::same(CARD_RADIUS as u8))
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .shadow(palette.card_shadow())
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(chat_h);
                        ui.set_max_height(chat_h);

                        egui::ScrollArea::vertical()
                            .stick_to_bottom(!state.chat_messages.is_empty())
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if state.chat_messages.is_empty() && !state.chat_busy {
                                    ui.add_space(34.0);
                                    ui.vertical_centered(|ui| {
                                        let (emblem_r, _) = ui.allocate_exact_size(
                                            Vec2::splat(46.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            emblem_r.center(),
                                            26.0,
                                            with_alpha(
                                                palette.violet,
                                                if palette.is_dark { 24 } else { 18 },
                                            ),
                                        );
                                        crate::icons::paint_icon_tile(
                                            ui.painter(),
                                            emblem_r,
                                            IconKind::Sparkles,
                                            palette.violet,
                                            palette,
                                            false,
                                        );
                                        ui.add_space(14.0);
                                        ui.label(
                                            egui::RichText::new(lang.t(
                                                "How can Jarvis help you today?",
                                                "Чем Джарвис может помочь сегодня?",
                                            ))
                                            .font(FontId::proportional(19.0))
                                            .strong()
                                            .color(palette.text),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            egui::RichText::new(lang.t(
                                                "Pick a starter workflow, attach your clipboard, or press Ctrl+Shift+Space to speak.",
                                                "Выберите сценарий, прикрепите буфер обмена или нажмите Ctrl+Shift+Space для голоса.",
                                            ))
                                            .font(FontId::proportional(12.5))
                                            .color(palette.secondary),
                                        );
                                    });
                                    ui.add_space(22.0);

                                    let starters = [
                                        (
                                            IconKind::Memory,
                                            palette.memory,
                                            lang.t("Memory & Tasks Brief", "Сводка памяти и задач"),
                                            lang.t(
                                                "Summarize my saved memories and open tasks",
                                                "Сделай сводку по моей памяти и открытым задачам",
                                            ),
                                        ),
                                        (
                                            IconKind::Terminal,
                                            palette.computer,
                                            lang.t("Inspect Workspace", "Проверить Workspace"),
                                            lang.t(
                                                "List files in my workspace and check git status",
                                                "Покажи файлы в workspace и статус проекта",
                                            ),
                                        ),
                                        (
                                            IconKind::Clock,
                                            palette.amber,
                                            lang.t("Morning Automation", "Утренняя автоматизация"),
                                            lang.t(
                                                "Create a daily morning briefing automation at 09:00 UTC",
                                                "Создай ежедневный утренний брифинг на 09:00 UTC",
                                            ),
                                        ),
                                        (
                                            IconKind::Globe,
                                            palette.telegram,
                                            lang.t("Research & Summarize", "Поиск и конспект"),
                                            lang.t(
                                                "Search the web for the latest Rust release highlights",
                                                "Найди в интернете главные новости последнего релиза Rust",
                                            ),
                                        ),
                                    ];

                                    let grid_w = (ui.available_width() - 24.0).max(280.0);
                                    let card_gap = 10.0;
                                    let col_w = ((grid_w - card_gap) * 0.5).max(140.0);
                                    let left_pad = ((ui.available_width() - grid_w) * 0.5).max(0.0);

                                    for row in starters.chunks(2) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(left_pad);
                                            ui.spacing_mut().item_spacing =
                                                Vec2::new(card_gap, 0.0);
                                            for (icon, accent, title, prompt) in row {
                                                if starter_prompt_card(
                                                    ui,
                                                    palette,
                                                    col_w,
                                                    *icon,
                                                    *accent,
                                                    title,
                                                    prompt,
                                                    !state.chat_busy,
                                                ) {
                                                    state.chat_input = (*prompt).to_string();
                                                }
                                            }
                                        });
                                        ui.add_space(card_gap);
                                    }
                                } else {
                                    let msg_count = state.chat_messages.len();
                                    for (idx, msg) in state.chat_messages.iter().enumerate() {
                                        let is_user = msg.role == "user";
                                        let is_err = msg.role == "error";
                                        let is_last = idx + 1 == msg_count;

                                        // Attached tool traces above assistant reply (Apple HIG transparency)
                                        if !is_user && !msg.tools.is_empty() {
                                            render_tool_traces(ui, palette, &msg.tools);
                                            ui.add_space(4.0);
                                        }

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
                                                .stroke(if is_user {
                                                    Stroke::NONE
                                                } else {
                                                    Stroke::new(1.0_f32, palette.border)
                                                })
                                                .corner_radius(CornerRadius::same(15))
                                                .inner_margin(egui::Margin::symmetric(14, 11))
                                                .show(ui, |ui| {
                                                    ui.set_max_width(content_w * 0.80);
                                                    render_markdown_body(
                                                        ui,
                                                        palette,
                                                        &msg.text,
                                                        fg,
                                                        is_user,
                                                        lang,
                                                        &mut deferred_copy,
                                                    );
                                                });
                                        });

                                        // Apple HIG Output Controls: Copy, Speak, Retry under assistant replies
                                        if !is_user && !is_err {
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.add_space(4.0);
                                                ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                                                if subtle_inline_action(
                                                    ui,
                                                    palette,
                                                    lang.t("Copy", "Копировать"),
                                                ) {
                                                    deferred_copy = Some(msg.text.clone());
                                                }
                                                if state.tts_speaking {
                                                    if subtle_inline_action(
                                                        ui,
                                                        palette,
                                                        lang.t("Stop Audio", "Стоп звук"),
                                                    ) {
                                                        deferred_stop_speak = true;
                                                    }
                                                } else if subtle_inline_action(
                                                    ui,
                                                    palette,
                                                    lang.t("Speak", "Озвучить"),
                                                ) {
                                                    deferred_speak = Some(msg.text.clone());
                                                }
                                                if is_last
                                                    && !state.chat_busy
                                                    && state.chat_last_user_prompt.is_some()
                                                    && subtle_inline_action(
                                                        ui,
                                                        palette,
                                                        lang.t("Retry", "Повторить"),
                                                    )
                                                {
                                                    deferred_retry = true;
                                                }
                                            });
                                        }

                                        ui.add_space(10.0);
                                    }

                                    // Live in-flight tool trace cards + specific progress status
                                    if state.chat_busy {
                                        if !state.chat_live_tools.is_empty() {
                                            render_tool_traces(ui, palette, &state.chat_live_tools);
                                            ui.add_space(6.0);
                                        }
                                        let label = if state.chat_progress.is_empty() {
                                            lang.t("Thinking…", "Думаю…")
                                        } else {
                                            &state.chat_progress
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(
                                                egui::RichText::new(label)
                                                    .font(FontId::proportional(12.5))
                                                    .color(palette.secondary),
                                            );
                                        });
                                    }
                                }
                            });
                    });

                ui.add_space(10.0);

                // Composer bar with Voice + Clipboard + Input + Send/Stop
                settings_card(ui, palette, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                let rec_active = state.recorder.is_some();
                                let mic_label = if rec_active {
                                    lang.t("Stop ●", "Стоп ●")
                                } else {
                                    lang.t("Voice", "Голос")
                                };
                                let mic_clicked = if rec_active {
                                    destructive_solid_button(ui, palette, mic_label, true).clicked()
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

                                if secondary_button(
                                    ui,
                                    palette,
                                    lang.t("Clip", "Буфер"),
                                    !state.chat_busy,
                                )
                                .on_hover_text(lang.t(
                                    "Attach clipboard contents as context",
                                    "Прикрепить содержимое буфера обмена",
                                ))
                                .clicked()
                                {
                                    state.ask_about_clipboard();
                                }

                                let input_resp = ui.add(
                                    egui::TextEdit::singleline(&mut state.chat_input)
                                        .hint_text(
                                            egui::RichText::new(lang.t(
                                                "Message Jarvis… (Ctrl+K for commands)",
                                                "Напишите Джарвису… (Ctrl+K — команды)",
                                            ))
                                            .color(palette.secondary),
                                        )
                                        .frame(false)
                                        .desired_width((ui.available_width() - 92.0).max(120.0)),
                                );

                                let enter_send = input_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));

                                if state.chat_busy {
                                    if destructive_solid_button(
                                        ui,
                                        palette,
                                        lang.t("Stop", "Стоп"),
                                        true,
                                    )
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
                                        let prompt = std::mem::take(&mut state.chat_input);
                                        state.submit_chat_prompt(prompt);
                                    }
                                }
                            });
                        });
                });
            },
        );
    });

    if let Some(text) = deferred_copy {
        let _ = crate::platform::copy_to_clipboard(&text);
        state.show_toast(lang.t("Copied to clipboard", "Скопировано в буфер"));
    }
    if deferred_stop_speak {
        state.stop_speaking();
    } else if let Some(text) = deferred_speak {
        state.speak_text(&text);
    }
    if deferred_retry {
        if let Some(prompt) = state.chat_last_user_prompt.clone() {
            state.submit_chat_prompt(prompt);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn starter_prompt_card(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    width: f32,
    icon: IconKind,
    accent: Color32,
    title: &str,
    prompt: &str,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 72.0), sense);
    let fill = if enabled && resp.is_pointer_button_down_on() {
        palette.surface_hover
    } else if enabled && resp.hovered() {
        palette.surface_hover
    } else {
        palette.surface
    };
    let stroke_col = if enabled && resp.hovered() {
        palette.selection_stroke()
    } else {
        palette.border
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );

    let tile_r = egui::Rect::from_min_size(
        egui::Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
        Vec2::splat(22.0),
    );
    crate::icons::paint_icon_tile(ui.painter(), tile_r, icon, accent, palette, false);

    ui.painter().text(
        egui::Pos2::new(rect.left() + 42.0, rect.top() + 23.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        palette.text,
    );
    let snippet = if prompt.chars().count() > 42 {
        format!("{}…", prompt.chars().take(41).collect::<String>())
    } else {
        prompt.to_string()
    };
    ui.painter().text(
        egui::Pos2::new(rect.left() + 12.0, rect.bottom() - 18.0),
        egui::Align2::LEFT_CENTER,
        snippet,
        FontId::proportional(11.0),
        palette.secondary,
    );
    enabled && resp.clicked()
}

fn subtle_inline_action(ui: &mut egui::Ui, palette: &DictatorPalette, label: &str) -> bool {
    let resp = ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .font(FontId::proportional(11.5))
                .color(palette.secondary),
        )
        .frame(false),
    );
    resp.clicked()
}

/// Renders compact Apple-clean Tool Execution Trace pills showing live & finished tools.
fn render_tool_traces(ui: &mut egui::Ui, palette: &DictatorPalette, traces: &[ToolTraceItem]) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
        for trace in traces {
            let (badge, badge_col) = match trace.state {
                ToolTraceState::Running => ("...", palette.telegram),
                ToolTraceState::WaitingApproval => ("!", palette.amber),
                ToolTraceState::Succeeded => ("OK", palette.mint),
                ToolTraceState::Failed => ("ERR", palette.rose),
            };
            egui::Frame::new()
                .fill(with_alpha(palette.surface, 180))
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0_f32, palette.border))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(badge)
                                .font(FontId::monospace(11.5))
                                .strong()
                                .color(badge_col),
                        );
                        ui.label(
                            egui::RichText::new(&trace.tool)
                                .font(FontId::monospace(11.5))
                                .strong()
                                .color(palette.text),
                        );
                        if !trace.args_summary.is_empty() {
                            ui.label(
                                egui::RichText::new(&trace.args_summary)
                                    .font(FontId::monospace(11.0))
                                    .color(palette.secondary),
                            );
                        }
                        if !trace.output_preview.is_empty()
                            && matches!(
                                trace.state,
                                ToolTraceState::Succeeded | ToolTraceState::Failed
                            )
                        {
                            ui.label(
                                egui::RichText::new(format!("→ {}", trace.output_preview))
                                    .font(FontId::proportional(11.0))
                                    .color(palette.muted),
                            );
                        }
                    });
                });
        }
    });
}

/// Splits text into prose and fenced code blocks so code renders inside clean
/// monospace surfaces with a 1-click Copy button.
fn render_markdown_body(
    ui: &mut egui::Ui,
    palette: &DictatorPalette,
    text: &str,
    fg: Color32,
    is_user: bool,
    lang: Lang,
    deferred_copy: &mut Option<String>,
) {
    let mut is_code = false;
    for chunk in text.split("```") {
        let trimmed = chunk.trim();
        if !trimmed.is_empty() {
            if is_code {
                let (code_lang, code_body) = match trimmed.split_once('\n') {
                    Some((first, rest)) if !first.contains(' ') && first.len() <= 20 => {
                        (first.trim(), rest)
                    }
                    _ => ("code", trimmed),
                };
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(if is_user {
                        with_alpha(palette.accent_text, 24)
                    } else {
                        palette.card
                    })
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(code_lang)
                                    .font(FontId::monospace(10.5))
                                    .color(if is_user { fg } else { palette.muted }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if subtle_inline_action(
                                        ui,
                                        palette,
                                        lang.t("Copy", "Копировать"),
                                    ) {
                                        *deferred_copy = Some(code_body.to_string());
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(code_body)
                                    .font(FontId::monospace(11.5))
                                    .color(fg),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    });
                ui.add_space(4.0);
            } else {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(trimmed)
                            .font(FontId::proportional(13.0))
                            .color(fg),
                    )
                    .selectable(true)
                    .wrap(),
                );
            }
        }
        is_code = !is_code;
    }
}
