#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(awk -F'"' '/^version = / {print $2; exit}' "$ROOT_DIR/desktop-gpui/Cargo.toml")}"
ARCH_RAW="${2:-}"
BIN_PATH="${3:-}"
OUT_DIR="${4:-$ROOT_DIR/desktop-gpui/dist}"

if [[ -z "$ARCH_RAW" ]]; then
  case "$(uname -m)" in
    x86_64|amd64) DEB_ARCH="amd64" ;;
    aarch64|arm64) DEB_ARCH="arm64" ;;
    *) echo "error: unsupported architecture $(uname -m)" >&2; exit 1 ;;
  esac
else
  case "$ARCH_RAW" in
    amd64|x64|x86_64) DEB_ARCH="amd64" ;;
    arm64|aarch64) DEB_ARCH="arm64" ;;
    *) echo "error: ARCH must be amd64/x64 or arm64 (got $ARCH_RAW)" >&2; exit 1 ;;
  esac
fi

if [[ -z "$BIN_PATH" ]]; then
  if [[ -x "$ROOT_DIR/target/release/eigna-bots-desktop" ]]; then
    BIN_PATH="$ROOT_DIR/target/release/eigna-bots-desktop"
  else
    BIN_PATH="$ROOT_DIR/desktop-gpui/target/release/eigna-bots-desktop"
  fi
fi

if [[ ! -x "$BIN_PATH" ]]; then
  echo "error: release binary not found at $BIN_PATH" >&2
  exit 1
fi

if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "error: dpkg-deb is required to build a Debian package" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

PKG_ROOT="$WORK_DIR/eigna-bots_${VERSION}_${DEB_ARCH}"
mkdir -p \
  "$PKG_ROOT/DEBIAN" \
  "$PKG_ROOT/usr/bin" \
  "$PKG_ROOT/usr/share/applications" \
  "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps"

cp "$BIN_PATH" "$PKG_ROOT/usr/bin/eigna-bots"
chmod 755 "$PKG_ROOT/usr/bin/eigna-bots"
strip --strip-unneeded "$PKG_ROOT/usr/bin/eigna-bots" 2>/dev/null || true

ICON_SRC=""
for candidate in \
  "$ROOT_DIR/desktop-gpui/assets/icon.png" \
  "$ROOT_DIR/mobile-ios/Sources/Assets.xcassets/AppIcon.appiconset/AppIcon.png" \
  "$ROOT_DIR/desktop-gpui/assets/harnesses/eigna.png"; do
  if [[ -f "$candidate" ]]; then
    ICON_SRC="$candidate"
    break
  fi
done

if [[ -z "$ICON_SRC" ]]; then
  echo "error: could not locate Eigna Bots PNG icon asset" >&2
  exit 1
fi

cp "$ICON_SRC" "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/eigna-bots.png"
chmod 644 "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/eigna-bots.png"

cat > "$PKG_ROOT/usr/share/applications/eigna-bots.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Eigna Bots
Comment=Native GPU-accelerated Eigna Bots desktop workspace
Exec=/usr/bin/eigna-bots %u
Icon=eigna-bots
Categories=Utility;Development;
MimeType=x-scheme-handler/eigna;x-scheme-handler/eigna-bots;
Terminal=false
StartupWMClass=eigna-bots-desktop
EOF
chmod 644 "$PKG_ROOT/usr/share/applications/eigna-bots.desktop"

INSTALLED_SIZE="$(du -sk "$PKG_ROOT/usr" | awk '{print $1}')"

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: eigna-bots
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Eigna Labs <support@eigna.ai>
Homepage: https://bots.eigna.ai
Installed-Size: ${INSTALLED_SIZE}
Depends: libc6, libgtk-3-0t64 | libgtk-3-0, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libvulkan1, libfontconfig1, libasound2t64 | libasound2, libssl3t64 | libssl3, ca-certificates
Description: Eigna Bots native desktop workspace
 Native GPU-accelerated desktop client for Eigna Bots, local AI models,
 and post-quantum encrypted workspaces.
EOF
chmod 644 "$PKG_ROOT/DEBIAN/control"

cat > "$PKG_ROOT/DEBIAN/postinst" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 755 "$PKG_ROOT/DEBIAN/postinst"

cat > "$PKG_ROOT/DEBIAN/postrm" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 755 "$PKG_ROOT/DEBIAN/postrm"

OUT_FILE="$OUT_DIR/Eigna-Bots-${VERSION}-linux-${DEB_ARCH}.deb"
rm -f "$OUT_FILE"

dpkg-deb --root-owner-group --build "$PKG_ROOT" "$OUT_FILE"
dpkg-deb -I "$OUT_FILE"
sha256sum "$OUT_FILE"
echo "Packaged: $OUT_FILE"
