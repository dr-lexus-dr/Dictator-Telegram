#!/usr/bin/env bash
set -euo pipefail

# Builds a Debian/Ubuntu amd64 .deb installer package for Dictator (CLI + GUI).
# Usage: ./packaging/linux/build-deb.sh <version> <release-bin-dir> <out-dir>

VERSION="${1:-1.0.0}"
BIN_DIR="${2:-rust/target/release}"
OUT_DIR="${3:-rust/dist}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

PKG_DIR="$(mktemp -d)"
chmod 755 "$PKG_DIR"
trap 'rm -rf "$PKG_DIR"' EXIT

mkdir -p "$PKG_DIR/DEBIAN"
mkdir -p "$PKG_DIR/usr/bin"
mkdir -p "$PKG_DIR/usr/share/applications"
mkdir -p "$PKG_DIR/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$PKG_DIR/usr/share/metainfo"
mkdir -p "$PKG_DIR/usr/share/doc/dictator"

install -m 755 "$BIN_DIR/dictator" "$PKG_DIR/usr/bin/dictator"
install -m 755 "$BIN_DIR/dictator-gui" "$PKG_DIR/usr/bin/dictator-gui"
install -m 644 "$SCRIPT_DIR/dictator.desktop" "$PKG_DIR/usr/share/applications/dictator.desktop"
install -m 644 "$SCRIPT_DIR/dictator.svg" "$PKG_DIR/usr/share/icons/hicolor/scalable/apps/dictator.svg"
install -m 644 "$SCRIPT_DIR/io.github.dr_lexus_dr.Dictator.metainfo.xml" "$PKG_DIR/usr/share/metainfo/io.github.dr_lexus_dr.Dictator.metainfo.xml"
install -m 644 "$REPO_ROOT/LICENSE" "$PKG_DIR/usr/share/doc/dictator/copyright"
install -m 644 "$REPO_ROOT/rust/config.example.toml" "$PKG_DIR/usr/share/doc/dictator/config.example.toml"

INSTALLED_KB="$(du -sk "$PKG_DIR/usr" | awk '{print $1}')"

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: dictator
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Depends: libc6, libasound2t64 | libasound2, libx11-6, libgl1 | libgl1-mesa-glx
Maintainer: Dictator Contributors <https://github.com/dr-lexus-dr/Dictator-Telegram>
Homepage: https://github.com/dr-lexus-dr/Dictator-Telegram
Description: Native Rust Pocket Jarvis AI Assistant & Offline Whisper Dictation
 Local-first personal AI assistant for Linux featuring an Apple HIG desktop GUI,
 Spotlight Command Palette (Ctrl+K), embedded offline GGML speech recognition
 (whisper-rs), two-way TTS, Deep Memory 256-dim local vector embeddings,
 OpenAI / OpenAI Codex / Anthropic / OpenRouter / Ollama support, MCP plugins,
 encrypted XChaCha20-Poly1305 secrets vault, and remote Telegram bot control.
EOF

mkdir -p "$OUT_DIR"
OUT_DEB="$OUT_DIR/dictator_${VERSION}_amd64.deb"
dpkg-deb --root-owner-group --build "$PKG_DIR" "$OUT_DEB"
dpkg-deb --info "$OUT_DEB"
ls -lh "$OUT_DEB"
