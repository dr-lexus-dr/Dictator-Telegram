# Contributing to Dictator (Rust)

Проект — Rust workspace в каталоге `rust/`, ориентированный на Linux и Windows. macOS/Swift-реализация удалена.

## Структура

- `rust/crates/dictator-core` — библиотека: конфиг, LLM-клиенты, агент (`agent.rs`), инструменты (`tools.rs`), runtime (`runtime.rs`), политики (`security.rs`), хранилища (`memory`, `tasks`, `agents`, `automations`, `journal`, `secrets`, `skills`, `dictation`), web, транскрипция, MCP, Telegram Bot API.
- `rust/crates/dictator` — CLI и библиотека сервисов: CLI (`main.rs`), Telegram-бот (`bot.rs`), HTTP API (`api.rs`), планировщик (`scheduler.rs`).
- `rust/crates/dictator-gui` — нативное кроссплатформенное десктопное приложение (Linux & Windows) с 1-to-1 GUI из `TelegramMessenger/Dictator`, живым DotScope, аудиозахватом `cpal`, чатом AI-ассистента и мониторингом `sysinfo`.
- `rust/config.example.toml` — полный шаблон конфигурации.

## Правила изменений

1. Держите слои разделёнными: `dictator-core` не должен зависеть от `axum` и CLI; транспортные адаптеры — в `dictator`.
2. Все файловые операции с workspace должны идти через `Workspace` (относительные пути, защита от `..` и symlink-выходов).
3. Новые инструменты должны иметь `ToolSpec`, классификацию в `security.rs` (`is_read_only`, `is_workspace_write`, `default_asks`) и тесты.
4. Секреты не должны попадать в журнал, ошибки или логи. Для новых полей инструментов с секретами добавляйте редактирование в `agent.rs`.
5. Сетевые запросы к произвольным URL должны использовать `WebClient` с SSRF-проверками.
6. При добавлении HTTP-эндпоинта в `api.rs` он должен быть в защищённой группе `/v1/*`; публичным остаётся только `/health`.
7. Обновляйте `config.example.toml`, README и тесты вместе с изменением поведения.

## Проверки перед коммитом

```bash
cd rust
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Тесты не должны зависеть от внешней сети или реальных токенов. Для HTTP/LLM используйте локальные mock-серверы или инъекцию `LlmClient`.

## Коммиты и релизы

- Коммиты — небольшими логическими шагами, сообщения в повелительном наклонении.
- Workflow `.github/workflows/rust-release.yml` запускает CI на `push`/`pull_request` в `main`, а на теги `v*` и `workflow_dispatch` собирает и публикует релизные архивы (`dictator` + `dictator-gui`) для Linux и Windows.
- Перед релизом поднимите версию в `rust/Cargo.toml` (`[workspace.package].version`), обновите `README.md` и создайте тег `vX.Y.Z`.
- Релизные архивы: `dictator-linux-x86_64.tar.gz` и `dictator-windows-x86_64.zip`.

## Безопасность

Не коммитьте реальные токены, ключи, `config.toml` с секретами, каталоги данных (`memory.json`, `secrets.json`, `secrets.key`, `sessions.json`) и `rust/target/`.
