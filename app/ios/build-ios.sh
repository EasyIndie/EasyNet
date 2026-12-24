#!/usr/bin/env bash
set -euo pipefail

# Builds the shared NSH UI bundle, the Rust iOS staticlib (XCFFramework), and
# the EasyNet iOS app. Requires macOS + Xcode, xcodegen, NSH 0.10.0, Rust with
# aarch64-apple-ios/aarch64-apple-ios-sim targets, and the NSH/Libbox iOS vendor
# artifacts under tools/spikes/nsh-embed/.vendor/ios (or env overrides).
#
# Usage: build-ios.sh [--device|--simulator|--archive] [--debug]
# Default: --simulator release Rust staticlib.
#   --archive  build a Release .xcarchive for App Store/TestFlight export
#              (env: VERSION_NAME, BUILD_NUMBER, TEAM_ID, ARCHIVE_PATH,
#              SKIP_XCODEGEN=1, and optional ASC_API_KEY_PATH/ID/ISSUER_ID).

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
XCODEGEN="${XCODEGEN:-/opt/homebrew/bin/xcodegen}"
TARGET="simulator"
CONFIG="Release"
NSH_FRAMEWORK_NAME="NativeShell.xcframework"
ARCHIVE=0
VERSION_NAME="${VERSION_NAME:-}"
BUILD_NUMBER="${BUILD_NUMBER:-}"
TEAM_ID="${TEAM_ID:-2N62934Y28}"
RUST_TARGETS="$REPO_ROOT/core/target"
VENDOR_NSH="${NSH_EMBED_IOS_DIR:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/nsh-embed-ios}"
VENDOR_LIBBOX="${LIBBOX_XCFRAMEWORK:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor/ios/Libbox.xcframework}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --device) TARGET="device" ;;
    --simulator) TARGET="simulator" ;;
    --dev) NSH_FRAMEWORK_NAME="NativeShellDev.xcframework" ;;
    --archive) TARGET="device"; ARCHIVE=1; CONFIG="Release" ;;
    --debug) CONFIG="Debug" ;;
    -h|--help)
      sed -n '1,14p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

SWIFT_CONDITIONS="Release"
if [[ "$NSH_FRAMEWORK_NAME" == NativeShellDev* || "$CONFIG" == "Debug" ]]; then
  SWIFT_CONDITIONS="DEBUG"
fi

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
python3 "$REPO_ROOT/tools/libbox.py" ios
[[ -d "$VENDOR_LIBBOX" ]] || { echo "missing Libbox.xcframework at $VENDOR_LIBBOX" >&2; exit 1; }

echo "==> 1/4 build shared NSH UI bundle"
(cd "$REPO_ROOT/app/ui" && "$NSH" build App.tsx --release --out "$ROOT/nsh")
rm -f "$ROOT/nsh/bundle.js.map"

echo "==> 2/4 build Rust iOS staticlibs + XCFramework"
RUST_PROFILE="release"
[[ "$CONFIG" == "Debug" ]] && RUST_PROFILE="debug"
if [[ "$TARGET" == "device" ]]; then
  RUST_TARGET="aarch64-apple-ios"
else
  RUST_TARGET="aarch64-apple-ios-sim"
fi
if ! rustup target list --installed | grep -qx "$RUST_TARGET"; then
  echo "installing Rust target $RUST_TARGET"
  rustup target add "$RUST_TARGET"
fi
if [[ "$RUST_PROFILE" == "release" ]]; then
  (cd "$REPO_ROOT/core" && \
    IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build --release -p easynet-ios-ffi --target "$RUST_TARGET")
else
  (cd "$REPO_ROOT/core" && \
    IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build -p easynet-ios-ffi --target "$RUST_TARGET")
fi
mkdir -p "$ROOT/vendor"
rm -rf "$ROOT/vendor/EasyNetCore.xcframework"
xcodebuild -create-xcframework \
  -library "$RUST_TARGETS/$RUST_TARGET/$RUST_PROFILE/libeasynet_core_ios.a" \
  -headers "$REPO_ROOT/core/ios-ffi/include" \
  -output "$ROOT/vendor/EasyNetCore.xcframework" >/dev/null

echo "==> 3/4 generate Xcode project"
export NSH_FRAMEWORK_NAME
if [[ "${SKIP_XCODEGEN:-0}" != "1" ]]; then
  (cd "$ROOT" && "$XCODEGEN" generate)
fi

echo "==> 4/4 build EasyNet.app ($TARGET, $CONFIG)"
if [[ "$ARCHIVE" == 1 ]]; then
  ARCHIVE_PATH="${ARCHIVE_PATH:-$ROOT/build-release/EasyNet.xcarchive}"
  DERIVED="${DERIVED_DATA:-$ROOT/build-release/DerivedData}"
  mkdir -p "$(dirname "$ARCHIVE_PATH")"
  rm -rf "$ARCHIVE_PATH"
  AUTH_ARGS=()
  if [[ -n "${ASC_API_KEY_PATH:-}" && -n "${ASC_API_KEY_ID:-}" && -n "${ASC_ISSUER_ID:-}" ]]; then
    AUTH_ARGS=(
      -authenticationKeyPath "$ASC_API_KEY_PATH"
      -authenticationKeyID "$ASC_API_KEY_ID"
      -authenticationKeyIssuerID "$ASC_ISSUER_ID"
    )
  fi
  VERSION_ARGS=()
  [[ -n "$VERSION_NAME" ]] && VERSION_ARGS+=(MARKETING_VERSION="$VERSION_NAME")
  [[ -n "$BUILD_NUMBER" ]] && VERSION_ARGS+=(CURRENT_PROJECT_VERSION="$BUILD_NUMBER")
  SIGN_ARGS=()
  if [[ -n "${EASYNET_APP_PROFILE_SPECIFIER:-}" && -n "${EASYNET_TUNNEL_PROFILE_SPECIFIER:-}" ]]; then
    # Release/CI signing uses the pre-generated Apple Distribution provisioning
    # profiles; never let Xcode automatic signing create extra certificates.
    SIGN_ARGS=(
      CODE_SIGN_STYLE=Manual
      CODE_SIGN_IDENTITY="Apple Distribution"
      EASYNET_APP_PROFILE_SPECIFIER="$EASYNET_APP_PROFILE_SPECIFIER"
      EASYNET_TUNNEL_PROFILE_SPECIFIER="$EASYNET_TUNNEL_PROFILE_SPECIFIER"
    )
  else
    SIGN_ARGS=(CODE_SIGN_STYLE=Automatic -allowProvisioningUpdates ${AUTH_ARGS[@]+"${AUTH_ARGS[@]}"})
  fi
  xcodebuild -project "$ROOT/EasyNet.xcodeproj" -scheme EasyNet \
    -configuration Release -sdk iphoneos \
    -destination "generic/platform=iOS" \
    -archivePath "$ARCHIVE_PATH" \
    -derivedDataPath "$DERIVED" \
    DEVELOPMENT_TEAM="$TEAM_ID" \
    SWIFT_ACTIVE_COMPILATION_CONDITIONS="$SWIFT_CONDITIONS" \
    ${VERSION_ARGS[@]+"${VERSION_ARGS[@]}"} \
    "${SIGN_ARGS[@]}" archive
  HOST_BIN="$ARCHIVE_PATH/Products/Applications/EasyNet.app/EasyNet"
  if [[ -f "$HOST_BIN" ]] && strings "$HOST_BIN" | grep -Eq 'easynet-autotest|easynet-dev-server|easynet-subscription-url|EASYNET_AUTOTEST|EASYNET_WIZARD|EASYNET_SUB_AUTOTEST'; then
    echo "release archive contains debug automation/dev-server hooks" >&2
    exit 1
  fi
  echo "archived $ARCHIVE_PATH"
elif [[ "$TARGET" == "simulator" ]]; then
  DERIVED="${DERIVED_DATA:-$ROOT/build}"
  xcodebuild -project "$ROOT/EasyNet.xcodeproj" -scheme EasyNet \
    -configuration "$CONFIG" -sdk iphonesimulator \
    -destination "generic/platform=iOS Simulator" \
    -derivedDataPath "$DERIVED" \
    SWIFT_ACTIVE_COMPILATION_CONDITIONS="$SWIFT_CONDITIONS" \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=YES CODE_SIGNING_ALLOWED=NO build
  echo "built $DERIVED/Build/Products/${CONFIG}-iphonesimulator/EasyNet.app"
else
  DEVICE_ID="${EASYNET_DEVICE_ID:-00008110-0001712226A0401E}"
  DERIVED="${DERIVED_DATA:-$ROOT/build-device}"
  xcodebuild -project "$ROOT/EasyNet.xcodeproj" -scheme EasyNet \
    -configuration "$CONFIG" -sdk iphoneos \
    -destination "platform=iOS,id=$DEVICE_ID" \
    -derivedDataPath "$DERIVED" \
    SWIFT_ACTIVE_COMPILATION_CONDITIONS="$SWIFT_CONDITIONS" \
    -allowProvisioningUpdates build
  echo "built $DERIVED/Build/Products/${CONFIG}-iphoneos/EasyNet.app"
  if [[ "${EASYNET_SKIP_INSTALL:-0}" != "1" ]]; then
    xcrun devicectl device install app --device "$DEVICE_ID" \
      "$DERIVED/Build/Products/${CONFIG}-iphoneos/EasyNet.app"
    echo "installed on $DEVICE_ID"
  fi
fi
