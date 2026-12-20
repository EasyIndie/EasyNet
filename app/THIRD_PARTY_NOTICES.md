# EasyNet desktop app — third-party notices

EasyNet itself is licensed under the GNU Affero General Public License v3.0
(see the repository `LICENSE`, included in the app bundle).

The macOS app bundle includes or links the following third-party components:

- **NSH / Native Shell** (`nsh-base`, `nsh-engine`, `nsh-platform-macos`,
  `nsh-js`, `nsh-core`, etc.), Apache-2.0 — https://github.com/longbridge/nsh
- **sing-box** (bundled engine binary and `libbox` on mobile), GPL-3.0-or-later,
  Copyright (C) SagerNet / sing-box contributors — https://github.com/SagerNet/sing-box
  (license text included as `Resources/sing-box-LICENSE`)
- **SQLite** (bundled via `rusqlite`/`libsqlite3-sys`), public domain
- **libssh2**, BSD-3-Clause — https://libssh2.org
- **OpenSSL** (vendored into the host/CLI binaries), Apache-2.0 — https://www.openssl.org
- Rust crates used by the host/core (see `core/Cargo.lock` and
  `app/Cargo.lock`), including serde/serde_json (MIT OR Apache-2.0),
  rusqlite (MIT), ssh2 (MIT OR Apache-2.0), libc (MIT OR Apache-2.0),
  sha2 (MIT OR Apache-2.0), base64 (MIT OR Apache-2.0), flate2 (MIT OR
  Apache-2.0), tar (MIT OR Apache-2.0), tempfile (MIT OR Apache-2.0).

- **ZXing core** (`com.google.zxing:core` 3.5.3, Android QR scanning),
  Apache-2.0 — https://github.com/zxing/zxing

The server-side Bash tool in `scripts/` is independent from the app bundle and
runs on the user's own VPS; see the repository for its notices.
