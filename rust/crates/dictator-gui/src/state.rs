use crate::audio::AudioRecorder;
use crate::backend::{
    ApprovalDecision, BackendBridge, BackendEvent, PendingApproval, ToolTraceItem, ToolTraceState,
};
use crate::i18n::Lang;
use crate::icons::IconKind;
use crate::platform::{MetricsSampler, SystemMetrics};
use crate::theme::DictatorPalette;
use dictator_core::dictation::DictationHistoryStore;
use dictator_core::paths;
use dictator_core::session::SessionStore;
use dictator_core::telegram::PairingManager;
use dictator_core::{Config, Provider, Runtime};
use eframe::egui::{Color32, Vec2};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::oneshot;

/// 1-to-1 Section enum matching `Section.swift` (+ built-in `Assistant` chat for Linux & Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Home,
    Assistant,
    Dictation,
    Model,
    Computer,
    Plugins,
    Memory,
    Telegram,
    System,
    Secrets,
    Updates,
}

impl Section {
    pub const ALL: &'static [Section] = &[
        Section::Home,
        Section::Assistant,
        Section::Dictation,
        Section::Model,
        Section::Computer,
        Section::Plugins,
        Section::Memory,
        Section::Telegram,
        Section::System,
        Section::Secrets,
        Section::Updates,
    ];

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Self::Home => lang.t("Home", "Главная"),
            Self::Assistant => lang.t("AI Assistant", "AI-ассистент"),
            Self::Dictation => lang.t("Dictation", "Диктовка"),
            Self::Model => lang.t("Model", "Модель"),
            Self::Computer => lang.t("Computer", "Компьютер"),
            Self::Plugins => lang.t("Plugins", "Плагины"),
            Self::Memory => lang.t("Memory", "Память"),
            Self::Telegram => "Telegram",
            Self::System => crate::platform::platform_name(),
            Self::Secrets => lang.t("Secrets", "Секреты"),
            Self::Updates => lang.t("Updates", "Обновления"),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Home => IconKind::Home,
            Self::Assistant => IconKind::Assistant,
            Self::Dictation => IconKind::Waveform,
            Self::Model => IconKind::Cpu,
            Self::Computer => IconKind::Computer,
            Self::Plugins => IconKind::Plugins,
            Self::Memory => IconKind::Memory,
            Self::Telegram => IconKind::Telegram,
            Self::System => IconKind::System,
            Self::Secrets => IconKind::Secrets,
            Self::Updates => IconKind::Updates,
        }
    }

    pub fn accent_color(self, p: &DictatorPalette) -> Color32 {
        match self {
            Self::Home => p.telegram,
            Self::Assistant => p.violet,
            Self::Dictation => p.dictation,
            Self::Model => p.mint,
            Self::Computer => p.computer,
            Self::Plugins => p.violet,
            Self::Memory => p.memory,
            Self::Telegram => p.telegram,
            Self::System => p.secondary,
            Self::Secrets => p.amber,
            Self::Updates => p.telegram,
        }
    }

    pub fn groups(lang: Lang) -> Vec<(Option<&'static str>, Vec<Section>)> {
        vec![
            (None, vec![Self::Home, Self::Assistant, Self::Dictation]),
            (
                Some(lang.t("Agent", "Агент")),
                vec![Self::Model, Self::Computer, Self::Plugins, Self::Memory],
            ),
            (
                Some(lang.t("Permissions", "Разрешения")),
                vec![Self::Telegram, Self::System, Self::Secrets],
            ),
            (Some(lang.t("Other", "Другое")), vec![Self::Updates]),
        ]
    }
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub text: String,
    pub tools: Vec<ToolTraceItem>,
}

#[derive(Debug, Clone)]
pub struct SearchResultItem {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub section: Section,
    pub keywords: &'static str,
}

pub fn search_settings(query: &str, lang: Lang) -> Vec<SearchResultItem> {
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let catalog = vec![
        SearchResultItem {
            title: lang.t("Home", "Главная"),
            subtitle: lang.t("Overview, Briefing & Daemon", "Обзор, брифинг и запуск"),
            section: Section::Home,
            keywords:
                "home overview start stop daemon status theme dark light briefing reduce motion",
        },
        SearchResultItem {
            title: lang.t("AI Assistant Chat", "Чат с AI-ассистентом"),
            subtitle: lang.t(
                "Talk to Jarvis with tools, voice & clipboard",
                "Прямой диалог с Джарвисом: инструменты, голос и буфер",
            ),
            section: Section::Assistant,
            keywords: "chat assistant jarvis message prompt talk voice tts tool approval clipboard",
        },
        SearchResultItem {
            title: lang.t("Voice Dictation & Speech", "Голосовая диктовка и речь"),
            subtitle: lang.t(
                "Whisper, DotScope, TTS voice replies, vocabulary",
                "Whisper, DotScope, озвучка ответов TTS, словарь",
            ),
            section: Section::Dictation,
            keywords: "dictation voice speech whisper tts speak microphone hotkey audio transcribe",
        },
        SearchResultItem {
            title: lang.t("AI Model & Providers", "Модель AI и провайдеры"),
            subtitle: lang.t(
                "OpenAI, OpenAI Codex, OpenRouter, Anthropic, Ollama",
                "OpenAI, OpenAI Codex, OpenRouter, Anthropic, Ollama",
            ),
            section: Section::Model,
            keywords:
                "model llm gpt codex claude openai openrouter anthropic ollama api key internet speed",
        },
        SearchResultItem {
            title: lang.t("Computer & System Metrics", "Компьютер и ресурсы"),
            subtitle: lang.t(
                "CPU, RAM, Disk, Console, Tasks, Automations",
                "CPU, RAM, консоль, задачи, расписания",
            ),
            section: Section::Computer,
            keywords: "computer cpu ram disk console terminal tasks automations cron schedule",
        },
        SearchResultItem {
            title: lang.t("Activity Log & Audit Journal", "Журнал активности"),
            subtitle: lang.t("Computer → Activity", "Компьютер → Активность"),
            section: Section::Computer,
            keywords: "activity log journal audit history events export clear",
        },
        SearchResultItem {
            title: lang.t(
                "MCP Servers, Sub-Agents & Skills",
                "MCP-серверы, субагенты и навыки",
            ),
            subtitle: lang.t("Plugins & extensions", "Плагины и расширения"),
            section: Section::Plugins,
            keywords: "plugins mcp servers agents subagents skills extensions tools",
        },
        SearchResultItem {
            title: lang.t("Long-Term Memory", "Долговременная память"),
            subtitle: lang.t("Saved facts & Ask Memory", "Сохранённые факты и поиск"),
            section: Section::Memory,
            keywords: "memory remember forget facts recall knowledge",
        },
        SearchResultItem {
            title: lang.t("Telegram Remote Control Bot", "Telegram-бот"),
            subtitle: lang.t(
                "Token, pairing, permissions, blocked chats",
                "Токен, привязка, права, блокировки",
            ),
            section: Section::Telegram,
            keywords: "telegram bot botfather token pair permissions full access groups",
        },
        SearchResultItem {
            title: lang.t("System & Security Rules", "Система и правила безопасности"),
            subtitle: lang.t(
                "Shell, workspace, glob rules, remembered",
                "Shell, workspace, правила, разрешения",
            ),
            section: Section::System,
            keywords: "system linux windows shell files editing security rules policy sandbox",
        },
        SearchResultItem {
            title: lang.t("Encrypted Secrets Vault", "Хранилище секретов"),
            subtitle: lang.t(
                "XChaCha20-Poly1305 API keys & tokens",
                "Шифрованный vault XChaCha20-Poly1305",
            ),
            section: Section::Secrets,
            keywords: "secrets vault keychain password token key encrypt xchacha20",
        },
        SearchResultItem {
            title: lang.t("Updates & Diagnostics", "Обновления и диагностика"),
            subtitle: lang.t("Check releases & doctor", "Проверка версий и doctor"),
            section: Section::Updates,
            keywords: "updates version release github doctor diagnostics",
        },
    ];

    catalog
        .into_iter()
        .filter(|item| {
            let hay = format!("{} {} {}", item.title, item.subtitle, item.keywords).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

pub const TIPS_EN: &[(&str, &str)] = &[
    (
        "Press Ctrl+K anywhere for Pocket Jarvis",
        "Summon the Spotlight Command Palette to jump to any page, trigger a Morning Briefing, ask about your clipboard, or send a prompt instantly.",
    ),
    (
        "Flick the neural orb with momentum",
        "The 3D neural sphere tracks your drag velocity and coasts to a smooth stop — just like native Apple spring physics.",
    ),
    (
        "Two-way Voice: Dictation + Jarvis TTS",
        "Speak with Ctrl+Shift+Space (or the Voice button) and enable Voice Replies so Jarvis talks back using offline OS speech or OpenAI neural voices.",
    ),
    (
        "Zero-trust Secrets Vault",
        "Store API keys in Secrets — encrypted at rest with XChaCha20-Poly1305 (0600 key) and never leaked into chat history or logs.",
    ),
    (
        "Control from your phone via Telegram",
        "Paste a @BotFather token in Telegram, start Dictator, and send /pair <code> from your phone for remote voice + tool approvals.",
    ),
];

pub const TIPS_RU: &[(&str, &str)] = &[
    (
        "Нажмите Ctrl+K для палитры Джарвиса",
        "Откройте Spotlight Command Palette в любом месте: мгновенный переход по разделам, утренний брифинг, вопрос по буферу обмена или быстрый промпт.",
    ),
    (
        "Закрутите нейронную сферу с инерцией",
        "3D-сфера сохраняет импульс вашего жеста и плавно тормозит — по законам физики пружин Apple HIG.",
    ),
    (
        "Двусторонний голос: диктовка + ответы TTS",
        "Говорите через Ctrl+Shift+Space и включите голосовые ответы, чтобы Джарвис отвечал вслух через офлайн-синтез ОС или голоса OpenAI.",
    ),
    (
        "Шифрованный Vault секретов",
        "Храните ключи в разделе Секреты — они шифруются XChaCha20-Poly1305 (ключ 0600) и никогда не попадают в историю чата или логи.",
    ),
    (
        "Управление с телефона через Telegram",
        "Вставьте токен @BotFather в разделе Telegram, нажмите Запустить и отправьте /pair <код> — получите голосового AI-агента с кнопками подтверждения.",
    ),
];

pub struct AppState {
    pub config_path: PathBuf,
    pub config: Config,
    pub runtime: Arc<Runtime>,
    pub dictation_history: DictationHistoryStore,
    pub backend: BackendBridge,

    // Navigation, Motion & Theme
    pub section: Section,
    pub search_query: String,
    pub lang: Lang,
    pub brain_spin: Vec2,
    pub brain_velocity: Vec2,
    pub tip_visible: bool,
    pub tip_index: usize,
    pub show_hero_more: bool,

    // Pocket Jarvis Command Palette (Ctrl+K)
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub command_palette_index: usize,
    pub command_palette_just_opened: bool,

    // Pocket Jarvis Daily Briefing
    pub briefing_text: String,
    pub briefing_busy: bool,

    // Pocket Jarvis Voice Replies (TTS)
    pub tts_speaking: bool,

    // Toast
    pub toast: Option<(String, Instant)>,

    // Daemon live state
    pub daemon_running: bool,
    pub daemon_bot_running: bool,
    pub daemon_api_running: bool,
    pub daemon_scheduler_running: bool,
    pub daemon_last_error: Option<String>,

    // Assistant Chat
    pub chat_session: String,
    pub chat_sessions_list: Vec<String>,
    pub chat_input: String,
    pub chat_busy: bool,
    pub chat_progress: String,
    pub chat_messages: Vec<ChatMessage>,
    pub chat_live_tools: Vec<ToolTraceItem>,
    pub chat_last_user_prompt: Option<String>,
    pub pending_approval: Option<(PendingApproval, oneshot::Sender<ApprovalDecision>)>,

    // Dictation & Offline Whisper
    pub recorder: Option<AudioRecorder>,
    pub dictation_processing: bool,
    pub dictation_last_text: String,
    pub dictation_waveform: Vec<f32>,
    pub dictation_send_to_chat: bool,
    pub dictation_show_history: bool,
    pub dictation_more_options: bool,
    pub audio_devices: Vec<String>,
    pub whisper_downloading: Option<(String, f32)>, // (filename, 0..=1 progress)

    // System Tray & Global Hotkey status mirror
    pub global_hotkey_active: bool,
    pub global_hotkey_status: String,
    pub tray_active: bool,
    pub pending_hotkey_rebind: Option<String>,

    // Model Page forms
    pub expanded_provider: Option<Provider>,
    pub provider_key_draft: String,
    pub provider_url_draft: String,
    pub provider_check_status: Option<(bool, String)>,
    pub custom_model_draft: String,

    // Computer Page
    pub computer_tab: usize,
    pub metrics_sampler: MetricsSampler,
    pub metrics: SystemMetrics,
    pub last_metrics_at: Instant,
    pub vm_section_open: bool,
    pub console_open: bool,
    pub console_input: String,
    pub console_transcript: String,
    pub activity_filter: String,
    pub activity_problems_only: bool,
    pub new_task_title: String,
    pub new_task_priority: i64,
    pub new_auto_name: String,
    pub new_auto_prompt: String,
    pub new_auto_schedule: String,
    pub new_auto_kind: usize,

    // Plugins Page
    pub plugins_tab: usize,
    pub plugins_query: String,
    pub adding_mcp: bool,
    pub mcp_name_draft: String,
    pub mcp_cmd_draft: String,
    pub mcp_args_draft: String,
    pub adding_agent: bool,
    pub agent_name_draft: String,
    pub agent_desc_draft: String,
    pub agent_prompt_draft: String,
    pub expanded_skill: Option<String>,

    // Memory Page
    pub memory_tab: usize,
    pub memory_new_text: String,
    pub memory_new_tag_idx: usize,
    pub memory_question: String,
    pub memory_answer: String,

    // Telegram Page
    pub telegram_tab: usize,
    pub tg_token_draft: String,
    pub tg_block_chat_draft: String,

    // System Page
    pub new_rule_tool: String,
    pub new_rule_arg: String,
    pub new_rule_action: usize,
    pub sandbox_test_busy: bool,
    pub sandbox_test_result: Option<dictator_core::sandbox::SandboxSelfTestResult>,

    // Secrets Page
    pub secret_name_draft: String,
    pub secret_value_draft: String,

    // Updates Page
    pub updates_diag_open: bool,
    pub updates_status: String,
    pub doctor_output: String,
}

impl AppState {
    pub fn load(config_path: PathBuf) -> anyhow::Result<Self> {
        let config = Config::load_effective(&config_path)?;
        let runtime = Runtime::load(config.clone())?;
        let history_path = runtime.data_dir.join("dictation-history.json");
        let dictation_history =
            DictationHistoryStore::load(history_path, config.dictation.history_limit)?;
        let backend = BackendBridge::new()?;
        let lang = Lang::from_code(&config.ui.language);
        let custom_model_draft = config.model.clone();

        let mut sampler = MetricsSampler::new();
        let metrics = sampler.sample();
        let audio_devices = AudioRecorder::list_input_devices();

        let mut state = Self {
            config_path,
            config,
            runtime,
            dictation_history,
            backend,
            section: Section::Home,
            search_query: String::new(),
            lang,
            brain_spin: Vec2::ZERO,
            brain_velocity: Vec2::ZERO,
            tip_visible: false,
            tip_index: 0,
            show_hero_more: false,
            command_palette_open: false,
            command_palette_query: String::new(),
            command_palette_index: 0,
            command_palette_just_opened: false,
            briefing_text: String::new(),
            briefing_busy: false,
            tts_speaking: false,
            toast: None,
            daemon_running: false,
            daemon_bot_running: false,
            daemon_api_running: false,
            daemon_scheduler_running: false,
            daemon_last_error: None,
            chat_session: "gui:default".to_string(),
            chat_sessions_list: vec!["gui:default".to_string()],
            chat_input: String::new(),
            chat_busy: false,
            chat_progress: String::new(),
            chat_messages: Vec::new(),
            chat_live_tools: Vec::new(),
            chat_last_user_prompt: None,
            pending_approval: None,
            recorder: None,
            dictation_processing: false,
            dictation_last_text: String::new(),
            dictation_waveform: vec![0.0; 32],
            dictation_send_to_chat: false,
            dictation_show_history: true,
            dictation_more_options: false,
            audio_devices,
            whisper_downloading: None,
            global_hotkey_active: false,
            global_hotkey_status: "In-window shortcut".to_string(),
            tray_active: false,
            pending_hotkey_rebind: None,
            expanded_provider: None,
            provider_key_draft: String::new(),
            provider_url_draft: String::new(),
            provider_check_status: None,
            custom_model_draft,
            computer_tab: 0,
            metrics_sampler: sampler,
            metrics,
            last_metrics_at: Instant::now(),
            vm_section_open: false,
            console_open: false,
            console_input: String::new(),
            console_transcript: String::new(),
            activity_filter: String::new(),
            activity_problems_only: false,
            new_task_title: String::new(),
            new_task_priority: 3,
            new_auto_name: String::new(),
            new_auto_prompt: String::new(),
            new_auto_schedule: "3600".to_string(),
            new_auto_kind: 0,
            plugins_tab: 0,
            plugins_query: String::new(),
            adding_mcp: false,
            mcp_name_draft: String::new(),
            mcp_cmd_draft: String::new(),
            mcp_args_draft: String::new(),
            adding_agent: false,
            agent_name_draft: String::new(),
            agent_desc_draft: String::new(),
            agent_prompt_draft: String::new(),
            expanded_skill: None,
            memory_tab: 0,
            memory_new_text: String::new(),
            memory_new_tag_idx: 0,
            memory_question: String::new(),
            memory_answer: String::new(),
            telegram_tab: 0,
            tg_token_draft: String::new(),
            tg_block_chat_draft: String::new(),
            new_rule_tool: String::new(),
            new_rule_arg: String::new(),
            new_rule_action: 1,
            sandbox_test_busy: false,
            sandbox_test_result: None,
            secret_name_draft: String::new(),
            secret_value_draft: String::new(),
            updates_diag_open: false,
            updates_status: format!(
                "Dictator v{} ({})",
                env!("CARGO_PKG_VERSION"),
                crate::platform::platform_name()
            ),
            doctor_output: String::new(),
        };
        state.reload_chat_session();
        state.refresh_doctor();
        Ok(state)
    }

    pub fn palette(&self) -> DictatorPalette {
        let is_dark = self.config.ui.theme != "light";
        DictatorPalette::build(
            is_dark,
            self.config.ui.monochrome,
            self.config.ui.reduce_motion,
        )
    }

    pub fn open_command_palette(&mut self) {
        self.command_palette_open = true;
        self.command_palette_query.clear();
        self.command_palette_index = 0;
        self.command_palette_just_opened = true;
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn save_config(&mut self) {
        if let Err(err) = self.config.save(&self.config_path) {
            self.show_toast(format!("Failed to save config: {err:#}"));
            return;
        }
        if let Ok(rt) = Runtime::load(self.config.clone()) {
            self.runtime = rt;
        }
        self.backend.invalidate_shared_core();
    }

    pub fn has_model_ready(&self) -> bool {
        self.config.provider == Provider::Ollama
            || self.config.resolved_api_key().is_some()
            || (self.config.provider == Provider::Codex
                && dictator_core::llm::codex::is_codex_cli_available())
    }

    pub fn has_telegram_token(&self) -> bool {
        self.config.telegram.resolved_token().is_some()
    }

    pub fn pairing_info(&self) -> (Option<i64>, Option<String>) {
        if let Ok(pm) = PairingManager::load(
            paths::state_file(),
            self.config.telegram.owner_id,
            self.config.telegram.pairing_ttl_secs,
        ) {
            return (pm.owner_id(), pm.pairing_code().map(ToOwned::to_owned));
        }
        (self.config.telegram.owner_id, None)
    }

    pub fn speak_text(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.tts_speaking = true;
        self.backend.speak(self.config.clone(), text.to_string());
    }

    pub fn stop_speaking(&mut self) {
        self.backend.stop_speaking();
        self.tts_speaking = false;
    }

    pub fn submit_chat_prompt(&mut self, prompt: String) {
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() || self.chat_busy {
            return;
        }
        if !self.has_model_ready() {
            self.show_toast(self.lang.t(
                "Configure an AI provider key in Model first.",
                "Сначала настройте ключ AI-провайдера в разделе Модель.",
            ));
            self.section = Section::Model;
            return;
        }
        self.section = Section::Assistant;
        self.chat_last_user_prompt = Some(prompt.clone());
        self.chat_live_tools.clear();
        self.chat_messages.push(ChatMessage {
            role: "user".to_string(),
            text: prompt.clone(),
            tools: Vec::new(),
        });
        self.chat_busy = true;
        self.chat_progress = self.lang.t("Thinking…", "Думаю…").to_string();
        self.backend
            .send_chat(self.config.clone(), self.chat_session.clone(), prompt);
    }

    pub fn ask_about_clipboard(&mut self) {
        match crate::platform::read_from_clipboard() {
            Ok(clip) if !clip.trim().is_empty() => {
                let trimmed = clip.trim();
                let preview = if trimmed.chars().count() > 3500 {
                    format!("{}…", trimmed.chars().take(3500).collect::<String>())
                } else {
                    trimmed.to_string()
                };
                self.section = Section::Assistant;
                self.chat_input = format!(
                    "{}\n\n```\n{}\n```",
                    self.lang.t(
                        "Analyze and explain this clipboard snippet:",
                        "Проанализируй и объясни этот фрагмент из буфера обмена:",
                    ),
                    preview
                );
                self.show_toast(self.lang.t(
                    "Clipboard attached to prompt — press Send",
                    "Буфер обмена добавлен в запрос — нажмите Отправить",
                ));
            }
            _ => {
                self.show_toast(self.lang.t(
                    "Clipboard is empty or has no text",
                    "Буфер обмена пуст или не содержит текст",
                ));
            }
        }
    }

    pub fn trigger_briefing(&mut self) {
        if self.briefing_busy {
            return;
        }
        self.briefing_busy = true;
        let tasks: Vec<String> = self
            .runtime
            .tasks
            .list(None)
            .into_iter()
            .filter(|t| t.status != "done")
            .take(8)
            .map(|t| format!("[P{}] {}", t.priority, t.title))
            .collect();
        let automations: Vec<String> = self
            .runtime
            .automations
            .list()
            .into_iter()
            .filter(|a| a.enabled)
            .take(6)
            .map(|a| a.name)
            .collect();
        let memories: Vec<String> = self
            .runtime
            .memory
            .list(5)
            .into_iter()
            .map(|m| m.text)
            .collect();
        let sys_line = format!(
            "CPU {:.0}%, RAM {:.1}/{:.1} GB, Disk {:.0}%",
            self.metrics.cpu_percent,
            self.metrics.mem_used_gb,
            self.metrics.mem_total_gb,
            self.metrics.disk_fraction * 100.0
        );
        self.backend.generate_briefing(
            self.config.clone(),
            tasks,
            automations,
            memories,
            sys_line,
            self.lang == Lang::Ru,
        );
    }

    pub fn reload_chat_session(&mut self) {
        let sessions_path = self.runtime.data_dir.join("sessions.json");
        if let Ok(store) = SessionStore::load(sessions_path) {
            let mut ids: Vec<String> = store.list().into_iter().map(|s| s.id).collect();
            if !ids.contains(&self.chat_session) {
                ids.insert(0, self.chat_session.clone());
            }
            self.chat_sessions_list = ids;
            self.chat_messages = store
                .get(&self.chat_session)
                .map(|s| {
                    s.messages
                        .iter()
                        .filter_map(|m| match m {
                            dictator_core::llm::Message::User { content } => Some(ChatMessage {
                                role: "user".to_string(),
                                text: content.clone(),
                                tools: Vec::new(),
                            }),
                            dictator_core::llm::Message::Assistant {
                                content: Some(text),
                                ..
                            } if !text.trim().is_empty() => Some(ChatMessage {
                                role: "assistant".to_string(),
                                text: text.clone(),
                                tools: Vec::new(),
                            }),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
        }
    }

    pub fn start_recording(&mut self, send_to_chat: bool) {
        if self.recorder.is_some() || self.dictation_processing {
            return;
        }
        let pref = self.config.dictation.microphone.clone();
        match AudioRecorder::start(Some(&pref)) {
            Ok(rec) => {
                self.recorder = Some(rec);
                self.dictation_send_to_chat = send_to_chat;
                self.show_toast(self.lang.t("Listening… Speak now", "Слушаю… Говорите"));
            }
            Err(err) => {
                self.show_toast(format!("Microphone error: {err:#}"));
            }
        }
    }

    pub fn cancel_recording(&mut self) {
        if self.recorder.take().is_some() {
            self.show_toast(self.lang.t("Recording cancelled", "Запись отменена"));
        }
    }

    pub fn stop_recording_and_transcribe(&mut self) {
        let Some(rec) = self.recorder.take() else {
            return;
        };
        let wav_path = self
            .runtime
            .data_dir
            .join(format!("dictation-{}.wav", uuid::Uuid::new_v4().simple()));
        match rec.stop_and_write_wav(&wav_path) {
            Ok(duration_ms) => {
                self.dictation_processing = true;
                let send_to_chat = self.dictation_send_to_chat;
                self.backend.transcribe_wav(
                    self.config.clone(),
                    wav_path,
                    duration_ms,
                    send_to_chat,
                );
            }
            Err(err) => {
                self.show_toast(format!("Audio capture error: {err:#}"));
            }
        }
    }

    pub fn refresh_doctor(&mut self) {
        let mut lines = Vec::new();
        lines.push(format!(
            "Dictator v{} ({})",
            env!("CARGO_PKG_VERSION"),
            crate::platform::platform_name()
        ));
        lines.push(format!("Config: {}", self.config_path.display()));
        lines.push(format!("Data: {}", self.runtime.data_dir.display()));
        lines.push(format!(
            "Workspace: {}",
            self.runtime.workspace_dir.display()
        ));
        lines.push(format!(
            "Provider: {} / {}",
            self.config.provider.display_name(),
            self.config.model
        ));
        lines.push(format!(
            "API Key / Auth: {}",
            if self.config.provider == Provider::Ollama {
                "Not required (local Ollama)".to_string()
            } else if self.config.provider == Provider::Codex {
                if let Some(src) = self.config.api_key_source() {
                    format!("Responses API ({src})")
                } else if let Some(ver) = dictator_core::llm::codex::detect_codex_cli_version() {
                    let oauth = if dictator_core::llm::codex::has_codex_oauth_file() {
                        "ChatGPT OAuth detected"
                    } else {
                        "run `codex login`"
                    };
                    format!("Local Codex CLI ({ver}, {oauth})")
                } else {
                    "MISSING — enter OPENAI_API_KEY or install `@openai/codex`".to_string()
                }
            } else {
                self.config
                    .api_key_source()
                    .unwrap_or_else(|| "MISSING — configure in Model".to_string())
            }
        ));
        lines.push(format!(
            "Telegram Bot: {}",
            self.config
                .telegram
                .token_source()
                .unwrap_or_else(|| "Not configured".to_string())
        ));
        lines.push(format!(
            "Voice Output (TTS): {} (auto-speak: {}, voice: {})",
            self.config.ui.tts_provider, self.config.ui.voice_replies, self.config.ui.tts_voice
        ));
        let sandbox_probe = dictator_core::sandbox::probe_sandbox(&self.config.security.sandbox);
        lines.push(format!(
            "Security: mode={}, full_access={}, shell={}",
            self.runtime.policy.mode(),
            self.runtime.policy.full_access(),
            self.config.tools.shell
        ));
        lines.push(format!(
            "OS Sandbox: {} (supported: {}) — {}",
            sandbox_probe.backend, sandbox_probe.supported, sandbox_probe.detail
        ));
        if cfg!(unix) {
            lines.push(format!(
                "IPC Socket (tdesktop): {} ({})",
                if self.config.api.ipc_enabled {
                    "enabled"
                } else {
                    "disabled"
                },
                self.config
                    .api
                    .resolved_ipc_socket(&self.runtime.data_dir)
                    .display()
            ));
        }
        lines.push(format!(
            "Stores: {} memories, {} tasks, {} agents, {} automations, {} secrets, {} MCP servers",
            self.runtime.memory.list(500).len(),
            self.runtime.tasks.list(None).len(),
            self.runtime.agents.list().len(),
            self.runtime.automations.list().len(),
            self.runtime.secrets.list().len(),
            self.config.mcp.servers.len(),
        ));
        self.doctor_output = lines.join("\n");
    }

    pub fn tick(&mut self) {
        if self.last_metrics_at.elapsed().as_secs_f32() >= 2.0 {
            self.metrics = self.metrics_sampler.sample();
            self.last_metrics_at = Instant::now();
        }
        if let Some(rec) = &self.recorder {
            self.dictation_waveform = rec.waveform_levels();
        }
        if let Some((_, at)) = &self.toast {
            if at.elapsed().as_secs_f32() > 4.5 {
                self.toast = None;
            }
        }

        let events = self.backend.poll_events();
        for ev in events {
            match ev {
                BackendEvent::DaemonStarted {
                    bot_running,
                    api_running,
                    scheduler_running,
                } => {
                    self.daemon_running = true;
                    self.daemon_bot_running = bot_running;
                    self.daemon_api_running = api_running;
                    self.daemon_scheduler_running = scheduler_running;
                    self.daemon_last_error = None;
                    self.show_toast(
                        self.lang
                            .t("Dictator agent is running", "Агент Dictator запущен"),
                    );
                }
                BackendEvent::DaemonStopped { reason } => {
                    self.daemon_running = false;
                    self.daemon_bot_running = false;
                    self.daemon_api_running = false;
                    self.daemon_scheduler_running = false;
                    if let Some(err) = reason {
                        self.daemon_last_error = Some(err.clone());
                        self.show_toast(err);
                    }
                }
                BackendEvent::ChatProgress { session, status } => {
                    if session == self.chat_session {
                        self.chat_progress = status;
                    }
                }
                BackendEvent::ChatToolEvent { session, item } => {
                    if session == self.chat_session {
                        // Update existing running trace for same tool, or append new
                        if matches!(
                            item.state,
                            ToolTraceState::Succeeded | ToolTraceState::Failed
                        ) {
                            if let Some(existing) = self
                                .chat_live_tools
                                .iter_mut()
                                .rev()
                                .find(|t| t.tool == item.tool)
                            {
                                existing.state = item.state;
                                existing.output_preview = item.output_preview;
                            } else {
                                self.chat_live_tools.push(item);
                            }
                        } else if let Some(existing) =
                            self.chat_live_tools.iter_mut().rev().find(|t| {
                                t.tool == item.tool
                                    && matches!(
                                        t.state,
                                        ToolTraceState::Running | ToolTraceState::WaitingApproval
                                    )
                            })
                        {
                            existing.state = item.state;
                            if !item.output_preview.is_empty() {
                                existing.output_preview = item.output_preview;
                            }
                        } else {
                            self.chat_live_tools.push(item);
                        }
                    }
                }
                BackendEvent::ChatReply { session, answer } => {
                    self.chat_busy = false;
                    self.chat_progress.clear();
                    let finished_tools = std::mem::take(&mut self.chat_live_tools);
                    if session == self.chat_session {
                        let speak_answer = self.config.ui.voice_replies;
                        self.reload_chat_session();
                        // Attach rich tool traces to the final assistant reply we just loaded
                        if let Some(last) = self
                            .chat_messages
                            .iter_mut()
                            .rev()
                            .find(|m| m.role == "assistant")
                        {
                            last.tools = finished_tools;
                        } else {
                            self.chat_messages.push(ChatMessage {
                                role: "assistant".to_string(),
                                text: answer.clone(),
                                tools: finished_tools,
                            });
                        }
                        if speak_answer {
                            self.speak_text(&answer);
                        }
                    } else {
                        self.reload_chat_session();
                    }
                }
                BackendEvent::ChatError { session, error } => {
                    self.chat_busy = false;
                    self.chat_progress.clear();
                    let tools = std::mem::take(&mut self.chat_live_tools);
                    if session == self.chat_session {
                        self.chat_messages.push(ChatMessage {
                            role: "error".to_string(),
                            text: format!("Error: {error}"),
                            tools,
                        });
                    }
                    self.show_toast(error);
                }
                BackendEvent::ApprovalRequested {
                    approval,
                    responder,
                } => {
                    self.pending_approval = Some((approval, responder));
                }
                BackendEvent::DictationDone {
                    text,
                    raw_text,
                    duration_ms,
                    copied,
                    send_to_chat,
                } => {
                    self.dictation_processing = false;
                    self.dictation_last_text = text.clone();
                    let _ = self.dictation_history.add(
                        &text,
                        (raw_text != text).then_some(raw_text),
                        duration_ms,
                        Some(self.config.dictation.language.clone()),
                    );
                    if send_to_chat {
                        if !self.chat_input.is_empty() {
                            self.chat_input.push(' ');
                        }
                        self.chat_input.push_str(&text);
                        self.show_toast(
                            self.lang
                                .t("Transcribed into chat input", "Текст добавлен в чат"),
                        );
                    } else if copied {
                        self.show_toast(self.lang.t(
                            "Transcribed & copied to clipboard",
                            "Расшифровано и скопировано",
                        ));
                    } else {
                        self.show_toast(
                            self.lang
                                .t("Transcription complete", "Расшифровка завершена"),
                        );
                    }
                }
                BackendEvent::DictationError(err) => {
                    self.dictation_processing = false;
                    self.show_toast(format!("Dictation failed: {err}"));
                }
                BackendEvent::ConsoleOutput {
                    command,
                    output,
                    exit_ok,
                } => {
                    let marker = if exit_ok { "✓" } else { "✗" };
                    if !self.console_transcript.is_empty() {
                        self.console_transcript.push_str("\n\n");
                    }
                    self.console_transcript
                        .push_str(&format!("$ {command}  [{marker}]\n{}", output.trim_end()));
                }
                BackendEvent::ProviderCheckResult {
                    provider,
                    ok,
                    message,
                } => {
                    self.provider_check_status = Some((ok, message.clone()));
                    if ok {
                        self.config.provider = provider;
                        self.save_config();
                    }
                    self.show_toast(message);
                }
                BackendEvent::UpdateCheckResult { message } => {
                    self.updates_status = message.clone();
                    self.show_toast(message);
                }
                BackendEvent::MemoryAnswer(ans) => {
                    self.memory_answer = ans;
                }
                BackendEvent::BriefingReady(text) => {
                    self.briefing_busy = false;
                    self.briefing_text = text.clone();
                    if self.config.ui.voice_replies {
                        self.speak_text(&text);
                    }
                }
                BackendEvent::TtsFinished => {
                    self.tts_speaking = false;
                }
                BackendEvent::TtsError(err) => {
                    self.tts_speaking = false;
                    self.show_toast(err);
                }
                BackendEvent::WhisperModelProgress {
                    filename,
                    downloaded,
                    total,
                } => {
                    let frac = if total > 0 {
                        (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    self.whisper_downloading = Some((filename, frac));
                }
                BackendEvent::WhisperModelReady { filename } => {
                    self.whisper_downloading = None;
                    self.config.transcription.offline_model = filename.clone();
                    self.config.transcription.provider = "whisper_rs".to_string();
                    self.save_config();
                    self.show_toast(format!(
                        "{}: {filename}",
                        self.lang.t(
                            "Offline Whisper model ready",
                            "Офлайн-модель Whisper готова"
                        )
                    ));
                }
                BackendEvent::WhisperModelError { filename, error } => {
                    self.whisper_downloading = None;
                    self.show_toast(format!("Whisper download ({filename}) failed: {error}"));
                }
                BackendEvent::SandboxSelfTestDone(res) => {
                    self.sandbox_test_busy = false;
                    let toast = if res.passed {
                        format!("Sandbox self-test PASSED ({} ms)", res.elapsed_ms)
                    } else {
                        format!("Sandbox self-test FAILED: {}", res.summary)
                    };
                    self.sandbox_test_result = Some(res);
                    self.show_toast(toast);
                }
            }
        }
    }
}
