#!/usr/bin/env bash
set -euo pipefail

# Builds the shared NSH UI bundle, the Rust iOS staticlib (XCFFramework), and
# the EasyNet iOS app. Requires macOS + Xcode, xcodegen, NSH 0.10.0, Rust with
# aarch64-apple-ios/aarch64-apple-ios-sim targets, and the NSH/Libbox iOS vendor
# artifacts under tools/spikes/nsh-embed/.vendor/ios (or env overrides).
#
# Usage: build-ios.sh [--device|--simulator] [--debug]
# Default: --simulator release Rust staticlib.

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
XCODEGEN="${XCODEGEN:-/opt/homebrew/bin/xcodegen}"
TARGET="simulator"
CONFIG="Release"
RUST_TARGETS="$REPO_ROOT/core/target"
VENDOR_NSH="${NSH_EMBED_IOS_DIR:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/nsh-embed-ios}"
VENDOR_LIBBOX="${LIBBOX_XCFRAMEWORK:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/Libbox.xcframework}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --device) TARGET="device" ;;
    --simulator) TARGET="simulator" ;;
    --debug) CONFIG="Debug" ;;
    -h|--help)
      sed -n '1,14p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

[[ -x "$NSH" ]] || { echo "missing NSH CLI at $NSH" >&2; exit 1; }
[[ -x "$XCODEGEN" ]] || { echo "missing xcodegen at $XCODEGEN" >&2; exit 1; }
if [[ ! -d "$VENDOR_NSH/NativeShell.xcframework" ]]; then
  if [[ -d "$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/nsh-embed-ios/NativeShell.xcframework" ]]; then
    VENDOR_NSH="$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/nsh-embed-ios"
  else
    echo "missing NativeShell.xcframework; download NSH v0.10.0 nsh-embed-ios.zip into tools/spikes/nsh-embed/.vendor/ios" >&2
    exit 1
  fi
fi
[[ -d "$VENDOR_LIBBOX" ]] || { echo "missing Libbox.xcframework at $VENDOR_LIBBOX" >&2; exit 1; }

echo "==> 1/4 build shared NSH UI bundle"
(cd "$REPO_ROOT/app/ui" && "$NSH" build App.tsx --release --out "$ROOT/nsh")

echo "==> 2/4 build Rust iOS staticlibs + XCFramework"
RUST_PROFILE="release"
[[ "$CONFIG" == "Debug" ]] && RUST_PROFILE="debug"
PROFILE_FLAG=()
[[ "$RUST_PROFILE" == "release" ]] && PROFILE_FLAG=(--release)
if [[ "$TARGET" == "device" ]]; then
  RUST_TARGET="aarch64-apple-ios"
else
  RUST_TARGET="aarch64-apple-ios-sim"
fi
if ! rustup target list --installed | grep -qx "$RUST_TARGET"; then
  echo "installing Rust target $RUST_TARGET"
  rustup target add "$RUST_TARGET"
fi
(cd "$REPO_ROOT/core" && \
  IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build "${PROFILE_FLAG[@]}" -p easynet-ios-ffi --target "$RUST_TARGET")
mkdir -p "$ROOT/vendor"
rm -rf "$ROOT/vendor/EasyNetCore.xcframework"
xcodebuild -create-xcframework \
  -library "$RUST_TARGETS/$RUST_TARGET/$RUST_PROFILE/libeasynet_core_ios.a" \
  -headers "$REPO_ROOT/core/ios-ffi/include" \
  -output "$ROOT/vendor/EasyNetCore.xcframework" >/dev/null

echo "==> 3/4 generate Xcode project"
(cd "$ROOT" && "$XCODEGEN" generate)

echo "==> 4/4 build EasyNet.app ($TARGET, $CONFIG)"
if [[ "$TARGET" == "simulator" ]]; then
  DERIVED="${DERIVED_DATA:-$ROOT/build}"
  xcodebuild -project "$ROOT/EasyNet.xcodeproj" -scheme EasyNet \
    -configuration "$CONFIG" -sdk iphonesimulator \
    -destination "generic/platform=iOS Simulator" \
    -derivedDataPath "$DERIVED" \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=YES CODE_SIGNING_ALLOWED=NO build
  echo "built $DERIVED/Build/Products/${CONFIG}-iphonesimulator/EasyNet.app"
else
  DEVICE_ID="${EASYNET_DEVICE_ID:-00008110-0001712226A0401E}"
  DERIVED="${DERIVED_DATA:-$ROOT/build-device}"
  xcodebuild -project "$ROOT/EasyNet.xcodeproj" -scheme EasyNet \
    -configuration "$CONFIG" -sdk iphoneos \
    -destination "platform=iOS,id=$DEVICE_ID" \
    -derivedDataPath "$DERIVED" -allowProvisioningUpdates build
  echo "built $DERIVED/Build/Products/${CONFIG}-iphoneos/EasyNet.app"
  if [[ "${EASYNET_SKIP_INSTALL:-0}" != "1" ]]; then
    xcrun devicectl device install app --device "$DEVICE_ID" \
      "$DERIVED/Build/Products/${CONFIG}-iphoneos/EasyNet.app"
    echo "installed on $DEVICE_ID"
  fi
fi
