use crate::audio::AudioRecorder;
use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, dot_scope_visualizer, keycap_pill, page_header, primary_button,
    row_divider, secondary_button, section_caption, section_note, segmented_control, settings_card,
    settings_page, settings_row, settings_switch,
};
use eframe::egui::{self, FontId};

/// 1-to-1 reproduction of `dictation.loom` + `DotScopeMetalView.swift`:
/// Live reactive DotScope visualizer, real microphone capture (`cpal`),
/// Whisper/local transcription, AI cleanup with digit guard, vocabulary,
/// dictation history, and More Options.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Waveform,
            palette.dictation,
            lang.t("Dictation", "Диктовка"),
            lang.t(
                "Record your voice, transcribe with Whisper or a local command, optionally clean up with AI, and copy straight to clipboard.",
                "Записывайте голос, расшифровывайте через Whisper или локальную команду, очищайте с помощью AI и копируйте в буфер обмена.",
            ),
        );

        // ─── LIVE DOTSCOPE & CAPTURE CARD ───
        settings_card(ui, palette, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let recording = state.recorder.is_some();
                        dot_scope_visualizer(
                            ui,
                            palette,
                            &state.dictation_waveform,
                            recording,
                            state.dictation_processing,
                        );
                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                            if recording {
                                let secs = state
                                    .recorder
                                    .as_ref()
                                    .map(|r| r.elapsed_ms() as f32 / 1000.0)
                                    .unwrap_or(0.0);
                                if destructive_button(
                                    ui,
                                    palette,
                                    &format!(
                                        "{} ({secs:.1}s)",
                                        lang.t("Stop & Transcribe", "Остановить и расшифровать")
                                    ),
                                    true,
                                )
                                .clicked()
                                {
                                    state.stop_recording_and_transcribe();
                                }
                            } else if state.dictation_processing {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        egui::RichText::new(
                                            lang.t("Transcribing audio...", "Расшифровка аудио..."),
                                        )
                                        .font(FontId::proportional(13.0))
                                        .color(palette.secondary),
                                    );
                                });
                            } else if primary_button(
                                ui,
                                palette,
                                lang.t("Start Dictation", "Начать диктовку"),
                                state.config.dictation.enabled,
                            )
                            .clicked()
                            {
                                state.start_recording(false);
                            }

                            if !state.dictation_last_text.is_empty() {
                                ui.add_space(6.0);
                                if secondary_button(
                                    ui,
                                    palette,
                                    lang.t("Copy Last", "Копировать"),
                                    true,
                                )
                                .clicked()
                                {
                                    let _ = crate::platform::copy_to_clipboard(
                                        &state.dictation_last_text,
                                    );
                                    state.show_toast(
                                        lang.t("Copied to clipboard", "Скопировано в буфер"),
                                    );
                                }
                            }
                        });

                        if !state.dictation_last_text.is_empty() {
                            ui.add_space(10.0);
                            egui::Frame::new()
                                .fill(palette.surface)
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&state.dictation_last_text)
                                                .font(FontId::proportional(13.0))
                                                .color(palette.text),
                                        )
                                        .selectable(true)
                                        .wrap(),
                                    );
                                });
                        }
                    });
                });

            row_divider(ui, palette, 52.0);
            let mut enabled = state.config.dictation.enabled;
            settings_row(
                ui,
                palette,
                Some((IconKind::Waveform, palette.dictation)),
                lang.t("Enable Dictation", "Включить диктовку"),
                lang.t(
                    "Capture speech from your microphone and transcribe on demand",
                    "Захват речи с микрофона и расшифровка по требованию",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut enabled) {
                        state.config.dictation.enabled = enabled;
                        state.save_config();
                    }
                },
            );
        });

        // ─── HISTORY CARD ───
        let history = state.dictation_history.list();
        if !history.is_empty() {
            ui.add_space(12.0);
            settings_card(ui, palette, |ui| {
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Clock, palette.telegram)),
                    lang.t("Dictation History", "История диктовок"),
                    &format!("{} {}", history.len(), lang.t("entries", "записей")),
                    |ui| {
                        let toggle_label = if state.dictation_show_history {
                            lang.t("Hide", "Скрыть")
                        } else {
                            lang.t("Show", "Показать")
                        };
                        if secondary_button(ui, palette, toggle_label, true).clicked() {
                            state.dictation_show_history = !state.dictation_show_history;
                        }
                    },
                );
                if state.dictation_show_history {
                    for entry in history.iter().take(15) {
                        row_divider(ui, palette, 14.0);
                        let preview = if entry.text.chars().count() > 110 {
                            format!("{}…", entry.text.chars().take(110).collect::<String>())
                        } else {
                            entry.text.clone()
                        };
                        let meta = format!(
                            "{} · {:.1}s",
                            entry.created_at.get(..19).unwrap_or(&entry.created_at),
                            entry.duration_ms as f32 / 1000.0
                        );
                        settings_row(ui, palette, None, &preview, &meta, |ui| {
                            if destructive_button(ui, palette, lang.t("Delete", "Удалить"), true)
                                .clicked()
                            {
                                let _ = state.dictation_history.delete(&entry.id);
                            }
                            if secondary_button(ui, palette, lang.t("Copy", "Копировать"), true)
                                .clicked()
                            {
                                let _ = crate::platform::copy_to_clipboard(&entry.text);
                                state.show_toast(lang.t("Copied", "Скопировано"));
                            }
                        });
                    }
                    row_divider(ui, palette, 14.0);
                    settings_row(
                        ui,
                        palette,
                        None,
                        lang.t(
                            "Stored locally in dictation-history.json",
                            "Хранится локально в dictation-history.json",
                        ),
                        "",
                        |ui| {
                            if destructive_button(ui, palette, lang.t("Clear", "Очистить"), true)
                                .clicked()
                            {
                                let _ = state.dictation_history.clear();
                                state.show_toast(
                                    lang.t("Dictation history cleared", "История очищена"),
                                );
                            }
                        },
                    );
                }
            });
        }

        // ─── SHORTCUT SECTION ───
        section_caption(ui, palette, lang.t("Shortcut", "Горячая клавиша"));
        settings_card(ui, palette, |ui| {
            settings_row(
                ui,
                palette,
                Some((IconKind::Bolt, palette.dictation)),
                lang.t("Shortcut", "Сочетание клавиш"),
                lang.t(
                    "Press inside Dictator to start/stop voice capture",
                    "Нажмите в окне Dictator для старта/остановки записи",
                ),
                |ui| {
                    keycap_pill(ui, palette, &state.config.dictation.shortcut);
                },
            );
            row_divider(ui, palette, 52.0);
            let mut mode_idx = if state.config.dictation.mode == "hold" {
                1
            } else {
                0
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Sliders, palette.violet)),
                lang.t("Shortcut mode", "Режим нажатия"),
                lang.t(
                    "Tap once to start and tap again to stop, or Hold while talking",
                    "Нажатие для старта/стопа или удержание во время речи",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "dictation_mode_seg",
                        &[lang.t("Tap", "Нажатие"), lang.t("Hold", "Удержание")],
                        &mut mode_idx,
                    ) {
                        state.config.dictation.mode =
                            if mode_idx == 1 { "hold" } else { "tap" }.to_string();
                        state.save_config();
                    }
                },
            );
        });

        // ─── SPEECH ENGINE SECTION ───
        section_caption(ui, palette, lang.t("Speech", "Распознавание речи"));
        settings_card(ui, palette, |ui| {
            let mut engine_idx = if state.config.transcription.provider == "local" {
                1
            } else {
                0
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Cpu, palette.mint)),
                lang.t("Engine", "Движок"),
                lang.t(
                    "OpenAI-compatible Whisper API or a local CLI command (whisper.cpp, faster-whisper)",
                    "OpenAI-совместимый Whisper API или локальная команда (whisper.cpp, faster-whisper)",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "dictation_engine_seg",
                        &["Whisper API", lang.t("Local CLI", "Локально")],
                        &mut engine_idx,
                    ) {
                        state.config.transcription.provider =
                            if engine_idx == 1 { "local" } else { "openai" }.to_string();
                        state.save_config();
                    }
                },
            );

            row_divider(ui, palette, 52.0);
            if state.config.transcription.provider == "local" {
                let mut cmd = state
                    .config
                    .transcription
                    .local_command
                    .clone()
                    .unwrap_or_else(|| "whisper {input}".to_string());
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Terminal, palette.violet)),
                    lang.t("Local command", "Локальная команда"),
                    lang.t(
                        "`{input}` is replaced by the recorded WAV path",
                        "`{input}` заменяется на путь к WAV-файлу",
                    ),
                    |ui| {
                        let r = ui.add(egui::TextEdit::singleline(&mut cmd).desired_width(240.0));
                        if r.changed() {
                            state.config.transcription.local_command = Some(cmd);
                        }
                        if r.lost_focus() {
                            state.save_config();
                        }
                    },
                );
            } else {
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Cpu, palette.violet)),
                    lang.t("Whisper model", "Модель Whisper"),
                    lang.t(
                        "Model sent to /audio/transcriptions",
                        "Модель для эндпоинта /audio/transcriptions",
                    ),
                    |ui| {
                        egui::ComboBox::from_id_salt("whisper_model_cb")
                            .selected_text(&state.config.transcription.model)
                            .show_ui(ui, |ui| {
                                for m in
                                    ["whisper-1", "gpt-4o-mini-transcribe", "gpt-4o-transcribe"]
                                {
                                    if ui
                                        .selectable_label(state.config.transcription.model == m, m)
                                        .clicked()
                                    {
                                        state.config.transcription.model = m.to_string();
                                        state.save_config();
                                    }
                                }
                            });
                    },
                );
            }

            row_divider(ui, palette, 52.0);
            settings_row(
                ui,
                palette,
                Some((IconKind::Globe, palette.telegram)),
                lang.t("Language", "Язык речи"),
                lang.t(
                    "Preferred speech language",
                    "Предпочитаемый язык распознавания",
                ),
                |ui| {
                    egui::ComboBox::from_id_salt("dictation_lang_cb")
                        .selected_text(&state.config.dictation.language)
                        .show_ui(ui, |ui| {
                            for l in ["auto", "en", "ru", "uk", "de", "fr", "es"] {
                                if ui
                                    .selectable_label(state.config.dictation.language == l, l)
                                    .clicked()
                                {
                                    state.config.dictation.language = l.to_string();
                                    state.save_config();
                                }
                            }
                        });
                },
            );
        });

        // ─── AFTER YOU SPEAK (AI CLEANUP + VOCABULARY) ───
        section_caption(ui, palette, lang.t("After you speak", "После диктовки"));
        settings_card(ui, palette, |ui| {
            let mut cleanup = state.config.dictation.clean_up_with_ai;
            settings_row(
                ui,
                palette,
                Some((IconKind::Sparkles, palette.violet)),
                lang.t("Clean up with AI", "Улучшать текст с помощью AI"),
                lang.t(
                    "Fixes punctuation and filler words while strictly preserving numbers",
                    "Исправляет пунктуацию и слова-паразиты, строго сохраняя числа",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut cleanup) {
                        state.config.dictation.clean_up_with_ai = cleanup;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 14.0);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            lang.t("Custom vocabulary", "Пользовательский словарь"),
                        )
                        .font(FontId::proportional(13.0))
                        .color(palette.text),
                    );
                    ui.label(
                        egui::RichText::new(lang.t(
                            "One term, name, or acronym per line",
                            "По одному термину, имени или аббревиатуре на строку",
                        ))
                        .font(FontId::proportional(11.5))
                        .color(palette.secondary),
                    );
                    ui.add_space(6.0);
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut state.config.dictation.vocabulary)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("Telegram\nDictator\nRust"),
                    );
                    if resp.lost_focus() {
                        state.save_config();
                    }
                });
        });

        // ─── MORE OPTIONS (MICROPHONE & PASTING) ───
        ui.add_space(14.0);
        settings_card(ui, palette, |ui| {
            settings_row(
                ui,
                palette,
                Some((IconKind::Ellipsis, palette.secondary)),
                lang.t("More options", "Дополнительные параметры"),
                lang.t(
                    "Microphone device, audio & clipboard",
                    "Микрофон, звук и буфер обмена",
                ),
                |ui| {
                    let lbl = if state.dictation_more_options {
                        lang.t("Hide", "Скрыть")
                    } else {
                        lang.t("Show", "Показать")
                    };
                    if secondary_button(ui, palette, lbl, true).clicked() {
                        state.dictation_more_options = !state.dictation_more_options;
                        if state.dictation_more_options {
                            state.audio_devices = AudioRecorder::list_input_devices();
                        }
                    }
                },
            );
            if state.dictation_more_options {
                row_divider(ui, palette, 52.0);
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Mic, palette.rose)),
                    lang.t("Microphone", "Микрофон"),
                    lang.t(
                        "Detected audio input devices",
                        "Обнаруженные устройства ввода",
                    ),
                    |ui| {
                        egui::ComboBox::from_id_salt("dictation_mic_cb")
                            .selected_text(&state.config.dictation.microphone)
                            .show_ui(ui, |ui| {
                                for dev in state.audio_devices.clone() {
                                    if ui
                                        .selectable_label(
                                            state.config.dictation.microphone == dev,
                                            &dev,
                                        )
                                        .clicked()
                                    {
                                        state.config.dictation.microphone = dev;
                                        state.save_config();
                                    }
                                }
                            });
                    },
                );
                row_divider(ui, palette, 52.0);
                let mut copy_only = state.config.dictation.copy_only;
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Check, palette.mint)),
                    lang.t(
                        "Copy to clipboard automatically",
                        "Копировать в буфер обмена",
                    ),
                    lang.t(
                        "Places recognized text on your clipboard right after transcription",
                        "Сразу помещает распознанный текст в буфер обмена",
                    ),
                    |ui| {
                        if settings_switch(ui, palette, &mut copy_only) {
                            state.config.dictation.copy_only = copy_only;
                            state.save_config();
                        }
                    },
                );
            }
        });
        section_note(
            ui,
            palette,
            lang.t(
                "Temporary audio files are deleted immediately after transcription.",
                "Временные аудиофайлы удаляются сразу после расшифровки.",
            ),
        );
    });
}
