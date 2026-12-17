#!/usr/bin/env bash
set -euo pipefail

# Packages EasyNet.app for the current macOS architecture:
#   Contents/MacOS/EasyNet
#   Contents/Resources/ui/bundle/             NSH bundle
#   Contents/Resources/scripts/               server-side Bash tool (for deploy)
#   Contents/Resources/easynet-tunnel-helper  root helper binary
#   Contents/Resources/sing-box               pinned sing-box binary
#   Contents/Resources/install-helper.sh      root launchd installer
#   Contents/Resources/LICENSE
#
# Usage:
#   ./package.sh [--no-build] [--identity ID] [--sing-box PATH] [--out DIR]
# Env: EASYNET_SINGBOX, EASYNET_CODESIGN_IDENTITY (default: ad-hoc "-")

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
VERSION="0.2.0"
IDENTITY="${EASYNET_CODESIGN_IDENTITY:--}"
SING_BOX="${EASYNET_SINGBOX:-/opt/homebrew/bin/sing-box}"
OUT="$APP_ROOT/dist"
BUILD=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-build) BUILD=0; shift ;;
    --identity) IDENTITY="${2:?}"; shift 2 ;;
    --sing-box) SING_BOX="${2:?}"; shift 2 ;;
    --out) OUT="${2:?}"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [[ "$BUILD" -eq 1 ]]; then
  (cd "$APP_ROOT" && cargo build --release -p easynet-macos -p easynet-tunnel-helper)
fi
HOST="$APP_ROOT/target/release/easynet-macos"
HELPER="$APP_ROOT/target/release/easynet-tunnel-helper"
UI_BUNDLE="$APP_ROOT/ui/bundle"

[[ -x "$HOST" ]] || { echo "host binary missing: $HOST" >&2; exit 1; }
[[ -x "$HELPER" ]] || { echo "helper binary missing: $HELPER" >&2; exit 1; }
[[ -x "$SING_BOX" ]] || { echo "sing-box binary missing: $SING_BOX" >&2; exit 1; }
if [[ ! -f "$UI_BUNDLE/bundle.js" ]]; then
  command -v nsh >/dev/null || { echo "missing $UI_BUNDLE/bundle.js and nsh not on PATH" >&2; exit 1; }
  (cd "$APP_ROOT/ui" && nsh build App.tsx --release --out bundle)
fi

for bin in "$HOST" "$HELPER" "$SING_BOX"; do
  if otool -L "$bin" | awk 'NR > 1 { print $1 }' | grep -vE '^(/System/|/usr/lib/|@rpath/|@loader_path/)' | grep -q .; then
    echo "non-system library dependency in $bin:" >&2
    otool -L "$bin" | awk 'NR > 1 { print "  " $1 }' >&2
    exit 1
  fi
done

HOST_ARCH="$(lipo -archs "$HOST" | awk '{print $1}')"
SING_BOX_ARCH="$(lipo -archs "$SING_BOX" | awk '{print $1}')"
if [[ "$HOST_ARCH" != "$SING_BOX_ARCH" ]]; then
  echo "architecture mismatch: host $HOST_ARCH vs sing-box $SING_BOX_ARCH" >&2
  exit 1
fi

APP="$OUT/EasyNet.app"
CONTENTS="$APP/Contents"
RESOURCES="$CONTENTS/Resources"
rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$RESOURCES/ui/bundle" "$RESOURCES/scripts"
cp "$HOST" "$CONTENTS/MacOS/EasyNet"
chmod 0755 "$CONTENTS/MacOS/EasyNet"
cp "$UI_BUNDLE"/bundle.js "$UI_BUNDLE"/bundle.nshc "$UI_BUNDLE"/app.json "$UI_BUNDLE"/capabilities.json "$RESOURCES/ui/bundle/"
cp -R "$REPO_ROOT/scripts/." "$RESOURCES/scripts/"
cp "$HELPER" "$RESOURCES/easynet-tunnel-helper"
cp "$SING_BOX" "$RESOURCES/sing-box"
cp "$ROOT/install-helper.sh" "$RESOURCES/install-helper.sh"
cp "$ROOT/AppIcon.icns" "$RESOURCES/AppIcon.icns"
cp "$APP_ROOT/THIRD_PARTY_NOTICES.md" "$RESOURCES/THIRD_PARTY_NOTICES.md"
cp "$ROOT/third_party/sing-box-LICENSE" "$RESOURCES/sing-box-LICENSE"
cp "$REPO_ROOT/LICENSE" "$RESOURCES/LICENSE"
chmod 0755 "$RESOURCES/easynet-tunnel-helper" "$RESOURCES/sing-box" "$RESOURCES/install-helper.sh"

cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>EasyNet</string>
  <key>CFBundleIdentifier</key><string>com.easynet.macos</string>
  <key>CFBundleName</key><string>EasyNet</string>
  <key>CFBundleDisplayName</key><string>EasyNet</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
</dict>
</plist>
PLIST
plutil -lint "$CONTENTS/Info.plist" >/dev/null

if [[ "$IDENTITY" == "-" ]]; then
  codesign --force --deep --sign - "$APP" >/dev/null
else
  # Sign nested Mach-O binaries first with hardened runtime + secure timestamp,
  # then the app bundle itself.
  for nested in "$RESOURCES/easynet-tunnel-helper" "$RESOURCES/sing-box"; do
    codesign --force --options runtime --timestamp --sign "$IDENTITY" "$nested" >/dev/null
  done
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP" >/dev/null
fi
codesign --verify --deep --strict "$APP"
echo "packaged $APP ($HOST_ARCH, codesign identity: ${IDENTITY:-none})"
du -sh "$APP"
