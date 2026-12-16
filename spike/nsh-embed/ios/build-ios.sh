#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
EMBED_ROOT="$(cd "$ROOT/.." && pwd)"
NSH="${NSH:-/opt/homebrew/bin/nsh}"
XCODEGEN="${XCODEGEN:-/opt/homebrew/bin/xcodegen}"
DERIVED="${DERIVED_DATA:-$ROOT/build}"

[[ -d "$EMBED_ROOT/.vendor/ios/nsh-embed-ios/NativeShell.xcframework" ]] || {
  echo "missing NativeShell.xcframework under $EMBED_ROOT/.vendor/ios"
  exit 1
}

EASYNET_TEST_CONFIG="${EASYNET_TEST_CONFIG:-$HOME/easynet-acceptance-test/profiles/test-proxy/singbox}"

echo "==> build NSH bundle"
(cd "$EMBED_ROOT/app" && "$NSH" build App.tsx --release --out "$ROOT/nsh")
if [[ -f "$EASYNET_TEST_CONFIG" ]]; then
  echo "    using test profile config: $EASYNET_TEST_CONFIG"
  python3 - "$EASYNET_TEST_CONFIG" "$ROOT/nsh/easynet-config.json" <<'PYCFG'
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
  cat > "$ROOT/nsh/easynet-config.json" <<'JSON'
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

echo "==> generate Xcode project"
cd "$ROOT"
"$XCODEGEN" generate

echo "==> build for iOS Simulator"
xcodebuild -project EasyNetHost.xcodeproj -scheme EasyNetHost \
  -configuration Debug -sdk iphonesimulator \
  -destination "platform=iOS Simulator,name=iPhone 18 Pro" \
  -derivedDataPath "$DERIVED" build

echo "built $DERIVED/Build/Products/Debug-iphonesimulator/EasyNetHost.app"
