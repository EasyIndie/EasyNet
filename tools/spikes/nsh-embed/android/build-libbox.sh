#!/usr/bin/env bash
set -euo pipefail

# Builds sing-box libbox.aar (arm64-v8a) for the Android embed spike.
#
# Requires: Go 1.26.10 toolchain (Go 1.27 rejects the cross-compiled
# `-l:libcronet.a` cgo flag), gomobile/gobind v0.1.12, JDK 17, Android SDK +
# NDK. The AAR is stored under ../.vendor (gitignored).

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
SING_BOX_VERSION="${SING_BOX_VERSION:-v1.14.12}"
SRC="${SING_BOX_SRC:-/tmp/sing-box}"
OUT_AAR="${LIBBOX_AAR:-$EMBED_ROOT/.vendor/android/libbox.aar}"

export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.1.13356709}"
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
  go run ./cmd/internal/build_libbox -target android -platform android/arm64
)
mkdir -p "$(dirname "$OUT_AAR")"
cp "$SRC/libbox.aar" "$OUT_AAR"
echo "built $OUT_AAR"
