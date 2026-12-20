#!/usr/bin/env bash
set -euo pipefail

# Packages EasyNet.app for the current macOS architecture:
#   Contents/MacOS/EasyNet
#   Contents/Resources/ui/bundle/             NSH bundle
#   Contents/Resources/server/               server-side Bash tool (for deploy)
#   Contents/Resources/easynet-tunnel-helper  root helper binary
#   Contents/Resources/easynet-qr-scan        camera QR scanner helper (Swift)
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
VERSION="$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.9.0)"
IDENTITY="${EASYNET_CODESIGN_IDENTITY:--}"
SING_BOX="${EASYNET_SINGBOX:-}"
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
QR_SOURCE="$ROOT/qr-scan/main.swift"
QR_PLIST="$ROOT/qr-scan/Info.plist"

[[ -x "$HOST" ]] || { echo "host binary missing: $HOST" >&2; exit 1; }
[[ -x "$HELPER" ]] || { echo "helper binary missing: $HELPER" >&2; exit 1; }
if [[ ! -f "$QR_SOURCE" || ! -f "$QR_PLIST" ]]; then
  echo "QR scanner source missing under $ROOT/qr-scan" >&2
  exit 1
fi
command -v swiftc >/dev/null || { echo "swiftc is required to build the macOS QR scanner helper" >&2; exit 1; }

if [[ -z "$SING_BOX" ]]; then
  ARCH="$(uname -m)"
  case "$ARCH" in
    arm64) SING_BOX_ARCH_NAME="darwin-arm64"; SING_BOX_SHA="925c5382eca8492b0150f868a6db20b18290a38700e621724b3703fd453e032d" ;;
    x86_64) SING_BOX_ARCH_NAME="darwin-amd64"; SING_BOX_SHA="b0bfb0dc70a5fc708710b9f5ea98b9ee76d40fa4169928d25d73edc4331df2fe" ;;
    *) echo "unsupported architecture: $ARCH" >&2; exit 1 ;;
  esac
  SING_BOX_VERSION="1.14.2"
  CACHE_DIR="$APP_ROOT/.cache/sing-box-$SING_BOX_VERSION-$SING_BOX_ARCH_NAME"
  if [[ ! -x "$CACHE_DIR/sing-box" ]]; then
    mkdir -p "$CACHE_DIR"
    TARBALL="$CACHE_DIR/sing-box.tar.gz"
    curl -fsSL -o "$TARBALL" "https://github.com/SagerNet/sing-box/releases/download/v$SING_BOX_VERSION/sing-box-$SING_BOX_VERSION-$SING_BOX_ARCH_NAME.tar.gz"
    printf '%s  %s\n' "$SING_BOX_SHA" "$TARBALL" | shasum -a 256 -c - >/dev/null
    tar -xzf "$TARBALL" -C "$CACHE_DIR"
    install -m 0755 "$CACHE_DIR/sing-box-$SING_BOX_VERSION-$SING_BOX_ARCH_NAME/sing-box" "$CACHE_DIR/sing-box"
    rm -rf "$TARBALL" "$CACHE_DIR/sing-box-$SING_BOX_VERSION-$SING_BOX_ARCH_NAME"
  fi
  SING_BOX="$CACHE_DIR/sing-box"
fi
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
mkdir -p "$CONTENTS/MacOS" "$RESOURCES/ui/bundle" "$RESOURCES/server"
cp "$HOST" "$CONTENTS/MacOS/EasyNet"
chmod 0755 "$CONTENTS/MacOS/EasyNet"
cp "$UI_BUNDLE"/bundle.js "$UI_BUNDLE"/bundle.nshc "$UI_BUNDLE"/app.json "$UI_BUNDLE"/capabilities.json "$RESOURCES/ui/bundle/"
cp -R "$REPO_ROOT/server/." "$RESOURCES/server/"
cp "$HELPER" "$RESOURCES/easynet-tunnel-helper"
cp "$SING_BOX" "$RESOURCES/sing-box"
cp "$ROOT/install-helper.sh" "$RESOURCES/install-helper.sh"
swiftc -O -swift-version 5 -target "$HOST_ARCH-apple-macosx14.0" \
  -framework AVFoundation -framework AppKit -framework CoreImage \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$QR_PLIST" \
  "$QR_SOURCE" -o "$RESOURCES/easynet-qr-scan"
chmod 0755 "$RESOURCES/easynet-qr-scan"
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
  <key>NSCameraUsageDescription</key><string>扫描订阅二维码以导入第三方配置。</string>
</dict>
</plist>
PLIST
plutil -lint "$CONTENTS/Info.plist" >/dev/null

if [[ -z "$IDENTITY" || "$IDENTITY" == "none" ]]; then
  :
elif [[ "$IDENTITY" == "-" ]]; then
  codesign --force --deep --sign - "$APP" >/dev/null
else
  # Sign nested Mach-O binaries first with hardened runtime + secure timestamp,
  # then the app bundle itself.
  for nested in "$RESOURCES/easynet-tunnel-helper" "$RESOURCES/easynet-qr-scan" "$RESOURCES/sing-box"; do
    codesign --force --options runtime --timestamp --sign "$IDENTITY" "$nested" >/dev/null
  done
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP" >/dev/null
fi
if [[ -n "$IDENTITY" && "$IDENTITY" != "none" ]]; then
  codesign --verify --deep --strict "$APP"
fi
echo "packaged $APP ($HOST_ARCH, codesign identity: ${IDENTITY:-none})"
du -sh "$APP"
