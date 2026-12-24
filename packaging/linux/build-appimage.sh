#!/usr/bin/env bash
set -euo pipefail

# Builds a portable x86_64 AppImage for Dictator (GUI + CLI).
# Usage: ./packaging/linux/build-appimage.sh <version> <release-bin-dir> <out-dir>

VERSION="${1:-1.0.0}"
BIN_DIR="${2:-rust/target/release}"
OUT_DIR="${3:-rust/dist}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

APPDIR="$WORK_DIR/Dictator.AppDir"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/applications"
mkdir -p "$APPDIR/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$APPDIR/usr/share/metainfo"

install -m 755 "$BIN_DIR/dictator" "$APPDIR/usr/bin/dictator"
install -m 755 "$BIN_DIR/dictator-gui" "$APPDIR/usr/bin/dictator-gui"
install -m 644 "$SCRIPT_DIR/dictator.desktop" "$APPDIR/dictator.desktop"
install -m 644 "$SCRIPT_DIR/dictator.desktop" "$APPDIR/usr/share/applications/dictator.desktop"
install -m 644 "$SCRIPT_DIR/dictator.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/dictator.svg"
install -m 644 "$SCRIPT_DIR/io.github.dr_lexus_dr.Dictator.metainfo.xml" "$APPDIR/usr/share/metainfo/io.github.dr_lexus_dr.Dictator.metainfo.xml"

# Generate a crisp 256x256 PNG icon cleanly using pure Python (no ImageMagick required)
python3 - "$APPDIR/dictator.png" <<'PY'
import math, struct, sys, zlib

size = 256
raw = bytearray()
c = (size - 1) * 0.5
for y in range(size):
    raw.append(0)
    for x in range(size):
        dx = x - c
        dy = y - c
        nx = abs(dx / 116.0) ** 4.0
        ny = abs(dy / 116.0) ** 4.0
        if nx + ny <= 1.0:
            r = math.hypot(dx, dy)
            if abs(r - 62.0) < 6.0 or r < 22.0:
                raw.extend((255, 255, 255, 255))
            elif 38.0 < r < 92.0 and abs(math.sin(math.atan2(dy, dx) * 4.0)) > 0.96:
                raw.extend((168, 168, 178, 255))
            else:
                raw.extend((17, 17, 20, 255))
        else:
            raw.extend((0, 0, 0, 0))

def chunk(tag, data):
    return struct.pack("!I", len(data)) + tag + data + struct.pack("!I", zlib.crc32(tag + data) & 0xffffffff)

ihdr = struct.pack("!IIBBBBB", size, size, 8, 6, 0, 0, 0)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
with open(sys.argv[1], "wb") as f:
    f.write(png)
PY
cp "$APPDIR/dictator.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/dictator.png"
ln -sf dictator.png "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
if [ "${1:-}" = "--cli" ]; then
  shift
  exec "$HERE/usr/bin/dictator" "$@"
fi
exec "$HERE/usr/bin/dictator-gui" "$@"
EOF
chmod +x "$APPDIR/AppRun"

APPIMAGETOOL="${APPIMAGETOOL:-$WORK_DIR/appimagetool-x86_64.AppImage}"
if [ ! -x "$APPIMAGETOOL" ]; then
  curl -fsSL -o "$APPIMAGETOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$APPIMAGETOOL"
fi

mkdir -p "$OUT_DIR"
OUT_APPIMAGE="$OUT_DIR/Dictator-${VERSION}-x86_64.AppImage"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" --no-appstream "$APPDIR" "$OUT_APPIMAGE"
chmod +x "$OUT_APPIMAGE"
ls -lh "$OUT_APPIMAGE"
