<p align="center">
  <img src="docs/assets/banner.svg" alt="Dictator for Linux & Windows — Native Rust Pocket Jarvis" width="100%" />
</p>

<p align="center">
  <b>English</b> &nbsp;|&nbsp; <a href="README.ru.md"><b>Русский</b></a>
</p>

<p align="center">
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/actions/workflows/rust-release.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/dr-lexus-dr/Dictator-Telegram/rust-release.yml?style=for-the-badge&label=CI%20%26%20Release" alt="CI Status" />
  </a>
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/releases">
    <img src="https://img.shields.io/github/v/release/dr-lexus-dr/Dictator-Telegram?style=for-the-badge&color=0A84FF" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Rust-1.92%2B-orange?style=for-the-badge&logo=rust" alt="Rust 1.92+" />
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-111111?style=for-the-badge" alt="Linux, Windows & macOS" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-30D158?style=for-the-badge" alt="MIT License" />
  </a>
</p>

<h3 align="center">
  The complete native <strong>Rust Pocket Jarvis</strong> &amp; cross-platform port of <a href="https://github.com/TelegramMessenger/Dictator">TelegramMessenger/Dictator</a> for <strong>Linux &amp; Windows</strong>.<br/>
  Zero-VM OS Kernel Sandbox (Linux Landlock LSM / <code>bwrap</code> &amp; Win32 Job Objects) · Native Unix Socket IPC for <code>tdesktop</code> · Apple HIG Spring-Physics GUI · <code>Ctrl+K</code> Liquid Glass Command Palette · Offline <code>whisper-rs</code> GGML STT + Two-Way TTS · System Tray &amp; Global PTT · Deep Memory Vector Search · OpenAI Codex · MCP · XChaCha20 Vault.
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
    <td><img src="docs/assets/screenshot-dictation-dark.png" alt="Dictator Two-Way Voice: Offline whisper-rs GGML, DotScope & TTS" width="100%" /></td>
    <td><img src="docs/assets/screenshot-computer-dark.png" alt="Dictator Computer Telemetry & Services" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Dictation &amp; Voice · Offline <code>whisper-rs</code> GGML + 60fps DotScope + Global PTT + TTS</b></td>
    <td align="center"><b>Computer · Live CPU/RAM/Disk, Console, Tasks &amp; Audit Journal</b></td>
  </tr>
</table>

> Want to integrate Dictator directly with **Telegram Desktop (`tdesktop`)** on Linux & Windows? See our local IPC bridge spec: **[`docs/tdesktop-ipc.md`](docs/tdesktop-ipc.md)** (`/v1/status`, `/v1/command`, `/v1/chat`).

---

## Why Dictator (Rust)?

Telegram's official [Dictator](https://github.com/TelegramMessenger/Dictator) is an inspiring local AI assistant — **but it is strictly macOS-only** (SwiftUI/AppKit + Apple Virtualization + 4+ GB Debian VM).

**Dictator (Rust)** brings the full Pocket Jarvis experience natively to **Linux (X11 & Wayland)** and **Windows (10/11)** as fast, compact Rust binaries with **native `.deb`, `.AppImage`, Flatpak, `.msi`, and `winget` installers** — no virtual machine required.

| Feature | Official Dictator (macOS) | Dictator Rust `v1.2` (Linux, Windows & macOS) |
| --- | :---: | :---: |
| **OS Support** | macOS 14+ only (4 GB VM) | **Linux (X11 & Wayland), Windows 10/11 & macOS Apple Silicon (`.dmg`, zero-VM)** |
| **Native Desktop GUI** | SwiftUI / Loom | **Apple HIG Spring-Physics Native Rust GUI (`dictator-gui`)** — WCAG 4.5:1+ Dark/Light/Mono themes, Liquid Glass `Ctrl+K` Command Palette, momentum 3D neural orb, Reduce Motion |
| **System Tray & Global Push-to-Talk** | macOS Menu Bar | **OS System Tray (`tray-icon` pure-Rust `ksni` D-Bus on Linux, Win32 on Windows) + Global OS-Wide Hotkey (`global-hotkey`, Tap & Hold PTT)** |
| **Offline Speech Recognition** | Apple Speech / Whisper | **Built-in `whisper-rs` (GGML, zero external binaries) + 1-click GGML Model Downloader (`tiny`/`base`/`small`/`large-v3-turbo`) + Whisper API + Local CLI** |
| **Two-Way Voice (TTS)** | — | **Offline OS Speech (Windows SAPI / Linux `spd-say` / `espeak-ng`) + OpenAI Neural `/audio/speech` played via `cpal`** |
| **LLM Providers** | OpenRouter / OpenAI / Anthropic / Local | **OpenAI, OpenAI Codex (Responses API + local `codex login` ChatGPT OAuth), OpenRouter, Anthropic, Ollama** |
| **Deep Memory Semantic Search** | JSON + Recall | **Persistent 256-dim Local Dense Vector Index + Bilingual EN/RU Stemming + Hybrid RRF Recall + Proactive Agent Memory Injection** |
| **Telegram Remote Control Bot** | Long polling + `/pair` + approvals | **Full Bot API long polling, `/pair <code>`, voice/media intake, inline Allow/Deny approvals** |
| **MCP, Skills & Autonomous Coding** | Stdio MCP + plugins | **Persistent stdio MCP (`mcp__server__tool`), `SKILL.md` skills, specialist sub-agents, built-in `codex_exec` tool** |
| **Security, OS Sandbox & Vault** | macOS VM + Keychain + Policy Engine | **Zero-VM OS Kernel Sandbox (Linux Landlock LSM / `bwrap`, macOS Seatbelt `sandbox-exec`, Windows Win32 Job Object + UI Isolation, secret env scrubbing, live Self-Test) + XChaCha20-Poly1305 Vault (`0600`) + `ask`/`auto`/`readonly` + SSRF guard** |
| **Local IPC (`tdesktop`)** | Unix socket `agent.sock` | **Native Unix domain socket (`$XDG_RUNTIME_DIR/dictator.sock`, `0600`) + Loopback HTTP JSON (`127.0.0.1:8787`)** |
| **Installers & Distribution** | `.dmg` | **`.deb`, `.AppImage`, Flatpak manifest, `.msi` installer, `winget` manifests, portable `.tar.gz` / `.zip`** |
| **Runtime Footprint** | Debian VM (4+ GB RAM) | **~20–50 MB RAM native Rust binaries (`dictator` & `dictator-gui`)** |

---

## Install (30 Seconds)

Download the latest release from **[GitHub Releases](https://github.com/dr-lexus-dr/Dictator-Telegram/releases)** (every release includes verified `SHA256SUMS.txt`):

### Linux
- **Debian / Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./dictator_1.2.0_amd64.deb
  dictator-gui
  ```
- **Universal Portable (`.AppImage`):**
  ```bash
  chmod +x Dictator-1.2.0-x86_64.AppImage
  ./Dictator-1.2.0-x86_64.AppImage
  ```
- **Tarball (`.tar.gz`):**
  ```bash
  tar -xzf dictator-linux-x86_64.tar.gz && cd dictator-linux-x86_64
  ./dictator-gui   # or ./dictator doctor
  ```
- **Flatpak (from manifest):**
  ```bash
  flatpak-builder --user --install --force-clean build-dir packaging/linux/io.github.dr_lexus_dr.Dictator.yml
  ```

### Windows (10 / 11)
- **Windows Installer (`.msi`) — Recommended:**
  Double-click **`Dictator-1.2.0-x86_64.msi`** (installs `dictator-gui.exe` + `dictator.exe`, adds `dictator` to your `PATH`, and creates a Start Menu shortcut).
- **Windows Package Manager (`winget`):**
  Manifests are included in [`packaging/windows/winget/`](packaging/windows/winget/).
- **Portable Archive (`.zip`):**
  Extract `dictator-windows-x86_64.zip` and launch `dictator-gui.exe`.

### macOS (Apple Silicon `arm64`)
- **macOS Disk Image (`.dmg`) — Zero-VM Native App:**
  Open **`Dictator-1.2.0-arm64.dmg`** and drag `Dictator.app` to Applications (or extract `dictator-macos-arm64.tar.gz`). Runs natively with XNU Seatbelt kernel sandboxing (`sandbox-exec`) and `$XDG_RUNTIME_DIR` / data-dir Unix socket IPC.

### Build From Source
Requirements: **Rust 1.92+**, **CMake**, **Clang/LLVM** (`libclang-dev` on Linux, LLVM on Windows for embedded `whisper-rs`).
On Linux: `sudo apt install cmake libclang-dev pkg-config libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl-dev`

```bash
git clone https://github.com/dr-lexus-dr/Dictator-Telegram.git
cd Dictator-Telegram/rust
cargo build --release --locked -p dictator -p dictator-gui
./target/release/dictator-gui
```

---

## Key Pocket Jarvis Capabilities

### 1. Apple HIG Craft & Spotlight Command Palette (`Ctrl+K`)
- **Real Interruptible Spring Physics** (`motion.rs`): critically-damped springs preserve live velocity across mid-flight target changes on switches, tabs, sidebar capsule, and sheets; instant pointer-down press compression (`0.965x`); momentum-projected 3D neural orb; full **Reduce Motion** accessibility toggle.
- **Liquid Glass Floating Chrome**: dimming scrim, soft shadows, and 1px luminous top specular edge strictly on floating controls (**Command Palette**, **Floating DotScope Mini-HUD**, **Toast**, **Status Card**).
- **Keyboard-First Workflow**: `Ctrl+K` Command Palette (fuzzy jump, Morning Briefing, Ask Clipboard, inline "Ask Jarvis"), `Ctrl+1..9` section jump, and **OS-wide global push-to-talk hotkey** (`Ctrl+Shift+Space`, `Alt+Space`, `Ctrl+Alt+D`, `F9`).

### 2. Offline Speech Recognition (`whisper-rs` GGML) & Two-Way Voice (TTS)
- **Zero External Binaries**: `whisper-rs` (`whisper.cpp` GGML) is compiled directly into Dictator! Download `Whisper Tiny (75 MB)`, `Base (142 MB)`, `Small (466 MB)`, or `Large v3 Turbo Q5 (574 MB)` in 1 click inside **Dictation → Speech Recognition → Offline GGML**.
- **Interactive Floating DotScope Mini-HUD**: borderless always-on-top Liquid Glass pill with 60fps reactive dot-matrix waveform and direct `■ Stop` / `× Cancel` buttons.
- **Jarvis Voice Output (TTS)**: auto-speak assistant replies & Daily Briefings via zero-dependency offline OS speech (Windows SAPI / Linux `spd-say`/`espeak-ng`) or OpenAI neural `/audio/speech` played natively through `cpal`.

### 3. OpenAI Codex Integration (Responses API + Local `codex login`)
- Select **OpenAI Codex** in **Model**:
  - With `OPENAI_API_KEY`: speaks OpenAI's native **`/v1/responses`** API (`gpt-5.3-codex`, `gpt-5.2-codex`, `gpt-5.1-codex`, `codex-mini-latest`) with full tool-calling loops.
  - Without an API key: seamlessly uses your local **`codex` CLI** (`npm i -g @openai/codex && codex login` with ChatGPT Plus/Pro OAuth)!
- Built-in **`codex_exec`** tool lets Jarvis delegate autonomous coding tasks inside your workspace (protected by `ask` approval policy).

### 4. Deep Memory (256-dim Local Vector Embeddings + Hybrid RRF)
- Every saved fact is automatically embedded into a local **256-dimensional dense vector index** (`memory.vectors.json`) using bilingual English/Russian stemming + subword projections (100% offline, zero API calls).
- **Hybrid Reciprocal Rank Fusion (RRF)** combines vector cosine similarity + lexical stem overlap, powers live `% match` previews in **Memory → Ask Memory**, and proactively injects relevant memories into the agent's system prompt.

---

## Architecture

```mermaid
flowchart LR
  subgraph Interfaces["Interfaces (Linux & Windows)"]
    GUI["dictator-gui\n(Apple HIG UI · Tray · Global PTT · Ctrl+K)"]
    CLI["dictator CLI\n(ask / chat / daemon / doctor)"]
    TG["Telegram Bot\n(Long Polling + /pair + Inline Approvals)"]
    API["Local HTTP API & tdesktop IPC\n(axum 127.0.0.1:8787)"]
  end

  subgraph Core["dictator-core (Shared Rust Engine)"]
    AGENT["Tool-Using Agent Loop\n(OpenAI / Codex / OpenRouter / Anthropic / Ollama)"]
    POLICY["Security Policy & Approver\n(ask / auto / readonly + glob rules)"]
    TOOLS["Workspace Tools · codex_exec · Web (SSRF Guard)\n+ Optional Shell"]
    MCP["MCP Stdio Client\n(mcp__server__tool)"]
    STT["Embedded Offline whisper-rs (GGML)\n+ Whisper API + Local CLI + TTS"]
    MEMORY["Deep Memory (256-dim Local Vector Index)\nTasks · Agents · Automations · XChaCha20 Vault"]
  end

  GUI --> AGENT
  CLI --> AGENT
  TG --> AGENT
  API --> AGENT
  AGENT --> POLICY
  POLICY --> TOOLS
  POLICY --> MCP
  AGENT --> MEMORY
  GUI --> STT
  TG --> STT
```

---

## CLI Commands & Local HTTP API

| Command | Description |
| --- | --- |
| `dictator gui` | Launch `dictator-gui` native desktop application |
| `dictator init [--force]` | Create `config.toml`, data directory, and jailed workspace |
| `dictator doctor` | Offline diagnostic check of config, keys, Codex CLI, workspace, and stores |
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
- **Opt-In Shell & Approval Gates:** Shell is disabled by default (`tools.shell = false`); risky tools (`shell`, `codex_exec`, `secret_*`, `mcp__*`) require interactive approval (GUI card, CLI prompt, or Telegram inline buttons).
- **SSRF Protection:** `web_fetch` & `web_search` block loopback, RFC1918 private networks, link-local/cloud metadata IPs, and unsafe redirects by default.
- **Encrypted Secrets Vault:** Secrets are encrypted with **XChaCha20-Poly1305** using a random 24-byte nonce, secret name as AAD, and a 256-bit key stored with `0600` permissions.
- **Owner-Only Telegram Pairing:** Unpaired users are silently ignored; pairing requires a one-time expiring `/pair <code>` sent in a private chat.

See [SECURITY.md](SECURITY.md) for reporting vulnerabilities.

---

## Roadmap

- [x] `dictator-core` embedded Rust agent, 5 LLM providers (OpenAI, OpenAI Codex, OpenRouter, Anthropic, Ollama), 30+ tools, MCP, Vault, Cron, Telegram Bot
- [x] `dictator-gui` Apple HIG cross-platform native GUI for Linux & Windows (Spring physics, Liquid Glass `Ctrl+K`, Mono Dark/Light, EN/RU, DotScope, Momentum Neural Orb, Two-Way TTS)
- [x] Automated GitHub Actions CI & Releases for `linux-x86_64` and `windows-x86_64`
- [x] System tray icon & global OS-wide push-to-talk hotkey (`global-hotkey` + `tray-icon` pure-Rust `ksni`/Win32)
- [x] Built-in `whisper-rs` offline GGML speech recognition + 1-click model downloader (zero external binaries)
- [x] Local 256-dim vector embeddings & Deep Memory hybrid RRF semantic recall
- [x] Linux `.AppImage` / `.deb` / Flatpak and Windows `.msi` / `winget` installers

---

## Contributing & License

Contributions, bug reports, MCP presets, and translations are warmly welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the **[MIT License](LICENSE)**. Inspired by [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator).

<p align="center">
  If Dictator saves you time on Linux or Windows, consider giving it a ⭐ on GitHub!
</p>
