#!/usr/bin/env bash
set -euo pipefail

# Builds the macOS Network Extension system extension bundle:
#   com.easynet.app.tunnel.systemextension
# It shares PacketTunnelProvider.swift with the iOS Packet Tunnel extension and
# embeds Libbox.xcframework (sing-box libbox).
#
# Usage:
#   ./build-extension.sh --out DIR [--libbox PATH] [--version VERSION]
#                        [--build BUILD] [--arch arm64|x86_64]
#                        [--identity ID] [--profile PROVISIONPROFILE]
#                        [--entitlements-in PATH] [--team TEAM_ID]

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
OUT="$APP_ROOT/dist"
LIBBOX="${LIBBOX_MAC_XCFRAMEWORK:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework}"
VERSION="$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.9.0)"
BUILD="1"
ARCH="$(uname -m)"
IDENTITY=""
PROFILE=""
ENTITLEMENTS_IN="$ROOT/ne/Extension.entitlements.in"
TEAM_ID="${TEAM_ID:-2N62934Y28}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) OUT="${2:?}"; shift 2 ;;
    --libbox) LIBBOX="${2:?}"; shift 2 ;;
    --version) VERSION="${2:?}"; shift 2 ;;
    --build) BUILD="${2:?}"; shift 2 ;;
    --arch) ARCH="${2:?}"; shift 2 ;;
    --identity) IDENTITY="${2:?}"; shift 2 ;;
    --profile) PROFILE="${2:?}"; shift 2 ;;
    --entitlements-in) ENTITLEMENTS_IN="${2:?}"; shift 2 ;;
    --team) TEAM_ID="${2:?}"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [[ "$LIBBOX" == "$REPO_ROOT/tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework" ]]; then
  python3 "$REPO_ROOT/tools/libbox.py" macos
fi
[[ -d "$LIBBOX" ]] || {
  echo "missing macOS Libbox.xcframework at $LIBBOX (run python3 tools/libbox.py macos)" >&2
  exit 1
}
SHARED_PROVIDER="$APP_ROOT/shared/apple/PacketTunnelProvider.swift"
[[ -f "$SHARED_PROVIDER" ]] || { echo "missing $SHARED_PROVIDER" >&2; exit 1; }
[[ -f "$ENTITLEMENTS_IN" ]] || { echo "missing extension entitlements template: $ENTITLEMENTS_IN" >&2; exit 1; }
command -v xcrun >/dev/null || { echo "xcrun is required" >&2; exit 1; }

FRAMEWORK=""
for slice in "$LIBBOX"/macos-*; do
  candidate="$slice/Libbox.framework"
  if [[ -d "$candidate" ]] && lipo -archs "$candidate/Libbox" 2>/dev/null | tr ' ' '\n' | grep -qx "$ARCH"; then
    FRAMEWORK="$candidate"
    break
  fi
done
[[ -n "$FRAMEWORK" ]] || {
  echo "no macOS Libbox slice for $ARCH in $LIBBOX" >&2
  find "$LIBBOX" -maxdepth 3 -type d -print >&2
  exit 1
}

BUNDLE="$OUT/com.easynet.app.tunnel.systemextension"
CONTENTS="$BUNDLE/Contents"
rm -rf "$BUNDLE"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
FRAMEWORK_DIR="$(dirname "$FRAMEWORK")"

sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUILD@/$BUILD/g" -e "s/@TEAM_ID@/$TEAM_ID/g" \
  "$ROOT/ne/Info.plist.in" > "$CONTENTS/Info.plist"
plutil -lint "$CONTENTS/Info.plist" >/dev/null

SWIFT_SOURCES=("$ROOT/ne/main.swift" "$SHARED_PROVIDER")
xcrun --sdk macosx swiftc -O -swift-version 5 \
  -target "$ARCH-apple-macosx14.0" \
  -module-name MacTunnel \
  -F "$FRAMEWORK_DIR" -framework Libbox \
  -framework NetworkExtension -framework Network -lresolv \
  -emit-executable "${SWIFT_SOURCES[@]}" \
  -o "$CONTENTS/MacOS/MacTunnel"
chmod 0755 "$CONTENTS/MacOS/MacTunnel"
PRIVACY_MANIFEST="$APP_ROOT/shared/apple/PrivacyInfo.xcprivacy"
if [[ -f "$PRIVACY_MANIFEST" ]]; then
  cp "$PRIVACY_MANIFEST" "$CONTENTS/Resources/PrivacyInfo.xcprivacy"
  chmod 0644 "$CONTENTS/Resources/PrivacyInfo.xcprivacy"
fi

if [[ -n "$IDENTITY" && "$IDENTITY" != "-" && "$IDENTITY" != "none" ]]; then
  [[ -f "$PROFILE" ]] || { echo "missing tunnel provisioning profile: $PROFILE" >&2; exit 1; }
  cp "$PROFILE" "$CONTENTS/embedded.provisionprofile"
  chmod 0644 "$CONTENTS/embedded.provisionprofile"
fi
chmod -R a+rX "$BUNDLE"

TMP_ENTITLEMENTS="$(mktemp "${TMPDIR:-/tmp}/easynet-ext-ent.XXXXXX")"
trap 'rm -f "$TMP_ENTITLEMENTS"' EXIT
sed -e "s/@TEAM_ID@/$TEAM_ID/g" "$ENTITLEMENTS_IN" > "$TMP_ENTITLEMENTS"
plutil -lint "$TMP_ENTITLEMENTS" >/dev/null
if [[ -z "$IDENTITY" || "$IDENTITY" == "none" || "$IDENTITY" == "-" ]]; then
  codesign --force --options runtime --entitlements "$TMP_ENTITLEMENTS" --sign - "$BUNDLE" >/dev/null
else
  codesign --force --options runtime --timestamp \
    --entitlements "$TMP_ENTITLEMENTS" \
    --sign "$IDENTITY" "$BUNDLE" >/dev/null
  chmod -R a+rX "$BUNDLE"
  codesign --verify --strict --verbose=2 "$BUNDLE"
fi
echo "built $BUNDLE ($ARCH)"
