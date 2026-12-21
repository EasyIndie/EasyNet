#!/usr/bin/env bats

@test "macOS pkg builder bundles the app and removes the legacy helper" {
  if [[ "$(uname -s)" != "Darwin" ]]; then
    skip "macOS pkgbuild is only available on macOS"
  fi
  ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
  TMP="$(mktemp -d "${TMPDIR:-/tmp}/easynet-pkg-test.XXXXXX")"
  trap 'rm -rf "$TMP"' EXIT
  APP="$TMP/Fake.app"
  EXT="$APP/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension"
  mkdir -p "$APP/Contents/Resources" "$EXT/Contents/MacOS"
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
  printf 'profile' > "$APP/Contents/embedded.provisionprofile"
  printf '#!/bin/sh\nexit 0\n' > "$EXT/Contents/MacOS/MacTunnel"
  chmod 0755 "$EXT/Contents/MacOS/MacTunnel"

  run "$ROOT/app/macos/build-pkg.sh" --app "$APP" --version 9.9.9 --out "$TMP/out"
  [ "$status" -eq 0 ]
  [ -f "$TMP/out/EasyNet-9.9.9.pkg" ]
  [ -f "$TMP/out/EasyNet-9.9.9.pkg.sha256" ]
  pkgutil --payload-files "$TMP/out/EasyNet-9.9.9.pkg" | grep -q 'Applications/EasyNet.app/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension/Contents/MacOS/MacTunnel'
  pkgutil --expand "$TMP/out/EasyNet-9.9.9.pkg" "$TMP/expanded"
  [ -x "$TMP/expanded/Scripts/postinstall" ]
  grep -q 'com.easynet.tunnelhelper' "$TMP/expanded/Scripts/postinstall"
  grep -q 'launchctl bootout' "$TMP/expanded/Scripts/postinstall"
  grep -q 'EasyNet-old.app' "$TMP/expanded/Scripts/postinstall"
  grep -q 'postinstall' "$TMP/expanded/PackageInfo"
}

@test "macOS network extension build uses the shared provider and system extension layout" {
  ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
  grep -q 'systemextension' "$ROOT/app/macos/build-extension.sh"
  grep -q 'NEProvider.startSystemExtensionMode' "$ROOT/app/macos/ne/main.swift"
  grep -q 'NetworkExtension' "$ROOT/app/macos/ne/Info.plist.in"
  grep -q 'packet-tunnel-provider-systemextension' "$ROOT/app/macos/ne/Extension.entitlements.in"
  grep -q 'com.easynet.macos.tunnel' "$ROOT/app/macos/ne/Info.plist.in"
  ! grep -q 'easynet-tunnel-helper' "$ROOT/app/macos/package.sh"
  grep -q 'easynet_menu_init' "$ROOT/app/macos/host/src/main.rs"
  grep -q 'NSStatusBar' "$ROOT/app/macos/host/menubar.m"
  grep -q 'status_icon' "$ROOT/app/macos/host/menubar.m"
  grep -q 'menu.selection' "$ROOT/app/macos/host/menubar.m" 2>/dev/null || grep -q 'menu.selection' "$ROOT/app/macos/host/src/main.rs"
  grep -q 'menu.target' "$ROOT/app/ui/state.ts"
  grep -q 'NSPasteboard' "$ROOT/app/macos/host/menubar.m"
  grep -q 'menubar.m' "$ROOT/app/macos/host/build.rs"
  grep -q 'CloudflareOAuthPolicy.swift' "$ROOT/app/macos/package.sh"
  grep -q 'dns.oauth_begin' "$ROOT/app/macos/host/src/main.rs"
  grep -q 'easynet_call_with_events' "$ROOT/core/ios-ffi/include/easynet_core_ios.h"
  grep -q 'nativeCallWithEvents' "$ROOT/app/android/src/com/easynet/android/CoreBridge.kt"
}
