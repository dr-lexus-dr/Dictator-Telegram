use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, secondary_button,
    section_caption, section_note, segmented_control, settings_card, settings_page, settings_row,
    settings_switch, stepper_pill, usage_meter,
};
use dictator_core::automations::Schedule;
use eframe::egui::{self, CornerRadius, FontId, Vec2};

/// 1-to-1 reproduction of `computer.loom`:
/// 3 tabs: Overview (live CPU/RAM/Disk meters, Runtime & Storage steppers,
/// Take Over terminal console, Running Services), Tasks & Automations, and Activity log.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Computer,
            palette.computer,
            lang.t("Computer", "Компьютер"),
            lang.t(
                "System telemetry, workspace console, background services, tasks, automations, and live audit journal.",
                "Мониторинг ресурсов, консоль workspace, сервисы, задачи, автоматизации и журнал активности.",
            ),
        );

        let tabs = [
            lang.t("Overview", "Обзор"),
            lang.t("Tasks & Jobs", "Задачи и расписания"),
            lang.t("Activity", "Активность"),
        ];
        segmented_control(
            ui,
            palette,
            "computer_page_tabs",
            &tabs,
            &mut state.computer_tab,
        );
        ui.add_space(12.0);

        match state.computer_tab {
            0 => show_overview(ui, state, palette),
            1 => show_tasks_and_automations(ui, state, palette),
            _ => show_activity(ui, state, palette),
        }
    });
}

fn show_overview(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let m = state.metrics.clone();

    // ─── LIVE USAGE METERS ───
    section_caption(ui, palette, lang.t("Usage", "Ресурсы"));
    settings_card(ui, palette, |ui| {
        let cpu_detail = format!(
            "{} {} · {}",
            m.cpu_cores,
            lang.t("cores", "ядер"),
            m.os_label
        );
        settings_row(
            ui,
            palette,
            Some((IconKind::Cpu, palette.mint)),
            "CPU",
            &cpu_detail,
            |ui| {
                usage_meter(
                    ui,
                    palette,
                    m.cpu_percent / 100.0,
                    &format!("{:.0}%", m.cpu_percent),
                    palette.mint,
                );
            },
        );
        row_divider(ui, palette, 52.0);

        let mem_detail = format!("{:.1} GB / {:.1} GB", m.mem_used_gb, m.mem_total_gb);
        settings_row(
            ui,
            palette,
            Some((IconKind::Memory, palette.violet)),
            lang.t("Memory", "Оперативная память"),
            &mem_detail,
            |ui| {
                usage_meter(
                    ui,
                    palette,
                    m.mem_fraction,
                    &format!("{:.0}%", m.mem_fraction * 100.0),
                    palette.violet,
                );
            },
        );
        row_divider(ui, palette, 52.0);

        let disk_detail = format!("{:.0} GB / {:.0} GB", m.disk_used_gb, m.disk_total_gb);
        settings_row(
            ui,
            palette,
            Some((IconKind::Folder, palette.amber)),
            lang.t("Disk", "Диск"),
            &disk_detail,
            |ui| {
                usage_meter(
                    ui,
                    palette,
                    m.disk_fraction,
                    &format!("{:.0}%", m.disk_fraction * 100.0),
                    palette.amber,
                );
            },
        );
    });

    // ─── RUNTIME & STORAGE CARD (mirrors Virtual Machine collapsible card) ───
    ui.add_space(10.0);
    settings_card(ui, palette, |ui| {
        let summary = format!(
            "{} iters · {} history · {}",
            state.config.agent.max_iterations,
            state.config.agent.max_history_messages,
            state.runtime.workspace_dir.display()
        );
        settings_row(
            ui,
            palette,
            Some((IconKind::Sliders, palette.mint)),
            lang.t("Runtime & Storage", "Среда и хранилище"),
            &summary,
            |ui| {
                let lbl = if state.vm_section_open {
                    lang.t("Hide", "Скрыть")
                } else {
                    lang.t("Configure", "Настроить")
                };
                if secondary_button(ui, palette, lbl, true).clicked() {
                    state.vm_section_open = !state.vm_section_open;
                }
            },
        );

        if state.vm_section_open {
            row_divider(ui, palette, 52.0);
            let mut iters = state.config.agent.max_iterations;
            settings_row(
                ui,
                palette,
                None,
                lang.t("Max tool iterations", "Макс. итераций инструментов"),
                lang.t(
                    "Maximum tool calls per user message",
                    "Лимит шагов агента на одно сообщение",
                ),
                |ui| {
                    if stepper_pill(ui, palette, "step_iters", &mut iters, 1, 32, 1) {
                        state.config.agent.max_iterations = iters;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut hist = state.config.agent.max_history_messages;
            settings_row(
                ui,
                palette,
                None,
                lang.t("History window", "Окно истории"),
                lang.t(
                    "Messages kept per conversation session",
                    "Сообщений в контексте сессии",
                ),
                |ui| {
                    if stepper_pill(ui, palette, "step_hist", &mut hist, 10, 200, 10) {
                        state.config.agent.max_history_messages = hist;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let ws = state.runtime.workspace_dir.display().to_string();
            settings_row(
                ui,
                palette,
                None,
                lang.t("Workspace folder", "Папка workspace"),
                &ws,
                |ui| {
                    if secondary_button(ui, palette, lang.t("Open", "Открыть"), true).clicked()
                    {
                        let _ = crate::platform::open_folder(&state.runtime.workspace_dir);
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let data = state.runtime.data_dir.display().to_string();
            settings_row(
                ui,
                palette,
                None,
                lang.t("Data & config folder", "Каталог данных"),
                &data,
                |ui| {
                    if secondary_button(ui, palette, lang.t("Open", "Открыть"), true).clicked()
                    {
                        let _ = crate::platform::open_folder(&state.runtime.data_dir);
                    }
                },
            );
        }
    });

    // ─── TAKE OVER CONSOLE CARD (`computer-console-card`) ───
    ui.add_space(10.0);
    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            Some((IconKind::Terminal, palette.secondary)),
            lang.t("Take Over", "Консоль управления"),
            lang.t(
                "Run shell commands directly inside the agent workspace",
                "Выполняйте команды напрямую в рабочем каталоге агента",
            ),
            |ui| {
                let lbl = if state.console_open {
                    lang.t("Hide", "Скрыть")
                } else {
                    lang.t("Open", "Открыть")
                };
                if secondary_button(ui, palette, lbl, true).clicked() {
                    state.console_open = !state.console_open;
                }
                if state.console_open
                    && !state.console_transcript.is_empty()
                    && secondary_button(ui, palette, lang.t("Clear", "Очистить"), true).clicked()
                {
                    state.console_transcript.clear();
                }
            },
        );

        if state.console_open {
            if !state.console_transcript.is_empty() {
                row_divider(ui, palette, 52.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 52,
                        right: 14,
                        top: 8,
                        bottom: 8,
                    })
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .fill(palette.surface)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(200.0)
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&state.console_transcript)
                                                    .font(FontId::monospace(11.5))
                                                    .color(palette.text),
                                            )
                                            .selectable(true)
                                            .wrap(),
                                        );
                                    });
                            });
                    });
            }

            row_divider(ui, palette, 52.0);
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 52,
                    right: 14,
                    top: 8,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut state.console_input)
                                .hint_text(lang.t("Command...", "Команда..."))
                                .desired_width((ui.available_width() - 80.0).max(160.0)),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let can_run = !state.console_input.trim().is_empty();
                        if secondary_button(ui, palette, lang.t("Run", "Выполнить"), can_run)
                            .clicked()
                            || (enter && can_run)
                        {
                            let cmd = state.console_input.trim().to_string();
                            state.console_input.clear();
                            state.backend.run_console_command(
                                state.runtime.workspace_dir.clone(),
                                state.config.security.sandbox.clone(),
                                state.config.tools.shell_timeout_secs,
                                cmd,
                            );
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        let suggestions = if cfg!(windows) {
                            [
                                "dir",
                                "whoami",
                                "systeminfo | findstr /B /C:\"OS\"",
                                "git status",
                            ]
                        } else {
                            ["ls -la", "uname -a", "df -h .", "git status"]
                        };
                        for cmd in suggestions {
                            if secondary_button(ui, palette, cmd, true).clicked() {
                                state.backend.run_console_command(
                                    state.runtime.workspace_dir.clone(),
                                    state.config.security.sandbox.clone(),
                                    state.config.tools.shell_timeout_secs,
                                    cmd.to_string(),
                                );
                            }
                        }
                    });
                });
        }
    });

    // ─── RUNNING SERVICES CARD (`computer-processes-card`) ───
    ui.add_space(10.0);
    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            Some((IconKind::Activity, palette.telegram)),
            lang.t("Background Services", "Фоновые сервисы"),
            lang.t(
                "Local HTTP API, Automation Scheduler, and Telegram Bot",
                "Локальный HTTP API, планировщик автоматизаций и Telegram-бот",
            ),
            |ui| {
                if state.daemon_running {
                    if secondary_button(ui, palette, lang.t("Stop All", "Остановить"), true)
                        .clicked()
                    {
                        state.backend.stop_daemon();
                    }
                } else if primary_button(ui, palette, lang.t("Start All", "Запустить"), true)
                    .clicked()
                {
                    state.backend.start_daemon(state.config.clone());
                }
            },
        );
        row_divider(ui, palette, 52.0);

        let mut api_enabled = state.config.api.enabled;
        let api_sub = format!(
            "{} · {}",
            state.config.api.bind,
            if state.daemon_api_running {
                lang.t("listening", "активен")
            } else {
                lang.t("stopped", "остановлен")
            }
        );
        settings_row(ui, palette, None, "Local HTTP API", &api_sub, |ui| {
            if settings_switch(ui, palette, &mut api_enabled) {
                state.config.api.enabled = api_enabled;
                state.save_config();
            }
        });
        row_divider(ui, palette, 52.0);

        let mut sched_enabled = state.config.automations.enabled;
        let sched_sub = format!(
            "tick {}s · {}",
            state.config.automations.tick_secs,
            if state.daemon_scheduler_running {
                lang.t("running", "работает")
            } else {
                lang.t("stopped", "остановлен")
            }
        );
        settings_row(
            ui,
            palette,
            None,
            lang.t("Automation Scheduler", "Планировщик автоматизаций"),
            &sched_sub,
            |ui| {
                if settings_switch(ui, palette, &mut sched_enabled) {
                    state.config.automations.enabled = sched_enabled;
                    state.save_config();
                }
            },
        );
    });
}

fn show_tasks_and_automations(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    // ─── TASKS ───
    section_caption(ui, palette, lang.t("Tasks", "Задачи"));
    settings_card(ui, palette, |ui| {
        let tasks = state.runtime.tasks.list(None);
        for (i, task) in tasks.iter().enumerate() {
            if i > 0 {
                row_divider(ui, palette, 14.0);
            }
            let done = task.status == "done";
            let title = if done {
                format!("✓ {}", task.title)
            } else {
                task.title.clone()
            };
            let sub = format!(
                "{} · P{}{}",
                task.status,
                task.priority,
                task.due
                    .as_deref()
                    .map(|d| format!(" · due {d}"))
                    .unwrap_or_default()
            );
            settings_row(ui, palette, None, &title, &sub, |ui| {
                if destructive_button(ui, palette, lang.t("Delete", "Удалить"), true).clicked()
                {
                    let _ = state.runtime.tasks.delete(&task.id);
                }
                if !done && secondary_button(ui, palette, lang.t("Done", "Готово"), true).clicked()
                {
                    let _ = state.runtime.tasks.complete(&task.id);
                }
            });
        }
        if !tasks.is_empty() {
            row_divider(ui, palette, 14.0);
        }
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_task_title)
                            .hint_text(lang.t("New task title...", "Новая задача..."))
                            .desired_width((ui.available_width() - 140.0).max(150.0)),
                    );
                    egui::ComboBox::from_id_salt("new_task_prio")
                        .selected_text(format!("P{}", state.new_task_priority))
                        .width(48.0)
                        .show_ui(ui, |ui| {
                            for p in 1..=5 {
                                ui.selectable_value(
                                    &mut state.new_task_priority,
                                    p,
                                    format!("P{p}"),
                                );
                            }
                        });
                    if primary_button(
                        ui,
                        palette,
                        lang.t("Add", "Добавить"),
                        !state.new_task_title.trim().is_empty(),
                    )
                    .clicked()
                        && state
                            .runtime
                            .tasks
                            .add(
                                &state.new_task_title,
                                "",
                                Some(state.new_task_priority),
                                None,
                            )
                            .is_ok()
                    {
                        state.new_task_title.clear();
                    }
                });
            });
    });

    // ─── AUTOMATIONS ───
    section_caption(
        ui,
        palette,
        lang.t("Scheduled Automations", "Автоматизации по расписанию"),
    );
    settings_card(ui, palette, |ui| {
        let autos = state.runtime.automations.list();
        for (i, item) in autos.iter().enumerate() {
            if i > 0 {
                row_divider(ui, palette, 14.0);
            }
            let sub = format!(
                "{} · {} · {}",
                item.schedule.describe(),
                item.deliver,
                item.last_status.as_deref().unwrap_or("pending")
            );
            let mut enabled = item.enabled;
            settings_row(ui, palette, None, &item.name, &sub, |ui| {
                if destructive_button(ui, palette, lang.t("Delete", "Удалить"), true).clicked()
                {
                    let _ = state.runtime.automations.delete(&item.id);
                }
                if settings_switch(ui, palette, &mut enabled) {
                    let _ = state.runtime.automations.set_enabled(&item.id, enabled);
                }
            });
        }
        if !autos.is_empty() {
            row_divider(ui, palette, 14.0);
        }
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_auto_name)
                            .hint_text(lang.t("Automation name", "Название"))
                            .desired_width(180.0),
                    );
                    segmented_control(
                        ui,
                        palette,
                        "auto_kind_seg",
                        &["Every (s)", "Daily UTC", "Cron"],
                        &mut state.new_auto_kind,
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_auto_schedule)
                            .hint_text(match state.new_auto_kind {
                                0 => "3600",
                                1 => "09:00",
                                _ => "0 9 * * 1-5",
                            })
                            .desired_width(110.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_auto_prompt)
                            .hint_text(lang.t(
                                "Prompt to run on schedule...",
                                "Запрос для агента по расписанию...",
                            ))
                            .desired_width((ui.available_width() - 90.0).max(160.0)),
                    );
                    let can_add = !state.new_auto_name.trim().is_empty()
                        && !state.new_auto_prompt.trim().is_empty();
                    if primary_button(ui, palette, lang.t("Add", "Добавить"), can_add).clicked()
                    {
                        let sched = match state.new_auto_kind {
                            0 => state
                                .new_auto_schedule
                                .trim()
                                .parse::<u64>()
                                .ok()
                                .map(|seconds| Schedule::Every { seconds }),
                            1 => Some(Schedule::Daily {
                                at: state.new_auto_schedule.trim().to_string(),
                            }),
                            _ => Some(Schedule::Cron {
                                expr: state.new_auto_schedule.trim().to_string(),
                            }),
                        };
                        if let Some(schedule) = sched {
                            match state.runtime.automations.add(
                                &state.new_auto_name,
                                &state.new_auto_prompt,
                                schedule,
                                "local",
                                None,
                                None,
                            ) {
                                Ok(_) => {
                                    state.new_auto_name.clear();
                                    state.new_auto_prompt.clear();
                                    state.show_toast(
                                        lang.t("Automation created", "Автоматизация создана"),
                                    );
                                }
                                Err(err) => state.show_toast(format!("Invalid schedule: {err:#}")),
                            }
                        } else {
                            state.show_toast(lang.t("Invalid interval", "Неверный интервал"));
                        }
                    }
                });
            });
    });
}

fn show_activity(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.activity_filter)
                .hint_text(lang.t("Filter the log...", "Фильтр журнала..."))
                .desired_width((ui.available_width() - 180.0).max(160.0)),
        );
        if secondary_button(ui, palette, lang.t("Copy", "Копировать"), true).clicked() {
            if let Ok(text) = state.runtime.journal.export_pretty(200) {
                let _ = crate::platform::copy_to_clipboard(&text);
                state.show_toast(lang.t("Activity log copied", "Журнал скопирован"));
            }
        }
        if destructive_button(ui, palette, lang.t("Clear", "Очистить"), true).clicked() {
            let _ = state.runtime.journal.clear();
            state.show_toast(lang.t("Activity log cleared", "Журнал очищен"));
        }
    });
    ui.add_space(10.0);

    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            None,
            lang.t("Problems only", "Только ошибки и отказы"),
            "",
            |ui| {
                settings_switch(ui, palette, &mut state.activity_problems_only);
            },
        );
    });
    ui.add_space(10.0);

    let entries = state.runtime.journal.tail(150).unwrap_or_default();
    let needle = state.activity_filter.trim().to_lowercase();
    let mut lines = Vec::new();
    for entry in entries.iter().rev() {
        let line = format!(
            "[{}] {:<10} tool={:<16} decision={}",
            entry.ts.get(..19).unwrap_or(&entry.ts),
            entry.event,
            entry.tool.as_deref().unwrap_or("-"),
            entry.decision.as_deref().unwrap_or("-")
        );
        if state.activity_problems_only
            && !line.to_lowercase().contains("deny")
            && !line.to_lowercase().contains("err")
        {
            continue;
        }
        if !needle.is_empty() && !line.to_lowercase().contains(&needle) {
            continue;
        }
        lines.push(line);
    }

    let log_text = if lines.is_empty() {
        lang.t("No activity recorded yet.", "Записей пока нет.")
            .to_string()
    } else {
        lines.join("\n")
    };

    settings_card(ui, palette, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(340.0)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(log_text)
                                    .font(FontId::monospace(11.5))
                                    .color(palette.text),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    });
            });
    });

    section_note(
        ui,
        palette,
        &format!("Log file: {}", state.runtime.journal.path().display()),
    );
}
