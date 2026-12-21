# EasyNet desktop app

NSH TSX UI + Rust macOS host over the `easynet-core` management core, using the
same Apple Network Extension Packet Tunnel implementation as iOS (libbox +
`PacketTunnelProvider.swift`). No root helper or standalone `sing-box` binary is
used on macOS.

```text
app/
├── ui/                 shared NSH app (App.tsx modules, App.test.tsx, nsh.json)
├── shared/apple/       PacketTunnelProvider.swift shared by iOS and macOS NE
├── macos/host/         Rust host: AppView + shared bridge + NE ObjC bridge
├── macos/ne/           macOS System Extension entry/Info.plist/entitlements
├── macos/host/         Rust host + ObjC NE/menu/OAuth/QR UI bridges
├── macos/build-extension.sh
├── macos/package.sh    Developer ID / App Store app packaging
├── macos/build-pkg.sh  GitHub Release Developer ID PKG
└── macos/build-appstore-pkg.sh  Mac App Store product archive
```

## Build and test

Requires macOS 14+ (NSH `0.10.0`'s macOS backend uses `NSView.displayLink`),
NSH `0.10.0`, Xcode/Swift command-line tools, Rust 1.98+, Go 1.26.10 (for
Libbox), and macOS Libbox (`tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework`).

```sh
# TSX app
cd app/ui
nsh check
nsh test
nsh build App.tsx --release --out bundle

# macOS Libbox (first build / sing-box update)
bash tools/spikes/nsh-embed/macos/build-libbox-macos.sh

# Rust host
cd app
cargo check --workspace --locked

# Package dist/EasyNet.app (host + UI bundle + server scripts + extension +
# QR scanner + licenses)
cd app/macos
export EASYNET_MACOS_PROFILE=/path/to/EasyNet-macos-app.provisionprofile
export EASYNET_MACOS_TUNNEL_PROFILE=/path/to/EasyNet-macos-tunnel.provisionprofile
./package.sh \
  --identity "Developer ID Application: Zhizhou Wang (2N62934Y28)" \
  --profile "$EASYNET_MACOS_PROFILE" \
  --tunnel-profile "$EASYNET_MACOS_TUNNEL_PROFILE"
```

Signing/notarization/PKG and Mac App Store details are in
`docs/macos-release.md`. The same source supports two channels:

- **GitHub Release**: Developer ID Application/Installer signing,
  `MAC_APP_DIRECT` profiles, notarized PKG (`build-pkg.sh`);
- **Mac App Store**: Apple Distribution + Mac Installer Distribution signing,
  `MAC_APP_STORE` profiles, App Sandbox entitlements, privacy manifest, and
  `productbuild --component` PKG (`--distribution appstore` +
  `build-appstore-pkg.sh`).

QR scanning and Cloudflare OAuth are implemented in-process in the Rust host's
Objective-C UI bridges, so no helper executables are bundled.

## Run

Fast local dev iteration (debug UI/host, reuse installed notarized
Network Extension, no notarization/PKG):

```sh
app/macos/dev.sh
# dev app: /Applications/EasyNetDev.app, state shared with the installed app
```

```sh
# UI app (state defaults to ~/Library/Application Support/EasyNet)
app/target/debug/easynet-macos
```

The UI supports server add/remove/select, host-key probe and fingerprint
confirmation, read-only preflight check, profile fetch, deploy with streamed
progress/log output, status/logs, QR subscription scanning, Cloudflare OAuth,
and one-click connect/disconnect. All state is shared with the Rust CLI/core
formats (`inventory/`, `state.db`, `known_hosts`, `profiles/<id>/`); the host
keeps only platform adapters (Network Extension, menu bar/status item,
clipboard, OAuth/QR presentation) and dispatches all management methods to
`easynet-mobile-bridge`. The macOS status bar item shows connection state,
toggles connect/disconnect, and reopens the main window; deploy log events are
coalesced in both the host and shared UI to handle high-frequency output.

## Selftest

Pre-populate a private state dir with `easynet-controller` (`server add/trust`,
`profile fetch`), then install a signed app/extension and run:

```sh
app/target/debug/easynet-macos \
  --state-dir /path/to/state --background \
  --selftest --selftest-server test --http-check api.ipify.org
```

The first connection requires approving the EasyNet System Extension in macOS
System Settings (Privacy & Security). After approval, TUN routes and DNS are
managed by the Network Extension; no root helper is installed.

## Android (v0.3, in progress)

The Android app reuses `app/ui` and embeds it with Kotlin `NshView`; server
management (inventory, SSH trust/auth, deploy, profile fetch, VPN config
preparation) runs in the Rust core through `core/android-jni`
(`libeasynet_core.so`), and `VpnService` + libbox carry the tunnel.

```sh
# Requires Android SDK platform 35, build-tools 36.0.0, NDK 28.1.13356709,
# JDK 17, rust target aarch64-linux-android, and the NSH/libbox/kotlinc vendor
# artifacts (defaults to tools/spikes/nsh-embed/.vendor; override with env vars).
app/android/build-android.sh
adb install -r app/android/EasyNetAndroid.apk
adb shell cmd appops set com.easynet.android ACTIVATE_VPN allow  # test devices

# Release build (non-debuggable, release keystore, defaults to
# EasyNetAndroid-${VERSION_NAME}.apk; VERSION_NAME defaults to 0.4.0)
export ANDROID_KEYSTORE=/path/to/release.keystore
export ANDROID_KEYSTORE_PASSWORD=...
export ANDROID_KEY_ALIAS=...
export ANDROID_KEY_PASSWORD=...
app/android/build-android.sh --release
```

Release signing secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`) are repository-level GitHub
secrets; `.github/workflows/android-release.yml` builds the signed APK on
`workflow_dispatch` or version tags and attaches it to the GitHub Release on
tags. The release keystore and its passwords must be backed up outside the repo;
losing the key prevents in-place updates of installed release APKs.

The shared UI bundle is built into the APK; the server Bash scripts are bundled
as assets and extracted to the app files dir so `deploy` works on Android.
SSH credentials can be imported from the shared UI's "SSH 凭据" section:
`ssh.import_key` / `ssh.status` / `ssh.remove_key` store an unencrypted private
key at `<app state>/ssh/id_ed25519` (mode 600) on both macOS and Android; macOS
also falls back to ssh-agent / `~/.ssh` default keys. For emulator/Pico
autotest, pass `easynet_autotest`, `easynet_server`, `easynet_host`, optional
`easynet_env` extras.

PICO 4 (Pico OS 5.13.7 / Android 10) blocks third-party apps from the Android
camera service (`persist.vendor.camera.picoapp.packagelist` allowlist; both
Camera1 and Camera2 report zero cameras even with CAMERA permission granted).
On devices without camera access the Android host falls back from `qr.scan` to
an in-app QR image picker (visible Cancel/Refresh toolbar; lists MediaStore and
Download/Pictures/DCIM/Documents images) and decodes the selected image with
ZXing. The shared UI shows “选择二维码图片 / Choose QR image” with an explanation,
and subscription URL import remains available.

Verified on the arm64 Android 15 emulator: shared UI loads (`bridge.ready`),
CoreBridge JNI added the server, fetched/trusted the host key, deployed and
fetched configs, prepared the libbox tun config, brought up `tun0`, egress
checked through the test VPS, and disconnected cleanly. Shared UI SSH key
management is covered by `nsh test` and the macOS/Android host bridge.
Verified on Pico A8110 (Android 10, arm64-v8a): foreground-service
`VpnService` + libbox brought up `tun0`, real HTTPS egress returned the test
VPS address, and disconnect restored `disconnected` with `tun0` removed
(SSH key/env were seeded via `run-as` for the test; app data cleared).
Android release signing remains before shipping.


## iOS (v0.5, in progress)

`app/ios/` is the production iOS host over the same shared `app/ui` bundle and
Rust mobile bridge (`core/mobile-bridge` + `core/ios-ffi`):

- `EasyNetHost/EmbedViewController.swift`: `NshAppView` + all shared UI bridge
  methods (`servers.*`, `server.*`, `profile.fetch`, `deploy.start`,
  `vpn.connect/disconnect/status`, `ssh.*`, `app.info`); deploy methods use
  `easynet_call_with_events` to stream coalesced logs, and Cloudflare OAuth uses
  the shared `dns.oauth_begin`/`dns.oauth_complete` flow.
- `EasyNetHost/CoreBridge.swift`: Swift wrapper over `easynet_call` and
  `easynet_call_with_events`; state root
  is `<Application Support>/EasyNet/state` (0700), and bundled `scripts/` are
  copied to `<Application Support>/EasyNet/source/scripts` for remote deploy.
- `EasyNetHost/SystemVPNController.swift` drives the Packet Tunnel extension
  via `NETunnelProviderManager`; the simulator uses a mock controller.
- `VPNExtension/` is the thin app-extension wrapper; the shared provider lives at
  `app/shared/apple/PacketTunnelProvider.swift`, with shared `VPNTunnelContract.swift`
  and C `cloudflare_oauth_policy.m` also under `app/shared/apple/` (arm64
  device/simulator XCFramework already built in the spike vendor dir).
- `build-ios.sh` builds the NSH bundle, the Rust iOS `staticlib` + XCFramework,
  gives the app its bundled scripts, generates `EasyNet.xcodeproj` with
  `xcodegen`, and builds `EasyNet.app` (or installs on a paired device).

Requirements: macOS + Xcode, `xcodegen`, NSH 0.10.0, Rust targets
`aarch64-apple-ios` / `aarch64-apple-ios-sim`, and the vendor artifacts under
`tools/spikes/nsh-embed/.vendor/ios` (`NativeShell.xcframework`,
`Libbox.xcframework`). Signing uses team `2N62934Y28` and bundle IDs
`com.easynet.app` / `com.easynet.app.tunnel` (same IDs as the
verified device spike).

```sh
# simulator build (arm64 simulator slice; no signing required)
app/ios/build-ios.sh --simulator --debug

# device build + install on the paired iPhone (automatic signing)
app/ios/build-ios.sh --device
```

Verified so far:

- Rust iOS staticlib (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) and
  `CoreBridge` C ABI tests pass.
- Release device app builds, signs with Apple Development, embeds
  `VPNExtension.appex` + `nsh/bundle.nshc` + `scripts/`, and installs on the
  iPhone SE3.
- Simulator app builds successfully (`Release-iphonesimulator/EasyNet.app`).
- Real-device acceptance on iPhone SE3: production app loads the shared NSH UI
  (`bridge.ready from ios-swift`), imports an SSH key, trusts the host key,
  fetches profiles, starts the Packet Tunnel through `NETunnelProviderManager`,
  observes `connecting -> connected`, checks HTTPS egress through the test VPS
  (different from the phone's direct egress), stops the tunnel, and returns to
  `disconnected`. This was driven by launch arguments:
  ```sh
  xcrun devicectl device process launch --device <UDID> --console \
    --terminate-existing com.easynet.app -- \
    --easynet-autotest --easynet-server test --easynet-host <host> \
    --easynet-key-base64 <base64-of-unencrypted-ssh-key>
  ```
  The autotest hooks are debug/acceptance only; the normal UI path uses the
  same bridge methods and the in-app SSH import field.


## Shared operations UI (v0.7, accepted)

The shared `app/ui` now exposes the v0.4/v0.6 operations through the bridge in
addition to servers/deploy/VPN/SSH:

- BYOC (Vultr first): store the provider API key locally (mode 600), load IPv4
  plans, review monthly/hourly price, two-step confirm create, list/destroy
  EasyNet-managed instances only. Cloud provider credentials never enter the repo.
- Cost records: list totals, add and remove entries.
- Backup/restore: list/create backups and two-step confirm restore (including
  restoring another server's archive onto the selected target).
- Cloudflare DNS: store token/zone config locally, set exact host A record to an
  IPv4 address (DNS-only, removes AAAA for that exact host, refuses CNAME), with a
  explicit confirmation step. `cloud create` can also update DNS when `dns_host`
  is supplied.

Bridge methods are shared by macOS (Rust host), Android (JNI) and iOS (FFI) via
`core/mobile-bridge`; the shared UI capability list is in `app/ui/nsh.json`.
`nsh check` and `nsh test` cover the new flows with fake bridge handlers.
