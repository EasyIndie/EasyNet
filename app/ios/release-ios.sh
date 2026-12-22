#!/usr/bin/env bash
set -euo pipefail

# EasyNet iOS release helper: archive -> export IPA -> optional TestFlight upload.
#
# Usage: release-ios.sh [--build] [--export] [--upload]
#   --build   build shared UI + Rust XCFramework + archive via build-ios.sh --archive
#   --export  export a signed IPA from the archive (default when no flags)
#   --upload  upload the IPA to App Store Connect / TestFlight with an API key
# Env:
#   VERSION_NAME (default 0.9.0), BUILD_NUMBER (default 1)
#   TEAM_ID (default 2N62934Y28)
#   ASC_API_KEY_PATH, ASC_API_KEY_ID, ASC_ISSUER_ID (required for --upload;
#     also passed to xcodebuild automatic signing when all three are set)

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
BUILD_DIR="${IOSS_RELEASE_DIR:-$ROOT/build-release}"
ARCHIVE_PATH="${ARCHIVE_PATH:-$BUILD_DIR/EasyNet.xcarchive}"
EXPORT_DIR="${EXPORT_DIR:-$BUILD_DIR/export}"
EXPORT_OPTIONS="$BUILD_DIR/ExportOptions.plist"
IPA_PATH="$EXPORT_DIR/EasyNet.ipa"
VERSION_NAME="${VERSION_NAME:-0.10.1}"
BUILD_NUMBER="${BUILD_NUMBER:-1}"
TEAM_ID="${TEAM_ID:-2N62934Y28}"

DO_BUILD=0
DO_EXPORT=0
DO_UPLOAD=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --build) DO_BUILD=1; DO_EXPORT=1 ;;
    --export) DO_EXPORT=1 ;;
    --upload) DO_UPLOAD=1 ;;
    -h|--help)
      sed -n '1,18p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done
if [[ $DO_BUILD -eq 0 && $DO_EXPORT -eq 0 && $DO_UPLOAD -eq 0 ]]; then
  DO_EXPORT=1
fi

if [[ $DO_BUILD -eq 1 ]]; then
  mkdir -p "$BUILD_DIR"
  VERSION_NAME="$VERSION_NAME" BUILD_NUMBER="$BUILD_NUMBER" TEAM_ID="$TEAM_ID" \
    ARCHIVE_PATH="$ARCHIVE_PATH" DERIVED_DATA="${DERIVED_DATA:-$BUILD_DIR/DerivedData}" \
    "$ROOT/build-ios.sh" --archive
fi

if [[ $DO_EXPORT -eq 1 ]]; then
  [[ -d "$ARCHIVE_PATH" ]] || { echo "missing archive: $ARCHIVE_PATH (run with --build)" >&2; exit 1; }
  mkdir -p "$BUILD_DIR" "$EXPORT_DIR"
  rm -rf "$EXPORT_DIR"
  mkdir -p "$EXPORT_DIR"
  export_manual=0
  if [[ -n "${EASYNET_APP_PROFILE_SPECIFIER:-}" && -n "${EASYNET_TUNNEL_PROFILE_SPECIFIER:-}" ]]; then
    export_manual=1
  fi
  if [[ "$export_manual" -eq 1 ]]; then
    cat > "$EXPORT_OPTIONS" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key>
  <string>app-store-connect</string>
  <key>destination</key>
  <string>export</string>
  <key>signingStyle</key>
  <string>manual</string>
  <key>teamID</key>
  <string>$TEAM_ID</string>
  <key>provisioningProfiles</key>
  <dict>
    <key>com.easynet.app</key>
    <string>$EASYNET_APP_PROFILE_SPECIFIER</string>
    <key>com.easynet.app.tunnel</key>
    <string>$EASYNET_TUNNEL_PROFILE_SPECIFIER</string>
  </dict>
  <key>uploadSymbols</key>
  <true/>
  <key>manageAppVersionAndBuildNumber</key>
  <false/>
</dict>
</plist>
PLIST
  else
    cat > "$EXPORT_OPTIONS" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key>
  <string>app-store-connect</string>
  <key>destination</key>
  <string>export</string>
  <key>signingStyle</key>
  <string>automatic</string>
  <key>teamID</key>
  <string>$TEAM_ID</string>
  <key>uploadSymbols</key>
  <true/>
  <key>manageAppVersionAndBuildNumber</key>
  <false/>
</dict>
</plist>
PLIST
  fi
  plutil -lint "$EXPORT_OPTIONS" >/dev/null
  AUTH_ARGS=()
  if [[ "$export_manual" -eq 0 && -n "${ASC_API_KEY_PATH:-}" && -n "${ASC_API_KEY_ID:-}" && -n "${ASC_ISSUER_ID:-}" ]]; then
    AUTH_ARGS=(
      -authenticationKeyPath "$ASC_API_KEY_PATH"
      -authenticationKeyID "$ASC_API_KEY_ID"
      -authenticationKeyIssuerID "$ASC_ISSUER_ID"
    )
  fi
  # Xcode 27's export packaging uses /usr/bin/rsync (openrsync). If Homebrew
  # rsync 3.x is earlier on PATH the IPA staging copy fails with "Copy failed"
  # / "--extended-attributes: unknown option", so keep PATH to system tools.
  if [[ "$export_manual" -eq 1 ]]; then
    PATH="/usr/bin:/bin:/usr/sbin:/sbin" xcodebuild -exportArchive \
      -archivePath "$ARCHIVE_PATH" \
      -exportPath "$EXPORT_DIR" \
      -exportOptionsPlist "$EXPORT_OPTIONS"
  else
    PATH="/usr/bin:/bin:/usr/sbin:/sbin" xcodebuild -exportArchive \
      -archivePath "$ARCHIVE_PATH" \
      -exportPath "$EXPORT_DIR" \
      -exportOptionsPlist "$EXPORT_OPTIONS" \
      -allowProvisioningUpdates ${AUTH_ARGS[@]+"${AUTH_ARGS[@]}"}
  fi
  [[ -f "$IPA_PATH" ]] || { echo "IPA not found at $IPA_PATH" >&2; exit 1; }
  echo "exported $IPA_PATH"
fi

if [[ $DO_UPLOAD -eq 1 ]]; then
  [[ -f "$IPA_PATH" ]] || { echo "missing IPA: $IPA_PATH (export first)" >&2; exit 1; }
  [[ -n "${ASC_API_KEY_PATH:-}" && -f "${ASC_API_KEY_PATH:-}" && -n "${ASC_API_KEY_ID:-}" && -n "${ASC_ISSUER_ID:-}" ]] || {
    echo "--upload requires ASC_API_KEY_PATH, ASC_API_KEY_ID and ASC_ISSUER_ID" >&2
    exit 1
  }
  xcrun altool --upload-app -f "$IPA_PATH" -t ios \
    --api-key "$ASC_API_KEY_ID" --api-issuer "$ASC_ISSUER_ID" \
    --p8-file-path "$ASC_API_KEY_PATH"
  echo "uploaded $IPA_PATH to App Store Connect/TestFlight"
fi
