#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION_FILE="$ROOT/VERSION"
[[ -s "$VERSION_FILE" ]] || { echo "missing VERSION file" >&2; exit 1; }
VERSION="$(tr -d '[:space:]' < "$VERSION_FILE")"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "invalid VERSION: $VERSION" >&2; exit 1; }
fail=0
check() {
  local file="$1" pattern="$2"
  if [[ ! -f "$ROOT/$file" ]] || ! grep -Fq -- "$pattern" "$ROOT/$file"; then
    echo "FAIL: $file does not contain $pattern" >&2
    fail=1
  fi
}
check "core/Cargo.toml" "version = \"$VERSION\""
check "core/mobile-bridge/Cargo.toml" "version = \"$VERSION\""
check "core/ios-ffi/Cargo.toml" "version = \"$VERSION\""
check "core/android-jni/Cargo.toml" "version = \"$VERSION\""
check "app/macos/host/Cargo.toml" "version = \"$VERSION\""
check "app/macos/helper/Cargo.toml" "version = \"$VERSION\""
check "app/ui/nsh.json" "\"version\": \"$VERSION\""
check "app/ui/App.tsx" "value=\"$VERSION\""
check "app/ios/project.yml" "MARKETING_VERSION: \"$VERSION\""
check "app/ios/release-ios.sh" "VERSION_NAME=\"\${VERSION_NAME:-$VERSION}\""
check "app/android/src/com/easynet/android/EasyNetVpnService.kt" "appVersion = \"$VERSION\""
check ".github/workflows/android-release.yml" "default: \"$VERSION\""
check ".github/workflows/ios-release.yml" "default: \"$VERSION\""
exit "$fail"
