use crate::icons::IconKind;
use crate::state::AppState;
use crate::theme::DictatorPalette;
use crate::widgets::{
    destructive_button, page_header, primary_button, row_divider, secondary_button,
    section_caption, section_note, segmented_control, settings_card, settings_page, settings_row,
    settings_switch,
};
use dictator_core::config::McpServerConfig;
use eframe::egui::{self, FontId, Vec2};
use std::collections::BTreeMap;

/// 1-to-1 reproduction of `plugins.loom`:
/// 3 tabs: MCP Servers (connected + one-click presets + custom add),
/// Sub-Agents (specialist profiles), and Skills (`SKILL.md` browser).
pub fn show(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;

    settings_page(ui, palette, |ui| {
        page_header(
            ui,
            palette,
            IconKind::Plugins,
            palette.violet,
            lang.t("Plugins", "Плагины"),
            lang.t(
                "Give the agent new abilities with MCP servers, specialist sub-agents, and SKILL.md workflows.",
                "Расширяйте возможности агента с помощью MCP-серверов, субагентов и навыков SKILL.md.",
            ),
        );

        let tabs = [
            "MCP Servers",
            lang.t("Sub-Agents", "Субагенты"),
            lang.t("Skills", "Навыки"),
        ];
        segmented_control(ui, palette, "plugins_tabs", &tabs, &mut state.plugins_tab);
        ui.add_space(10.0);

        ui.add(
            egui::TextEdit::singleline(&mut state.plugins_query)
                .hint_text(lang.t(
                    "Search servers, agents, and skills...",
                    "Поиск серверов, агентов и навыков...",
                ))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(10.0);

        match state.plugins_tab {
            0 => show_mcp(ui, state, palette),
            1 => show_agents(ui, state, palette),
            _ => show_skills(ui, state, palette),
        }
    });
}

fn show_mcp(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let query = state.plugins_query.trim().to_lowercase();

    settings_card(ui, palette, |ui| {
        let mut mcp_on = state.config.mcp.enabled;
        settings_row(
            ui,
            palette,
            Some((IconKind::Bolt, palette.violet)),
            lang.t("Enable MCP Client", "Включить MCP-клиент"),
            lang.t(
                "Connect local stdio MCP servers as `mcp__<server>__<tool>`",
                "Подключает локальные stdio MCP-серверы как `mcp__<server>__<tool>`",
            ),
            |ui| {
                if secondary_button(
                    ui,
                    palette,
                    if state.adding_mcp {
                        lang.t("Cancel", "Отмена")
                    } else {
                        lang.t("Add Your Own", "Добавить свой")
                    },
                    true,
                )
                .clicked()
                {
                    state.adding_mcp = !state.adding_mcp;
                }
                if settings_switch(ui, palette, &mut mcp_on) {
                    state.config.mcp.enabled = mcp_on;
                    state.save_config();
                }
            },
        );

        if state.adding_mcp {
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
                    ui.add(
                        egui::TextEdit::singleline(&mut state.mcp_name_draft)
                            .hint_text(lang.t("Server name (e.g. github)", "Имя сервера (например, github)"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut state.mcp_cmd_draft)
                            .hint_text(lang.t("Command (e.g. npx)", "Команда (например, npx)"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut state.mcp_args_draft)
                            .hint_text(lang.t(
                                "Arguments (space-separated, e.g. -y @modelcontextprotocol/server-filesystem .)",
                                "Аргументы через пробел",
                            ))
                            .desired_width(f32::INFINITY),
                    );
                    let can_add = !state.mcp_name_draft.trim().is_empty()
                        && !state.mcp_cmd_draft.trim().is_empty();
                    if primary_button(ui, palette, lang.t("Connect", "Подключить"), can_add)
                        .clicked()
                    {
                        let args: Vec<String> = state
                            .mcp_args_draft
                            .split_whitespace()
                            .map(ToOwned::to_owned)
                            .collect();
                        state.config.mcp.servers.push(McpServerConfig {
                            name: state.mcp_name_draft.trim().to_string(),
                            command: state.mcp_cmd_draft.trim().to_string(),
                            args,
                            env: BTreeMap::new(),
                            enabled: true,
                            timeout_secs: 30,
                        });
                        state.config.mcp.enabled = true;
                        state.mcp_name_draft.clear();
                        state.mcp_cmd_draft.clear();
                        state.mcp_args_draft.clear();
                        state.adding_mcp = false;
                        state.save_config();
                        state.show_toast(lang.t("MCP server added", "MCP-сервер добавлен"));
                    }
                });
        }
    });

    // Connected servers
    if !state.config.mcp.servers.is_empty() {
        section_caption(ui, palette, lang.t("Connected", "Подключённые"));
        let mut remove_idx: Option<usize> = None;
        let mut changed = false;
        settings_card(ui, palette, |ui| {
            for (idx, srv) in state.config.mcp.servers.iter_mut().enumerate() {
                if !query.is_empty() && !srv.name.to_lowercase().contains(&query) {
                    continue;
                }
                if idx > 0 {
                    row_divider(ui, palette, 52.0);
                }
                let cmd_desc = format!("{} {}", srv.command, srv.args.join(" "));
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Plugins, palette.violet)),
                    &srv.name,
                    &cmd_desc,
                    |ui| {
                        if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true)
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                        if settings_switch(ui, palette, &mut srv.enabled) {
                            changed = true;
                        }
                    },
                );
            }
        });
        if let Some(i) = remove_idx {
            state.config.mcp.servers.remove(i);
            state.save_config();
        } else if changed {
            state.save_config();
        }
    }

    // One-click Presets (like `onlinePresets` / `localPresets` in `plugins.loom`)
    section_caption(ui, palette, lang.t("Popular Presets", "Популярные пресеты"));
    let presets: &[(&str, &str, &str, &[&str])] = &[
        (
            "filesystem",
            "Filesystem MCP — structured file access",
            "npx",
            &["-y", "@modelcontextprotocol/server-filesystem", "."],
        ),
        (
            "github",
            "GitHub MCP — issues, PRs, code search",
            "npx",
            &["-y", "@modelcontextprotocol/server-github"],
        ),
        (
            "playwright",
            "Playwright MCP — headless browser automation",
            "npx",
            &["-y", "@playwright/mcp@latest"],
        ),
        (
            "fetch",
            "Fetch MCP — clean web content extraction",
            "uvx",
            &["mcp-server-fetch"],
        ),
    ];

    settings_card(ui, palette, |ui| {
        for (i, (name, desc, cmd, args)) in presets.iter().enumerate() {
            if !query.is_empty() && !name.contains(&query) && !desc.to_lowercase().contains(&query)
            {
                continue;
            }
            if i > 0 {
                row_divider(ui, palette, 52.0);
            }
            let installed = state.config.mcp.servers.iter().any(|s| s.name == *name);
            settings_row(
                ui,
                palette,
                Some((IconKind::Sparkles, palette.telegram)),
                name,
                desc,
                |ui| {
                    if installed {
                        ui.label(
                            egui::RichText::new(lang.t("Installed ✓", "Установлен ✓"))
                                .font(FontId::proportional(12.0))
                                .color(palette.mint),
                        );
                    } else if primary_button(ui, palette, lang.t("Connect", "Подключить"), true)
                        .clicked()
                    {
                        state.config.mcp.servers.push(McpServerConfig {
                            name: (*name).to_string(),
                            command: (*cmd).to_string(),
                            args: args.iter().map(|s| (*s).to_string()).collect(),
                            env: BTreeMap::new(),
                            enabled: true,
                            timeout_secs: 30,
                        });
                        state.config.mcp.enabled = true;
                        state.save_config();
                        state.show_toast(format!("Added MCP preset `{name}`"));
                    }
                },
            );
        }
    });
}

fn show_agents(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let agents = state.runtime.agents.list();

    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            Some((IconKind::Assistant, palette.violet)),
            lang.t("Specialist Sub-Agents", "Профили субагентов"),
            lang.t(
                "Delegate focused tasks via `agent_call` with custom system prompts",
                "Делегирование задач через `agent_call` со своими инструкциями",
            ),
            |ui| {
                let lbl = if state.adding_agent {
                    lang.t("Cancel", "Отмена")
                } else {
                    lang.t("New Agent", "Новый агент")
                };
                if primary_button(ui, palette, lbl, true).clicked() {
                    state.adding_agent = !state.adding_agent;
                }
            },
        );
        if state.adding_agent {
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
                    ui.add(
                        egui::TextEdit::singleline(&mut state.agent_name_draft)
                            .hint_text(lang.t("Name (e.g. reviewer)", "Имя (например, reviewer)"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut state.agent_desc_draft)
                            .hint_text(lang.t("Short description", "Краткое описание"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut state.agent_prompt_draft)
                            .hint_text(lang.t("System prompt...", "Системный промпт..."))
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    let ok = !state.agent_name_draft.trim().is_empty()
                        && !state.agent_prompt_draft.trim().is_empty();
                    if primary_button(ui, palette, lang.t("Save Agent", "Сохранить"), ok).clicked()
                    {
                        match state.runtime.agents.upsert(
                            &state.agent_name_draft,
                            &state.agent_desc_draft,
                            &state.agent_prompt_draft,
                            None,
                            None,
                            None,
                            Vec::new(),
                        ) {
                            Ok(_) => {
                                state.agent_name_draft.clear();
                                state.agent_desc_draft.clear();
                                state.agent_prompt_draft.clear();
                                state.adding_agent = false;
                                state.show_toast(lang.t("Sub-agent saved", "Субагент сохранён"));
                            }
                            Err(err) => state.show_toast(format!("{err:#}")),
                        }
                    }
                });
        }
    });

    if !agents.is_empty() {
        section_caption(ui, palette, lang.t("Saved Profiles", "Сохранённые профили"));
        settings_card(ui, palette, |ui| {
            for (i, a) in agents.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 52.0);
                }
                let sub = if a.description.is_empty() {
                    a.system_prompt.chars().take(90).collect::<String>()
                } else {
                    a.description.clone()
                };
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Sparkles, palette.mint)),
                    &a.name,
                    &sub,
                    |ui| {
                        if destructive_button(ui, palette, lang.t("Remove", "Удалить"), true)
                            .clicked()
                        {
                            let _ = state.runtime.agents.delete(&a.name);
                        }
                    },
                );
            }
        });
    }
}

fn show_skills(ui: &mut egui::Ui, state: &mut AppState, palette: &DictatorPalette) {
    let lang = state.lang;
    let skills = state.runtime.skills.list();
    let skills_dir = state.runtime.data_dir.join("skills");

    settings_card(ui, palette, |ui| {
        settings_row(
            ui,
            palette,
            Some((IconKind::Folder, palette.amber)),
            lang.t("Skills Directory", "Каталог навыков"),
            &skills_dir.display().to_string(),
            |ui| {
                if secondary_button(ui, palette, lang.t("Open Folder", "Открыть"), true).clicked()
                {
                    let _ = crate::platform::open_folder(&skills_dir);
                }
            },
        );
    });

    if skills.is_empty() {
        section_note(
            ui,
            palette,
            lang.t(
                "No SKILL.md files found yet. Drop `<name>/SKILL.md` into the skills folder to teach Dictator new workflows.",
                "Файлы SKILL.md пока не найдены. Добавьте `<имя>/SKILL.md` в папку навыков.",
            ),
        );
    } else {
        section_caption(ui, palette, lang.t("Discovered Skills", "Найденные навыки"));
        settings_card(ui, palette, |ui| {
            for (i, skill) in skills.iter().enumerate() {
                if i > 0 {
                    row_divider(ui, palette, 52.0);
                }
                let expanded = state.expanded_skill.as_deref() == Some(&skill.name);
                settings_row(
                    ui,
                    palette,
                    Some((IconKind::Sparkles, palette.violet)),
                    &skill.name,
                    &skill.description,
                    |ui| {
                        let lbl = if expanded {
                            lang.t("Hide", "Скрыть")
                        } else {
                            lang.t("Inspect", "Открыть")
                        };
                        if secondary_button(ui, palette, lbl, true).clicked() {
                            state.expanded_skill = if expanded {
                                None
                            } else {
                                Some(skill.name.clone())
                            };
                        }
                    },
                );
                if expanded {
                    row_divider(ui, palette, 52.0);
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 52,
                            right: 14,
                            top: 8,
                            bottom: 10,
                        })
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&skill.body)
                                        .font(FontId::monospace(11.5))
                                        .color(palette.secondary),
                                )
                                .wrap(),
                            );
                        });
                }
            }
        });
    }
}
