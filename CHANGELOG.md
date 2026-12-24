# Changelog

All notable changes to **Dictator (Rust — Linux & Windows)** are documented in this file.

## [0.6.0] - 2026-12-24

### Added
- **First-Class OpenAI Codex Support (`Provider::Codex`, `llm/codex.rs`)**:
  - **Dual-Mode Engine**:
    1. **Native OpenAI Responses API (`/v1/responses`)** when `OPENAI_API_KEY` is configured — supports `gpt-5.3-codex`, `gpt-5.2-codex`, `gpt-5.1-codex`, `gpt-5-codex`, `codex-mini-latest`, and full `function_call` / `function_call_output` tool loops.
    2. **Local OpenAI Codex CLI (`codex exec`)** when no API key is configured — works directly with your ChatGPT Plus / Pro OAuth login (`~/.codex/auth.json` via `codex login`) with zero extra API billing!
  - **Built-in `codex_exec` Tool (`tools.codex = true`)**: Delegate autonomous coding/refactoring tasks to local OpenAI Codex CLI right from **AI Assistant**, **Telegram Bot**, or **Automations** — gated under `ask` approval policy by default (`Allow Once` / `Always Allow` / `Deny`).
  - **Model GUI & `doctor` Diagnostics**: Live detection of local `codex` CLI version and `~/.codex/auth.json` OAuth state inside `dictator-gui` (`Model → OpenAI Codex → Check Connection`) and `dictator doctor`.

## [0.5.0] - 2026-12-24

### Added
- **Apple HIG Design System & Real Spring Physics (`motion.rs`, `theme.rs`, `widgets.rs`)**:
  - Interruptible critically-damped 1D spring solver preserving live velocity on switches, segmented controls, sidebar selection capsule, and modal sheets.
  - Zero-latency pointer-down press compression (`0.965x`) on buttons, thumb elongation on switches, and momentum-projected flick physics with synaptic links on the 3D neural orb.
  - Apple HIG Dark (`#000000` / `#1C1C1E` / `#2C2C2E`) and Light (`#F2F2F7` / `#FFFFFF`) palettes meeting WCAG AA 4.5:1+ contrast, plus Liquid Glass floating chrome with dimming scrim and 1px top specular highlight.
  - Full **Reduce Motion** accessibility toggle (`ui.reduce_motion`) and keyboard-first shortcuts (`Ctrl+K`, `Ctrl+1..9`, `Ctrl+Shift+Space`, `Esc`).
- **Pocket Jarvis Command Palette (`Ctrl+K`)**: Spotlight-style Liquid Glass floating command center with instant search across all sections, quick actions (Morning Briefing, Ask Clipboard, Voice Dictation, Daemon, TTS, Theme, Workspace), and direct inline **"Ask Jarvis"** prompt execution.
- **Two-Way Voice Output / TTS (`tts.rs`)**: Zero-extra-dependency cross-platform speech synthesis supporting offline OS voices (Windows `System.Speech` / Linux `spd-say`, `espeak-ng`, `espeak`) and OpenAI neural `/audio/speech` WAV playback directly through `cpal` + `hound`, with automatic markdown stripping and instant cancellation.
- **Pocket Jarvis Command Center & Daily Briefing (`views/home.rs`)**: Live telemetry summary and one-click executive briefing (AI-powered with instant offline structured fallback) + Read Aloud / Copy.
- **Apple HIG Generative AI Assistant (`views/assistant.rs`)**: Live & attached **Tool Execution Trace** pills, Markdown fenced code-block cards with 1-click Copy, per-reply **Copy / Speak / Retry** actions, and 1-click **Ask Clipboard** context attachment.
- **Interactive Floating DotScope Mini-HUD**: Upgraded with Liquid Glass chrome and direct **Stop & Transcribe** / **Cancel** controls right on the floating pill.

## [0.4.0] - 2026-12-24

### Added
- **Floating Borderless Always-On-Top `DotScope` Mini-HUD** (`dictator-gui`) while recording or transcribing audio.
- **Offline Hybrid Semantic Memory Recall** (`MemoryStore::recall_semantic`) combining token matching + character trigram cosine similarity across English & Russian morphology with zero external embedding APIs.
- **Telegram Desktop (`tdesktop`) Local IPC Bridge** endpoints (`GET /v1/status`, `POST /v1/command`) + technical specification in [`docs/tdesktop-ipc.md`](docs/tdesktop-ipc.md).
- Real live PNG screenshot gallery in `README.md` (`Home Dark`, `Home Light`, `Dictation DotScope`, `Computer Telemetry`) + `--theme` / `--screenshot` CLI flags in `dictator-gui`.

## [0.3.0] - 2026-12-24

### Added
- **Native 1-to-1 Desktop GUI (`dictator-gui`)** for Linux (X11 & Wayland) and Windows (10/11):
  - Exact Dictator Monochrome Light & Dark themes (plus Color Accent toggle) and bilingual **English / Русский** UI.
  - 220px Sidebar with live settings search, animated sliding selection pill, and pulsing bottom Status Card.
  - **Home**: Draggable 3D neural particle orb with interactive tip cycle, Setup Journey rail, Status overview, OS autostart.
  - **AI Assistant**: Native desktop chat with multi-session support, voice input, live tool progress, and interactive **Allow Once / Always Allow / Deny** approval modal.
  - **Dictation**: Live 60fps **DotScope** audio visualizer, real cross-platform microphone capture (`cpal` + `hound`), Whisper API & local CLI transcription, AI cleanup with digit-preservation guardrail, custom vocabulary, and persistent dictation history.
  - **Model**: Inline provider setup (OpenAI, OpenRouter, Anthropic, Ollama) with live connection checks, model presets, and behavior toggles.
  - **Computer**: Live CPU/RAM/Disk telemetry (`sysinfo`), Runtime & Storage steppers, Take Over workspace console, Background Services, Tasks & Automations CRUD, and filterable Activity audit log.
  - **Plugins**: One-click MCP Server presets + custom stdio MCP builder, Sub-Agents CRUD, and `SKILL.md` inspector.
  - **Memory, Telegram, System (Linux/Windows), Secrets (XChaCha20 Vault), Updates & Diagnostics**.
- `dictator gui` CLI subcommand to launch the desktop app.
- `Config::save()`, `DictationHistoryStore`, `DictationConfig`, `UiConfig`, and `Journal::clear/export_pretty` in `dictator-core`.
- GitHub Actions CI & Release pipeline building both `dictator` and `dictator-gui` for `ubuntu-latest` and `windows-latest`.

## [0.2.0] - 2026-12-24

### Added
- Cross-platform Rust core (`dictator-core`) and CLI/Bot/HTTP API/Scheduler binary (`dictator`) for Linux and Windows.
- OpenAI, OpenRouter, Anthropic, and Ollama LLM providers, workspace file tools, SSRF-protected web tools, encrypted XChaCha20-Poly1305 secrets vault, MCP stdio client, and Telegram Bot long polling with `/pair` and inline approvals.
