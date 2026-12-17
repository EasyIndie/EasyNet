#!/usr/bin/env bash
set -euo pipefail

# Builds the v0.3 EasyNet Android debug APK without Gradle:
# - shared NSH TSX UI from app/ui
# - Rust core JNI library (controller-rs/android-jni, arm64-v8a)
# - Kotlin host + existing NSH/libbox AARs
# Requires Android SDK (platform android-35, build-tools 36.0.0), NDK 28.1,
# JDK 17, rust target aarch64-linux-android, and the NSH/libbox/Kotlin vendor
# artifacts (defaults to the spike vendor directory or env overrides).

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
VENDOR="${EASYNET_ANDROID_VENDOR:-$REPO_ROOT/spike/nsh-embed/.vendor}"
AAR="${NSH_EMBED_AAR:-$VENDOR/android/nsh-embed-android/nsh.aar}"
LIBBOX_AAR="${LIBBOX_AAR:-$VENDOR/android/libbox.aar}"
KOTLINC="${KOTLINC:-$VENDOR/kotlin/kotlinc/bin/kotlinc}"
KOTLIN_STDLIB="${KOTLIN_STDLIB:-$VENDOR/kotlin/kotlinc/lib/kotlin-stdlib.jar}"
NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.1.13356709}"
BUILD_TOOLS="$ANDROID_HOME/build-tools/36.0.0"
ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
OUT="$ROOT/build"
APK_OUT="${APK_OUT:-$ROOT/EasyNetAndroid.apk}"

export JAVA_HOME
export PATH="$JAVA_HOME/bin:/opt/homebrew/bin:$PATH"

[[ -f "$ANDROID_JAR" ]] || { echo "missing $ANDROID_JAR"; exit 1; }
[[ -x "$BUILD_TOOLS/aapt2" ]] || { echo "missing build-tools 36.0.0"; exit 1; }
[[ -f "$AAR" ]] || { echo "missing $AAR"; exit 1; }
[[ -f "$LIBBOX_AAR" ]] || { echo "missing $LIBBOX_AAR"; exit 1; }
[[ -x "$KOTLINC" ]] || { echo "missing kotlinc at $KOTLINC"; exit 1; }
[[ -f "$KOTLIN_STDLIB" ]] || { echo "missing kotlin-stdlib at $KOTLIN_STDLIB"; exit 1; }

echo "==> 1/8 build shared NSH bundle + Rust Android JNI"
rm -rf "$OUT"
mkdir -p "$OUT/assets" "$OUT/assets/scripts" "$OUT/aar" "$OUT/aar-libbox" "$OUT/classes" "$OUT/dex" "$OUT/stage/lib/arm64-v8a"
(cd "$REPO_ROOT/app/ui" && "$NSH" build App.tsx --release --out "$OUT/assets/nsh")
cp -R "$REPO_ROOT/scripts/." "$OUT/assets/scripts/"
NDK_BIN="$NDK/toolchains/llvm/prebuilt/darwin-x86_64/bin"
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
(cd "$REPO_ROOT/controller-rs" && cargo build --release -p easynet-android-jni --target aarch64-linux-android)
CORE_SO="$REPO_ROOT/controller-rs/target/aarch64-linux-android/release/libeasynet_core.so"
[[ -f "$CORE_SO" ]] || { echo "missing $CORE_SO"; exit 1; }

echo "==> 2/8 extract NSH + libbox AARs"
(cd "$OUT/aar" && unzip -q -o "$AAR" classes.jar jni/arm64-v8a/libnsh.so)
(cd "$OUT/aar-libbox" && unzip -q -o "$LIBBOX_AAR" classes.jar jni/arm64-v8a/libbox.so)
NSH_CLASSES_JAR="$OUT/aar/classes.jar"
LIBBOX_CLASSES_JAR="$OUT/aar-libbox/classes.jar"

echo "==> 3/8 link manifest + assets"
"$BUILD_TOOLS/aapt2" link \
  -o "$OUT/base.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$ROOT/AndroidManifest.xml" \
  -A "$OUT/assets" \
  --min-sdk-version 26 \
  --target-sdk-version 35 \
  --version-code 1 \
  --version-name 0.3.0

echo "==> 4/8 compile Kotlin host"
"$KOTLINC" -jvm-target 17 -no-reflect \
  -classpath "$ANDROID_JAR:$NSH_CLASSES_JAR:$LIBBOX_CLASSES_JAR" \
  -d "$OUT/classes" \
  "$ROOT"/src/com/easynet/android/*.kt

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
  "$KOTLIN_STDLIB"

echo "==> 6/8 package APK"
cp "$OUT/dex/classes.dex" "$OUT/stage/classes.dex"
cp "$OUT/aar/jni/arm64-v8a/libnsh.so" "$OUT/stage/lib/arm64-v8a/libnsh.so"
cp "$OUT/aar-libbox/jni/arm64-v8a/libbox.so" "$OUT/stage/lib/arm64-v8a/libbox.so"
cp "$CORE_SO" "$OUT/stage/lib/arm64-v8a/libeasynet_core.so"
cp "$OUT/base.apk" "$OUT/unsigned.apk"
(cd "$OUT/stage" && zip -q -0 -r "$OUT/unsigned.apk" classes.dex lib)
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

KEYSTORE="$HOME/.android/debug.keystore"
if [[ ! -f "$KEYSTORE" ]]; then
  echo "==> creating debug keystore"
  "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$KEYSTORE" \
    -storepass android -alias androiddebugkey -keypass android \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Android Debug,O=Android,C=US" >/dev/null
fi

echo "==> 7/8 sign APK"
"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out "$APK_OUT" "$OUT/aligned.apk"

echo "built $APK_OUT"
