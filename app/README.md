# EasyNet desktop app (v0.2)

NSH TSX UI + Rust macOS host over the `easynet-core` management core, plus the
root privileged sing-box helper.

```text
app/
├── ui/                 shared NSH app (App.tsx, App.test.tsx, nsh.json)
├── macos/host/         Rust host: AppView + host.call bridge + easynet-core
├── macos/helper/       root tunnel helper (Unix socket; proxy/TUN sing-box)
└── macos/install-helper.sh
```

## Build and test

Requires macOS 14+ (NSH `0.10.0`'s macOS backend uses `NSView.displayLink`),
NSH `0.10.0`, Rust 1.98+, and `sing-box` on PATH.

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

Notarization (requires an App Store Connect API issuer id or a stored
`notarytool` keychain profile; not run automatically):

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
progress/log output, status/logs, and one-click connect/disconnect. All state
is shared with the Rust/Go CLI formats (`inventory/`, `known_hosts`,
`profiles/<id>/`).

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
- Not yet verified: Developer ID signing/notarization (packages are ad-hoc
  signed for local acceptance).
