#!/usr/bin/env bash
set -euo pipefail

# Builds a Mac App Store product archive (.pkg) from an App Store-signed app.
# Uses productbuild --component (required by the Mac App Store), with no
# postinstall scripts, so it differs from the Developer ID PKG builder.
#
# Usage:
#   ./build-appstore-pkg.sh --app PATH --identity "Mac Installer Distribution: ..."
#                           --version VERSION [--out DIR]
#   (--identity none builds an unsigned pkg for local structural tests)

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
VERSION="$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.9.0)"
APP="$APP_ROOT/dist/EasyNet.app"
OUT="$APP_ROOT/dist"
IDENTITY=""
PKG_ID="com.easynet.app.pkg"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --app) APP="${2:?}"; shift 2 ;;
    --identity) IDENTITY="${2:?}"; shift 2 ;;
    --version) VERSION="${2:?}"; shift 2 ;;
    --out) OUT="${2:?}"; shift 2 ;;
    -h|--help)
      sed -n '1,14p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

[[ -d "$APP" ]] || { echo "app bundle missing: $APP" >&2; exit 1; }
EXT="$APP/Contents/Library/SystemExtensions/com.easynet.app.tunnel.systemextension"
[[ -d "$EXT" ]] || { echo "app is missing the Network Extension system extension: $APP" >&2; exit 1; }
[[ -f "$APP/Contents/embedded.provisionprofile" ]] || {
  echo "app is missing its Mac App Store provisioning profile: $APP" >&2; exit 1
}
[[ -f "$EXT/Contents/embedded.provisionprofile" ]] || {
  echo "extension is missing its Mac App Store provisioning profile: $EXT" >&2; exit 1
}
[[ -f "$APP/Contents/Resources/PrivacyInfo.xcprivacy" ]] || {
  echo "app is missing PrivacyInfo.xcprivacy: $APP" >&2; exit 1
}
[[ -f "$EXT/Contents/Resources/PrivacyInfo.xcprivacy" ]] || {
  echo "extension is missing PrivacyInfo.xcprivacy: $EXT" >&2; exit 1
}

if [[ -n "$IDENTITY" && "$IDENTITY" != "none" && "$IDENTITY" != "-" ]]; then
  codesign --verify --deep --strict "$APP"
  codesign -d --entitlements :- "$APP" 2>/dev/null | grep -q 'com.apple.security.app-sandbox' || {
    echo "app is not App Sandbox signed: $APP" >&2; exit 1;
  }
  codesign -d --entitlements :- "$EXT" 2>/dev/null | grep -q 'com.apple.security.app-sandbox' || {
    echo "extension is not App Sandbox signed: $EXT" >&2; exit 1;
  }
fi

# App Store validation rejects files that are not readable by non-root users.
chmod -R a+rX "$APP"
mkdir -p "$OUT"
OUT_PKG="$OUT/EasyNet-${VERSION}-appstore.pkg"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/easynet-appstore-pkg.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
UNSIGNED="$TMP/EasyNet-${VERSION}-appstore-unsigned.pkg"

productbuild \
  --component "$APP" /Applications \
  --identifier "$PKG_ID" \
  --version "$VERSION" \
  "$UNSIGNED"

if [[ -n "$IDENTITY" && "$IDENTITY" != "none" && "$IDENTITY" != "-" ]]; then
  productsign --sign "$IDENTITY" "$UNSIGNED" "$OUT_PKG"
  pkgutil --check-signature "$OUT_PKG"
else
  echo "warning: building unsigned App Store pkg (no --identity); not suitable for upload" >&2
  cp "$UNSIGNED" "$OUT_PKG"
fi
(cd "$OUT" && shasum -a 256 "EasyNet-${VERSION}-appstore.pkg" > "EasyNet-${VERSION}-appstore.pkg.sha256")
echo "packaged $OUT_PKG"
ls -lh "$OUT_PKG" "$OUT_PKG.sha256"
