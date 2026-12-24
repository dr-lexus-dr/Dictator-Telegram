use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, secondary_button,
    section_caption, section_note, segmented_control, settings_card, settings_page, settings_row,
    settings_switch, stepper_pill,
};
use eframe::egui::{self, FontId};

const MEMORY_KINDS: &[&str] = &[
    "general",
    "preference",
    "person",
    "project",
    "rule",
    "infra",
];

/// 1-to-1 reproduction of `memory.loom`:
/// Settings card, Saved / Ask Memory tabs, categorized memory facts with Forget,
/// inline Add Memory form, and Forget Everything destructive card.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let items = state.runtime.memory.list(400);

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Memory,
            palette.memory,
            lang.t("Memory", "Память"),
            lang.t(
                "What the agent knows about you. Shared across AI Assistant chat, Telegram bot, and CLI.",
                "Что агент знает о вас. Общая память для чата, Telegram-бота и CLI.",
            ),
        );

        // Top controls card
        settings_card(ui, palette, |ui| {
            let mut mem_on = state.config.memory.enabled;
            settings_row(
                ui,
                palette,
                Some((IconKind::Memory, palette.violet)),
                lang.t("Shared Memory", "Долговременная память"),
                lang.t(
                    "Allow the agent to remember facts and preferences across sessions",
                    "Разрешить агенту запоминать факты и предпочтения между сессиями",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut mem_on) {
                        state.config.memory.enabled = mem_on;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);
            let (indexed, total, dim) = state.runtime.memory.vector_stats();
            settings_row(
                ui,
                palette,
                Some((IconKind::Sparkles, palette.telegram)),
                lang.t("Deep Memory Vector Index", "Векторный индекс Deep Memory"),
                &format!(
                    "{dim}-dim local embeddings · {indexed}/{total} {}",
                    lang.t("indexed", "проиндексировано")
                ),
                |ui| {
                    if secondary_button(ui, palette, lang.t("Rebuild", "Перестроить"), true)
                        .clicked()
                    {
                        match state.runtime.memory.rebuild_vector_index() {
                            Ok(n) => state.show_toast(format!(
                                "{} ({n})",
                                lang.t("Vector index rebuilt", "Векторный индекс перестроен")
                            )),
                            Err(err) => state.show_toast(format!("Index error: {err:#}")),
                        }
                    }
                },
            );
            row_divider(ui, palette, 54.0);
            let mut max_items = state.config.memory.max_items;
            settings_row(
                ui,
                palette,
                Some((IconKind::Sliders, palette.mint)),
                lang.t("Memory capacity", "Лимит записей"),
                lang.t(
                    "Maximum number of saved facts",
                    "Максимальное количество фактов",
                ),
                |ui| {
                    if stepper_pill(ui, palette, "mem_cap_step", &mut max_items, 50, 2000, 50) {
                        state.config.memory.max_items = max_items;
                        state.save_config();
                    }
                },
            );
        });

        section_note(
            ui,
            palette,
            lang.t(
                "Everything stays locally in memory.json. Say \"remember ...\" or \"forget ...\" in any chat.",
                "Все данные хранятся локально в memory.json. Скажите «запомни ...» или «забудь ...» в любом чате.",
            ),
        );
        ui.add_space(6.0);

        let tabs = [
            lang.t("Saved", "Сохранённые"),
            lang.t("Ask Memory", "Спросить память"),
        ];
        segmented_control(ui, palette, "memory_tabs", &tabs, &mut state.memory_tab);
        ui.add_space(10.0);

        if state.memory_tab == 0 {
            if !items.is_empty() {
                section_caption(
                    ui,
                    palette,
                    &format!(
                        "{} ({})",
                        lang.t("Saved memories", "Сохранённые факты"),
                        items.len()
                    ),
                );
                settings_card(ui, palette, |ui| {
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            row_divider(ui, palette, 14.0);
                        }
                        let detail = if item.tags.is_empty() {
                            item.created_at
                                .get(..10)
                                .unwrap_or(&item.created_at)
                                .to_string()
                        } else {
                            format!(
                                "#{} · {}",
                                item.tags.join(" #"),
                                item.created_at.get(..10).unwrap_or(&item.created_at)
                            )
                        };
                        settings_row(ui, palette, None, &item.text, &detail, |ui| {
                            if destructive_button(ui, palette, lang.t("Forget", "Забыть"), true)
                                .clicked()
                            {
                                let _ = state.runtime.memory.delete(&item.id);
                            }
                        });
                    }
                });
            }

            section_caption(ui, palette, lang.t("Add a memory", "Добавить факт"));
            settings_card(ui, palette, |ui| {
                settings_row(
                    ui,
                    palette,
                    None,
                    lang.t("Category", "Категория"),
                    "",
                    |ui| {
                        egui::ComboBox::from_id_salt("mem_kind_cb")
                            .selected_text(
                                MEMORY_KINDS[state.memory_new_tag_idx % MEMORY_KINDS.len()],
                            )
                            .show_ui(ui, |ui| {
                                for (idx, kind) in MEMORY_KINDS.iter().enumerate() {
                                    ui.selectable_value(&mut state.memory_new_tag_idx, idx, *kind);
                                }
                            });
                    },
                );
                row_divider(ui, palette, 14.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut state.memory_new_text)
                                    .hint_text(lang.t(
                                        "e.g. Prefers concise answers in Russian",
                                        "например: Предпочитает краткие ответы на русском",
                                    ))
                                    .desired_width((ui.available_width() - 88.0).max(160.0)),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let can_add = !state.memory_new_text.trim().is_empty();
                            if primary_button(ui, palette, lang.t("Add", "Добавить"), can_add)
                                .clicked()
                                || (enter && can_add)
                            {
                                let tag = MEMORY_KINDS
                                    [state.memory_new_tag_idx % MEMORY_KINDS.len()]
                                .to_string();
                                if state
                                    .runtime
                                    .memory
                                    .add(&state.memory_new_text, &[tag])
                                    .is_ok()
                                {
                                    state.memory_new_text.clear();
                                    state.show_toast(lang.t("Memory saved", "Факт сохранён"));
                                }
                            }
                        });
                    });
            });
        } else {
            section_caption(ui, palette, lang.t("Ask your memory", "Поиск по памяти"));
            settings_card(ui, palette, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut state.memory_question)
                                    .hint_text(lang.t(
                                        "e.g. What editor and stack do I prefer?",
                                        "например: Какой редактор и стек я предпочитаю?",
                                    ))
                                    .desired_width((ui.available_width() - 88.0).max(160.0)),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let can_ask = !state.memory_question.trim().is_empty();
                            if secondary_button(ui, palette, lang.t("Ask", "Спросить"), can_ask)
                                .clicked()
                                || (enter && can_ask)
                            {
                                let q = state.memory_question.trim().to_string();
                                let matched: Vec<String> = state
                                    .runtime
                                    .memory
                                    .recall_semantic(&q, 12)
                                    .into_iter()
                                    .map(|m| m.text)
                                    .collect();
                                let all_fallback: Vec<String> = if matched.is_empty() {
                                    state
                                        .runtime
                                        .memory
                                        .list(20)
                                        .into_iter()
                                        .map(|m| m.text)
                                        .collect()
                                } else {
                                    matched
                                };
                                state.memory_answer = lang
                                    .t("Searching memory...", "Поиск в памяти...")
                                    .to_string();
                                state
                                    .backend
                                    .ask_memory(state.config.clone(), q, all_fallback);
                            }
                        });
                    });
                if !state.memory_question.trim().is_empty() {
                    let preview_hits = state
                        .runtime
                        .memory
                        .deep_recall(state.memory_question.trim(), 5);
                    if !preview_hits.is_empty() {
                        row_divider(ui, palette, 16.0);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(lang.t(
                                        "Live Deep Memory vector matches:",
                                        "Совпадения векторного поиска Deep Memory:",
                                    ))
                                    .font(FontId::proportional(11.5))
                                    .color(palette.secondary),
                                );
                                ui.add_space(6.0);
                                for hit in preview_hits {
                                    ui.horizontal_wrapped(|ui| {
                                        let pct = (hit.score * 100.0).round() as u32;
                                        ui.label(
                                            egui::RichText::new(format!("[{pct}%]"))
                                                .font(FontId::monospace(11.0))
                                                .strong()
                                                .color(palette.mint),
                                        );
                                        ui.label(
                                            egui::RichText::new(&hit.item.text)
                                                .font(FontId::proportional(12.5))
                                                .color(palette.text),
                                        );
                                    });
                                }
                            });
                    }
                }
                if !state.memory_answer.is_empty() {
                    row_divider(ui, palette, 14.0);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&state.memory_answer)
                                        .font(FontId::proportional(13.0))
                                        .color(palette.text),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                        });
                }
            });
        }

        // ─── FORGET EVERYTHING CARD ───
        ui.add_space(28.0);
        settings_card(ui, palette, |ui| {
            settings_row(
                ui,
                palette,
                None,
                lang.t("Forget Everything", "Забыть всё"),
                lang.t(
                    "Removes all saved memories from local storage.",
                    "Удаляет все сохранённые факты из локального хранилища.",
                ),
                |ui| {
                    if destructive_button(
                        ui,
                        palette,
                        lang.t("Forget Everything", "Очистить всё"),
                        !items.is_empty(),
                    )
                    .clicked()
                    {
                        let _ = state.runtime.memory.clear();
                        state.memory_answer.clear();
                        state.show_toast(lang.t("All memories cleared", "Память очищена"));
                    }
                },
            );
        });
    });
}
