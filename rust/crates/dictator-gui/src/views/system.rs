use crate::icons::IconKind;
use crate::platform::platform_name;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, secondary_button,
    section_caption, section_note, segmented_control, settings_card, settings_page, settings_row,
    settings_switch,
};
use dictator_core::config::PolicyRuleConfig;
use eframe::egui::{self, Vec2};

/// 1-to-1 Linux & Windows equivalent of `mac.loom`:
/// System capabilities (Shell, Files, Editing, Web, Private URLs),
/// Policy Rules editor (glob + arg_contains + Allow/Ask/Deny), and Remembered Answers.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let os = platform_name();

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::System,
            palette.secondary,
            os,
            lang.t(
                "Control which local system capabilities, workspace tools, and policy rules the agent may use.",
                "Управляйте системными возможностями, инструментами workspace и правилами безопасности.",
            ),
        );

        // ─── OS KERNEL SANDBOX CARD ───
        let probe = dictator_core::sandbox::probe_sandbox(&state.config.security.sandbox);
        section_caption(
            ui,
            palette,
            lang.t(
                "OS Kernel Sandbox (Zero-VM Isolation)",
                "Песочница ядра ОС (изоляция без VM)",
            ),
        );
        settings_card(ui, palette, |ui| {
            let status_color = if probe.enabled && probe.supported {
                palette.mint
            } else if probe.enabled {
                palette.amber
            } else {
                palette.rose
            };
            let backend_title = match probe.backend.as_str() {
                "landlock" => lang.t("Linux Landlock LSM Active", "Linux Landlock LSM активен"),
                "bwrap" => lang.t("Linux Bubblewrap (bwrap)", "Linux Bubblewrap (bwrap)"),
                "seatbelt" => lang.t(
                    "macOS Seatbelt (sandbox-exec) Active",
                    "macOS Seatbelt (sandbox-exec) активен",
                ),
                "win32-job" => lang.t(
                    "Win32 Job Object + UI Isolation",
                    "Win32 Job Object + UI-изоляция",
                ),
                "off" => lang.t("OS Sandbox Disabled", "Песочница ОС выключена"),
                _ => lang.t("Basic Process Isolation", "Базовая изоляция процессов"),
            };
            settings_row(
                ui,
                palette,
                Some((IconKind::Shield, status_color)),
                backend_title,
                &probe.detail,
                |ui| {
                    let btn_label = if state.sandbox_test_busy {
                        lang.t("Testing…", "Проверка…")
                    } else {
                        lang.t("Run Self-Test", "Тест защиты")
                    };
                    if secondary_button(ui, palette, btn_label, !state.sandbox_test_busy).clicked()
                    {
                        state.sandbox_test_busy = true;
                        let ws = state.runtime.workspace_dir.clone();
                        let cfg = state.config.security.sandbox.clone();
                        state.backend.run_sandbox_self_test(ws, cfg);
                    }
                },
            );

            if let Some(res) = &state.sandbox_test_result {
                row_divider(ui, palette, 52.0);
                let (icon, color, title) = if res.passed {
                    (
                        IconKind::Check,
                        palette.mint,
                        format!(
                            "{} ({} ms)",
                            lang.t("Self-Test Passed", "Тест песочницы пройден"),
                            res.elapsed_ms
                        ),
                    )
                } else {
                    (
                        IconKind::Shield,
                        palette.rose,
                        format!(
                            "{} ({} ms)",
                            lang.t("Self-Test Failed", "Тест песочницы не пройден"),
                            res.elapsed_ms
                        ),
                    )
                };
                settings_row(
                    ui,
                    palette,
                    Some((icon, color)),
                    &title,
                    &res.summary,
                    |_| {},
                );
            }

            row_divider(ui, palette, 52.0);
            let mut sb_enabled = state.config.security.sandbox.enabled;
            settings_row(
                ui,
                palette,
                Some((IconKind::Shield, palette.telegram)),
                lang.t("Enforce OS kernel sandbox", "Включить песочницу ядра ОС"),
                if cfg!(target_os = "linux") {
                    lang.t(
                        "Blocks ~/.ssh, TelegramDesktop/tdata, and host writes outside workspace at kernel level (EACCES)",
                        "Блокирует ~/.ssh, TelegramDesktop/tdata и запись вне workspace на уровне ядра (EACCES)",
                    )
                } else if cfg!(target_os = "macos") {
                    lang.t(
                        "Seatbelt default-deny kernel profile blocks ~/.ssh, Telegram tdata, and outside writes (EPERM)",
                        "Профиль ядра Seatbelt (default-deny) блокирует ~/.ssh, Telegram tdata и запись вне workspace (EPERM)",
                    )
                } else {
                    lang.t(
                        "Enforces Win32 Job Object memory/process caps, blocks clipboard/desktop, kills process trees",
                        "Лимиты памяти/процессов Win32 Job Object, блокировка буфера/рабочего стола и авто-kill дерева",
                    )
                },
                |ui| {
                    if settings_switch(ui, palette, &mut sb_enabled) {
                        state.config.security.sandbox.enabled = sb_enabled;
                        state.save_config();
                        state.refresh_doctor();
                    }
                },
            );

            if cfg!(target_os = "linux") {
                row_divider(ui, palette, 52.0);
                let mut backend_idx = match state.config.security.sandbox.backend.as_str() {
                    "bwrap" => 1,
                    "off" => 2,
                    _ => 0,
                };
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Sliders, palette.secondary)),
                    lang.t("Linux sandbox backend", "Движок песочницы Linux"),
                    lang.t(
                        "Landlock LSM (zero-config) or bwrap namespaces",
                        "Landlock LSM (из коробки) или bwrap namespaces",
                    ),
                    |ui| {
                        if segmented_control(
                            ui,
                            palette,
                            "linux_sandbox_backend",
                            &["Landlock", "bwrap", "Off"],
                            &mut backend_idx,
                        ) {
                            state.config.security.sandbox.backend = match backend_idx {
                                1 => "bwrap",
                                2 => "off",
                                _ => "auto",
                            }
                            .to_string();
                            state.config.security.sandbox.enabled = backend_idx != 2;
                            state.save_config();
                            state.refresh_doctor();
                        }
                    },
                );
            }

            row_divider(ui, palette, 52.0);
            let mut scrub = state.config.security.sandbox.scrub_env_secrets;
            settings_row(
                ui,
                palette,
                Some((IconKind::Secrets, palette.amber)),
                lang.t("Scrub secrets from child env", "Очищать секреты из env"),
                lang.t(
                    "Strips API keys, Telegram bot tokens, and cloud secrets before spawning shell commands",
                    "Удаляет API-ключи, токены Telegram и облачные секреты перед запуском shell-команд",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut scrub) {
                        state.config.security.sandbox.scrub_env_secrets = scrub;
                        state.save_config();
                    }
                },
            );

            if cfg!(unix) {
                row_divider(ui, palette, 52.0);
                let mut ipc = state.config.api.ipc_enabled;
                let sock_path = state
                    .config
                    .api
                    .resolved_ipc_socket(&state.runtime.data_dir);
                let sock_sub = format!("unix://{} (0600)", sock_path.display());
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Terminal, palette.violet)),
                    lang.t(
                        "Native Unix socket IPC (tdesktop)",
                        "Нативный Unix-сокет IPC (tdesktop)",
                    ),
                    &sock_sub,
                    |ui| {
                        if settings_switch(ui, palette, &mut ipc) {
                            state.config.api.ipc_enabled = ipc;
                            state.save_config();
                            state.refresh_doctor();
                        }
                    },
                );
            }
        });

        // ─── CAPABILITIES CARD ───
        section_caption(
            ui,
            palette,
            lang.t("Capabilities", "Возможности на этом компьютере"),
        );
        settings_card(ui, palette, |ui| {
            let mut shell = state.config.tools.shell;
            settings_row(
                ui,
                palette,
                Some((IconKind::Terminal, palette.amber)),
                lang.t("Allow shell execution", "Разрешить выполнение shell-команд"),
                if cfg!(windows) {
                    lang.t(
                        "Runs `cmd /C` inside workspace with Win32 Job Object isolation (opt-in)",
                        "Выполняет `cmd /C` в workspace под Win32 Job Object (opt-in)",
                    )
                } else if cfg!(target_os = "macos") {
                    lang.t(
                        "Runs `sh -c` inside workspace with macOS Seatbelt kernel isolation (opt-in)",
                        "Выполняет `sh -c` в workspace под изоляцией ядра macOS Seatbelt (opt-in)",
                    )
                } else {
                    lang.t(
                        "Runs `sh -c` inside workspace with Landlock LSM kernel isolation (opt-in)",
                        "Выполняет `sh -c` в workspace под изоляцией ядра Landlock LSM (opt-in)",
                    )
                },
                |ui| {
                    if settings_switch(ui, palette, &mut shell) {
                        state.config.tools.shell = shell;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut files = state.config.tools.files;
            settings_row(
                ui,
                palette,
                Some((IconKind::Folder, palette.telegram)),
                lang.t("Workspace file access", "Доступ к файлам workspace"),
                lang.t(
                    "list_dir, read_file, write_file — strictly jailed inside workspace (symlink-safe)",
                    "list_dir, read_file, write_file — строго внутри workspace (защита от symlink)",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut files) {
                        state.config.tools.files = files;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut editing = state.config.tools.editing;
            settings_row(
                ui,
                palette,
                Some((IconKind::Sliders, palette.mint)),
                lang.t("File editing & search", "Редактирование и поиск файлов"),
                lang.t(
                    "edit_file, make_dir, move_file, delete_file, search_files",
                    "edit_file, make_dir, move_file, delete_file, search_files",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut editing) {
                        state.config.tools.editing = editing;
                        state.save_config();
                    }
                },
            );
            row_divider(ui, palette, 52.0);

            let mut private_urls = state.config.tools.allow_private_urls;
            settings_row(
                ui,
                palette,
                Some((IconKind::Shield, palette.rose)),
                lang.t("Allow private/localhost URLs", "Разрешить локальные/приватные URL"),
                lang.t(
                    "Off by default (SSRF protection blocks 127.0.0.1, 10.x, 192.168.x, metadata IPs)",
                    "По умолчанию выкл (защита SSRF блокирует 127.0.0.1, 10.x, 192.168.x)",
                ),
                |ui| {
                    if settings_switch(ui, palette, &mut private_urls) {
                        state.config.tools.allow_private_urls = private_urls;
                        state.save_config();
                    }
                },
            );
        });

        // ─── POLICY RULES CARD ───
        section_caption(
            ui,
            palette,
            lang.t("Security Policy Rules", "Правила безопасности"),
        );
        let mut remove_rule: Option<usize> = None;
        let mut changed_rule = false;
        settings_card(ui, palette, |ui| {
            for (i, rule) in state.config.security.rules.iter_mut().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 14.0);
                }
                let sub = rule
                    .arg_contains
                    .as_deref()
                    .map(|a| format!("arg contains `{a}`"))
                    .unwrap_or_else(|| lang.t("Any arguments", "Любые аргументы").to_string());
                let mut choice_idx = match rule.action.as_str() {
                    "allow" => 0,
                    "deny" => 2,
                    _ => 1,
                };
                settings_row(ui, palette, None, &rule.tool, &sub, |ui| {
                    if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true).clicked()
                    {
                        remove_rule = Some(i);
                    }
                    if segmented_control(
                        ui,
                        palette,
                        &format!("rule_act_{i}"),
                        &[
                            lang.t("Allow", "Разр."),
                            lang.t("Ask", "Спрос."),
                            lang.t("Deny", "Запр."),
                        ],
                        &mut choice_idx,
                    ) {
                        rule.action = match choice_idx {
                            0 => "allow",
                            2 => "deny",
                            _ => "ask",
                        }
                        .to_string();
                        changed_rule = true;
                    }
                });
            }

            if !state.config.security.rules.is_empty() {
                row_divider(ui, palette, 14.0);
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_rule_tool)
                                .hint_text(
                                    lang.t(
                                        "Tool glob (e.g. shell, mcp__*)",
                                        "Glob (shell, mcp__*)",
                                    ),
                                )
                                .desired_width(180.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_rule_arg)
                                .hint_text(
                                    lang.t(
                                        "Optional arg filter (e.g. rm -rf)",
                                        "Фильтр аргументов",
                                    ),
                                )
                                .desired_width(180.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        segmented_control(
                            ui,
                            palette,
                            "new_rule_action_seg",
                            &[
                                lang.t("Allow", "Разрешить"),
                                lang.t("Ask", "Спрашивать"),
                                lang.t("Deny", "Запретить"),
                            ],
                            &mut state.new_rule_action,
                        );
                        let can_add = !state.new_rule_tool.trim().is_empty();
                        if primary_button(ui, palette, lang.t("Add Rule", "Добавить"), can_add)
                            .clicked()
                        {
                            let act = match state.new_rule_action {
                                0 => "allow",
                                2 => "deny",
                                _ => "ask",
                            };
                            let arg = state.new_rule_arg.trim().to_string();
                            state.config.security.rules.push(PolicyRuleConfig {
                                tool: state.new_rule_tool.trim().to_string(),
                                arg_contains: (!arg.is_empty()).then_some(arg),
                                action: act.to_string(),
                            });
                            state.new_rule_tool.clear();
                            state.new_rule_arg.clear();
                            state.save_config();
                            state.show_toast(lang.t("Security rule added", "Правило добавлено"));
                        }
                    });
                });
        });
        if let Some(i) = remove_rule {
            state.config.security.rules.remove(i);
            state.save_config();
        } else if changed_rule {
            state.save_config();
        }
        section_note(
            ui,
            palette,
            lang.t(
                "Rules are evaluated top to bottom; the first matching rule wins.",
                "Правила проверяются сверху вниз — срабатывает первое совпадение.",
            ),
        );

        // ─── REMEMBERED ANSWERS (`always_allow_tools`) ───
        let remembered = state.runtime.policy.auto_approve_tools();
        if !remembered.is_empty() {
            section_caption(
                ui,
                palette,
                lang.t("Remembered answers", "Запомненные разрешения"),
            );
            settings_card(ui, palette, |ui| {
                for (i, tool) in remembered.iter().enumerate() {
                    if i > 0 {
                        row_divider(ui, palette, 52.0);
                    }
                    settings_row(
                        ui,
                        palette,
                        Some((IconKind::Check, palette.mint)),
                        tool,
                        lang.t("Always allowed", "Всегда разрешён"),
                        |ui| {
                            if secondary_button(ui, palette, lang.t("Forget", "Забыть"), true)
                                .clicked()
                            {
                                let _ = state.runtime.policy.revoke_always_allow(tool);
                            }
                        },
                    );
                }
            });
        }
    });
}
