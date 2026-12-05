#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(awk -F'"' '/^version = / {print $2; exit}' "$ROOT_DIR/desktop-gpui/Cargo.toml")}"
ARCH_LABEL="${2:-}"
BIN_PATH="${3:-$ROOT_DIR/desktop-gpui/target/release/eigna-bots-desktop}"
OUT_DIR="${4:-$ROOT_DIR/desktop-gpui/dist}"

if [[ -z "$ARCH_LABEL" ]]; then
  case "$(uname -m)" in
    x86_64|amd64) ARCH_LABEL="x64" ;;
    aarch64|arm64) ARCH_LABEL="arm64" ;;
    *) echo "error: unsupported architecture $(uname -m)" >&2; exit 1 ;;
  esac
fi

case "$ARCH_LABEL" in
  x64)
    APPIMAGE_ARCH="x86_64"
    TOOL_NAME="appimagetool-x86_64.AppImage"
    ;;
  arm64)
    APPIMAGE_ARCH="aarch64"
    TOOL_NAME="appimagetool-aarch64.AppImage"
    ;;
  *)
    echo "error: ARCH must be x64 or arm64 (got $ARCH_LABEL)" >&2
    exit 1
    ;;
esac

if [[ ! -x "$BIN_PATH" ]]; then
  echo "error: release binary not found at $BIN_PATH" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

APPDIR="$WORK_DIR/Eigna-Bots.AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"

cp "$BIN_PATH" "$APPDIR/usr/bin/eigna-bots-desktop"
chmod +x "$APPDIR/usr/bin/eigna-bots-desktop"
strip --strip-unneeded "$APPDIR/usr/bin/eigna-bots-desktop" 2>/dev/null || true

ICON_SRC="$ROOT_DIR/desktop-gpui/assets/icon.png"
if [[ ! -f "$ICON_SRC" ]]; then
  ICON_SRC="$ROOT_DIR/desktop/src-tauri/icons/icon.png"
fi
if [[ -f "$ICON_SRC" ]]; then
  cp "$ICON_SRC" "$APPDIR/eigna-bots.png"
  cp "$ICON_SRC" "$APPDIR/.DirIcon"
  cp "$ICON_SRC" "$APPDIR/usr/share/icons/hicolor/256x256/apps/eigna-bots.png"
fi

cat > "$APPDIR/eigna-bots.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Eigna Bots
Comment=Native GPU-accelerated Eigna Bots desktop workspace
Exec=eigna-bots-desktop %u
Icon=eigna-bots
Categories=Utility;
MimeType=x-scheme-handler/eigna;
Terminal=false
StartupWMClass=eigna-bots-desktop
X-AppImage-Version=${VERSION}
EOF
cp "$APPDIR/eigna-bots.desktop" "$APPDIR/usr/share/applications/eigna-bots.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "${0}")")"
export PATH="${HERE}/usr/bin:${PATH}"
exec "${HERE}/usr/bin/eigna-bots-desktop" "$@"
EOF
chmod -R a+rX "$APPDIR"
chmod 755 "$APPDIR/AppRun" "$APPDIR/usr/bin/eigna-bots-desktop"

TOOL_CACHE="${APPIMAGETOOL_CACHE:-/tmp/${TOOL_NAME}}"
if [[ ! -x "$TOOL_CACHE" ]]; then
  TOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/${TOOL_NAME}"
  echo "Downloading ${TOOL_URL}..."
  curl -fsSL "$TOOL_URL" -o "$TOOL_CACHE"
  chmod +x "$TOOL_CACHE"
fi

OUT_FILE="$OUT_DIR/Eigna-Bots-${VERSION}-linux-${ARCH_LABEL}.AppImage"
rm -f "$OUT_FILE"

ARCH="$APPIMAGE_ARCH" APPIMAGE_EXTRACT_AND_RUN=1 \
  "$TOOL_CACHE" --appimage-extract-and-run --no-appstream "$APPDIR" "$OUT_FILE"

chmod +x "$OUT_FILE"
sha256sum "$OUT_FILE"
echo "Packaged: $OUT_FILE"
