#!/usr/bin/env bash
set -euo pipefail

# Builds Libbox.xcframework for the macOS Network Extension (system extension)
# from sing-box v1.14.12 (matching scripts/core/pins.sh). Output is stored under
# ../.vendor/macos (gitignored) unless LIBBOX_XCFRAMEWORK is provided.

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
SING_BOX_VERSION="${SING_BOX_VERSION:-v1.14.12}"
SRC="${SING_BOX_SRC:-/tmp/sing-box}"
OUT="${LIBBOX_XCFRAMEWORK:-$EMBED_ROOT/.vendor/macos/Libbox.xcframework}"

export GOTOOLCHAIN="${GOTOOLCHAIN:-go1.26.10}"
export PATH="$HOME/go/bin:/opt/homebrew/bin:$PATH"

if [[ ! -d "$SRC/experimental/libbox" ]]; then
  TARBALL="$(mktemp "${TMPDIR:-/tmp}/sing-box-${SING_BOX_VERSION}.XXXXXX.tar.gz")"
  curl -fsSL "https://codeload.github.com/SagerNet/sing-box/tar.gz/68c269c0f816ab3740a29f8531ba544e56694506" -o "$TARBALL"
  printf '%s  %s\n' \
    2684f51119544bca7a5a71d3b9aff12eca1b776b4681a18626d24557a8cd14b1 \
    "$TARBALL" | shasum -a 256 -c - >/dev/null
  rm -rf "$SRC"
  mkdir -p "$SRC"
  tar -xzf "$TARBALL" --strip-components=1 -C "$SRC"
  rm -f "$TARBALL"
fi
if [[ ! -x "$HOME/go/bin/gomobile" || ! -x "$HOME/go/bin/gobind" ]]; then
  GOBIN="$HOME/go/bin" go install github.com/sagernet/gomobile/cmd/gomobile@v0.1.12
  GOBIN="$HOME/go/bin" go install github.com/sagernet/gomobile/cmd/gobind@v0.1.12
fi

LIBBOX_TAGS="with_gvisor,with_quic,with_utls,with_dhcp,grpcnotrace,badlinkname,tfogo_checklinkname0"
LIBBOX_LDFLAGS="-X github.com/sagernet/sing-box/constant.Version=${SING_BOX_VERSION} -X runtime.godebugDefault=multipathtcp=0,tlssha1=1 -checklinkname=0 -s -w -buildid="
rm -rf "$OUT" "$SRC/Libbox.xcframework"
mkdir -p "$(dirname "$OUT")"
(
  cd "$SRC"
  export GOTOOLCHAIN="${GOTOOLCHAIN:-go1.26.10}"
  gomobile bind -v \
    -o "$SRC/Libbox.xcframework" \
    -target macos/arm64,macos/amd64 \
    -libname box \
    -tags "$LIBBOX_TAGS" \
    -trimpath -buildvcs=false \
    -ldflags "$LIBBOX_LDFLAGS" \
    ./experimental/libbox
)
cp -R "$SRC/Libbox.xcframework" "$OUT"
echo "built $OUT"
