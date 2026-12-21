#!/usr/bin/env bash
set -euo pipefail

# Packages EasyNet.app for the current macOS architecture:
#   Contents/MacOS/EasyNet
#   Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension
#   Contents/Resources/ui/bundle/             NSH bundle
#   Contents/Resources/server/               server-side Bash tool (for deploy)
#   Contents/Resources/easynet-qr-scan        camera QR scanner helper (Swift)
#   Contents/Resources/LICENSE
# The Packet Tunnel is the same Network Extension implementation as iOS
# (PacketTunnelProvider.swift + libbox); no root helper or sing-box CLI is used.
#
# Usage:
#   ./package.sh [--no-build] [--identity ID] [--out DIR]
#                [--profile PATH] [--tunnel-profile PATH]
#                [--libbox PATH] [--build-number N]
# Env: EASYNET_CODESIGN_IDENTITY (default: ad-hoc "-"),
#      EASYNET_MACOS_PROFILE, EASYNET_MACOS_TUNNEL_PROFILE,
#      LIBBOX_MAC_XCFRAMEWORK.

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
VERSION="$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.9.0)"
IDENTITY="${EASYNET_CODESIGN_IDENTITY:--}"
PROFILE="${EASYNET_MACOS_PROFILE:-}"
TUNNEL_PROFILE="${EASYNET_MACOS_TUNNEL_PROFILE:-}"
LIBBOX="${LIBBOX_MAC_XCFRAMEWORK:-}"
BUILD_NUMBER="${EASYNET_BUILD_NUMBER:-1}"
OUT="$APP_ROOT/dist"
BUILD=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-build) BUILD=0; shift ;;
    --identity) IDENTITY="${2:?}"; shift 2 ;;
    --profile) PROFILE="${2:?}"; shift 2 ;;
    --tunnel-profile) TUNNEL_PROFILE="${2:?}"; shift 2 ;;
    --libbox) LIBBOX="${2:?}"; shift 2 ;;
    --build-number) BUILD_NUMBER="${2:?}"; shift 2 ;;
    --out) OUT="${2:?}"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [[ "$BUILD" -eq 1 ]]; then
  (cd "$APP_ROOT" && cargo build --release -p easynet-macos)
fi
HOST="$APP_ROOT/target/release/easynet-macos"
UI_BUNDLE="$APP_ROOT/ui/bundle"
QR_SOURCE="$ROOT/qr-scan/main.swift"
QR_PLIST="$ROOT/qr-scan/Info.plist"
OAUTH_SOURCE="$ROOT/oauth-login/main.swift"
OAUTH_PLIST="$ROOT/oauth-login/Info.plist"

[[ -x "$HOST" ]] || { echo "host binary missing: $HOST" >&2; exit 1; }
if [[ ! -f "$QR_SOURCE" || ! -f "$QR_PLIST" ]]; then
  echo "QR scanner source missing under $ROOT/qr-scan" >&2
  exit 1
fi
if [[ ! -f "$OAUTH_SOURCE" || ! -f "$OAUTH_PLIST" ]]; then
  echo "Cloudflare OAuth helper source missing under $ROOT/oauth-login" >&2
  exit 1
fi
command -v swiftc >/dev/null || { echo "swiftc is required to build the macOS QR scanner helper" >&2; exit 1; }
command -v nsh >/dev/null || { echo "nsh is required to build the shared UI bundle" >&2; exit 1; }
(cd "$APP_ROOT/ui" && nsh build App.tsx --release --out bundle)

if [[ -z "$LIBBOX" ]]; then
  LIBBOX="$REPO_ROOT/tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework"
fi

HOST_ARCH="$(lipo -archs "$HOST" | awk '{print $1}')"
APP="$OUT/EasyNet.app"
CONTENTS="$APP/Contents"
RESOURCES="$CONTENTS/Resources"
rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$RESOURCES/ui/bundle" "$RESOURCES/server" "$CONTENTS/Library/SystemExtensions"
cp "$HOST" "$CONTENTS/MacOS/EasyNet"
chmod 0755 "$CONTENTS/MacOS/EasyNet"
cp "$UI_BUNDLE"/bundle.js "$UI_BUNDLE"/bundle.nshc "$UI_BUNDLE"/app.json "$UI_BUNDLE"/capabilities.json "$RESOURCES/ui/bundle/"
cp -R "$REPO_ROOT/server/." "$RESOURCES/server/"
swiftc -O -swift-version 5 -target "$HOST_ARCH-apple-macosx14.0" \
  -framework AVFoundation -framework AppKit -framework CoreImage \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$QR_PLIST" \
  "$QR_SOURCE" -o "$RESOURCES/easynet-qr-scan"
chmod 0755 "$RESOURCES/easynet-qr-scan"
swiftc -O -swift-version 5 -target "$HOST_ARCH-apple-macosx14.0" \
  -framework AppKit -framework WebKit \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$OAUTH_PLIST" \
  "$APP_ROOT/shared/apple/CloudflareOAuthPolicy.swift" "$OAUTH_SOURCE" -o "$RESOURCES/easynet-cloudflare-oauth"
chmod 0755 "$RESOURCES/easynet-cloudflare-oauth"
cp "$ROOT/AppIcon.icns" "$RESOURCES/AppIcon.icns"
cp "$APP_ROOT/THIRD_PARTY_NOTICES.md" "$RESOURCES/THIRD_PARTY_NOTICES.md"
cp "$ROOT/third_party/sing-box-LICENSE" "$RESOURCES/sing-box-LICENSE"
cp "$REPO_ROOT/LICENSE" "$RESOURCES/LICENSE"

EXT_ARGS=(--out "$CONTENTS/Library/SystemExtensions" --libbox "$LIBBOX" \
  --version "$VERSION" --build "$BUILD_NUMBER" --arch "$HOST_ARCH" --identity "$IDENTITY")
if [[ -n "$TUNNEL_PROFILE" ]]; then
  EXT_ARGS+=(--profile "$TUNNEL_PROFILE")
fi
"$ROOT/build-extension.sh" "${EXT_ARGS[@]}"
EXT_BUNDLE="$CONTENTS/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension"
EXT_EXEC="$EXT_BUNDLE/Contents/MacOS/MacTunnel"

for bin in "$CONTENTS/MacOS/EasyNet" "$RESOURCES/easynet-qr-scan" "$RESOURCES/easynet-cloudflare-oauth" "$EXT_EXEC"; do
  if otool -L "$bin" | awk 'NR > 1 { print $1 }' | grep -vE '^(/System/|/usr/lib/|@rpath/|@loader_path/)' | grep -q .; then
    echo "non-system library dependency in $bin:" >&2
    otool -L "$bin" | awk 'NR > 1 { print "  " $1 }' >&2
    exit 1
  fi
done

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
  <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSCameraUsageDescription</key><string>扫描订阅二维码以导入第三方配置。</string>
  <key>NSSystemExtensionUsageDescription</key><string>EasyNet uses a Network Extension to connect to your own VPN server.</string>
</dict>
</plist>
PLIST
plutil -lint "$CONTENTS/Info.plist" >/dev/null

# Builds may run with a restrictive umask (e.g. release workflow uses
# umask 077 to protect credentials). The installed app must stay readable by
# the console user, so normalize bundle permissions before signing.
chmod -R a+rX "$APP"

TMP_SIGN="$(mktemp -d "${TMPDIR:-/tmp}/easynet-sign.XXXXXX")"
trap 'rm -rf "$TMP_SIGN"' EXIT
HOST_ENTITLEMENTS="$TMP_SIGN/Host.entitlements"
sed -e "s/@TEAM_ID@/${TEAM_ID:-2N62934Y28}/g" "$ROOT/ne/Host.entitlements.in" > "$HOST_ENTITLEMENTS"
plutil -lint "$HOST_ENTITLEMENTS" >/dev/null

if [[ -z "$IDENTITY" || "$IDENTITY" == "none" ]]; then
  :
elif [[ "$IDENTITY" == "-" ]]; then
  codesign --force --options runtime --entitlements "$ROOT/qr-scan/QRScanner.entitlements" --sign - "$RESOURCES/easynet-qr-scan" >/dev/null
  codesign --force --options runtime --sign - "$RESOURCES/easynet-cloudflare-oauth" >/dev/null
  codesign --force --options runtime --entitlements "$HOST_ENTITLEMENTS" --sign - "$APP" >/dev/null
else
  [[ -f "$PROFILE" ]] || { echo "missing host provisioning profile: $PROFILE" >&2; exit 1; }
  cp "$PROFILE" "$CONTENTS/embedded.provisionprofile"
  chmod 0644 "$CONTENTS/embedded.provisionprofile"
  codesign --force --options runtime --timestamp --entitlements "$ROOT/qr-scan/QRScanner.entitlements" --sign "$IDENTITY" "$RESOURCES/easynet-qr-scan" >/dev/null
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$RESOURCES/easynet-cloudflare-oauth" >/dev/null
  codesign --force --options runtime --timestamp --entitlements "$HOST_ENTITLEMENTS" --sign "$IDENTITY" "$APP" >/dev/null
fi
if [[ -n "$IDENTITY" && "$IDENTITY" != "none" ]]; then
  codesign --verify --deep --strict --verbose=2 "$APP"
fi
echo "packaged $APP ($HOST_ARCH, codesign identity: ${IDENTITY:-none})"
du -sh "$APP"
