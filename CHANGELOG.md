# Changelog

All notable changes to **Dictator (Rust — Linux, Windows & macOS)** are documented in this file.

## [1.2.0] - 2026-12-25

### Added
- **Native macOS (Apple Silicon `arm64`) Support & Seatbelt Kernel Sandbox**:
  - Added full **macOS Seatbelt (`sandbox-exec`)** default-deny kernel sandbox in `dictator-core/src/sandbox.rs` (`(deny default)` + read-only OS runtime paths + read-write `workspace` only — blocks `~/.ssh`, Telegram `tdata`, and outside writes with `EPERM`, irreversibly inherited by child processes).
  - Automated macOS Seatbelt breakout test (`macos_seatbelt_blocks_outside_tdata_and_ssh_while_allowing_workspace`) running live on `macos-14` CI.
  - Native macOS integrations: `say` offline TTS, `open` folder/URL launcher, `~/Library/LaunchAgents` autostart, menu bar tray (`NSStatusItem`), and Unix domain socket IPC (`0600`).
  - Automated macOS **`Dictator-1.2.0-arm64.dmg`** (`Dictator.app` bundle, ad-hoc signed for Apple Silicon) and `dictator-macos-arm64.tar.gz` built alongside Linux (`.deb`, `.AppImage`, `.tar.gz`) and Windows (`.msi`, `.zip`) in GitHub Actions!

## [1.1.0] - 2026-12-25

### Added
- **Zero-VM OS Kernel Sandbox (`dictator-core/src/sandbox.rs`)**:
  - **Linux Landlock LSM (`ABI::V5` best-effort)** applied in `Command::pre_exec` alongside `PR_SET_NO_NEW_PRIVS` and `RLIMIT_FSIZE` (256 MiB) — strictly confines agent `shell` processes to read-only OS runtime paths and read-write `workspace` only, blocking reads of `~/.ssh`, `TelegramDesktop/tdata`, and host writes outside `workspace` at the Linux kernel level (`EACCES`).
  - **Optional Linux `bubblewrap` (`bwrap`) backend** (`[security.sandbox].backend = "bwrap"`) adding isolated mount/PID/session (and optional `--unshare-net`) namespaces.
  - **Windows Win32 Job Object + UI Isolation** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, per-process memory cap, active process limit, and `JobObjectBasicUIRestrictions` blocking clipboard read/write, desktop switching, global atoms, system parameters, and exit-windows) ensuring atomic cleanup of the entire child process tree.
  - **Automatic Secret Env Scrubbing** (`scrub_sensitive_env`) strips LLM API keys, Telegram bot tokens, local API tokens, and cloud/Git credentials before spawning child commands in `shell` and `codex_exec`.
  - **Live Kernel Breakout Self-Test** (`run_sandbox_self_test`) + automated CI penetration tests (`linux_landlock_blocks_outside_tdata_and_ssh_while_allowing_workspace`) proving outside `tdata` and `.ssh` reads are kernel-blocked while workspace R/W succeeds.
- **Native Unix Domain Socket IPC for `tdesktop` (`dictator/src/api.rs`)**:
  - Automatically binds `$XDG_RUNTIME_DIR/dictator.sock` (mode `0600`, configurable via `[api].ipc_socket`) alongside loopback HTTP `127.0.0.1:8787`, serving `/health`, `/v1/status` (now including live `sandbox` & `ipc_socket` telemetry), `/v1/command` (including `/sandbox`), `/v1/chat`, `/v1/memory`, and `/v1/security`.
  - Automated E2E Unix domain socket test (`unix_socket_ipc_serves_health_and_status`).
- **GUI OS Kernel Sandbox Control Center (`dictator-gui/src/views/system.rs`)**:
  - Live kernel sandbox status card on **System**, Linux `Landlock` / `bwrap` / `Off` selector, secret env scrubbing toggle, native Unix IPC socket toggle, and 1-click **Run Self-Test** button showing live PASS/FAIL verification results & latency.
  - Updated `dictator doctor` CLI diagnostics and [`docs/tdesktop-ipc.md`](docs/tdesktop-ipc.md) security specification.

## [1.0.0] - 2026-12-25

### Added
- **System Tray Icon & OS-Wide Global Push-to-Talk Hotkey (`desktop.rs`)**:
  - Native OS System Tray via `tray-icon 0.29` (pure-Rust `ksni` StatusNotifierItem over D-Bus on Linux — zero GTK3 dependency — and native Win32 tray on Windows) with quick menu (*Show*, *Dictation*, *Command Palette*, *Daemon*, *Quit*).
  - Global OS-wide Push-to-Talk hotkey via `global-hotkey 0.11` supporting both **Tap** toggle and **Hold (PTT)** modes across curated presets (`Ctrl+Shift+Space`, `Alt+Space`, `Ctrl+Alt+D`, `Ctrl+Shift+D`, `F9`, `F8`) with live rebinding in **Dictation → Global Shortcut**.
- **Built-In Offline Speech Recognition (`whisper-rs` GGML, `offline_stt.rs`)**:
  - Embedded `whisper-rs 0.16` (`whisper.cpp` GGML) compiled directly into `dictator-core` — zero external binaries required!
  - Automatic 16 kHz mono `f32` WAV resampling (`decode_wav_to_16k_mono_f32`) and curated 1-click GGML Model Manager right inside **Dictation → Speech Recognition → Offline GGML** (`ggml-tiny.bin`, `ggml-base.bin`, `ggml-small.bin`, `ggml-large-v3-turbo-q5_0.bin`) with streaming progress bars.
- **Local Vector Embeddings & Deep Memory Semantic Recall (`embeddings.rs`, `memory.rs`, `agent.rs`)**:
  - Persistent 256-dimensional offline local dense vector index (`memory.vectors.json`) with bilingual English/Russian stemming, word bigrams, and subword hashing (plus optional `/embeddings` remote support).
  - Hybrid Reciprocal Rank Fusion (RRF) search (`MemoryStore::deep_recall`), live `% match` vector previews and Rebuild Index control in **Memory**, and automatic proactive Deep Memory injection into the agent's system prompt.
- **Native Installers & Packaging (`packaging/`)**:
  - Linux: automated Debian/Ubuntu `.deb` (`build-deb.sh`), portable `.AppImage` (`build-appimage.sh`), Freedesktop `.desktop` + SVG icon + AppStream metainfo + Flatpak manifest (`io.github.dr_lexus_dr.Dictator.yml`).
  - Windows: automated WiX v4 `.msi` installer (`dictator.wxs`, `build-msi.ps1` with Start Menu shortcut & PATH setup) + complete `winget` manifests (`packaging/windows/winget/`).
  - GitHub Releases now auto-publish `.tar.gz`, `.deb`, `.AppImage`, `.zip`, `.msi`, and `SHA256SUMS.txt`.
- **Bilingual Documentation**: Full Russian README ([`README.ru.md`](README.ru.md)) paired with English [`README.md`](README.md) with language switchers.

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
