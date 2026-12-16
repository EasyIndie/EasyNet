#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
XCODEGEN="${XCODEGEN:-/opt/homebrew/bin/xcodegen}"
DERIVED="${DERIVED_DATA:-$ROOT/build}"

[[ -d "$EMBED_ROOT/.vendor/ios/nsh-embed-ios/NativeShell.xcframework" ]] || {
  echo "missing NativeShell.xcframework under $EMBED_ROOT/.vendor/ios"
  exit 1
}

echo "==> build NSH bundle"
(cd "$EMBED_ROOT/app" && "$NSH" build App.tsx --release --out "$ROOT/nsh")

echo "==> generate Xcode project"
cd "$ROOT"
"$XCODEGEN" generate

echo "==> build for iOS Simulator"
xcodebuild -project EasyNetHost.xcodeproj -scheme EasyNetHost \
  -configuration Debug -sdk iphonesimulator \
  -destination "platform=iOS Simulator,name=iPhone 18 Pro" \
  -derivedDataPath "$DERIVED" build

echo "built $DERIVED/Build/Products/Debug-iphonesimulator/EasyNetHost.app"
