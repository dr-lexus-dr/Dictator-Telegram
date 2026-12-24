<p align="center">
  <img src="docs/assets/banner.svg" alt="Dictator for Linux & Windows — Rust Port of TelegramMessenger/Dictator" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/actions/workflows/rust-release.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/dr-lexus-dr/Dictator-Telegram/rust-release.yml?style=for-the-badge&label=CI%20%26%20Release" alt="CI Status" />
  </a>
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/releases">
    <img src="https://img.shields.io/github/v/release/dr-lexus-dr/Dictator-Telegram?style=for-the-badge&color=299EE8" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Rust-1.89%2B-orange?style=for-the-badge&logo=rust" alt="Rust 1.89+" />
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-111111?style=for-the-badge" alt="Linux & Windows" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-30D158?style=for-the-badge" alt="MIT License" />
  </a>
</p>

<h3 align="center">
  The native <strong>Rust</strong> <strong>Pocket Jarvis</strong> &amp; full port of <a href="https://github.com/TelegramMessenger/Dictator">TelegramMessenger/Dictator</a> for <strong>Linux &amp; Windows</strong>.<br/>
  Apple HIG Spring Physics &amp; Liquid Glass UI · <code>Ctrl+K</code> Command Palette · Two-Way Voice (Whisper + TTS) · Embedded AI Agent · Telegram Bot &amp; <code>tdesktop</code> IPC · MCP · XChaCha20 Vault.
</h3>

---

## Screenshots (Apple HIG Native Rust GUI on Linux & Windows)

<table>
  <tr>
    <td><img src="docs/assets/screenshot-home-dark.png" alt="Dictator Apple HIG Dark — Home & Pocket Jarvis" width="100%" /></td>
    <td><img src="docs/assets/screenshot-home-light.png" alt="Dictator Apple HIG Light — Home & Pocket Jarvis" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Home · Apple HIG Dark</b> (Momentum 3D Neural Orb, Pocket Jarvis Briefing, Setup Rail)</td>
    <td align="center"><b>Home · Apple HIG Light</b> (WCAG 4.5:1+ Palette &amp; Tactile Spring Controls)</td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-palette-dark.png" alt="Pocket Jarvis Liquid Glass Command Palette (Ctrl+K)" width="100%" /></td>
    <td><img src="docs/assets/screenshot-assistant-dark.png" alt="Pocket Jarvis AI Assistant with Tool Traces & TTS" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Pocket Jarvis · Liquid Glass Command Palette (<code>Ctrl+K</code>)</b> (Spotlight Actions + Inline Prompt)</td>
    <td align="center"><b>AI Assistant</b> (Live Tool Trace Cards, Markdown Code Copy, Clipboard &amp; Spoken Replies)</td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-dictation-dark.png" alt="Dictator Two-Way Voice: DotScope & TTS" width="100%" /></td>
    <td><img src="docs/assets/screenshot-computer-dark.png" alt="Dictator Computer Telemetry & Services" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Dictation &amp; Voice · 60fps DotScope + Floating HUD + TTS</b> (Offline OS Speech &amp; OpenAI Neural Voices)</td>
    <td align="center"><b>Computer · Live CPU/RAM/Disk, Console, Tasks &amp; Audit Journal</b></td>
  </tr>
</table>

> Want to integrate Dictator directly with **Telegram Desktop (`tdesktop`)** on Linux & Windows? See our local IPC bridge spec: **[`docs/tdesktop-ipc.md`](docs/tdesktop-ipc.md)** (`/v1/status`, `/v1/command`, `/v1/chat`).

---

## Why Dictator-Rust?

Telegram's official [Dictator](https://github.com/TelegramMessenger/Dictator) is an awesome local AI assistant — **but it is strictly macOS-only** (SwiftUI/AppKit + Apple Virtualization + Xcode 26).

**Dictator (Rust)** brings the entire experience — **1-to-1 monochrome desktop GUI, interactive neural orb, DotScope voice dictation, multi-provider LLM agent, Telegram remote control bot, MCP plugins, persistent memory, cron automations, and encrypted secrets vault** — natively to **Linux (X11 & Wayland)** and **Windows (10/11)** as fast, zero-runtime-dependency Rust binaries.

| Feature | Official Dictator (macOS) | Dictator Rust (Linux & Windows) |
| --- | :---: | :---: |
| **OS Support** | macOS 14+ only | **Linux (X11/Wayland) & Windows 10/11** |
| **Native Desktop GUI** | SwiftUI / Loom (Mono Dark & Light) | **1-to-1 Native Rust GUI (`dictator-gui`)** — exact Mono Dark/Light palette, 220px sidebar, sliding selection pill, draggable neural brain, 60fps DotScope |
| **Built-in AI Assistant Chat** | Inside Telegram macOS | **Native Desktop Chat + Telegram Bot + CLI + HTTP API** |
| **Voice Dictation + AI Cleanup** | AVFoundation + Whisper | **Cross-platform `cpal` mic capture + Whisper API / Local CLI + AI cleanup with digit-protection guard** |
| **LLM Providers** | OpenRouter / OpenAI / Anthropic / Local | **OpenAI, OpenAI Codex (Responses API + local `codex login` OAuth), OpenRouter, Anthropic, Ollama** |
| **Telegram Remote Control Bot** | Long polling + `/pair` + approvals | **Full Bot API long polling, `/pair <code>`, voice/media intake, inline Allow/Deny approvals** |
| **MCP Servers & Skills** | Stdio MCP + plugins | **Persistent stdio MCP client (`mcp__<server>__<tool>`), presets, `SKILL.md` skills, specialist sub-agents** |
| **Long-Term Memory & Tasks** | JSON + Recall | **Persistent `memory.json` + Ask Memory synthesis + `tasks.json` + Cron/Daily/Interval automations** |
| **Security & Secrets Vault** | Keychain + Policy Engine | **XChaCha20-Poly1305 Vault (`0600` key, AAD-bound) + `ask`/`auto`/`readonly` + glob rules + SSRF guard** |
| **Runtime Footprint** | Debian VM (4+ GB RAM) | **~15–40 MB RAM native Rust binaries (`dictator` & `dictator-gui`)** |

---

## Apple HIG Craft & Pocket Jarvis (`dictator-gui`)

Built following Apple Human Interface Guidelines & spring physics engineering, with bilingual **English / Русский** UI, **Dark / Light / Monochrome / Color** themes, and **Reduce Motion** accessibility:

- **Real Interruptible Spring Physics & Tactile Feedback** — Critically-damped spring solver (`motion.rs`) preserves live velocity across mid-flight target changes on switches, segmented tabs, sidebar selection capsule, and modal sheets; zero-latency pointer-down press compression (`0.965x`) on buttons; momentum-projected flick physics on the 3D neural orb.
- **Liquid Glass Floating Chrome** — Dimming scrim, soft elevation shadows, and 1px luminous top specular edge strictly on floating chrome (**`Ctrl+K` Command Palette**, **Interactive Floating DotScope Mini-HUD**, **Toast**, and **Sidebar Status Card**).
- **Spotlight Command Palette (`Ctrl+K`)** — Fuzzy-search every section and Pocket Jarvis action (*Morning Briefing*, *Ask About Clipboard*, *Start/Stop Dictation*, *Toggle Daemon*, *Toggle TTS*, *Toggle Dark/Light*, *Reduce Motion*) or type any question directly to ask Jarvis immediately. Plus `Ctrl+1..9` instant section shortcuts.
- **Home & Pocket Jarvis Command Center** — Momentum-driven 3D neural particle orb with synaptic links (flick for tips!), **Daily Briefing** card summarizing open tasks, automations, memories & CPU/RAM (AI-synthesized or instant offline fallback), Setup Journey rail, Status overview, and OS autostart.
- **Two-Way Voice (Dictation + Jarvis TTS)** — Live 60fps **DotScope** + interactive borderless **Floating Mini-HUD** (`Stop` / `Cancel`), `cpal` mic capture, Whisper API or local CLI (`whisper.cpp` / `faster-whisper`), AI cleanup with digit guard, AND **Jarvis Voice Output (TTS)** supporting zero-dependency offline OS speech (Windows SAPI / Linux `spd-say`/`espeak-ng`) or OpenAI neural `/audio/speech` played natively via `cpal`.
- **AI Assistant (Generative AI UX)** — Transparent live & attached **Tool Execution Trace** cards, Markdown code-block containers with 1-click **Copy**, per-reply **Copy / Speak / Retry** actions, **Ask Clipboard** context attach, Voice input, and interactive **Allow Once / Always Allow / Deny** approval cards.
- **Model, Computer, Plugins (MCP/Agents/Skills), Memory (Hybrid Semantic Recall), Telegram, System, Encrypted Secrets Vault, Updates & Diagnostics** — Full control over your entire local AI stack.

---

## Architecture

```mermaid
flowchart LR
  subgraph Interfaces["Interfaces (Linux & Windows)"]
    GUI["dictator-gui\n(Native Rust UI + DotScope)"]
    CLI["dictator CLI\n(ask / chat / run / daemon)"]
    TG["Telegram Bot\n(Long Polling + /pair + Inline Approvals)"]
    API["Local HTTP API\n(axum 127.0.0.1:8787)"]
  end

  subgraph Core["dictator-core (Shared Rust Engine)"]
    AGENT["Tool-Using Agent Loop\n(OpenAI / Codex / OpenRouter / Anthropic / Ollama)"]
    POLICY["Security Policy & Approver\n(ask / auto / readonly + glob rules)"]
    TOOLS["Workspace Tools & Web (SSRF Guard)\n+ Optional Shell"]
    MCP["MCP Stdio Client\n(mcp__server__tool)"]
    STT["Audio Capture (cpal) &\nTranscription (Whisper / Local)"]
    STORES["Stores: Memory · Tasks · Agents\nAutomations · Journal · XChaCha20 Vault"]
  end

  GUI --> AGENT
  CLI --> AGENT
  TG --> AGENT
  API --> AGENT
  AGENT --> POLICY
  POLICY --> TOOLS
  POLICY --> MCP
  AGENT --> STORES
  GUI --> STT
  TG --> STT
```

---

## Quick Start (30 Seconds)

### Download Prebuilt Release (Linux & Windows)

Download the latest archive from **[GitHub Releases](https://github.com/dr-lexus-dr/Dictator-Telegram/releases)**:
- **Linux (`x86_64`)**: `dictator-linux-x86_64.tar.gz` — contains `dictator-gui` + `dictator`
- **Windows (`x86_64`)**: `dictator-windows-x86_64.zip` — contains `dictator-gui.exe` + `dictator.exe`

#### Linux
```bash
tar -xzf dictator-linux-x86_64.tar.gz
cd dictator-linux-x86_64
chmod +x dictator dictator-gui

# Launch the native 1-to-1 desktop GUI:
./dictator-gui

# Or use the CLI / headless daemon:
./dictator init
export OPENAI_API_KEY="sk-..."
./dictator doctor
./dictator ask "Hello Dictator!"
```

#### Windows (PowerShell)
```powershell
Expand-Archive .\dictator-windows-x86_64.zip -DestinationPath .
cd .\dictator-windows-x86_64

# Launch the native 1-to-1 desktop GUI:
.\dictator-gui.exe

# Or use the CLI:
.\dictator.exe init
$env:OPENAI_API_KEY = "sk-..."
.\dictator.exe doctor
.\dictator.exe ask "Hello Dictator!"
```

### Build From Source

Requirements: **Rust 1.89+**. On Linux, install `pkg-config libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl-dev`.

```bash
git clone https://github.com/dr-lexus-dr/Dictator-Telegram.git
cd Dictator-Telegram/rust

# Build both native GUI and headless CLI/daemon:
cargo build --release --locked -p dictator -p dictator-gui

# Run GUI:
./target/release/dictator-gui

# Run CLI / Telegram Bot / Daemon:
./target/release/dictator daemon
```

---

## CLI Commands & Local HTTP API

| Command | Description |
| --- | --- |
| `dictator gui` | Launch `dictator-gui` native desktop application |
| `dictator init [--force]` | Create `config.toml`, data directory, and jailed workspace |
| `dictator doctor` | Offline diagnostic check of config, keys, workspace, and stores |
| `dictator ask <prompt>` | One-shot prompt (reads STDIN if empty) |
| `dictator chat [--session <name>]` | Interactive terminal REPL with persistent history |
| `dictator bot` | Start Telegram remote-control bot (`DICTATOR_TELEGRAM_BOT_TOKEN`) |
| `dictator serve` | Start local `axum` HTTP API (`127.0.0.1:8787`, optional Bearer auth) |
| `dictator scheduler` | Run cron / interval / daily automations loop |
| `dictator daemon` | Run HTTP API + Automation Scheduler + Telegram Bot together |

Full configuration template: [`rust/config.example.toml`](rust/config.example.toml).

---

## Security Model

- **Workspace Jailing:** File tools only accept relative paths and reject `..` traversal, absolute paths, and symlink escapes outside `<data>/workspace`.
- **Opt-In Shell:** Disabled by default (`tools.shell = false`) and gated by policy rules + interactive approval (GUI modal, CLI prompt, or Telegram inline buttons).
- **SSRF Protection:** `web_fetch` & `web_search` block loopback, RFC1918 private networks, link-local/cloud metadata IPs, and unsafe redirects by default.
- **Encrypted Secrets Vault:** Secrets are encrypted with **XChaCha20-Poly1305** using a random 24-byte nonce, secret name as AAD, and a 256-bit key stored with `0600` permissions.
- **Owner-Only Telegram Pairing:** Unpaired users are silently ignored; pairing requires a one-time expiring `/pair <code>` sent in a private chat.

See [SECURITY.md](SECURITY.md) for reporting vulnerabilities.

---

## Roadmap

- [x] `dictator-core` embedded Rust agent, 4 LLM providers, 30+ tools, MCP, Vault, Cron, Telegram Bot
- [x] `dictator-gui` 1-to-1 cross-platform native GUI for Linux & Windows (Mono Dark/Light, EN/RU, DotScope, Neural Orb)
- [x] Automated GitHub Actions CI & Releases for `linux-x86_64` and `windows-x86_64`
- [ ] System tray icon & global OS-wide push-to-talk hotkey (`global-hotkey` + `tray-icon`)
- [ ] Built-in `whisper-rs` offline ONNX/GGML speech recognition (zero external binaries)
- [ ] Local vector embeddings & Deep Memory semantic recall
- [ ] Linux `.AppImage` / `.deb` / Flatpak and Windows `.msi` / `winget` installers

---

## Contributing & License

Contributions, bug reports, MCP presets, and translations are warmly welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the **[MIT License](LICENSE)**. Inspired by [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator).

<p align="center">
  If Dictator saves you time on Linux or Windows, consider giving it a ⭐ on GitHub!
</p>
