#!/usr/bin/env bash
set -euo pipefail

# Builds Libbox.xcframework for the iOS Packet Tunnel extension from
# sing-box v1.14.2 (matching scripts/core/pins.sh). Requires Go 1.26.10
# (Go 1.27 rejects the cross-compiled `-l:libcronet.a` cgo flag), gomobile /
# gobind v0.1.12 and Xcode. Output is stored under ../.vendor/ios (gitignored).

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
SING_BOX_VERSION="${SING_BOX_VERSION:-v1.14.2}"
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
(
  cd "$SRC"
  go run ./cmd/internal/build_libbox -target apple -platform ios,iossimulator
)
rm -rf "$OUT"
mkdir -p "$(dirname "$OUT")"
cp -R "$SRC/Libbox.xcframework" "$OUT"
echo "built $OUT"
