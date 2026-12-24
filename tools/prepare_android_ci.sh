#!/usr/bin/env bash
# Linux hosted runners only. No signing credentials are needed.
set -euo pipefail
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:?missing Android SDK}}"
vendor="${RUNNER_TEMP:?}/easynet-android-vendor"
mkdir -p "$vendor"/{android,kotlin,nsh-cli,zxing}

find_ndk() {
  local candidate
  for candidate in \
    "$ANDROID_HOME/ndk/28.1.13356709" \
    "${ANDROID_NDK_HOME:-}" \
    "$ANDROID_HOME/ndk/27.3.13750724"; do
    [[ -n "$candidate" && -x "$candidate/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang" ]] || continue
    printf '%s\n' "$candidate"
    return 0
  done
  return 1
}

ensure_sdk() {
  local tools="$ANDROID_HOME/build-tools/36.0.0"
  local -a missing=()
  NDK_HOME="$(find_ndk || true)"
  [[ -s "$ANDROID_HOME/platforms/android-36/android.jar" ]] || missing+=('platforms;android-36')
  [[ -x "$tools/aapt2" && -x "$tools/d8" && -x "$tools/zipalign" && -x "$tools/apksigner" ]] || missing+=('build-tools;36.0.0')
  [[ -n "$NDK_HOME" ]] || missing+=('ndk;28.1.13356709')
  if (( ${#missing[@]} )); then
    echo "Installing ${missing[*]}"
    sdkmanager --install "${missing[@]}"
    NDK_HOME="$(find_ndk || true)"
  fi
  test -n "$NDK_HOME" && test -x "$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang"
  if [[ -n "${GITHUB_ENV:-}" ]]; then
    {
      echo "ANDROID_NDK_HOME=$NDK_HOME"
      echo "ANDROID_NDK_ROOT=$NDK_HOME"
    } >> "$GITHUB_ENV"
  fi
}

ensure_packages() {
  local cmd
  for cmd in make gcc g++ perl pkg-config unzip zip curl sha256sum; do
    if ! command -v "$cmd" >/dev/null; then
      sudo apt-get update
      sudo apt-get install -y --no-install-recommends build-essential pkg-config unzip zip curl ca-certificates perl
      return
    fi
  done
}

download() {
  local url="$1" file="$2"
  local -a auth=()
  if [[ -n "${GH_TOKEN:-}" && "$url" == https://github.com/* ]]; then
    auth=(-H "Authorization: Bearer $GH_TOKEN")
  fi
  curl -fsSL --proto '=https' --retry 5 --retry-delay 3 "${auth[@]}" "$url" -o "$file"
}

fetch() {
  local file="$vendor/$1" url="$2" sha="$3" marker=""
  local file_ok=false
  case $1 in
    nsh-linux*) marker="$vendor/nsh-cli/nsh/bin/nsh" ;;
    nsh-embed*) marker="$vendor/android/nsh-embed-android/nsh.aar" ;;
    kotlin*) marker="$vendor/kotlin/kotlinc/bin/kotlinc" ;;
  esac
  if [[ -f "$file" ]]; then
    if printf '%s  %s\n' "$sha" "$file" | sha256sum --check --strict >/dev/null 2>&1; then
      file_ok=true
    else
      rm -f "$file"
    fi
  fi
  if [[ "$file_ok" == false ]]; then
    download "$url" "$file"
    printf '%s  %s\n' "$sha" "$file" | sha256sum --check --strict
  fi
  if [[ -n "$marker" && ! -e "$marker" ]]; then
    case $1 in
      nsh-linux*) tar -xzf "$file" -C "$vendor/nsh-cli" ;;
      nsh-embed*) unzip -q "$file" -d "$vendor/android" ;;
      kotlin*) unzip -q "$file" -d "$vendor/kotlin" ;;
    esac
  fi
}

ensure_packages
pids=()
start() {
  "$@" &
  pids+=("$!")
}
start ensure_sdk
start fetch nsh-linux-x86_64.tar.gz https://github.com/longbridge/nsh/releases/download/v0.10.0/nsh-linux-x86_64.tar.gz e3cf02629ba3efc781f76a60a29b7a85d89c5fba700dc868f346136f987e7f01
start fetch nsh-embed-android.zip https://github.com/longbridge/nsh/releases/download/v0.10.0/nsh-embed-android.zip d9d15c5fa2893718b47f308d44467ffa748c3b20a48a2e730219576ea9372db8
start fetch kotlin-compiler-2.5.0.zip https://github.com/JetBrains/kotlin/releases/download/v2.5.0/kotlin-compiler-2.5.0.zip eed3e0c994d7588d27f74e80c5623a97118006d78ed2c5bb756af97903815a27
start fetch zxing/core-3.5.3.jar https://repo.maven.apache.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar 8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82
start python3 tools/libbox.py android --dest "$vendor/android"
if [[ ${1:-} == release ]]; then
  start fetch bundletool-all-1.18.3.jar https://github.com/google/bundletool/releases/download/1.18.3/bundletool-all-1.18.3.jar a099cfa1543f55593bc2ed16a70a7c67fe54b1747bb7301f37fdfd6d91028e29
fi
failed=0
for pid in "${pids[@]}"; do
  wait "$pid" || failed=1
done
(( failed == 0 )) || exit 1
test -x "$vendor/nsh-cli/nsh/bin/nsh"
echo "ZXING_CORE_JAR=$vendor/zxing/core-3.5.3.jar" >> "${GITHUB_ENV:?}"
