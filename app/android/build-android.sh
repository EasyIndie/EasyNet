#!/usr/bin/env bash
set -euo pipefail

# Builds the EasyNet Android APK without Gradle:
# - shared NSH TSX UI from app/ui
# - Rust core JNI library (core/android-jni, arm64-v8a)
# - Kotlin host + existing NSH/libbox AARs
# Requires Android SDK (platform android-36, build-tools 36.0.0), NDK 28.1,
# JDK 17, rust target aarch64-linux-android, and the NSH/libbox/Kotlin vendor
# artifacts (defaults to the spike vendor directory or env overrides).
#
# Usage: build-android.sh [--release] [--aab]
#   --release  build non-debuggable APK signed with ANDROID_KEYSTORE,
#              ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD.
#              Defaults to EasyNetAndroid-${VERSION_NAME}.apk.
#   --aab      also build a signed Android App Bundle (.aab) for Google Play;
#              requires --release, BUNDLETOOL_JAR, ANDROID_UPLOAD_KEYSTORE
#              and ANDROID_UPLOAD_STORE_PASSWORD (PKCS12, alias easynet-upload).
#   (no flag)  debug-signed APK using ~/.android/debug.keystore.
# VERSION_NAME / VERSION_CODE / APK_OUT / AAB_OUT override the defaults.

RELEASE=false
BUILD_AAB=false
while [[ $# -gt 0 ]]; do
  case "$1" in
    --release) RELEASE=true ;;
    --aab) BUILD_AAB=true ;;
    -h|--help)
      sed -n '1,27p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown argument: $1 (expected --release and/or --aab)" >&2
      exit 2
      ;;
  esac
  shift
done
if [[ "$BUILD_AAB" == true && "$RELEASE" != true ]]; then
  echo "--aab requires --release" >&2
  exit 2
fi

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
VENDOR="${EASYNET_ANDROID_VENDOR:-$REPO_ROOT/tools/spikes/nsh-embed/.vendor}"
AAR="${NSH_EMBED_AAR:-$VENDOR/android/nsh-embed-android/nsh.aar}"
LIBBOX_AAR="${LIBBOX_AAR:-$VENDOR/android/libbox.aar}"
KOTLINC="${KOTLINC:-$VENDOR/kotlin/kotlinc/bin/kotlinc}"
KOTLIN_STDLIB="${KOTLIN_STDLIB:-$VENDOR/kotlin/kotlinc/lib/kotlin-stdlib.jar}"
NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.1.13356709}"
BUILD_TOOLS="$ANDROID_HOME/build-tools/36.0.0"
ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
OUT="$ROOT/build"
APP_ID=com.easynet.app
VERSION_NAME="${VERSION_NAME:-$(cat "$REPO_ROOT/VERSION" 2>/dev/null || echo 0.13.6)}"
if [[ -z "${VERSION_CODE:-}" ]]; then
  if [[ "$VERSION_NAME" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
    VERSION_CODE=$((10#${BASH_REMATCH[1]} * 10000 + 10#${BASH_REMATCH[2]} * 100 + 10#${BASH_REMATCH[3]}))
  else
    VERSION_CODE=0
  fi
fi
BUNDLETOOL_JAR="${BUNDLETOOL_JAR:-$HOME/.easynet/bundletool-all-1.18.3.jar}"
ZXING_CORE_VERSION="3.5.3"
ZXING_CORE_SHA256="8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82"
ZXING_CORE_JAR="${ZXING_CORE_JAR:-$VENDOR/zxing/core-${ZXING_CORE_VERSION}.jar}"
if [[ "$RELEASE" == true ]]; then
  APK_OUT="${APK_OUT:-$ROOT/EasyNetAndroid-${VERSION_NAME}.apk}"
  AAB_OUT="${AAB_OUT:-$ROOT/EasyNetAndroid-${VERSION_NAME}.aab}"
else
  APK_OUT="${APK_OUT:-$ROOT/EasyNetAndroid.apk}"
fi

if [[ "$RELEASE" == true ]]; then
  [[ -n "${ANDROID_KEYSTORE:-}" && -f "$ANDROID_KEYSTORE" ]] || {
    echo "--release requires ANDROID_KEYSTORE pointing to a release keystore" >&2
    exit 1
  }
  [[ -n "${ANDROID_KEYSTORE_PASSWORD:-}" ]] || {
    echo "--release requires ANDROID_KEYSTORE_PASSWORD" >&2
    exit 1
  }
  [[ -n "${ANDROID_KEY_ALIAS:-}" ]] || {
    echo "--release requires ANDROID_KEY_ALIAS" >&2
    exit 1
  }
  [[ -n "${ANDROID_KEY_PASSWORD:-}" ]] || {
    echo "--release requires ANDROID_KEY_PASSWORD" >&2
    exit 1
  }
fi

# Public certificate pins. A Play upload key reset must never change the APK signer.
APK_CERT_SHA256=78d8d10273a985cc6a101ba149efe969707c6a25a3b20c6a9b24436d9fa1b0f4
UPLOAD_CERT_SHA256=cf72b7a478459f323667cd3f840ce90fc4c3ff33e5250c2cdecdf905c16842f0
if [[ "$BUILD_AAB" == true ]]; then
  [[ -f "${ANDROID_UPLOAD_KEYSTORE:-}" && -n "${ANDROID_UPLOAD_STORE_PASSWORD:-}" ]] || {
    echo "--aab requires ANDROID_UPLOAD_KEYSTORE and ANDROID_UPLOAD_STORE_PASSWORD" >&2
    exit 1
  }
  if [[ "$ANDROID_UPLOAD_KEYSTORE" -ef "$ANDROID_KEYSTORE" ]]; then
    echo "Play upload and APK keystores must be distinct" >&2
    exit 1
  fi
  export ANDROID_UPLOAD_STORE_PASSWORD
  upload_cert=$("$JAVA_HOME/bin/keytool" -exportcert -alias easynet-upload \
    -keystore "$ANDROID_UPLOAD_KEYSTORE" -storepass:env ANDROID_UPLOAD_STORE_PASSWORD |
    shasum -a 256 | awk '{print $1}')
  [[ "$upload_cert" == "$UPLOAD_CERT_SHA256" ]] || { echo "unexpected Play upload certificate" >&2; exit 1; }
fi

export JAVA_HOME
export PATH="$JAVA_HOME/bin:/opt/homebrew/bin:$PATH"

[[ -f "$ANDROID_JAR" ]] || { echo "missing $ANDROID_JAR"; exit 1; }
[[ -x "$BUILD_TOOLS/aapt2" ]] || { echo "missing build-tools 36.0.0"; exit 1; }
[[ -f "$AAR" ]] || { echo "missing $AAR"; exit 1; }
if [[ "$LIBBOX_AAR" == "$VENDOR/android/libbox.aar" ]]; then
  python3 "$REPO_ROOT/tools/libbox.py" android --dest "$VENDOR/android"
fi
[[ -f "$LIBBOX_AAR" ]] || { echo "missing $LIBBOX_AAR"; exit 1; }
[[ -x "$KOTLINC" ]] || { echo "missing kotlinc at $KOTLINC"; exit 1; }
[[ -f "$KOTLIN_STDLIB" ]] || { echo "missing kotlin-stdlib at $KOTLIN_STDLIB"; exit 1; }
if [[ ! -f "$ZXING_CORE_JAR" ]]; then
  mkdir -p "$(dirname "$ZXING_CORE_JAR")"
  zxing_tmp="$ZXING_CORE_JAR.tmp.$$"
  curl -fsSL --retry 3 \
    "https://repo1.maven.org/maven2/com/google/zxing/core/${ZXING_CORE_VERSION}/core-${ZXING_CORE_VERSION}.jar" \
    -o "$zxing_tmp" || { rm -f "$zxing_tmp"; echo "cannot download ZXing core ${ZXING_CORE_VERSION}" >&2; exit 1; }
  if command -v shasum >/dev/null 2>&1; then
    printf '%s  %s\n' "$ZXING_CORE_SHA256" "$zxing_tmp" | shasum -a 256 -c --strict -
  else
    printf '%s  %s\n' "$ZXING_CORE_SHA256" "$zxing_tmp" | sha256sum -c --strict -
  fi || { rm -f "$zxing_tmp"; exit 1; }
  mv "$zxing_tmp" "$ZXING_CORE_JAR"
fi
if command -v shasum >/dev/null 2>&1; then
  printf '%s  %s\n' "$ZXING_CORE_SHA256" "$ZXING_CORE_JAR" | shasum -a 256 -c --strict - >/dev/null || {
    echo "ZXing core checksum mismatch: $ZXING_CORE_JAR" >&2; exit 1;
  }
else
  printf '%s  %s\n' "$ZXING_CORE_SHA256" "$ZXING_CORE_JAR" | sha256sum -c --strict - >/dev/null || {
    echo "ZXing core checksum mismatch: $ZXING_CORE_JAR" >&2; exit 1;
  }
fi
if [[ "$BUILD_AAB" == true ]]; then
  [[ -f "$BUNDLETOOL_JAR" ]] || { echo "missing bundletool jar at $BUNDLETOOL_JAR (set BUNDLETOOL_JAR)"; exit 1; }
  command -v "$JAVA_HOME/bin/java" >/dev/null || { echo "missing java at $JAVA_HOME/bin/java"; exit 1; }
fi

echo "==> 1/8 build shared NSH bundle + Rust Android JNI"
rm -rf "$OUT"
mkdir -p "$OUT/assets" "$OUT/assets/server" "$OUT/aar" "$OUT/aar-libbox" "$OUT/classes" "$OUT/dex" "$OUT/stage/lib/arm64-v8a"
(cd "$REPO_ROOT/app/ui" && "$NSH" build App.tsx --release --out "$OUT/assets/nsh")
cp -R "$REPO_ROOT/server/." "$OUT/assets/server/"
cp "$REPO_ROOT/app/shared/cloudflare_oauth_css_compat.js" "$OUT/assets/cloudflare_oauth_css_compat.js"
NDK_BIN=""
for candidate in "$NDK"/toolchains/llvm/prebuilt/*/bin; do
  if [[ -x "$candidate/aarch64-linux-android24-clang" ]]; then
    NDK_BIN="$candidate"
    break
  fi
done
[[ -n "$NDK_BIN" ]] || { echo "missing NDK clang under $NDK/toolchains/llvm/prebuilt"; exit 1; }
TOOLBIN="$OUT/toolchain-bin"
mkdir -p "$TOOLBIN"
ln -sf "$NDK_BIN/llvm-ranlib" "$TOOLBIN/aarch64-linux-android-ranlib"
ln -sf "$NDK_BIN/llvm-ar" "$TOOLBIN/aarch64-linux-android-ar"
export PATH="$TOOLBIN:$NDK_BIN:$PATH"
export CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$NDK_BIN/llvm-ar"
export RANLIB_aarch64_linux_android="$TOOLBIN/aarch64-linux-android-ranlib"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export ANDROID_NDK_HOME="$NDK"
export ANDROID_NDK_ROOT="$NDK"
(cd "$REPO_ROOT/core" && cargo build --release -p easynet-android-jni --target aarch64-linux-android)
CORE_SO="$REPO_ROOT/core/target/aarch64-linux-android/release/libeasynet_core.so"
[[ -f "$CORE_SO" ]] || { echo "missing $CORE_SO"; exit 1; }

echo "==> 2/8 extract NSH + libbox AARs"
(cd "$OUT/aar" && unzip -q -o "$AAR" classes.jar jni/arm64-v8a/libnsh.so)
(cd "$OUT/aar-libbox" && unzip -q -o "$LIBBOX_AAR" classes.jar jni/arm64-v8a/libbox.so)
NSH_CLASSES_JAR="$OUT/aar/classes.jar"
LIBBOX_CLASSES_JAR="$OUT/aar-libbox/classes.jar"

echo "==> 3/8 compile resources + link manifest + assets"
"$BUILD_TOOLS/aapt2" compile --dir "$ROOT/res" -o "$OUT/resources.zip"
MANIFEST="$OUT/AndroidManifest.xml"
if [[ "$RELEASE" == true ]]; then
  sed 's/android:debuggable="false"/android:debuggable="false"/' "$ROOT/AndroidManifest.xml" > "$MANIFEST"
  grep -q 'android:debuggable="false"' "$MANIFEST" || {
    echo "failed to keep android:debuggable disabled for release build" >&2
    exit 1
  }
else
  sed 's/android:debuggable="false"/android:debuggable="true"/' "$ROOT/AndroidManifest.xml" > "$MANIFEST"
  grep -q 'android:debuggable="true"' "$MANIFEST" || {
    echo "failed to enable android:debuggable for debug build" >&2
    exit 1
  }
fi
KOTLIN_SRC="$OUT/kt-src"
mkdir -p "$KOTLIN_SRC/com/easynet/app"
cp "$ROOT"/src/com/easynet/app/*.kt "$KOTLIN_SRC/com/easynet/app/"
if [[ "$RELEASE" == true ]]; then
  cat > "$KOTLIN_SRC/com/easynet/app/DebugHooks.kt" <<'KOTLIN'
package com.easynet.app

/** Release stub: no device-automation entry points are compiled into release builds. */
object DebugHooks {
    fun onCreated(activity: MainActivity) {}
}
KOTLIN
else
  cp "$ROOT"/src-debug/com/easynet/app/*.kt "$KOTLIN_SRC/com/easynet/app/"
fi
"$BUILD_TOOLS/aapt2" link \
  -o "$OUT/base.apk" \
  -I "$ANDROID_JAR" \
  -R "$OUT/resources.zip" \
  --auto-add-overlay \
  --manifest "$MANIFEST" \
  -A "$OUT/assets" \
  --min-sdk-version 26 \
  --target-sdk-version 36 \
  --version-code "$VERSION_CODE" \
  --version-name "$VERSION_NAME"

echo "==> 4/8 compile Kotlin host"
mapfile -t KOTLIN_SOURCES < <(find "$KOTLIN_SRC" -name '*.kt' -type f | sort)
"$KOTLINC" -jvm-target 17 -no-reflect \
  -classpath "$ANDROID_JAR:$NSH_CLASSES_JAR:$LIBBOX_CLASSES_JAR:$ZXING_CORE_JAR" \
  -d "$OUT/classes" \
  "${KOTLIN_SOURCES[@]}"

echo "==> 5/8 dex classes"
CLASS_FILES=()
while IFS= read -r class_file; do
  CLASS_FILES+=("$class_file")
done < <(find "$OUT/classes" -name '*.class')
"$BUILD_TOOLS/d8" --min-api 26 --lib "$ANDROID_JAR" \
  --output "$OUT/dex" \
  "${CLASS_FILES[@]}" \
  "$NSH_CLASSES_JAR" \
  "$LIBBOX_CLASSES_JAR" \
  "$ZXING_CORE_JAR" \
  "$KOTLIN_STDLIB"

echo "==> 6/8 package APK"
cp "$OUT/dex/classes.dex" "$OUT/stage/classes.dex"
cp "$OUT/aar/jni/arm64-v8a/libnsh.so" "$OUT/stage/lib/arm64-v8a/libnsh.so"
cp "$OUT/aar-libbox/jni/arm64-v8a/libbox.so" "$OUT/stage/lib/arm64-v8a/libbox.so"
cp "$CORE_SO" "$OUT/stage/lib/arm64-v8a/libeasynet_core.so"
cp "$OUT/base.apk" "$OUT/unsigned.apk"
(cd "$OUT/stage" && zip -q -0 -r "$OUT/unsigned.apk" classes.dex lib)
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

if [[ "$RELEASE" == true ]]; then
  echo "==> 7/8 sign release APK"
  export ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_PASSWORD
  "$BUILD_TOOLS/apksigner" sign \
    --ks "$ANDROID_KEYSTORE" \
    --ks-pass env:ANDROID_KEYSTORE_PASSWORD \
    --key-pass env:ANDROID_KEY_PASSWORD \
    --ks-key-alias "$ANDROID_KEY_ALIAS" \
    --out "$APK_OUT" "$OUT/aligned.apk"
else
  KEYSTORE="$HOME/.android/debug.keystore"
  if [[ ! -f "$KEYSTORE" ]]; then
    echo "==> creating debug keystore"
    mkdir -p "$HOME/.android"
    "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$KEYSTORE" \
      -storepass android -alias androiddebugkey -keypass android \
      -keyalg RSA -keysize 2048 -validity 10000 \
      -dname "CN=Android Debug,O=Android,C=US" >/dev/null
  fi

  echo "==> 7/8 sign debug APK"
  "$BUILD_TOOLS/apksigner" sign \
    --ks "$KEYSTORE" --ks-pass pass:android --key-pass pass:android \
    --ks-key-alias androiddebugkey \
    --out "$APK_OUT" "$OUT/aligned.apk"
fi

if [[ "$BUILD_AAB" == true ]]; then
  echo "==> 8/9 build signed Android App Bundle"
  "$BUILD_TOOLS/aapt2" link \
    --proto-format \
    -o "$OUT/proto.apk" \
    -I "$ANDROID_JAR" \
    -R "$OUT/resources.zip" \
    --auto-add-overlay \
    --manifest "$MANIFEST" \
    -A "$OUT/assets" \
    --min-sdk-version 26 \
    --target-sdk-version 36 \
    --version-code "$VERSION_CODE" \
    --version-name "$VERSION_NAME"
  rm -rf "$OUT/module" "$OUT/proto"
  mkdir -p "$OUT/module/manifest" "$OUT/module/dex" "$OUT/module/lib" "$OUT/proto"
  (cd "$OUT/proto" && unzip -q -o "$OUT/proto.apk")
  cp "$OUT/proto/AndroidManifest.xml" "$OUT/module/manifest/AndroidManifest.xml"
  cp "$OUT/proto/resources.pb" "$OUT/module/resources.pb"
  if [[ -d "$OUT/proto/res" ]]; then cp -R "$OUT/proto/res" "$OUT/module/res"; fi
  cp -R "$OUT/assets" "$OUT/module/assets"
  cp "$OUT/dex/classes.dex" "$OUT/module/dex/classes.dex"
  cp "$OUT/stage/lib/arm64-v8a/"*.so "$OUT/module/lib/"
  # bundletool expects native libraries under lib/<abi>/
  mkdir -p "$OUT/module/lib/arm64-v8a"
  mv "$OUT/module/lib/"*.so "$OUT/module/lib/arm64-v8a/"
  (cd "$OUT/module" && zip -q -r "$OUT/base.zip" .)
  "$JAVA_HOME/bin/java" -jar "$BUNDLETOOL_JAR" build-bundle \
    --modules="$OUT/base.zip" \
    --output="$OUT/unsigned.aab"
  "$JAVA_HOME/bin/jarsigner" -sigalg SHA256withRSA -digestalg SHA-256 \
    -keystore "$ANDROID_UPLOAD_KEYSTORE" \
    -storepass:env ANDROID_UPLOAD_STORE_PASSWORD \
    -signedjar "$AAB_OUT" "$OUT/unsigned.aab" easynet-upload
  "$JAVA_HOME/bin/jarsigner" -verify "$AAB_OUT"
  aab_cert=$("$JAVA_HOME/bin/keytool" -J-Duser.language=en -printcert -jarfile "$AAB_OUT" |
    awk '/SHA256:/ {gsub(/:/, "", $2); print tolower($2)}')
  [[ "$aab_cert" == "$UPLOAD_CERT_SHA256" ]] || { echo "unexpected AAB signer" >&2; exit 1; }
  echo "Verified Play upload certificate: $aab_cert"
  "$JAVA_HOME/bin/java" -jar "$BUNDLETOOL_JAR" validate --bundle="$AAB_OUT"
  bundle_id="$("$JAVA_HOME/bin/java" -jar "$BUNDLETOOL_JAR" dump manifest --bundle="$AAB_OUT" --xpath=/manifest/@package)"
  [[ "$bundle_id" == "$APP_ID" ]] || { echo "unexpected AAB package: $bundle_id" >&2; exit 1; }
  echo "built $AAB_OUT"
fi

echo "==> 9/9 verify APK"
"$BUILD_TOOLS/apksigner" verify --verbose --print-certs "$APK_OUT" | tee "$OUT/apk-signing.txt"
if [[ "$RELEASE" == true ]]; then
  apk_cert=$(awk '/^Signer #[0-9]+ certificate SHA-256 digest:/ {print $NF}' "$OUT/apk-signing.txt")
  [[ "$apk_cert" == "$APK_CERT_SHA256" ]] || { echo "unexpected release APK signer" >&2; exit 1; }
fi
"$BUILD_TOOLS/aapt2" dump badging "$APK_OUT" > "$OUT/badging.txt"
grep -Fq "package: name='$APP_ID'" "$OUT/badging.txt" || { echo "unexpected APK package" >&2; exit 1; }
if [[ "$RELEASE" == true ]]; then
  if grep -q '^application-debuggable' "$OUT/badging.txt"; then
    echo "release APK is still debuggable" >&2
    exit 1
  fi
  if unzip -p "$APK_OUT" classes.dex | strings | grep -Eq 'easynet_autotest|easynet_ssh_key_base64|easynet_ops_autotest|easynet_profile_autotest|easynet_subscription_url|EASYNET_AUTOTEST|EASYNET_SUB_AUTOTEST'; then
    echo "release APK contains debug device-automation hooks" >&2
    exit 1
  fi
fi

echo "built $APK_OUT"
