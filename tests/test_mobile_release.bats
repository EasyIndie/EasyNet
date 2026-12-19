#!/usr/bin/env bats

setup_file() {
  REPO_ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export REPO_ROOT
}

@test "iOS and Android hosts register all shared ops bridge methods" {
  local method
  for method in $(jq -r '.capabilities.host[]' "$REPO_ROOT/app/ui/nsh.json" | grep -E '^(cloud|cost|backup|dns)\.'); do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/android/MainActivity.kt"
  done
  for method in ssh.generate_key deploy.quick; do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/android/MainActivity.kt"
    grep -q "\"$method\"" "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q "\"$method\"" "$REPO_ROOT/app/ui/nsh.json"
  done
}

@test "iOS app has store icon, privacy manifest and version placeholders" {
  local icon="$REPO_ROOT/app/ios/EasyNetHost/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png"
  [ -s "$icon" ]
  # PNG IHDR color type at byte 25: 2 = RGB without alpha (App Store requirement)
  [ "$(od -An -tu1 -j25 -N1 "$icon" | tr -d ' ')" = "2" ]
  [ -f "$REPO_ROOT/app/ios/Shared/PrivacyInfo.xcprivacy" ]
  grep -q '<key>NSPrivacyTracking</key>' "$REPO_ROOT/app/ios/Shared/PrivacyInfo.xcprivacy"
  grep -q 'ASSETCATALOG_COMPILER_APPICON_NAME: AppIcon' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'MARKETING_VERSION' "$REPO_ROOT/app/ios/EasyNetHost/Info.plist"
}

@test "Android app has launcher icons and release AAB workflow" {
  [ -s "$REPO_ROOT/app/android/res/mipmap-mdpi/ic_launcher.png" ]
  [ -s "$REPO_ROOT/app/android/res/mipmap-xxxhdpi/ic_launcher.png" ]
  grep -q 'android:icon="@mipmap/ic_launcher"' "$REPO_ROOT/app/android/AndroidManifest.xml"
  grep -q -- '--aab' "$REPO_ROOT/.github/workflows/android-release.yml"
  grep -q 'bundletool-all-1.18.3.jar' "$REPO_ROOT/.github/workflows/android-release.yml"
  [ -f "$REPO_ROOT/.github/workflows/ios-release.yml" ]
  grep -q 'release-ios.sh --build' "$REPO_ROOT/.github/workflows/ios-release.yml"
}

@test "mobile release scripts pass shell syntax checks" {
  bash -n "$REPO_ROOT/app/ios/build-ios.sh" \
    "$REPO_ROOT/app/ios/release-ios.sh" \
    "$REPO_ROOT/app/ios/dev-hot.sh" \
    "$REPO_ROOT/app/android/build-android.sh"
}

@test "app identifiers stay unified across platforms" {
  grep -q 'PRODUCT_BUNDLE_IDENTIFIER: com.easynet.ios$' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'PRODUCT_BUNDLE_IDENTIFIER: com.easynet.ios.tunnel$' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'providerBundleID = "com.easynet.ios.tunnel"' "$REPO_ROOT/app/ios/Shared/VPNTunnelContract.swift"
  grep -q 'com.easynet.ios.tunnel' "$REPO_ROOT/app/ios/VPNExtension/PacketTunnelProvider.swift"
  grep -q 'package="com.easynet.android"' "$REPO_ROOT/app/android/AndroidManifest.xml"
  grep -q '<string>com.easynet.macos</string>' "$REPO_ROOT/app/macos/package.sh"
  grep -q '"id": "com.easynet.app"' "$REPO_ROOT/app/ui/nsh.json"
  local file
  for file in \
    app/ios/project.yml \
    app/ios/Shared/VPNTunnelContract.swift \
    app/ios/VPNExtension/PacketTunnelProvider.swift \
    app/README.md \
    docs/mobile-release.md \
    app/ui/nsh.json
  do
    ! grep -q 'com.joker.easynet.host' "$REPO_ROOT/$file"
  done
}
