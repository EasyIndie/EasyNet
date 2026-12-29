#!/usr/bin/env bash
set -euo pipefail

# Builds Libbox.xcframework for the iOS Packet Tunnel extension from
# sing-box v1.14.12 (matching scripts/core/pins.sh). Requires Go 1.26.10
# (Go 1.27 rejects the cross-compiled `-l:libcronet.a` cgo flag), gomobile /
# gobind v0.1.12 and Xcode. Output is stored under ../.vendor/ios (gitignored).

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
SING_BOX_VERSION="${SING_BOX_VERSION:-v1.14.12}"
SRC="${SING_BOX_SRC:-/tmp/sing-box}"
OUT="${LIBBOX_XCFRAMEWORK:-$EMBED_ROOT/.vendor/ios/Libbox.xcframework}"

export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
export GOTOOLCHAIN="${GOTOOLCHAIN:-go1.26.10}"
export PATH="$JAVA_HOME/bin:$HOME/go/bin:/opt/homebrew/bin:$PATH"

if [[ ! -d "$SRC/.git" ]]; then
  git clone --depth 1 --branch "$SING_BOX_VERSION" https://github.com/SagerNet/sing-box.git "$SRC"
fi
if [[ ! -x "$HOME/go/bin/gomobile" || ! -x "$HOME/go/bin/gobind" ]]; then
  GOBIN="$HOME/go/bin" go install github.com/sagernet/gomobile/cmd/gomobile@v0.1.12
  GOBIN="$HOME/go/bin" go install github.com/sagernet/gomobile/cmd/gobind@v0.1.12
fi

# Only features EasyNet's sing-box client actually uses. Upstream's Apple
# build also enables Tailscale, OpenVPN, OpenConnect, USB/IP, NaiveProxy and
# Clash API, which adds tens of MiB to the Packet Tunnel extension. Keeping
# these tags (plus low-memory mode) trims the framework substantially.
LIBBOX_TAGS="with_gvisor,with_quic,with_utls,with_dhcp,grpcnotrace,badlinkname,tfogo_checklinkname0"
LIBBOX_LDFLAGS="-X github.com/sagernet/sing-box/constant.Version=${SING_BOX_VERSION} -X runtime.godebugDefault=multipathtcp=0,tlssha1=1 -checklinkname=0 -s -w -buildid="
rm -rf "$OUT" "$SRC/Libbox.xcframework"
mkdir -p "$(dirname "$OUT")"
(
  cd "$SRC"
  export PATH="$HOME/go/bin:$PATH"
  export GOTOOLCHAIN="${GOTOOLCHAIN:-go1.26.10}"
  gomobile bind -v \
    -o "$SRC/Libbox.xcframework" \
    -target ios,iossimulator \
    -libname box \
    -tags-not-macos=with_low_memory \
    -iosversion=15.0 \
    -tags "$LIBBOX_TAGS" \
    -trimpath -buildvcs=false \
    -ldflags "$LIBBOX_LDFLAGS" \
    ./experimental/libbox
)
cp -R "$SRC/Libbox.xcframework" "$OUT"
echo "built $OUT"
