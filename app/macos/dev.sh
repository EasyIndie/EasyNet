#!/usr/bin/env bash
set -euo pipefail

# Fast local macOS development loop (no notarization / PKG build):
#   - build shared UI bundle (debug, no release minify)
#   - build Rust host (debug, incremental)
#   - reuse the notarized Network Extension + embedded profiles from the
#     installed /Applications/EasyNet.app
#   - Developer ID sign a dev app (same bundle id/profile, no notarization)
#   - launch it directly.
# The installed app is closed first; state is shared with
# ~/Library/Application Support/EasyNet.
#
# Usage: ./dev.sh [--no-run] [--release]

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
INSTALLED="${EASYNET_INSTALLED_APP:-/Applications/EasyNet.app}"
DEV_APP="${EASYNET_DEV_APP:-/Applications/EasyNetDev.app}"
IDENTITY="${EASYNET_CODESIGN_IDENTITY:-Developer ID Application: Zhizhou Wang (2N62934Y28)}"
TEAM_ID="${TEAM_ID:-2N62934Y28}"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
RUN=1
CARGO_ARGS=()
HOST_BIN="$APP_ROOT/target/debug/easynet-macos"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-run) RUN=0; shift ;;
    --release) CARGO_ARGS+=(--release); HOST_BIN="$APP_ROOT/target/release/easynet-macos"; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

[[ -d "$INSTALLED" ]] || { echo "missing installed app: $INSTALLED" >&2; exit 1; }
[[ -d "$INSTALLED/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension" ]] || {
  echo "missing installed Network Extension in $INSTALLED" >&2; exit 1
}
[[ -x "$NSH" ]] || { echo "missing nsh at $NSH" >&2; exit 1; }

echo "==> build UI bundle (debug)"
(cd "$APP_ROOT/ui" && "$NSH" build App.tsx --out bundle)

echo "==> build host (debug, incremental)"
(cd "$APP_ROOT" && cargo build -p easynet-macos "${CARGO_ARGS[@]+"${CARGO_ARGS[@]}"}")

echo "==> prepare dev app"
mkdir -p "$DEV_APP/Contents/MacOS" "$DEV_APP/Contents/Resources/ui/bundle" \
  "$DEV_APP/Contents/Resources" "$DEV_APP/Contents/Library/SystemExtensions" \
  "$DEV_APP/Contents/Resources/server"
if [[ ! -f "$DEV_APP/Contents/Info.plist" ]]; then
  cp "$INSTALLED/Contents/Info.plist" "$DEV_APP/Contents/Info.plist"
  cp "$INSTALLED/Contents/embedded.provisionprofile" "$DEV_APP/Contents/embedded.provisionprofile"
  cp "$INSTALLED/Contents/Resources/AppIcon.icns" "$DEV_APP/Contents/Resources/AppIcon.icns"
  ditto "$INSTALLED/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension" \
    "$DEV_APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension"
fi
ARCH="$(uname -m)"
swiftc -O -swift-version 5 -target "$ARCH-apple-macosx14.0" \
  -framework AVFoundation -framework AppKit -framework CoreImage \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$ROOT/qr-scan/Info.plist" \
  "$ROOT/qr-scan/main.swift" -o "$DEV_APP/Contents/Resources/easynet-qr-scan"
chmod 0755 "$DEV_APP/Contents/Resources/easynet-qr-scan"
swiftc -O -swift-version 5 -target "$ARCH-apple-macosx14.0" \
  -framework AppKit -framework WebKit \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$ROOT/oauth-login/Info.plist" \
  "$APP_ROOT/shared/apple/CloudflareOAuthPolicy.swift" "$ROOT/oauth-login/main.swift" -o "$DEV_APP/Contents/Resources/easynet-cloudflare-oauth"
chmod 0755 "$DEV_APP/Contents/Resources/easynet-cloudflare-oauth"
# Always refresh the Network Extension/profile if the installed app changed.
if [[ "$INSTALLED/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension/Contents/Info.plist" -nt "$DEV_APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension/Contents/Info.plist" ]]; then
  rm -rf "$DEV_APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension"
  ditto "$INSTALLED/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension" \
    "$DEV_APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension"
  cp "$INSTALLED/Contents/embedded.provisionprofile" "$DEV_APP/Contents/embedded.provisionprofile"
fi
cp "$HOST_BIN" "$DEV_APP/Contents/MacOS/EasyNet"
chmod 0755 "$DEV_APP/Contents/MacOS/EasyNet"
rm -rf "$DEV_APP/Contents/Resources/ui/bundle"
mkdir -p "$DEV_APP/Contents/Resources/ui/bundle"
cp "$APP_ROOT/ui/bundle/bundle.js" "$APP_ROOT/ui/bundle/bundle.nshc" \
  "$APP_ROOT/ui/bundle/app.json" "$APP_ROOT/ui/bundle/capabilities.json" \
  "$DEV_APP/Contents/Resources/ui/bundle/"
rm -rf "$DEV_APP/Contents/Resources/server"
mkdir -p "$DEV_APP/Contents/Resources/server"
cp -R "$REPO_ROOT/server/." "$DEV_APP/Contents/Resources/server/"
chmod -R a+rX "$DEV_APP"

TMP_ENT="$(mktemp "${TMPDIR:-/tmp}/easynet-dev-ent.XXXXXX")"
trap 'rm -f "$TMP_ENT"' EXIT
sed -e "s/@TEAM_ID@/$TEAM_ID/g" "$ROOT/ne/Host.entitlements.in" > "$TMP_ENT"
codesign --force --options runtime --timestamp=none \
  --entitlements "$ROOT/qr-scan/QRScanner.entitlements" --sign "$IDENTITY" \
  "$DEV_APP/Contents/Resources/easynet-qr-scan" >/dev/null
codesign --force --options runtime --timestamp=none --sign "$IDENTITY" \
  "$DEV_APP/Contents/Resources/easynet-cloudflare-oauth" >/dev/null
codesign --force --options runtime --timestamp=none \
  --entitlements "$TMP_ENT" --sign "$IDENTITY" "$DEV_APP" >/dev/null
codesign --verify --deep --strict --verbose=2 "$DEV_APP"

if [[ "$RUN" -eq 0 ]]; then
  echo "built $DEV_APP"
  exit 0
fi

# Stop any running EasyNet instance (installed or dev) so the dev build is the
# one showing the window; state is shared.
pkill -f "$INSTALLED/Contents/MacOS/EasyNet" 2>/dev/null || true
pkill -f "$DEV_APP/Contents/MacOS/EasyNet" 2>/dev/null || true
sleep 1
# Launch through LaunchServices so TCC attributes camera access to EasyNet
# (not to the terminal/agent that ran this script).
open -n "$DEV_APP"
echo "launched dev app: $DEV_APP"
