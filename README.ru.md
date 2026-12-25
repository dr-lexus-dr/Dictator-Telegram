<p align="center">
  <img src="docs/assets/banner.svg" alt="Dictator для Linux и Windows — нативный Rust Карманный Джарвис" width="100%" />
</p>

<p align="center">
  <a href="README.md"><b>English</b></a> &nbsp;|&nbsp; <b>Русский</b>
</p>

<p align="center">
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/actions/workflows/rust-release.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/dr-lexus-dr/Dictator-Telegram/rust-release.yml?style=for-the-badge&label=CI%20%26%20Release" alt="Статус CI" />
  </a>
  <a href="https://github.com/dr-lexus-dr/Dictator-Telegram/releases">
    <img src="https://img.shields.io/github/v/release/dr-lexus-dr/Dictator-Telegram?style=for-the-badge&color=0A84FF" alt="Последний релиз" />
  </a>
  <img src="https://img.shields.io/badge/Rust-1.92%2B-orange?style=for-the-badge&logo=rust" alt="Rust 1.92+" />
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-111111?style=for-the-badge" alt="Linux, Windows и macOS" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-30D158?style=for-the-badge" alt="Лицензия MIT" />
  </a>
</p>

<h3 align="center">
  Полноценный нативный <strong>«Карманный Джарвис» на Rust</strong> и кроссплатформенный порт <a href="https://github.com/TelegramMessenger/Dictator">TelegramMessenger/Dictator</a> для <strong>Linux и Windows</strong>.<br/>
  Нативная песочница ядра ОС без VM (Linux Landlock LSM / <code>bwrap</code> и Win32 Job Objects) · Unix-сокет IPC для <code>tdesktop</code> · GUI по Apple HIG · Палитра <code>Ctrl+K</code> · Офлайн <code>whisper-rs</code> GGML + TTS · Трей и глобальный PTT · Векторная память Deep Memory · OpenAI Codex · MCP · XChaCha20 Vault.
</h3>

---

## Скриншоты (Нативный Rust GUI на Linux и Windows)

<table>
  <tr>
    <td><img src="docs/assets/screenshot-home-dark.png" alt="Dictator Apple HIG Dark — Главная и Карманный Джарвис" width="100%" /></td>
    <td><img src="docs/assets/screenshot-home-light.png" alt="Dictator Apple HIG Light — Главная" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Главная · Apple HIG Dark</b> (инерционная 3D-сфера, брифинг Джарвиса, мастер настройки)</td>
    <td align="center"><b>Главная · Apple HIG Light</b> (палитра WCAG 4.5:1+ и пружинные контролы)</td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-palette-dark.png" alt="Liquid Glass палитра команд Ctrl+K" width="100%" /></td>
    <td><img src="docs/assets/screenshot-assistant-dark.png" alt="AI-ассистент с трассировкой инструментов и TTS" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Pocket Jarvis · Liquid Glass Command Palette (<code>Ctrl+K</code>)</b> (быстрые команды + прямой запрос)</td>
    <td align="center"><b>AI-ассистент</b> (живые карточки инструментов, копирование кода, буфер обмена и TTS)</td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-dictation-dark.png" alt="Диктовка и голос: офлайн whisper-rs GGML, DotScope и TTS" width="100%" /></td>
    <td><img src="docs/assets/screenshot-computer-dark.png" alt="Компьютер: телеметрия, консоль и журнал аудита" width="100%" /></td>
  </tr>
  <tr>
    <td align="center"><b>Диктовка и голос · Офлайн <code>whisper-rs</code> GGML + DotScope 60fps + Global PTT + TTS</b></td>
    <td align="center"><b>Компьютер · CPU/RAM/Disk в реальном времени, консоль, задачи и журнал аудита</b></td>
  </tr>
</table>

> Интересует прямая интеграция Dictator с **Telegram Desktop (`tdesktop`)** на Linux и Windows? Смотрите спецификацию локального IPC-моста: **[`docs/tdesktop-ipc.md`](docs/tdesktop-ipc.md)** (`/v1/status`, `/v1/command`, `/v1/chat`).

---

## Зачем нужен Dictator на Rust?

Официальный [Dictator от Telegram](https://github.com/TelegramMessenger/Dictator) — отличный локальный AI-ассистент, **но он работает только на macOS** (SwiftUI/AppKit + Apple Virtualization + 4+ ГБ RAM под Debian VM).

**Dictator (Rust)** переносит весь опыт «Карманного Джарвиса» на **Linux (X11 и Wayland)** и **Windows (10/11)** в виде быстрых нативных бинарников без виртуальных машин, с готовыми установщиками **`.deb`, `.AppImage`, Flatpak, `.msi` и `winget`**.

| Возможность | Официальный Dictator (macOS) | Dictator Rust `v1.2` (Linux, Windows и macOS) |
| --- | :---: | :---: |
| **Платформы** | Только macOS 14+ (4 ГБ VM) | **Linux (X11/Wayland), Windows 10/11 и macOS Apple Silicon (`.dmg`, без VM)** |
| **Нативный GUI** | SwiftUI / Loom | **Нативный Rust GUI по Apple HIG (`dictator-gui`)** — физика пружин, Liquid Glass `Ctrl+K`, Dark/Light/Mono, двуязычный интерфейс RU/EN, Reduce Motion |
| **Системный трей и глобальный хоткей** | macOS Menu Bar | **Трей ОС (`tray-icon` через чистый Rust `ksni` D-Bus на Linux, Win32 на Windows) + глобальный Push-to-Talk (`global-hotkey`, режимы Tap и Hold)** |
| **Офлайн-распознавание речи** | Apple Speech / Whisper | **Встроенный `whisper-rs` (GGML, без внешних программ) + загрузчик моделей в 1 клик (`tiny`/`base`/`small`/`large-v3-turbo`) + Whisper API + Local CLI** |
| **Голосовые ответы (TTS)** | — | **Офлайн-синтез ОС (Windows SAPI / Linux `spd-say` / `espeak-ng`) + нейронные голоса OpenAI `/audio/speech` через `cpal`** |
| **Провайдеры LLM** | OpenRouter / OpenAI / Anthropic / Local | **OpenAI, OpenAI Codex (Responses API + локальный `codex login` ChatGPT OAuth), OpenRouter, Anthropic, Ollama** |
| **Векторная память Deep Memory** | JSON + поиск | **Локальный 256-мерный векторный индекс + двуязычный RU/EN стемминг + гибридный RRF-поиск + проактивная подстановка фактов в контекст** |
| **Telegram-бот удалённого управления** | Long polling + `/pair` + подтверждения | **Полный Bot API long polling, привязка `/pair <код>`, голос/файлы, inline-кнопки Разрешить/Отклонить** |
| **MCP, Skills и автономный кодинг** | Stdio MCP + плагины | **Постоянный stdio MCP-клиент (`mcp__server__tool`), навыки `SKILL.md`, субагенты и встроенный инструмент `codex_exec`** |
| **Безопасность, песочница ОС и Vault** | macOS VM + Keychain + правила | **Песочница ядра ОС без VM (Linux Landlock LSM / `bwrap`, macOS Seatbelt `sandbox-exec`, Windows Win32 Job Object + UI-изоляция, очистка секретов env, живой Self-Test) + XChaCha20-Poly1305 Vault (`0600`) + `ask`/`auto`/`readonly` + защита от SSRF** |
| **Локальный IPC (`tdesktop`)** | Unix-сокет `agent.sock` | **Нативный Unix-сокет (`$XDG_RUNTIME_DIR/dictator.sock`, `0600`) + Loopback HTTP JSON (`127.0.0.1:8787`)** |
| **Установщики** | `.dmg` | **`.deb`, `.AppImage`, манифест Flatpak, `.msi`-установщик, манифесты `winget`, портативные `.tar.gz` / `.zip`** |
| **Потребление памяти** | Debian VM (4+ ГБ RAM) | **~20–50 МБ RAM нативные бинарники Rust (`dictator` и `dictator-gui`)** |

---

## Быстрая установка (30 секунд)

Скачайте последний релиз со страницы **[GitHub Releases](https://github.com/dr-lexus-dr/Dictator-Telegram/releases)** (к каждому релизу приложен `SHA256SUMS.txt`):

### Linux
- **Debian / Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./dictator_1.2.0_amd64.deb
  dictator-gui
  ```
- **Универсальный портативный `.AppImage`:**
  ```bash
  chmod +x Dictator-1.2.0-x86_64.AppImage
  ./Dictator-1.2.0-x86_64.AppImage
  ```
- **Архив `.tar.gz`:**
  ```bash
  tar -xzf dictator-linux-x86_64.tar.gz && cd dictator-linux-x86_64
  ./dictator-gui   # или ./dictator doctor
  ```
- **Flatpak (сборка из манифеста):**
  ```bash
  flatpak-builder --user --install --force-clean build-dir packaging/linux/io.github.dr_lexus_dr.Dictator.yml
  ```

### Windows (10 / 11)
- **Установщик Windows (`.msi`) — рекомендуется:**
  Запустите **`Dictator-1.2.0-x86_64.msi`** — установит `dictator-gui.exe` и `dictator.exe`, добавит `dictator` в `PATH` и создаст ярлык в меню «Пуск».
- **Windows Package Manager (`winget`):**
  Готовые манифесты лежат в [`packaging/windows/winget/`](packaging/windows/winget/).
- **Портативный архив (`.zip`):**
  Распакуйте `dictator-windows-x86_64.zip` и запустите `dictator-gui.exe`.

### macOS (Apple Silicon `arm64`)
- **Образ `.dmg` (нативное приложение без VM):**
  Откройте **`Dictator-1.2.0-arm64.dmg`** и перетащите `Dictator.app` в «Программы» (или распакуйте `dictator-macos-arm64.tar.gz`). Работает с нативной песочницей ядра macOS Seatbelt (`sandbox-exec`) и Unix-сокетом IPC.

### Сборка из исходников
Требования: **Rust 1.92+**, **CMake**, **Clang/LLVM** (`libclang-dev` на Linux, LLVM на Windows для встроенного `whisper-rs`).
На Ubuntu/Debian: `sudo apt install cmake libclang-dev pkg-config libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl-dev`

```bash
git clone https://github.com/dr-lexus-dr/Dictator-Telegram.git
cd Dictator-Telegram/rust
cargo build --release --locked -p dictator -p dictator-gui
./target/release/dictator-gui
```

---

## Ключевые возможности «Карманного Джарвиса»

### 1. Дизайн Apple HIG и Spotlight Command Palette (`Ctrl+K`)
- **Настоящая физика пружин** (`motion.rs`): прерываемые critically-damped пружины с сохранением скорости на свитчах, вкладках, капсуле сайдбара и шторках; мгновенный отклик на `pointer-down` (`0.965x`), инерционная 3D-сфера и настройка доступности **Уменьшение движения (Reduce Motion)**.
- **Liquid Glass хром**: затемняющий scrim, мягкие тени и верхний 1px блик на плавающих элементах (**Command Palette**, **плавающий DotScope HUD**, **Toast**, **Status Card**).
- **Управление с клавиатуры**: `Ctrl+K` открывает палитру команд (утренний брифинг, вопрос про буфер обмена, быстрый промпт, переходы по разделам), `Ctrl+1..9` — переключение вкладок, а **глобальный хоткей ОС** (`Ctrl+Shift+Space`, `Alt+Space`, `Ctrl+Alt+D`, `F9`) запускает диктовку из любого приложения.

### 2. Офлайн-распознавание речи (`whisper-rs` GGML) и озвучка (TTS)
- **Без внешних утилит**: `whisper-rs` (`whisper.cpp` GGML) встроен прямо в бинарник! Скачивайте модели `Whisper Tiny (75 МБ)`, `Base (142 МБ)`, `Small (466 МБ)` или `Large v3 Turbo Q5 (574 МБ)` в один клик прямо в разделе **Диктовка → Распознавание речи → Офлайн GGML**.
- **Интерактивный плавающий DotScope Mini-HUD**: безрамочная пилюля поверх всех окон с 60fps-осциллографом и кнопками `■ Стоп` / `× Отмена`.
- **Голосовые ответы Джарвиса (TTS)**: озвучивает ответы AI и ежедневные брифинги через офлайн-синтез ОС (Windows SAPI / Linux `spd-say`, `espeak-ng`) или через OpenAI `/audio/speech` напрямую через `cpal`.

### 3. Поддержка OpenAI Codex (Responses API + локальный `codex login`)
- Выберите **OpenAI Codex** в разделе **Модель**:
  - С `OPENAI_API_KEY`: нативно работает через **`/v1/responses`** (`gpt-5.3-codex`, `gpt-5.2-codex`, `gpt-5.1-codex`, `codex-mini-latest`) с поддержкой всех инструментов агента.
  - Без API-ключа: автоматически использует локальный **`codex` CLI** (`npm i -g @openai/codex && codex login` по вашей подписке ChatGPT Plus/Pro)!
- Встроенный инструмент **`codex_exec`** позволяет делегировать автономные задачи по коду из GUI или Telegram-бота (с обязательным подтверждением пользователя по умолчанию).

### 4. Векторная память Deep Memory (256-dim + гибридный RRF)
- Каждый сохранённый факт автоматически индексируется в локальный **256-мерный векторный индекс** (`memory.vectors.json`) с русским и английским стеммингом (100% офлайн, без внешних API).
- **Гибридный Reciprocal Rank Fusion (RRF)** объединяет косинусную близость и лексическое совпадение, показывает процент релевантности в **Память → Спросить память** и проактивно подставляет важные факты в системный промпт агента.

---

## Команды CLI и локальный HTTP API

| Команда | Описание |
| --- | --- |
| `dictator gui` | Запуск нативного десктопного приложения `dictator-gui` |
| `dictator init [--force]` | Создание `config.toml`, каталога данных и изолированного workspace |
| `dictator doctor` | Офлайн-диагностика конфига, ключей, Codex CLI, workspace и хранилищ |
| `dictator ask <запрос>` | Одноразовый запрос (читает STDIN, если аргумент пуст) |
| `dictator chat [--session <имя>]` | Интерактивный терминальный чат с сохранением истории |
| `dictator bot` | Запуск Telegram-бота удалённого управления (`DICTATOR_TELEGRAM_BOT_TOKEN`) |
| `dictator serve` | Запуск локального `axum` HTTP API (`127.0.0.1:8787`, опционально Bearer-токен) |
| `dictator scheduler` | Фоновый планировщик cron / интервальных / ежедневных автоматизаций |
| `dictator daemon` | Запуск HTTP API + планировщика + Telegram-бота вместе |

Полный шаблон конфигурации: [`rust/config.example.toml`](rust/config.example.toml).

---

## Дорожная карта (100% выполнено в `v1.0.0`)

- [x] `dictator-core`: встроенный Rust-агент, 5 LLM-провайдеров (OpenAI, OpenAI Codex, OpenRouter, Anthropic, Ollama), 30+ инструментов, MCP, Vault, Cron, Telegram-бот
- [x] `dictator-gui`: нативный Apple HIG интерфейс для Linux и Windows (физика пружин, Liquid Glass `Ctrl+K`, Mono Dark/Light, RU/EN, DotScope, инерционная 3D-сфера, двусторонний TTS)
- [x] Автоматический GitHub Actions CI & Releases для `linux-x86_64` и `windows-x86_64`
- [x] Системный трей и глобальный OS-wide Push-to-Talk хоткей (`global-hotkey` + `tray-icon` на чистом Rust `ksni`/Win32)
- [x] Встроенное офлайн-распознавание речи `whisper-rs` (GGML) + загрузчик моделей в 1 клик (без внешних утилит)
- [x] Локальные 256-мерные векторные эмбеддинги и семантический поиск Deep Memory (гибридный RRF)
- [x] Установщики для Linux (`.AppImage`, `.deb`, Flatpak) и Windows (`.msi`, `winget`)

---

## Лицензия и вклад

Pull Request'ы, баг-репорты, пресеты MCP и переводы всегда приветствуются! См. [CONTRIBUTING.md](CONTRIBUTING.md) и [SECURITY.md](SECURITY.md).

Распространяется под лицензией **[MIT](LICENSE)**. Вдохновлено проектом [TelegramMessenger/Dictator](https://github.com/TelegramMessenger/Dictator).

<p align="center">
  Если Dictator экономит вам время на Linux или Windows — поставьте ⭐ репозиторию на GitHub!
</p>
