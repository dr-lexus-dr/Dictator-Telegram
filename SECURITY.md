# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.3.x` | Yes |
| `< 0.3` | Upgrade to latest release |

## Security Architecture

- **Workspace isolation:** File tools resolve paths strictly relative to `<data>/workspace` and reject path traversal (`..`), absolute paths, and symlink escapes.
- **Opt-in shell:** `tools.shell` is disabled by default. When enabled, commands execute with the current OS user's permissions and should be protected by `approval_mode = "ask"` and explicit `deny` rules.
- **Encrypted secrets vault:** Secrets are encrypted with XChaCha20-Poly1305 (24-byte random nonce, secret name as AAD) using a 256-bit key in `secrets.key` (`0600` permissions on Unix).
- **SSRF protection:** `web_fetch` and `web_search` block loopback, private RFC1918, and link-local addresses unless `allow_private_urls = true`.
- **Owner-only Telegram bot:** Only the explicitly paired Telegram `owner_id` may interact with the bot or press inline approval buttons.

## Reporting a Vulnerability

Please do **not** open public GitHub issues for security vulnerabilities.
Instead, open a private GitHub Security Advisory on this repository or email the maintainer with reproduction steps and impact details. We aim to acknowledge reports within 48 hours.
