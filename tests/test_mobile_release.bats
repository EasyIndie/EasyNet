#!/usr/bin/env bats

setup_file() {
  REPO_ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export REPO_ROOT
}

@test "iOS and Android hosts register all shared ops bridge methods" {
  local method
  for method in $(jq -r '.capabilities.host[]' "$REPO_ROOT/app/ui/nsh.json" | grep -E '^(cloud|cost|backup|dns)\.'); do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    if [ "$method" != "dns.oauth_login" ]; then
      grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    fi
  done
  for method in subscription.server_links clipboard.write; do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q "\"$method\"" "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q "\"$method\"" "$REPO_ROOT/app/ui/nsh.json"
  done
  for method in profiles.list profiles.import profiles.refresh profiles.select_node profiles.test_latency profiles.delete profiles.export; do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q "\"$method\"" "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q "\"$method\"" "$REPO_ROOT/app/ui/nsh.json"
  done
  grep -q 'pub const CLOUDFLARE_OAUTH_SCOPE: &str = "zone.read dns.read dns.write offline_access"' "$REPO_ROOT/core/src/dns.rs"
  grep -q 'isEqualToString:@"https"' "$REPO_ROOT/app/shared/apple/cloudflare_oauth_policy.m"
  grep -q 'dns.oauth_begin' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'dns.oauth_complete' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'dns.oauth_cancel' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'CloudflareOAuthActivity' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'Cloudflare 登录' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'webView.goBack()' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'text = "刷新"' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'setUseWideViewPort' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'setLoadWithOverviewMode' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'setSupportZoom' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  ! grep -q 'webScale' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  [ -s "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js" ]
  grep -q '__easynetCfCssCompat' "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js"
  grep -q 'unwrapLayers' "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js"
  grep -q 'oklch' "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js"
  grep -q 'color-mix' "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js"
  grep -q 'cloudflare_oauth_css_compat.js' "$REPO_ROOT/app/android/build-android.sh"
  grep -q 'cloudflare_oauth_css_compat.js' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'evaluateJavascript(script' "$REPO_ROOT/app/android/src/com/easynet/app/CloudflareOAuthActivity.kt"
  grep -q 'cloudflare_oauth_css_compat' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'WKUserScript' "$REPO_ROOT/app/ios/EasyNetHost/CloudflareOAuth.swift"
  grep -q 'loadCssCompatScript' "$REPO_ROOT/app/ios/EasyNetHost/CloudflareOAuth.swift"
  grep -q 'cloudflare_oauth_css_compat' "$REPO_ROOT/app/macos/host/oauth_ui.m"
  grep -q 'WKUserScript' "$REPO_ROOT/app/macos/host/oauth_ui.m"
  grep -q 'cloudflare_oauth_css_compat.js' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'cloudflare_oauth_css_compat.js' "$REPO_ROOT/app/macos/dev.sh"
  grep -q 'cloudflare_oauth_reason' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'android_webview_legacy' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'cloudflare_oauth_reason' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'ios_webkit_legacy' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'oauthUnavailableMessage' "$REPO_ROOT/app/ui/App.tsx"
  grep -q 'wizard-oauth-unavailable' "$REPO_ROOT/app/ui/App.tsx"
  grep -q 'dns-oauth-unavailable' "$REPO_ROOT/app/ui/App.tsx"
  grep -q 'dns.oauth_begin' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'dns.oauth_complete' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'dns.oauth_cancel' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q '"cloudflare_oauth" to if (cloudflareOAuthSupported)' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'oauth_ui.m' "$REPO_ROOT/app/macos/host/build.rs"
  grep -q 'easynet_oauth_present' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q '\"qr.scan\"' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
  grep -q 'NSCameraUsageDescription' "$REPO_ROOT/app/ios/EasyNetHost/Info.plist"
  grep -q '\"qr.scan\"' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'QRScannerActivity' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'android.permission.CAMERA' "$REPO_ROOT/app/android/AndroidManifest.xml"
  grep -q 'com.google.zxing' "$REPO_ROOT/app/android/src/com/easynet/app/QrDecoder.kt"
  grep -q 'decodeImage' "$REPO_ROOT/app/android/src/com/easynet/app/QrDecoder.kt"
  local host="$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'Intent.ACTION_OPEN_DOCUMENT' "$host"
  grep -q 'Intent.CATEGORY_OPENABLE' "$host"
  grep -Fq 'type = "image/*"' "$host"
  grep -Fq 'uri.scheme != "content"' "$host"
  grep -q '已取消选择二维码图片' "$host"
  if grep -Eq 'READ_MEDIA_|READ_EXTERNAL_STORAGE|WRITE_EXTERNAL_STORAGE|MANAGE_EXTERNAL_STORAGE|requestLegacyExternalStorage|QrImagePickerActivity' "$REPO_ROOT/app/android/AndroidManifest.xml"; then
    return 1
  fi
  grep -q 'camera unavailable; using QR image picker fallback' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q '"qr_camera"' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
  grep -q 'qrCameraAvailable' "$REPO_ROOT/app/ui/state.ts"
  grep -q '选择二维码图片' "$REPO_ROOT/app/ui/App.tsx"
  grep -q '未向应用开放摄像头' "$REPO_ROOT/app/android/src/com/easynet/app/QRScannerActivity.kt"
  grep -q 'ZXING_CORE_VERSION="3.5.3"' "$REPO_ROOT/app/android/build-android.sh"
  grep -q '8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82' "$REPO_ROOT/app/android/build-android.sh"
  grep -q '\"qr.scan\"' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'qr_ui.m' "$REPO_ROOT/app/macos/host/build.rs"
  grep -q 'easynet_qr_scan' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'NSCameraUsageDescription' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'testID="profile-scan"' "$REPO_ROOT/app/ui/App.tsx"
  ! grep -q 'isAppleMobile ? (' "$REPO_ROOT/app/ui/App.tsx"
  grep -q 'AVCaptureVideoDataOutput' "$REPO_ROOT/app/macos/host/qr_ui.m"
  grep -q 'com.apple.security.device.camera' "$REPO_ROOT/app/macos/ne/Host.entitlements.in"
  grep -q 'com.apple.security.device.camera' "$REPO_ROOT/app/macos/ne/Host.entitlements.appstore.in"
  ! grep -q 'easynet-qr-scan' "$REPO_ROOT/app/macos/package.sh"
  ! grep -q 'easynet-cloudflare-oauth' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'PrivacyInfo.xcprivacy' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'Host.entitlements.appstore.in' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'Extension.entitlements.appstore.in' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'appstore' "$REPO_ROOT/.github/workflows/macos-appstore.yml"
  grep -q 'Mac Installer Distribution' "$REPO_ROOT/.github/workflows/macos-appstore.yml"
  grep -q 'build-appstore-pkg.sh' "$REPO_ROOT/.github/workflows/macos-appstore.yml"
  grep -q '"capabilities"' "$REPO_ROOT/release/apple-bundles.json"
  grep -q 'EasyIndie/EasyRelease/apple-profiles@apple-v0.9.0' "$REPO_ROOT/.github/workflows/apple-profiles.yml"
  grep -q 'distribution: ios' "$REPO_ROOT/.github/workflows/apple-profiles.yml"
  grep -q 'distribution: appstore' "$REPO_ROOT/.github/workflows/apple-profiles.yml"
  grep -q 'cloudflare_oauth_policy.m' "$REPO_ROOT/app/shared/apple/cloudflare_oauth_policy.h" 2>/dev/null || true
  grep -q 'easynet_cloudflare_oauth_policy_is_allowed_url' "$REPO_ROOT/app/shared/apple/cloudflare_oauth_policy.h"
  grep -q 'cloudflare_oauth_policy.m' "$REPO_ROOT/app/macos/host/build.rs"
  grep -q 'com.apple.security.app-sandbox' "$REPO_ROOT/app/macos/ne/Host.entitlements.appstore.in"
  grep -q '<string>packet-tunnel-provider</string>' "$REPO_ROOT/app/macos/ne/Extension.entitlements.appstore.in"
  ! grep -q 'packet-tunnel-provider-systemextension' "$REPO_ROOT/app/macos/ne/Extension.entitlements.appstore.in"
  grep -q '<string>packet-tunnel-provider</string>' "$REPO_ROOT/app/macos/ne/Host.entitlements.appstore.in"
  grep -q '\"dns.oauth_login\"' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'dns.oauth_begin' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'dns.oauth_complete' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'dns.oauth_cancel' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'easynet_menu_init' "$REPO_ROOT/app/macos/host/src/main.rs"
  grep -q 'easynet_menu_update' "$REPO_ROOT/app/macos/host/menubar.m"
  grep -q 'ZXing core' "$REPO_ROOT/app/THIRD_PARTY_NOTICES.md"
  # Release builds must exclude device automation/dev-server hooks.
  grep -q 'easynet-autotest' "$REPO_ROOT/app/ios/build-ios.sh"
  grep -q 'EASYNET_SUB_AUTOTEST' "$REPO_ROOT/app/ios/build-ios.sh"
  grep -q 'easynet_autotest' "$REPO_ROOT/app/android/build-android.sh"
  grep -q 'EASYNET_SUB_AUTOTEST' "$REPO_ROOT/app/android/build-android.sh"
  for method in ssh.generate_key deploy.quick; do
    grep -q "\"$method\"" "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q "\"$method\"" "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q "\"$method\"" "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q "\"$method\"" "$REPO_ROOT/app/ui/nsh.json"
  done
}

@test "Cloudflare OAuth CSS compatibility shim transforms legacy stylesheets" {
  grep -q 'cloudflare_oauth_css_compat.js' "$REPO_ROOT/app/ios/project.yml"
  if command -v node >/dev/null 2>&1; then
    local out
    out="$(node -e 'const c=require(process.argv[1]); const css="@layer x{.a{color:oklch(57.72% .2324 260);background:color-mix(in srgb, red 50%, blue)}}.b{display:flex}"; process.stdout.write(c.transformCss(css))' "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js")"
    [[ "$out" != *"@layer"* ]]
    [[ "$out" != *"oklch("* ]]
    [[ "$out" != *"color-mix("* ]]
    [[ "$out" == *".b{display:flex}"* ]]
  fi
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
  [ -s "$REPO_ROOT/app/macos/AppIcon.icns" ]
  file "$REPO_ROOT/app/macos/AppIcon.icns" | grep -q 'Mac OS X icon'
  for asset in \
    docs/assets/branding/easynet-logo-light.png \
    docs/assets/branding/easynet-logo-dark.png \
    docs/assets/branding/easynet-logo-light-rounded.png \
    docs/assets/branding/easynet-logo-dark-rounded.png \
    docs/assets/branding/easynet-app-icon-dark-1024.png \
    docs/assets/branding/easynet-app-icon-dark-rounded-1024.png
  do
    [ -s "$REPO_ROOT/$asset" ]
  done
  grep -q 'easynet-logo-light-rounded.png' "$REPO_ROOT/README.md"
}

@test "Android refreshes cached server scripts whenever any bundled file changes" {
    run grep -nE 'serverAssetsFingerprint|server_assets.sha256' \
        "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    [ "$status" -eq 0 ]
    [ "$(printf '%s\n' "$output" | wc -l | tr -d ' ')" -ge 2 ]
    # 不能只比对 deploy.sh：server/exposure/edge/render_site.sh 等改动也必须刷新缓存。
    ! grep -q 'assets.open("server/deploy.sh").use { it.readBytes() }' \
        "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
}

@test "Android versionCode formula matches between local build and release workflow" {
  grep -q '10#${BASH_REMATCH\[1\]} \* 10000 + 10#${BASH_REMATCH\[2\]} \* 100 + 10#${BASH_REMATCH\[3\]}' "$REPO_ROOT/app/android/build-android.sh"
  grep -q '10#${major} \* 10000 + 10#${minor} \* 100 + 10#${patch}' "$REPO_ROOT/.github/workflows/android-release.yml"
  grep -q '`0.10.0` → `1000`' "$REPO_ROOT/docs/mobile-release.md"
}

@test "Android app has launcher icons and release AAB workflow" {
  [ -s "$REPO_ROOT/app/android/res/mipmap-mdpi/ic_launcher.png" ]
  [ -s "$REPO_ROOT/app/android/res/mipmap-xxxhdpi/ic_launcher.png" ]
  grep -q 'android:icon="@mipmap/ic_launcher"' "$REPO_ROOT/app/android/AndroidManifest.xml"
  grep -q -- '--aab' "$REPO_ROOT/.github/workflows/android-release.yml"
  grep -q 'bundletool-all-1.18.3.jar' "$REPO_ROOT/.github/workflows/android-release.yml"
  [ -f "$REPO_ROOT/.github/workflows/ios-release.yml" ]
  grep -q 'build-ios.sh --archive' "$REPO_ROOT/.github/workflows/ios-release.yml"
  grep -q 'EasyIndie/EasyRelease/apple-ios-export@apple-v0.8.0' "$REPO_ROOT/.github/workflows/ios-release.yml"
}

@test "Android targets API 36 required by Google Play" {
  local android="$REPO_ROOT/app/android"
  grep -Fq 'android:targetSdkVersion="36"' "$android/AndroidManifest.xml"
  grep -Fq 'platforms/android-36/android.jar' "$android/build-android.sh"
  [ "$(grep -Fc -- '--target-sdk-version 36' "$android/build-android.sh")" -eq 2 ]
  ! grep -Fq -- '--target-sdk-version 35' "$android/build-android.sh"
  grep -Fq 'platforms;android-36' "$REPO_ROOT/tools/prepare_android_ci.sh"
  grep -Fq 'bash tools/prepare_android_ci.sh release' "$REPO_ROOT/.github/workflows/android-release.yml"
  grep -Fq 'bash tools/prepare_android_ci.sh debug' "$REPO_ROOT/.github/workflows/core.yml"
  grep -Fq 'Android SDK platform 36' "$REPO_ROOT/docs/mobile-release.md"
}

@test "Android release workflow skips Play upload for existing version codes" {
  local workflow="$REPO_ROOT/.github/workflows/android-release.yml"
  local checker="$REPO_ROOT/tools/play_version_exists.rb"
  [ -x "$checker" ]
  ruby -c "$checker" >/dev/null
  grep -Fq "EasyIndie/EasyRelease/play-version@android-v0.5.0" "$workflow"
  grep -Fq "package_name: com.easynet.app" "$workflow"
  grep -Fq "steps.play_credentials.outputs.configured == 'true'" "$workflow"
  grep -Fq "steps.play_version.outputs.exists != 'true'" "$workflow"
}

@test "mobile release scripts pass shell syntax checks" {
  bash -n "$REPO_ROOT/app/ios/build-ios.sh" \
    "$REPO_ROOT/app/ios/release-ios.sh" \
    "$REPO_ROOT/app/ios/dev-hot.sh" \
    "$REPO_ROOT/app/android/build-android.sh" \
    "$REPO_ROOT/app/macos/package.sh"
}

@test "Android libbox uses the physical DNS server for local DNS and rule-set bootstrap" {
    local kt="$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'patchLocalDnsConfig(config, physicalDns)' "$kt"
    grep -q 'physicalDnsServers' "$kt"
    grep -q 'entry.put("type", "udp")' "$kt"
    grep -q 'entry.remove("domain_resolver")' "$kt"
    ! grep -q 'localDNSTransport(): LocalDNSTransport = localDnsTransport' "$kt"
}

@test "mobile DNS refreshes on network changes instead of keeping the startup snapshot" {
    local kt="$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'registerNetworkCallback(request, callback)' "$kt"
    grep -q 'onLinkPropertiesChanged' "$kt"
    grep -q 'dnsSignature(servers)' "$kt"
    grep -q 'physical DNS changed -> reloading libbox' "$kt"
    grep -q 'server.startOrReloadService(patched, OverrideOptions())' "$kt"
    grep -q '!activeCaps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)' "$kt"
    grep -q 'private fun physicalNetwork' "$kt"
    grep -q 'unregisterNetworkCallback(callback)' "$kt"
    local swift="$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
    grep -q 'network path changed, refreshing DNS settings' "$swift"
    grep -q 'previous != signature' "$swift"
    grep -q 'physicalNetworkSignature' "$swift"
    grep -q 'lastNetworkRefresh' "$swift"
    grep -q 'clearDNSCache()' "$swift"
}

@test "self-hosted rule sets are prefetched, cached and materialized in each VPN container" {
    grep -q 'pub fn prepare_for_runtime' "$REPO_ROOT/core/src/rule_cache.rs"
    grep -q 'RULE_DIR_PLACEHOLDER' "$REPO_ROOT/core/src/rule_cache.rs"
    grep -q 'sha256_hex' "$REPO_ROOT/core/src/rule_cache.rs"
    grep -q 'prepare_for_runtime(&config, &cache_dir)' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'value\["rule_sets"\]' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'vpn-rules.json' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q 'materializeRuleSets' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'RULE_DIR_PLACEHOLDER' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'materializeRuleSets' "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
    grep -q '"ruleSets"' "$REPO_ROOT/app/ios/EasyNetHost/SystemVPNController.swift"
    grep -q '"ruleSets"' "$REPO_ROOT/app/macos/host/ne_bridge.m"
    grep -q 'rule_sets' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q 'rule_sets' "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q 'profiles.test_latency' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'profile-latency-' "$REPO_ROOT/app/ui/App.tsx"
}

@test "custom split rules and DNS settings are shared across bridge, UI and hosts" {
    grep -q 'routing.set_rules' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'routing.set_dns' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'CustomRule::parse' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'DnsConfig::parse' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'custom_rules' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'dns_mode' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'RoutingRuleKind' "$REPO_ROOT/core/src/engine.rs"
    grep -q 'DnsMode::FakeIp' "$REPO_ROOT/core/src/engine.rs"
    grep -q 'query_type' "$REPO_ROOT/core/src/engine.rs"
    grep -q 'domain_resolver' "$REPO_ROOT/core/src/engine.rs"
    grep -q 'routing.set_rules' "$REPO_ROOT/app/ui/nsh.json"
    grep -q 'routing.set_dns' "$REPO_ROOT/app/ui/nsh.json"
    grep -q 'saveCustomRules' "$REPO_ROOT/app/ui/App.tsx"
    grep -q 'setRoutingDns' "$REPO_ROOT/app/ui/App.tsx"
    grep -q -- '-rule-value' "$REPO_ROOT/app/ui/App.tsx"
    grep -q -- '-dns-mode' "$REPO_ROOT/app/ui/App.tsx"
}

@test "traffic stats are wired through libbox status and every host" {
    grep -q 'traffic.status' "$REPO_ROOT/app/ui/nsh.json"
    grep -q 'traffic.status' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q 'traffic.status' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q 'traffic.status' "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q 'CommandClient' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'Libbox.CommandStatus' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'LibboxCommandClientHandlerProtocol' "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
    grep -q 'LibboxCommandStatus' "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
    grep -q 'sendProviderMessage' "$REPO_ROOT/app/macos/host/ne_bridge.m"
    grep -q 'easynet_ne_traffic' "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q 'TrafficSummary' "$REPO_ROOT/app/ui/App.tsx"
    grep -q 'formatTrafficRate' "$REPO_ROOT/app/ui/App.tsx"
}

@test "device controls cover per-app split, on-demand, shortcuts and system proxy" {
    grep -q '"vpn.device"' "$REPO_ROOT/app/ui/nsh.json"
    grep -q '"vpn.set_app_split"' "$REPO_ROOT/app/ui/nsh.json"
    grep -q '"vpn.set_on_demand"' "$REPO_ROOT/app/ui/nsh.json"
    grep -q 'DeviceControls' "$REPO_ROOT/app/ui/App.tsx"
    grep -q 'setAppSplit' "$REPO_ROOT/app/ui/actions.ts"
    grep -q 'setOnDemand' "$REPO_ROOT/app/ui/actions.ts"
    grep -q 'addAllowedApplication' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'addDisallowedApplication' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'applyAppSplit' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetVpnService.kt"
    grep -q 'EasyNetTileService' "$REPO_ROOT/app/android/AndroidManifest.xml"
    grep -q 'android.app.shortcuts' "$REPO_ROOT/app/android/AndroidManifest.xml"
    grep -q 'ACTION_TOGGLE' "$REPO_ROOT/app/android/src/com/easynet/app/EasyNetTileService.kt"
    [ -f "$REPO_ROOT/app/android/res/xml/shortcuts.xml" ]
    grep -q 'NEOnDemandRuleConnect' "$REPO_ROOT/app/ios/EasyNetHost/SystemVPNController.swift"
    grep -q 'setOnDemand' "$REPO_ROOT/app/ios/EasyNetHost/SystemVPNController.swift"
    grep -q 'AppIntent' "$REPO_ROOT/app/ios/EasyNetHost/EasyNetIntents.swift"
    grep -q 'EasyNetConnectIntent' "$REPO_ROOT/app/ios/EasyNetHost/EasyNetIntents.swift"
    grep -q 'NEOnDemandRuleConnect' "$REPO_ROOT/app/macos/host/ne_bridge.m"
    grep -q 'easynet_ne_set_on_demand' "$REPO_ROOT/app/macos/host/src/main.rs"
    grep -q -- '--system-proxy' "$REPO_ROOT/core/src/bin/easynet-controller.rs"
    grep -q 'SystemProxyGuard' "$REPO_ROOT/core/src/bin/easynet-controller.rs"
}

@test "macOS uses the shared Apple Network Extension instead of a root helper" {
  [ ! -e "$REPO_ROOT/app/macos/helper" ]
  [ ! -e "$REPO_ROOT/app/macos/install-helper.sh" ]
  [ -f "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift" ]
  grep -q 'PacketTunnelProvider' "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
  grep -q 'shared/apple/PacketTunnelProvider.swift' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'shared/apple/PacketTunnelProvider.swift' "$REPO_ROOT/app/macos/build-extension.sh"
  grep -q 'packet-tunnel-provider-systemextension' "$REPO_ROOT/app/macos/ne/Extension.entitlements.in"
  grep -q 'com.apple.developer.system-extension.install' "$REPO_ROOT/app/macos/ne/Host.entitlements.in"
  grep -q 'Libbox.xcframework' "$REPO_ROOT/app/macos/package.sh"
  grep -q 'python3 tools/libbox.py macos' "$REPO_ROOT/.github/workflows/macos-release.yml"
  ! grep -rq 'easynet-tunnel-helper' "$REPO_ROOT/app/macos/package.sh" "$REPO_ROOT/.github/workflows/macos-release.yml"
}

@test "app identifiers stay unified across platforms" {
  grep -q 'PRODUCT_BUNDLE_IDENTIFIER: com.easynet.app$' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'PRODUCT_BUNDLE_IDENTIFIER: com.easynet.app.tunnel$' "$REPO_ROOT/app/ios/project.yml"
  grep -q 'providerBundleID = "com.easynet.app.tunnel"' "$REPO_ROOT/app/shared/apple/VPNTunnelContract.swift"
  grep -q 'com.easynet.app.tunnel' "$REPO_ROOT/app/shared/apple/PacketTunnelProvider.swift"
  grep -q 'com.easynet.app' "$REPO_ROOT/app/macos/ne/Host.entitlements.in"
  grep -q 'com.easynet.app.tunnel' "$REPO_ROOT/app/macos/ne/Info.plist.in"
  grep -q 'com.easynet.app' "$REPO_ROOT/app/ios/EasyNetHost/CoreBridge.swift"
  grep -q 'com.easynet.app' "$REPO_ROOT/core/src/state.rs"
  [ -f "$REPO_ROOT/app/shared/apple/VPNTunnelContract.swift" ]
  [ -f "$REPO_ROOT/app/shared/apple/cloudflare_oauth_policy.m" ]
  [ -f "$REPO_ROOT/app/shared/apple/CloudflareOAuthPolicy.swift" ]
  # Inspect sources once. A search error must not count as "no matches".
  run rg --hidden --no-config --no-ignore-global --no-ignore-parent -n -F \
    -e 'com.easynet.macos' -e 'com.easynet.ios' "$REPO_ROOT/app" "$REPO_ROOT/.github/workflows"
  [ "$status" -eq 1 ]
  grep -q 'LEGACY_SERVICES' "$REPO_ROOT/core/src/state.rs"
  grep -q 'package="com.easynet.app"' "$REPO_ROOT/app/android/AndroidManifest.xml"
  grep -q '<string>com.easynet.app</string>' "$REPO_ROOT/app/macos/package.sh"
  grep -q '"id": "com.easynet.app"' "$REPO_ROOT/app/ui/nsh.json"
  local file
  for file in \
    app/ios/project.yml \
    app/shared/apple/VPNTunnelContract.swift \
    app/shared/apple/PacketTunnelProvider.swift \
    app/README.md \
    docs/mobile-release.md \
    app/ui/nsh.json
  do
    ! grep -q 'com.joker.easynet.host' "$REPO_ROOT/$file"
  done
}

@test "Android identity matches JNI, shortcuts, VPN actions and Play uploads" {
  local android="$REPO_ROOT/app/android" id=com.easynet.app method action
  local src="$android/src/com/easynet/app"
  grep -Fxq "APP_ID=$id" "$android/build-android.sh"
  grep -Fq "package=\"$id\"" "$android/AndroidManifest.xml"
  grep -Fq "package $id" "$android/src-debug/com/easynet/app/DebugHooks.kt"
  grep -Fq "serviceClass = \"$id.EasyNetVpnService\"" "$src/VPNController.kt"
  grep -Fq -- "--package_name $id" "$REPO_ROOT/.github/workflows/android-release.yml"
  for method in nativeCall nativeCallWithEvents nativeSetSecretKey; do
    grep -Fq "external fun $method(" "$src/CoreBridge.kt"
    grep -Fq "Java_com_easynet_app_CoreBridge_$method(" "$REPO_ROOT/core/android-jni/src/lib.rs"
  done
  for action in CONNECT DISCONNECT TOGGLE; do
    grep -Fq "android:name=\"$id.action.$action\"" "$android/AndroidManifest.xml"
    grep -Fq "ACTION_$action = \"$id.action.$action\"" "$src/EasyNetVpnService.kt"
  done
  for action in CONNECT DISCONNECT; do
    grep -Fq "android:action=\"$id.action.$action\"" "$android/res/xml/shortcuts.xml"
  done
  [ "$(grep -Fc "android:targetPackage=\"$id\"" "$android/res/xml/shortcuts.xml")" -eq 2 ]
  [ "$(grep -Fc "android:targetClass=\"$id.MainActivity\"" "$android/res/xml/shortcuts.xml")" -eq 2 ]
}

@test "Android bundles fail closed without an independent Play keystore" {
  local script="$REPO_ROOT/app/android/build-android.sh"
  export ANDROID_KEYSTORE="$BATS_TEST_TMPDIR/app.keystore"
  export ANDROID_KEYSTORE_PASSWORD=fixture ANDROID_KEY_ALIAS=fixture ANDROID_KEY_PASSWORD=fixture
  touch "$ANDROID_KEYSTORE"
  unset ANDROID_UPLOAD_KEYSTORE ANDROID_UPLOAD_STORE_PASSWORD
  run bash "$script" --release --aab
  [ "$status" -ne 0 ]
  [[ "$output" == *"--aab requires ANDROID_UPLOAD_KEYSTORE"* ]]

  export ANDROID_UPLOAD_STORE_PASSWORD=fixture
  export ANDROID_UPLOAD_KEYSTORE="$BATS_TEST_TMPDIR/alias.p12"
  ln -s "$ANDROID_KEYSTORE" "$ANDROID_UPLOAD_KEYSTORE"
  run bash "$script" --release --aab
  [ "$status" -ne 0 ]
  [[ "$output" == *"keystores must be distinct"* ]]
}
