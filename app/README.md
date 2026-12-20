# EasyNet desktop app (v0.9)

NSH TSX UI + Rust macOS host over the `easynet-core` management core, plus the
root privileged sing-box helper.

```text
app/
├── ui/                 shared NSH app (App.tsx modules, App.test.tsx, nsh.json)
├── macos/host/         Rust host: AppView + shared bridge + helper adapter
├── macos/helper/       root tunnel helper (Unix socket; proxy/TUN sing-box)
├── macos/qr-scan/      Swift AVFoundation QR scanner helper (camera/permissions/image test)
└── macos/install-helper.sh
```

## Build and test

Requires macOS 14+ (NSH `0.10.0`'s macOS backend uses `NSView.displayLink`),
NSH `0.10.0`, Xcode/Swift command-line tools (for the bundled QR scanner helper),
Rust 1.98+, and `sing-box` on PATH.

```sh
# TSX app
cd app/ui
nsh check
nsh test                         # headless UI + fake host bridge test
nsh build App.tsx --release --out bundle

# Rust host (and helper)
cd app
cargo build -p easynet-macos
cargo build --release -p easynet-tunnel-helper

# Package dist/EasyNet.app (host + UI bundle + scripts + helper + sing-box,
# app icon, LICENSE/THIRD_PARTY_NOTICES and sing-box license)
cd app/macos
./package.sh --sing-box /path/to/sing-box-for-this-arch

# Developer ID + hardened runtime signed package
./package.sh --sing-box /opt/homebrew/bin/sing-box \
  --identity "Developer ID Application: Zhizhou Wang (2N62934Y28)"
```

Notarization is run by `.github/workflows/notarize-preview.yml` (manual
`workflow_dispatch`, no public Release). It uses repository-level secrets
(`APPLE_CERTIFICATE_P12_BASE64`, `APPLE_CERTIFICATE_P12_PASSWORD`,
`APPLE_ASC_API_KEY_ID`, `APPLE_ASC_ISSUER_ID`, `APPLE_ASC_API_KEY`): imports
the Developer ID certificate into a temporary keychain, builds/signs the app
and nested helper/sing-box via `package.sh`, submits with `notarytool`,
staples, runs `spctl`, and uploads `EasyNet-0.9.0-notarized.zip` plus SHA-256
and notary result for 14 days:

```sh
gh workflow run notarize-preview.yml --ref main -f ref=main
gh run download <run-id> -n easynet-macos-notarized -D /tmp/easynet-notarized
```

Verified preview (run `50018635174`, notarization id
`ca0e2a6d-f565-42ba-a101-709794dd2fb8`): status `Accepted`, `stapler validate`
passed, `spctl` reports `accepted / source=Notarized Developer ID`; app and
nested `easynet-tunnel-helper`/`sing-box` are all Developer ID signed with
hardened runtime and secure timestamps.

Local manual notarization (requires issuer id or a stored profile):

```sh
ditto -c -k --keepParent dist/EasyNet.app dist/EasyNet.zip
xcrun notarytool submit dist/EasyNet.zip \
  --key ~/.appstoreconnect/private_keys/AuthKey_KEYID.p8 \
  --key-id KEYID --issuer ISSUER-UUID --wait
xcrun stapler staple dist/EasyNet.app
```

Install/update the root helper on macOS (once, or after helper changes):

```sh
cd app/macos
sudo ./install-helper.sh
```

The helper listens on `/var/run/easynet-helper.sock` (mode 600, owned by the
invoking user), runs `sing-box check` before starting, refuses TUN mode without
root, and cleans up the child process/temp config on stop.

## Run

```sh
# UI app (default mode tun; state defaults to ~/Library/Application Support/EasyNet)
app/target/debug/easynet-macos

# development / proxy mode without root helper changes
app/target/debug/easynet-macos --mode proxy
```

The UI supports server add/remove/select, host-key probe and fingerprint
confirmation, read-only preflight check, profile fetch, deploy with streamed
progress/log output, status/logs, QR subscription scanning, and one-click
connect/disconnect. All state is shared with the Rust CLI/core formats
(`inventory/`, `state.db`, `known_hosts`, `profiles/<id>/`); the privileged
helper is intentionally the only macOS-specific orchestration left in the host
(all other methods dispatch to `easynet-mobile-bridge`).

## Selftest (host -> core -> helper)

Pre-populate a private state dir with `easynet-controller` (`server add/trust`,
`profile fetch`), then:

```sh
# proxy: deploy (optional), connect, HTTP check through proxy, disconnect
app/target/debug/easynet-macos \
  --state-dir /path/to/state --mode proxy --background \
  --selftest --selftest-server test \
  --selftest-deploy-env /path/to/mode-600.env \
  --http-check api.ipify.org

# tun (requires the root helper and no competing local VPN default route)
app/target/debug/easynet-macos \
  --state-dir /path/to/state --mode tun --background \
  --selftest --selftest-server test --http-check api.ipify.org
```

Verified in development (macOS arm64):

- `nsh check`, `nsh test` (UI bridge flow: add, probe, trust, check, fetch,
  deploy + streamed log event, connect/disconnect, logs, status);
- host `--mode proxy` selftest on the test VPS: deploy, profile fetch,
  `sing-box` proxy start, HTTP egress check, clean disconnect and no leftover
  sing-box process;
- host `--mode tun` selftest on the test VPS (with the local Mac VPN
  disconnected): root helper created `utun7`, the HTTP egress check returned the
  test server's address, disconnect removed `utun7`, restored the `en0` default
  route, and left no sing-box process;
- Intel (x86_64) build: Rust core's full test suite passes on macOS 13.7.8
  x86_64; the ad-hoc signed x86_64 `EasyNet.app` was packaged and on a clean
  Intel Mac reached deploy/profile fetch and bundled-helper proxy connect.
  That machine runs macOS 13.7.8, below NSH 0.10.0's macOS 14+ requirement
  (`NshView displayLinkWithTarget:` aborts), so full clean-Mac UI/TUN
  acceptance needs a macOS 14+ Mac (and admin rights to install the root
  helper).
- Clean arm64 Mac (macOS 27.2.1, no EasyNet state/helper): ad-hoc signed
  `EasyNet.app` installed in `~/Applications` with only system library
  dependencies (vendored OpenSSL), GUI launched and stayed running in
  LaunchServices, packaged `scripts/`/assets resolved from Resources; bundled
  helper+sing-box proxy connect returned the test server egress and disconnected
  cleanly; profile fetch succeeded. Deploy uploaded scripts/env and ran
  `deploy.sh` until an external Ubuntu mirror package 404 interrupted that test
  VPS run (the same packaged deploy succeeded earlier on arm64 and x86_64 hosts).
- Clean arm64 Mac (macOS 27.2.1, admin installed root helper via bundled
  `install-helper.sh`): full host TUN selftest passed — root helper created
  `utun11`, HTTP egress check returned the test server address, disconnect
  removed `utun11`, restored the `en0` default route, and left no sing-box
  process. TUN uses the gVisor stack: the macOS `system` stack returned no
  payload on this macOS 27.2.1 host when other utun/Network Extension state was
  present, while gVisor worked on both arm64 and Intel hosts.
- Developer ID signing/notarization: verified via `notarize-preview` workflow
  (see the macOS notarization section above).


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
  `vpn.connect/disconnect/status`, `ssh.*`, `app.info`).
- `EasyNetHost/CoreBridge.swift`: Swift wrapper over `easynet_call`; state root
  is `<Application Support>/EasyNet/state` (0700), and bundled `scripts/` are
  copied to `<Application Support>/EasyNet/source/scripts` for remote deploy.
- `EasyNetHost/SystemVPNController.swift` drives the Packet Tunnel extension
  via `NETunnelProviderManager`; the simulator uses a mock controller.
- `VPNExtension/PacketTunnelProvider.swift`: Network Extension + libbox
  (arm64 device/simulator XCFramework already built in the spike vendor dir).
- `build-ios.sh` builds the NSH bundle, the Rust iOS `staticlib` + XCFramework,
  gives the app its bundled scripts, generates `EasyNet.xcodeproj` with
  `xcodegen`, and builds `EasyNet.app` (or installs on a paired device).

Requirements: macOS + Xcode, `xcodegen`, NSH 0.10.0, Rust targets
`aarch64-apple-ios` / `aarch64-apple-ios-sim`, and the vendor artifacts under
`tools/spikes/nsh-embed/.vendor/ios` (`NativeShell.xcframework`,
`Libbox.xcframework`). Signing uses team `2N62934Y28` and bundle IDs
`com.easynet.ios` / `com.easynet.ios.tunnel` (same IDs as the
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
    --terminate-existing com.easynet.ios -- \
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
