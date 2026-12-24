# Telegram Desktop (`tdesktop`) ↔ Dictator Local IPC Bridge

This document outlines how **Telegram Desktop** (Windows & Linux, C++/Qt) can optionally integrate with **Dictator (Rust)** using the exact same architectural separation as Telegram for macOS (`Packages/LocalAgent` ↔ `Dictator.app`).

## Why a Local IPC Bridge?

On macOS, `Telegram-Mac` talks to `Dictator.app` over a local Unix domain socket (`agent.sock`) and polls `/v1/status`, `/v1/command`, `/v1/message`, and `/v1/transcribe`.

On **Linux & Windows**, `dictator` / `dictator-gui` already runs a lightweight, zero-VM Rust core (~20–40 MB RAM) exposing a loopback HTTP/JSON API on `127.0.0.1:8787` (with optional `Authorization: Bearer <token>` and constant-time token comparison):

| Endpoint | Purpose | Parity with macOS `LocalAgentClient` |
| --- | --- | --- |
| `GET /health` | Liveness probe | Health check |
| `GET /v1/status` | Agent status, version, platform, provider, model, security mode, tool count | `AIAssistantService` 2s status poll |
| `POST /v1/command` | Local slash commands (`/status`, `/tools`, `/memory`, `/tasks`, `/security`, `/new`, `/commands`) without spending LLM tokens | `POST /v1/command` |
| `POST /v1/chat` | Serialized per-session agent turn (`{"message", "session"}`) | `POST /v1/message` |
| `GET /v1/sessions` / `DELETE /v1/sessions/:id` | Conversation state management | Chat session sync |
| `GET /v1/memory` / `POST /v1/memory` | Offline hybrid semantic recall & shared facts | Shared memory service |
| `GET /v1/security` / `PATCH /v1/security` | Inspect/update `ask` / `auto` / `readonly` & Full Access | Telegram permissions policy |
| `GET /v1/journal` | Audit trail for every tool call & policy decision | Activity log |

## Security Boundaries for `tdesktop` Integration

1. **Loopback-only by default:** Without a bearer token, `dictator` refuses to bind non-loopback interfaces.
2. **Process / Token Pairing:** On Linux (Unix socket with `0600` + `SO_PEERCRED`) and Windows (Named Pipe with DACL restricted to current user SID, or per-launch random bearer token in `%APPDATA%\dictator`), only the user's own `tdesktop` instance can connect.
3. **Never inside the UI thread:** All tool execution, MCP stdio subprocesses, Whisper transcription, and encrypted XChaCha20-Poly1305 secret decryption stay strictly inside the Rust `dictator` process.
4. **Zero mandatory dependency on `tdesktop`:** When `tdesktop` is not connected, Dictator works standalone via `dictator-gui` (native 1-to-1 desktop app), CLI, and the `@BotFather` remote control bot.
