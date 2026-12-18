#!/usr/bin/env bash
set -euo pipefail

# Builds a minimal Kotlin host APK that embeds an NSH TSX bundle and declares a
# VpnService shell, using only Android SDK build tools (no Gradle).
#
# Requires: JDK 17, Android SDK (platforms;android-35, build-tools, NDK not needed
# for this host), NSH CLI on PATH, and the NSH embed AAR in ../.vendor.

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
AAR="${NSH_EMBED_AAR:-$EMBED_ROOT/.vendor/android/nsh-embed-android/nsh.aar}"
LIBBOX_AAR="${LIBBOX_AAR:-$EMBED_ROOT/.vendor/android/libbox.aar}"
KOTLINC="${KOTLINC:-$EMBED_ROOT/.vendor/kotlin/kotlinc/bin/kotlinc}"
EASYNET_TEST_CONFIG="${EASYNET_TEST_CONFIG:-$HOME/easynet-acceptance-test/profiles/test-proxy/singbox}"
BUILD_TOOLS="$ANDROID_HOME/build-tools/36.0.0"
ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
OUT="$ROOT/build"
APK_OUT="$ROOT/EasyNetHost.apk"

export JAVA_HOME
export PATH="$JAVA_HOME/bin:/opt/homebrew/bin:$PATH"

[[ -f "$ANDROID_JAR" ]] || { echo "missing $ANDROID_JAR"; exit 1; }
[[ -x "$BUILD_TOOLS/aapt2" ]] || { echo "missing build-tools 36.0.0"; exit 1; }
[[ -f "$AAR" ]] || { echo "missing $AAR"; exit 1; }
[[ -f "$LIBBOX_AAR" ]] || { echo "missing $LIBBOX_AAR (build sing-box libbox.aar)"; exit 1; }
[[ -x "$KOTLINC" ]] || { echo "missing kotlinc at $KOTLINC"; exit 1; }

echo "==> 1/7 build NSH bundle + Android libbox config"
rm -rf "$OUT"
mkdir -p "$OUT/assets" "$OUT/aar" "$OUT/aar-libbox" "$OUT/classes" "$OUT/dex" "$OUT/stage/lib/arm64-v8a"
(cd "$EMBED_ROOT/app" && "$NSH" build App.tsx --release --out "$OUT/assets/nsh")

if [[ -f "$EASYNET_TEST_CONFIG" ]]; then
  echo "    using test profile config: $EASYNET_TEST_CONFIG"
  python3 - "$EASYNET_TEST_CONFIG" "$OUT/assets/easynet-config.json" <<'PYCFG'
import json, sys
src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src))
d["inbounds"] = [{
    "type": "tun",
    "tag": "tun-in",
    "address": ["172.19.0.1/30"],
    "auto_route": True,
    "strict_route": True,
    "stack": "system",
    "mtu": 1500,
}]
route = d.get("route", {})
for rule in route.get("rules", []):
    if rule.get("inbound") == "mixed-in":
        rule["inbound"] = "tun-in"
route["auto_detect_interface"] = True
route["default_domain_resolver"] = "local"
d["route"] = route
d["dns"] = {
    "servers": [
        {"type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "Proxy"},
        {"type": "local", "tag": "local"},
    ],
    "final": "remote",
}
json.dump(d, open(dst, "w"), indent=2)
PYCFG
else
  echo "    WARN: no test config at $EASYNET_TEST_CONFIG; using tun+direct fallback"
  cat > "$OUT/assets/easynet-config.json" <<'JSON'
{
  "log": { "level": "info" },
  "inbounds": [
    { "type": "tun", "tag": "tun-in", "address": ["172.19.0.1/30"], "auto_route": true, "strict_route": true, "stack": "system", "mtu": 1500 }
  ],
  "outbounds": [{ "type": "direct", "tag": "DIRECT" }],
  "route": { "auto_detect_interface": true, "final": "DIRECT" }
}
JSON
fi

echo "==> 2/7 extract NSH + libbox AARs"
(cd "$OUT/aar" && unzip -q -o "$AAR" classes.jar jni/arm64-v8a/libnsh.so)
(cd "$OUT/aar-libbox" && unzip -q -o "$LIBBOX_AAR" classes.jar jni/arm64-v8a/libbox.so)
NSH_CLASSES_JAR="$OUT/aar/classes.jar"
LIBBOX_CLASSES_JAR="$OUT/aar-libbox/classes.jar"

echo "==> 3/7 link manifest + assets"
"$BUILD_TOOLS/aapt2" link \
  -o "$OUT/base.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$ROOT/AndroidManifest.xml" \
  -A "$OUT/assets" \
  --min-sdk-version 26 \
  --target-sdk-version 35 \
  --version-code 1 \
  --version-name 1.0

echo "==> 4/7 compile Kotlin host"
"$KOTLINC" -jvm-target 17 -no-reflect \
  -classpath "$ANDROID_JAR:$NSH_CLASSES_JAR:$LIBBOX_CLASSES_JAR" \
  -d "$OUT/classes" \
  "$ROOT"/src/com/example/easynet/host/*.kt

echo "==> 5/7 dex classes (host + NSH runtime + kotlin-stdlib)"
mapfile -t CLASS_FILES < <(find "$OUT/classes" -name '*.class')
"$BUILD_TOOLS/d8" --min-api 26 --lib "$ANDROID_JAR" \
  --output "$OUT/dex" \
  "${CLASS_FILES[@]}" \
  "$NSH_CLASSES_JAR" \
  "$LIBBOX_CLASSES_JAR" \
  "$EMBED_ROOT/.vendor/kotlin/kotlinc/lib/kotlin-stdlib.jar"

echo "==> 6/7 package APK"
cp "$OUT/base.apk" "$OUT/unsigned.apk"
cp "$OUT/dex/classes.dex" "$OUT/stage/classes.dex"
cp "$OUT/aar/jni/arm64-v8a/libnsh.so" "$OUT/stage/lib/arm64-v8a/libnsh.so"
cp "$OUT/aar-libbox/jni/arm64-v8a/libbox.so" "$OUT/stage/lib/arm64-v8a/libbox.so"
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

echo "==> 7/7 sign APK"
"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out "$APK_OUT" "$OUT/aligned.apk"

echo "built $APK_OUT"
