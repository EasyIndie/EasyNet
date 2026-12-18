#!/usr/bin/env bash
set -euo pipefail

# Builds, signs (automatic signing) and installs EasyNetHost onto a physical
# iPhone/iPad. Requires the Apple Development team/profiles configured in
# project.yml and an unlocked, paired device visible to devicectl.
#
# Launch with auto-test after install:
#   xcrun devicectl device process launch --device "$DEVICE_ID" --console \
#     --terminate-existing com.joker.easynet.host -- --easynet-autotest

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
DEVICE_ID="${EASYNET_DEVICE_ID:-00008110-0001712226A0401E}"
DERIVED="${DERIVED_DATA:-$ROOT/build-device}"

"$ROOT/build-ios.sh"
cd "$ROOT"
/opt/homebrew/bin/xcodegen generate
xcodebuild -project EasyNetHost.xcodeproj -scheme EasyNetHost \
  -configuration Debug -sdk iphoneos \
  -destination "platform=iOS,id=$DEVICE_ID" \
  -derivedDataPath "$DERIVED" -allowProvisioningUpdates build
xcrun devicectl device install app --device "$DEVICE_ID" \
  "$DERIVED/Build/Products/Debug-iphoneos/EasyNetHost.app"
