use crate::audio::AudioRecorder;
use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, destructive_solid_button, dot_scope_visualizer, page_header,
    primary_button, row_divider, secondary_button, section_caption, section_note,
    segmented_control, settings_card, settings_page, settings_row, settings_switch,
};
use eframe::egui::{self, FontId};

/// 1-to-1 Dictation & Two-Way Voice Studio:
/// Live reactive DotScope visualizer, real microphone capture (`cpal`),
/// Whisper/local transcription, AI cleanup with digit guard, vocabulary,
/// dictation history, AND Pocket Jarvis Voice Output (TTS)!
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Waveform,
            palette.dictation,
            lang.t("Dictation & Voice", "Диктовка и голос"),
            lang.t(
                "Record your voice with live DotScope, transcribe via Whisper or local CLI, clean up with AI, and enable Jarvis spoken replies.",
                "Записывайте голос с DotScope, расшифровывайте через Whisper или локальный движок и включите голосовые ответы Джарвиса.",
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
                                if destructive_solid_button(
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
                                            lang.t("Transcribing audio…", "Расшифровка аудио…"),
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

            row_divider(ui, palette, 54.0);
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

        // ─── POCKET JARVIS VOICE OUTPUT (TTS) ───
        section_caption(
            ui,
            palette,
            lang.t("Jarvis Voice Output (TTS)", "Голосовые ответы (TTS)"),
        );
        settings_card(ui, palette, |ui| {
            let mut voice_replies = state.config.ui.voice_replies;
            settings_row(
                ui,
                palette,
                Some((IconKind::Mic, palette.violet)),
                lang.t(
                    "Auto-speak assistant replies",
                    "Озвучивать ответы ассистента",
                ),
                lang.t(
                    "Jarvis reads AI responses and daily briefings aloud automatically",
                    "Джарвис автоматически читает вслух ответы AI и брифинги",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut voice_replies) {
                        state.config.ui.voice_replies = voice_replies;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 54.0);

            let mut tts_idx = if state.config.ui.tts_provider == "openai" {
                1
            } else {
                0
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Cpu, palette.mint)),
                lang.t("Voice Engine", "Движок синтеза речи"),
                lang.t(
                    "Offline OS speech (Windows SAPI / Linux spd-say) or OpenAI Neural TTS",
                    "Офлайн-синтез ОС (Windows SAPI / Linux spd-say) или OpenAI Neural TTS",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "dictation_tts_engine_seg",
                        &[lang.t("System", "Система"), "OpenAI"],
                        &mut tts_idx,
                    ) {
                        state.config.ui.tts_provider =
                            if tts_idx == 1 { "openai" } else { "system" }.to_string();
                        state.save_config();
                    }
                },
            );

            if state.config.ui.tts_provider == "openai" {
                row_divider(ui, palette, 54.0);
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Sparkles, palette.telegram)),
                    lang.t("Neural Voice", "Голос OpenAI"),
                    lang.t(
                        "Voice model used for /audio/speech playback",
                        "Выбор голоса для /audio/speech",
                    ),
                    |ui| {
                        egui::ComboBox::from_id_salt("tts_voice_cb")
                            .selected_text(&state.config.ui.tts_voice)
                            .show_ui(ui, |ui| {
                                for v in ["onyx", "alloy", "nova", "shimmer", "echo", "fable"] {
                                    if ui
                                        .selectable_label(state.config.ui.tts_voice == v, v)
                                        .clicked()
                                    {
                                        state.config.ui.tts_voice = v.to_string();
                                        state.save_config();
                                    }
                                }
                            });
                    },
                );
            }

            row_divider(ui, palette, 54.0);
            settings_row(
                ui,
                palette,
                Some((IconKind::Play, palette.dictation)),
                lang.t("Test Voice Output", "Проверить голос"),
                lang.t(
                    "Play a quick Jarvis greeting through your speakers",
                    "Воспроизвести короткое приветствие Джарвиса",
                ),
                |ui| {
                    if state.tts_speaking {
                        if destructive_solid_button(ui, palette, lang.t("Stop", "Стоп"), true)
                            .clicked()
                        {
                            state.stop_speaking();
                        }
                    } else if secondary_button(ui, palette, lang.t("Test Voice", "Тест"), true)
                        .clicked()
                    {
                        let sample = lang.t(
                            "Dictator Pocket Jarvis is online and ready to assist.",
                            "Карманный Джарвис Диктатор в сети и готов к работе.",
                        );
                        state.speak_text(sample);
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
                        row_divider(ui, palette, 16.0);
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
                    row_divider(ui, palette, 16.0);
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
        section_caption(
            ui,
            palette,
            lang.t(
                "Global Shortcut & Push-to-Talk",
                "Глобальная клавиша и Push-to-Talk",
            ),
        );
        settings_card(ui, palette, |ui| {
            let hk_sub = if state.global_hotkey_active {
                format!(
                    "{} · {}",
                    lang.t(
                        "Works OS-wide even in background",
                        "Работает глобально по всей системе"
                    ),
                    state.global_hotkey_status
                )
            } else {
                state.global_hotkey_status.clone()
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Bolt, palette.dictation)),
                lang.t("Global Hotkey", "Глобальное сочетание"),
                &hk_sub,
                |ui| {
                    egui::ComboBox::from_id_salt("dictation_hotkey_cb")
                        .selected_text(&state.config.dictation.shortcut)
                        .show_ui(ui, |ui| {
                            for preset in crate::desktop::PRESET_SHORTCUTS {
                                if ui
                                    .selectable_label(
                                        state.config.dictation.shortcut == *preset,
                                        *preset,
                                    )
                                    .clicked()
                                {
                                    state.config.dictation.shortcut = (*preset).to_string();
                                    state.pending_hotkey_rebind = Some((*preset).to_string());
                                    state.save_config();
                                }
                            }
                        });
                },
            );
            row_divider(ui, palette, 54.0);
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
                    "Tap once to start/stop, or Hold (Push-to-Talk) while speaking",
                    "Нажатие для старта/стопа или удержание (Push-to-Talk) во время речи",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "dictation_mode_seg",
                        &[lang.t("Tap", "Нажатие"), lang.t("Hold (PTT)", "Удержание")],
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
        section_caption(
            ui,
            palette,
            lang.t("Speech Recognition", "Распознавание речи"),
        );
        settings_card(ui, palette, |ui| {
            let mut engine_idx = match state.config.transcription.provider.as_str() {
                "whisper_rs" | "offline" | "ggml" => 0,
                "local" => 2,
                _ => 1,
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Cpu, palette.mint)),
                lang.t("Engine", "Движок"),
                lang.t(
                    "Built-in offline whisper-rs (GGML, zero external binaries), Whisper API, or Local CLI",
                    "Встроенный офлайн whisper-rs (GGML, без внешних программ), Whisper API или Local CLI",
                ),
                |ui| {
                    if segmented_control(
                        ui,
                        palette,
                        "dictation_engine_seg",
                        &[
                            lang.t("Offline GGML", "Офлайн GGML"),
                            "Whisper API",
                            lang.t("Local CLI", "CLI"),
                        ],
                        &mut engine_idx,
                    ) {
                        state.config.transcription.provider = match engine_idx {
                            0 => "whisper_rs",
                            2 => "local",
                            _ => "openai",
                        }
                        .to_string();
                        state.save_config();
                    }
                },
            );

            row_divider(ui, palette, 54.0);
            if matches!(
                state.config.transcription.provider.as_str(),
                "whisper_rs" | "offline" | "ggml"
            ) {
                for (idx, spec) in dictator_core::offline_stt::WHISPER_MODELS
                    .iter()
                    .enumerate()
                {
                    if idx > 0 {
                        row_divider(ui, palette, 54.0);
                    }
                    let installed = dictator_core::offline_stt::is_model_installed(spec.filename);
                    let is_active = state.config.transcription.offline_model == spec.filename;
                    let downloading = state
                        .whisper_downloading
                        .as_ref()
                        .filter(|(f, _)| f == spec.filename)
                        .map(|(_, frac)| *frac);

                    let status_text = if let Some(frac) = downloading {
                        format!(
                            "{} {:.0}% ({} MB)",
                            lang.t("Downloading", "Загрузка"),
                            frac * 100.0,
                            spec.size_mb
                        )
                    } else if installed && is_active {
                        format!(
                            "{} · {} MB · {}",
                            lang.t("Active offline model", "Активная офлайн-модель"),
                            spec.size_mb,
                            spec.filename
                        )
                    } else if installed {
                        format!(
                            "{} · {} MB · {}",
                            lang.t("Downloaded", "Скачана"),
                            spec.size_mb,
                            spec.filename
                        )
                    } else {
                        format!("{} MB · {}", spec.size_mb, spec.filename)
                    };

                    settings_row(
                        ui,
                        palette,
                        Some((
                            IconKind::Waveform,
                            if is_active && installed {
                                palette.mint
                            } else {
                                palette.secondary
                            },
                        )),
                        spec.label,
                        &status_text,
                        |ui| {
                            if let Some(frac) = downloading {
                                crate::widgets::usage_meter(
                                    ui,
                                    palette,
                                    frac,
                                    &format!("{:.0}%", frac * 100.0),
                                    palette.telegram,
                                );
                            } else if installed {
                                if destructive_button(
                                    ui,
                                    palette,
                                    lang.t("Delete", "Удалить"),
                                    true,
                                )
                                .clicked()
                                {
                                    let _ = dictator_core::offline_stt::delete_model(spec.filename);
                                    state.show_toast(lang.t("Model removed", "Модель удалена"));
                                }
                                if !is_active {
                                    if primary_button(ui, palette, lang.t("Use", "Выбрать"), true)
                                        .clicked()
                                    {
                                        state.config.transcription.offline_model =
                                            spec.filename.to_string();
                                        state.save_config();
                                    }
                                } else {
                                    let (chk_r, _) = ui.allocate_exact_size(
                                        egui::Vec2::splat(16.0),
                                        egui::Sense::hover(),
                                    );
                                    crate::icons::paint_glyph(
                                        ui.painter(),
                                        chk_r,
                                        IconKind::Check,
                                        palette.mint,
                                    );
                                }
                            } else if secondary_button(
                                ui,
                                palette,
                                lang.t("Download", "Скачать"),
                                state.whisper_downloading.is_none(),
                            )
                            .clicked()
                            {
                                state.whisper_downloading = Some((spec.filename.to_string(), 0.0));
                                state
                                    .backend
                                    .download_whisper_model(spec.filename.to_string());
                            }
                        },
                    );
                }
            } else if state.config.transcription.provider == "local" {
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

            row_divider(ui, palette, 54.0);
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
            row_divider(ui, palette, 16.0);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            lang.t("Custom vocabulary", "Пользовательский словарь"),
                        )
                        .font(FontId::proportional(13.5))
                        .color(palette.text),
                    );
                    ui.label(
                        egui::RichText::new(lang.t(
                            "One term, name, or acronym per line",
                            "По одному термину, имени или аббревиатуре на строку",
                        ))
                        .font(FontId::proportional(12.0))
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
                row_divider(ui, palette, 54.0);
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
                row_divider(ui, palette, 54.0);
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
