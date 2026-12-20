#!/usr/bin/env bats

@test "macOS pkg builder bundles the app and helper postinstall script" {
  if [[ "$(uname -s)" != "Darwin" ]]; then
    skip "macOS pkgbuild is only available on macOS"
  fi
  ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
  TMP="$(mktemp -d "${TMPDIR:-/tmp}/easynet-pkg-test.XXXXXX")"
  trap 'rm -rf "$TMP"' EXIT
  APP="$TMP/Fake.app"
  mkdir -p "$APP/Contents/Resources"
  cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.easynet.macos</string>
  <key>CFBundleExecutable</key><string>EasyNet</string>
  <key>CFBundleShortVersionString</key><string>9.9.9</string>
  <key>CFBundleVersion</key><string>1</string>
</dict></plist>
PLIST
  printf '#!/bin/sh\nexit 0\n' > "$APP/Contents/Resources/install-helper.sh"
  printf '#!/bin/sh\nexit 0\n' > "$APP/Contents/Resources/easynet-tunnel-helper"
  printf '#!/bin/sh\nexit 0\n' > "$APP/Contents/Resources/sing-box"
  chmod 0755 "$APP/Contents/Resources/install-helper.sh" \
    "$APP/Contents/Resources/easynet-tunnel-helper" \
    "$APP/Contents/Resources/sing-box"

  run "$ROOT/app/macos/build-pkg.sh" --app "$APP" --version 9.9.9 --out "$TMP/out"
  [ "$status" -eq 0 ]
  [ -f "$TMP/out/EasyNet-9.9.9.pkg" ]
  [ -f "$TMP/out/EasyNet-9.9.9.pkg.sha256" ]
  pkgutil --payload-files "$TMP/out/EasyNet-9.9.9.pkg" | grep -q 'Applications/EasyNet.app/Contents/Resources/install-helper.sh'
  pkgutil --expand "$TMP/out/EasyNet-9.9.9.pkg" "$TMP/expanded"
  [ -x "$TMP/expanded/Scripts/postinstall" ]
  grep -q 'install-helper.sh' "$TMP/expanded/Scripts/postinstall"
  grep -q 'postinstall' "$TMP/expanded/PackageInfo"
}

@test "macOS helper installer renders host requirement and non-root socket uid" {
  if [[ "$(uname -s)" != "Darwin" ]]; then
    skip "macOS helper installer is only available on macOS"
  fi
  ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
  run "$ROOT/app/macos/install-helper.sh" --print-plist
  [ "$status" -eq 0 ]
  [[ "$output" == *"com.easynet.tunnelhelper"* ]]
  [[ "$output" == *"--host-requirement"* ]]
  [[ "$output" == *"--socket-uid"* ]]
  [[ "$output" != *"<string>0</string>"* ]]
}
