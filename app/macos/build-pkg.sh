#!/usr/bin/env bash
set -euo pipefail

# Builds the macOS installer package for EasyNet:
#   payload: /Applications/EasyNet.app (must already be signed) including the
#            Network Extension system extension.
#   postinstall: removes a legacy EasyNet <= 0.9.0 privileged helper if present.
#
# Usage:
#   ./build-pkg.sh [--app PATH] [--identity "Developer ID Installer: ..."]
#                  [--version VERSION] [--out DIR]

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
REPO_ROOT="$(cd "$APP_ROOT/.." && pwd)"
VERSION="$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.9.0)"
APP="$APP_ROOT/dist/EasyNet.app"
OUT="$APP_ROOT/dist"
IDENTITY=""
PKG_ID="com.easynet.macos.pkg"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --app) APP="${2:?}"; shift 2 ;;
    --identity) IDENTITY="${2:?}"; shift 2 ;;
    --version) VERSION="${2:?}"; shift 2 ;;
    --out) OUT="${2:?}"; shift 2 ;;
    -h|--help)
      sed -n '1,12p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

[[ -d "$APP" ]] || { echo "app bundle missing: $APP" >&2; exit 1; }
[[ -d "$APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension" ]] || {
  echo "app is missing the Network Extension system extension: $APP" >&2
  exit 1
}
[[ -f "$APP/Contents/embedded.provisionprofile" ]] || {
  echo "app is missing its Developer ID provisioning profile: $APP" >&2
  exit 1
}
if [[ -n "$IDENTITY" && "$IDENTITY" != "none" && "$IDENTITY" != "-" ]]; then
  codesign --verify --deep --strict "$APP"
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/easynet-pkg.XXXXXX")"
cleanup() {
  rm -rf "$TMP"
}
trap cleanup EXIT

STAGE="$TMP/root"
SCRIPTS="$TMP/scripts"
mkdir -p "$STAGE/Applications" "$SCRIPTS"
ditto "$APP" "$STAGE/Applications/EasyNet.app"
chmod -R a+rX "$STAGE/Applications/EasyNet.app"
cp "$ROOT/pkg/postinstall" "$SCRIPTS/postinstall"
chmod 0755 "$SCRIPTS/postinstall"

mkdir -p "$OUT"
UNSIGNED="$TMP/EasyNet-${VERSION}-unsigned.pkg"
COMPONENTS="$TMP/components.plist"
pkgbuild --analyze --root "$STAGE" "$COMPONENTS" >/dev/null
# Never relocate the app to an existing copy elsewhere on disk: the payload
# must always install to /Applications.
if /usr/libexec/PlistBuddy -c "Print :0:BundleIsRelocatable" "$COMPONENTS" >/dev/null 2>&1; then
  /usr/libexec/PlistBuddy -c "Set :0:BundleIsRelocatable false" "$COMPONENTS"
else
  /usr/libexec/PlistBuddy -c "Add :0:BundleIsRelocatable bool false" "$COMPONENTS"
fi
pkgbuild \
  --root "$STAGE" \
  --component-plist "$COMPONENTS" \
  --scripts "$SCRIPTS" \
  --identifier "$PKG_ID" \
  --version "$VERSION" \
  --install-location "/" \
  --ownership recommended \
  "$UNSIGNED"

OUT_PKG="$OUT/EasyNet-${VERSION}.pkg"
if [[ -n "$IDENTITY" && "$IDENTITY" != "none" && "$IDENTITY" != "-" ]]; then
  productsign --sign "$IDENTITY" "$UNSIGNED" "$OUT_PKG"
  pkgutil --check-signature "$OUT_PKG"
else
  echo "warning: building unsigned pkg (no --identity); not suitable for release" >&2
  cp "$UNSIGNED" "$OUT_PKG"
fi
(cd "$OUT" && shasum -a 256 "EasyNet-${VERSION}.pkg" > "EasyNet-${VERSION}.pkg.sha256")
echo "packaged $OUT_PKG"
ls -lh "$OUT_PKG" "$OUT_PKG.sha256"
