#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(awk -F'"' '/^version = / {print $2; exit}' "$ROOT_DIR/desktop-gpui/Cargo.toml")}"
OUT_DIR="${2:-$ROOT_DIR/desktop-gpui/dist}"
INSTALL_APP="${3:-}"
if [[ -z "${BIN_PATH:-}" ]]; then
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

mkdir -p "$OUT_DIR"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

APP_DIR="$WORK_DIR/Eigna Bots.app"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources/characters/eigna-bots"

cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/eigna-bots-desktop"
chmod +x "$APP_DIR/Contents/MacOS/eigna-bots-desktop"
cp "$ROOT_DIR/desktop-gpui/assets/icon.icns" "$APP_DIR/Contents/Resources/AppIcon.icns"
cp "$ROOT_DIR/desktop-gpui/assets/avatars/"*.webp "$APP_DIR/Contents/Resources/characters/eigna-bots/"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDisplayName</key>
	<string>Eigna Bots</string>
	<key>CFBundleExecutable</key>
	<string>eigna-bots-desktop</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundleIdentifier</key>
	<string>ai.eigna.bots.desktop</string>
	<key>CFBundleName</key>
	<string>Eigna Bots</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>${VERSION}</string>
	<key>CFBundleVersion</key>
	<string>${VERSION}</string>
	<key>CFBundleURLTypes</key>
	<array>
		<dict>
			<key>CFBundleTypeRole</key>
			<string>Viewer</string>
			<key>CFBundleURLName</key>
			<string>ai.eigna.bots.protocol</string>
			<key>CFBundleURLSchemes</key>
			<array>
				<string>eigna</string>
			</array>
		</dict>
	</array>
	<key>LSMinimumSystemVersion</key>
	<string>13.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSMicrophoneUsageDescription</key>
	<string>Eigna Bots uses your microphone for voice dictation, Duplex Voice conversations, and voice cloning.</string>
</dict>
</plist>
EOF

ENTITLEMENTS_PATH="$ROOT_DIR/desktop-gpui/scripts/entitlements.plist"
if [[ ! -f "$ENTITLEMENTS_PATH" ]]; then
  echo "error: macOS entitlements file not found at $ENTITLEMENTS_PATH" >&2
  exit 1
fi

SIGN_IDENTITY="${SIGN_IDENTITY:-}"
REQUIRE_DEVELOPER_ID="${REQUIRE_DEVELOPER_ID:-0}"
KEYCHAIN_PATH="${KEYCHAIN_PATH:-}"
KEYCHAIN_ARGS=()
if [[ -n "$KEYCHAIN_PATH" ]]; then
  KEYCHAIN_ARGS=(--keychain "$KEYCHAIN_PATH")
fi

if [[ -z "$SIGN_IDENTITY" ]]; then
  if [[ -z "${CI:-}" ]]; then
    IDENTITIES="$(security find-identity -v -p codesigning ${KEYCHAIN_PATH:+"$KEYCHAIN_PATH"} 2>/dev/null || true)"
    SIGN_IDENTITY="$(printf '%s\n' "$IDENTITIES" | awk -F'"' '/Developer ID Application:/ {print $2; exit}')"
    if [[ -z "$SIGN_IDENTITY" && "$REQUIRE_DEVELOPER_ID" != "1" ]]; then
      SIGN_IDENTITY="$(printf '%s\n' "$IDENTITIES" | awk -F'"' '/Apple Development:/ {print $2; exit}')"
    fi
  fi
  if [[ -z "$SIGN_IDENTITY" ]]; then
    if [[ "$REQUIRE_DEVELOPER_ID" == "1" ]]; then
      echo "error: REQUIRE_DEVELOPER_ID=1 but no Developer ID Application signing identity was provided or found." >&2
      exit 1
    fi
    SIGN_IDENTITY="-"
  fi
fi

if [[ "$REQUIRE_DEVELOPER_ID" == "1" && "$SIGN_IDENTITY" != *"Developer ID Application"* ]]; then
  echo "error: REQUIRE_DEVELOPER_ID=1 requires a 'Developer ID Application' identity (got '$SIGN_IDENTITY')." >&2
  exit 1
fi

if [[ "$SIGN_IDENTITY" != "-" ]]; then
  echo "Signing app bundle with identity: $SIGN_IDENTITY"
  # Sign any embedded shared libraries or helpers before signing the outer app bundle.
  while IFS= read -r -d '' embedded; do
    codesign --force --options runtime --timestamp ${KEYCHAIN_ARGS[@]+"${KEYCHAIN_ARGS[@]}"} --sign "$SIGN_IDENTITY" "$embedded"
  done < <(find "$APP_DIR/Contents" -type f \( -name '*.dylib' -o -name '*.so' \) -print0)

  if ! codesign --force --deep --options runtime --entitlements "$ENTITLEMENTS_PATH" --timestamp ${KEYCHAIN_ARGS[@]+"${KEYCHAIN_ARGS[@]}"} --sign "$SIGN_IDENTITY" "$APP_DIR"; then
    if [[ "$REQUIRE_DEVELOPER_ID" == "1" ]]; then
      echo "error: Developer ID codesign failed for $APP_DIR" >&2
      exit 1
    fi
    echo "warning: codesign failed with '$SIGN_IDENTITY' (keychain locked or unavailable); falling back to ad-hoc '-'" >&2
    SIGN_IDENTITY="-"
    codesign --force --deep --entitlements "$ENTITLEMENTS_PATH" --sign - "$APP_DIR"
  fi
else
  echo "Signing app bundle ad-hoc (-)"
  codesign --force --deep --entitlements "$ENTITLEMENTS_PATH" --sign - "$APP_DIR"
fi
codesign --verify --deep --strict --verbose=2 "$APP_DIR"

if [[ "$INSTALL_APP" == "--install-app" ]]; then
  rm -rf "/Applications/Eigna Bots.app"
  ditto "$APP_DIR" "/Applications/Eigna Bots.app"
  codesign --verify --deep --strict "/Applications/Eigna Bots.app"
  echo "Installed signed /Applications/Eigna Bots.app (v${VERSION})"
fi

DMG_STAGE="$WORK_DIR/dmg-stage"
mkdir -p "$DMG_STAGE"
ditto "$APP_DIR" "$DMG_STAGE/Eigna Bots.app"
ln -s /Applications "$DMG_STAGE/Applications"

DMG_PATH="$OUT_DIR/Eigna-Bots-${VERSION}-macos-arm64.dmg"
rm -f "$DMG_PATH"
hdiutil create \
  -volname "Eigna Bots" \
  -srcfolder "$DMG_STAGE" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

if [[ "$SIGN_IDENTITY" != "-" ]]; then
  echo "Signing DMG with identity: $SIGN_IDENTITY"
  codesign --force --timestamp ${KEYCHAIN_ARGS[@]+"${KEYCHAIN_ARGS[@]}"} --sign "$SIGN_IDENTITY" "$DMG_PATH"
  codesign --verify --strict --verbose=2 "$DMG_PATH"
fi

shasum -a 256 "$DMG_PATH"
echo "Packaged: $DMG_PATH"
