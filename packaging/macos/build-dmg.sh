#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:?Usage: build-dmg.sh <version> <bin-dir> <out-dir>}"
BIN_DIR="${2:?Usage: build-dmg.sh <version> <bin-dir> <out-dir>}"
OUT_DIR="${3:?Usage: build-dmg.sh <version> <bin-dir> <out-dir>}"

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

APP_DIR="$STAGE_DIR/Dictator.app"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$OUT_DIR"

cp "$BIN_DIR/dictator-gui" "$APP_DIR/Contents/MacOS/dictator-gui"
cp "$BIN_DIR/dictator" "$APP_DIR/Contents/MacOS/dictator"
chmod 755 "$APP_DIR/Contents/MacOS/dictator-gui" "$APP_DIR/Contents/MacOS/dictator"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Dictator</string>
  <key>CFBundleExecutable</key>
  <string>dictator-gui</string>
  <key>CFBundleIdentifier</key>
  <string>io.github.dr-lexus-dr.dictator</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Dictator</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSMicrophoneUsageDescription</key>
  <string>Dictator uses the microphone for local Whisper voice dictation and Pocket Jarvis voice commands.</string>
</dict>
</plist>
EOF

# Ad-hoc sign so Apple Silicon Gatekeeper allows local launch cleanly.
codesign --force --deep --sign - "$APP_DIR" || true

ln -s /Applications "$STAGE_DIR/Applications"

DMG_OUT="$OUT_DIR/Dictator-${VERSION}-arm64.dmg"
hdiutil create \
  -volname "Dictator ${VERSION}" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$DMG_OUT"

echo "Built $DMG_OUT"
