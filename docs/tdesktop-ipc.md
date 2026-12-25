# Telegram Desktop (`tdesktop`) ↔ Dictator Local IPC Bridge

This document describes how **Telegram Desktop** (`tdesktop`, C++/Qt on Linux & Windows) integrates with **Dictator (Rust)** using the same architectural separation as macOS (`Packages/LocalAgent` ↔ `Dictator.app`) — without requiring a 4+ GB virtual machine.

## Transports (`v1.1.0+`)

`dictator serve` / `dictator daemon` / `dictator-gui` exposes the exact same JSON API over **two local transports simultaneously**:

1. **Native Unix Domain Socket (Linux — default `ipc_enabled = true`):**
   - Path: `$XDG_RUNTIME_DIR/dictator.sock` (fallback: `<data_dir>/dictator.sock`, configurable via `[api].ipc_socket`).
   - Permissions: strictly **`0600`** (owner-only read/write, automatically cleaned up on shutdown).
   - Speaks standard HTTP/1.1 JSON over `AF_UNIX`, matching macOS `Dictator.app`'s `agent.sock` contract (compatible with Qt `QLocalSocket` / `curl --unix-socket`).
   - Example test:
     ```bash
     curl --unix-socket "$XDG_RUNTIME_DIR/dictator.sock" http://localhost/v1/status
     ```
2. **Loopback HTTP/JSON (`127.0.0.1:8787` — Linux & Windows):**
   - Optional `Authorization: Bearer <token>` with constant-time comparison (`DICTATOR_API_TOKEN` or `[api].token`).
   - Refuses to bind non-loopback interfaces without a configured token.

## Endpoints

| Endpoint | Purpose | Parity with macOS `LocalAgentClient` |
| --- | --- | --- |
| `GET /health` | Liveness probe (`status`, `version`) | Health check |
| `GET /v1/status` | Ready state, version, OS/arch, provider, model, security mode, live **OS Kernel Sandbox** status (`landlock` / `bwrap` / `win32-job`), `ipc_socket`, tool/memory/task counts | `AIAssistantService` 2s status poll |
| `POST /v1/command` | Zero-token local slash commands (`/status`, `/sandbox`, `/tools`, `/memory [query]`, `/tasks`, `/security`, `/new [session]`, `/commands`) | `POST /v1/command` |
| `POST /v1/chat` | Serialized per-session agent turn (`{"message", "session"}`) | `POST /v1/message` |
| `GET /v1/sessions` / `DELETE /v1/sessions/:id` | Conversation state management | Chat session sync |
| `GET /v1/memory` / `POST /v1/memory` | Offline 256-dim vector + RRF Deep Memory recall | Shared memory service |
| `GET /v1/security` / `PATCH /v1/security` | Inspect/update `ask` / `auto` / `readonly`, Full Access, and OS sandbox state | Telegram permissions policy |
| `GET /v1/journal` | Audit trail for every tool call & policy decision | Activity log |

## Zero-VM Security Model (Why `tdesktop`'s `tdata` Stays Protected)

Instead of shipping a 4 GB Debian VM, Dictator `v1.1.0` enforces **layered OS kernel isolation** on every agent subprocess (`dictator-core/src/sandbox.rs`):

| Layer | Linux | Windows |
| --- | --- | --- |
| **Filesystem Isolation** | In-kernel **Landlock LSM** (`ABI::V5` best-effort, zero external binaries) or optional **`bubblewrap` (`bwrap`)** namespaces. Only read-only OS runtime dirs (`/usr`, `/bin`, `/lib*`, minimal `/etc`) and read-write `workspace` are accessible — reading `TelegramDesktop/tdata` or `~/.ssh` fails with kernel **`EACCES`**. | Workspace-jailed file tools with canonical symlink validation + opt-in shell gating. |
| **Privilege & Process Tree Limits** | `PR_SET_NO_NEW_PRIVS` + `RLIMIT_FSIZE` (256 MiB file cap) + hard timeout + `kill_on_drop`. | **Win32 Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, memory cap, max active processes) + **`JobObjectBasicUIRestrictions`** blocking clipboard read/write, desktop switching, global atoms, system parameters, and shutdown. |
| **Secret Scrubbing** | Sensitive env vars (`OPENAI_API_KEY`, `DICTATOR_TELEGRAM_BOT_TOKEN`, `DICTATOR_API_TOKEN`, AWS/GitHub tokens, `*_SECRET*`, `*_TOKEN*`) stripped before `execve()`. | Same automatic environment scrubbing before `CreateProcessW`. |
| **Live Verification** | Automated kernel breakout tests in CI (`linux_landlock_blocks_outside_tdata_and_ssh_while_allowing_workspace`) + 1-click **Run Self-Test** inside `dictator-gui → System`. | Automated Win32 Job Object tests in CI + 1-click **Run Self-Test** inside `dictator-gui → System`. |
| **Process Separation** | All tool execution, MCP stdio servers, Whisper GGML decoding, and XChaCha20-Poly1305 vault decryption run strictly outside `tdesktop`'s UI process. | Same strict process separation. |
