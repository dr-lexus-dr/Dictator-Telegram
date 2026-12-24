# Dictator (Rust workspace)

Исходники кроссплатформенной версии Dictator для Linux и Windows. Полное описание возможностей, конфигурации, CLI, Telegram-бота, API, MCP и релизов — в [корневом README](../README.md).

## Быстрая сборка

```bash
cargo build --release --locked -p dictator -p dictator-gui
./target/release/dictator version
./target/release/dictator-gui
```

## Проверки

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Состав

- `crates/dictator-core` — библиотека: конфиг и пути, LLM-клиенты (OpenAI-совместимый и Anthropic), агент с `TurnContext`/событиями/отменой/субагентами, инструменты и workspace, политики безопасности и approver-абстракция, память, задачи, профили агентов, автоматизации, журнал, шифрованный vault секретов, навыки, web с SSRF-защитой, транскрипция, MCP stdio-клиент, Telegram Bot API (медиа, callbacks, разметка).
- `crates/dictator` — CLI и библиотека сервисов (`init`, `doctor`, `ask`, `chat`, `run`, `bot`, `serve`, `scheduler`, `daemon`, `gui`, `version`), Telegram-бот, axum HTTP API, планировщик.
- `crates/dictator-gui` — нативный десктопный интерфейс для Linux и Windows (1-to-1 GUI, Mono Dark/Light, EN/RU, DotScope диктовка, AI-чат, MCP, Vault, системный мониторинг).

## Конфигурация

Шаблон: [`config.example.toml`](config.example.toml).

- Linux: `~/.config/dictator/config.toml`, данные `~/.local/share/dictator/`.
- Windows: `%APPDATA%\dictator\config.toml`, данные `%APPDATA%\dictator\`.
- Переносимый режим: `DICTATOR_HOME=/path/to/dir` (`config.toml` и `data/`).

## Релиз

Workflow `.github/workflows/rust-release.yml` проверяет `fmt`/`clippy`/`test` и собирает релизные архивы (`dictator` + `dictator-gui`) `dictator-linux-x86_64.tar.gz` и `dictator-windows-x86_64.zip`, публикуя GitHub Release на тег `v*`.
