#!/bin/bash
# Real handshake/forwarding probe for Xray+Reality using the installed server binary as a local client.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
XRAY_DIR="${XRAY_DIR:-/usr/local/etc/xray}"
XRAY_BIN="${XRAY_BIN:-/usr/local/bin/xray}"
XRAY_SERVICE="${XRAY_SERVICE:-xray.service}"
PROBE_URL="${EASYNET_HEALTH_PROBE_URL:-https://www.gstatic.com/generate_204}"

if ! systemctl is-active --quiet "$XRAY_SERVICE" 2>/dev/null; then
    echo "health=xray-reality service=inactive config=unknown handshake=unknown forward=unknown"
    exit 1
fi
if ! bash "$SCRIPT_DIR/lifecycle.sh" validate >/dev/null 2>&1; then
    echo "health=xray-reality service=active config=invalid handshake=failed forward=failed"
    exit 1
fi

config="$XRAY_DIR/config.json"
public_key_file="$XRAY_DIR/public.key"
if [ ! -x "$XRAY_BIN" ] || [ ! -s "$public_key_file" ]; then
    echo "health=xray-reality service=active config=ok handshake=failed forward=failed"
    exit 1
fi

port="$(jq -r '.inbounds[0].port // empty' "$config")"
uuid="$(jq -r '.inbounds[0].settings.clients[0].id // empty' "$config")"
flow="$(jq -r '.inbounds[0].settings.clients[0].flow // empty' "$config")"
network="$(jq -r '.inbounds[0].streamSettings.network // "tcp"' "$config")"
sni="$(jq -r '.inbounds[0].streamSettings.realitySettings.serverNames[0] // empty' "$config")"
sid="$(jq -r '.inbounds[0].streamSettings.realitySettings.shortIds[0] // empty' "$config")"
fp="$(jq -r '.inbounds[0].streamSettings.realitySettings.fingerprint // "chrome"' "$config")"
xhttp_mode="$(jq -r '.inbounds[0].streamSettings.xhttpSettings.mode // "auto"' "$config")"
public_key="$(cat "$public_key_file")"

if [ -z "$port" ] || [ -z "$uuid" ] || [ -z "$sni" ] || [ -z "$public_key" ]; then
    echo "health=xray-reality service=active config=invalid handshake=failed forward=failed"
    exit 1
fi

tmp="$(mktemp -d)"
chmod 700 "$tmp"
socks_port=$((30000 + ($$ % 20000)))
client_pid=""
# shellcheck disable=SC2329  # invoked by trap
cleanup() {
    if [ -n "$client_pid" ]; then
        kill "$client_pid" 2>/dev/null || true
        wait "$client_pid" 2>/dev/null || true
    fi
    rm -rf "$tmp"
}
trap cleanup EXIT HUP INT TERM

jq -n \
    --argjson socks "$socks_port" \
    --argjson port "$port" \
    --arg uuid "$uuid" \
    --arg flow "$flow" \
    --arg network "$network" \
    --arg sni "$sni" \
    --arg sid "$sid" \
    --arg fp "$fp" \
    --arg public_key "$public_key" \
    --arg xhttp_mode "$xhttp_mode" \
    '{
        log: { loglevel: "error" },
        inbounds: [{
            listen: "127.0.0.1",
            port: $socks,
            protocol: "socks",
            settings: { udp: true }
        }],
        outbounds: [{
            protocol: "vless",
            settings: {
                vnext: [{
                    address: "127.0.0.1",
                    port: $port,
                    users: [({ id: $uuid, encryption: "none" } + (if $flow != "" then { flow: $flow } else {} end))]
                }]
            },
            streamSettings: ({
                network: $network,
                security: "reality",
                realitySettings: {
                    serverName: $sni,
                    fingerprint: $fp,
                    publicKey: $public_key,
                    shortId: $sid,
                    spiderX: "/"
                }
            } + (if $network == "xhttp" then { xhttpSettings: { mode: $xhttp_mode } } else {} end))
        }]
    }' > "$tmp/client.json"
chmod 600 "$tmp/client.json"

"$XRAY_BIN" run -c "$tmp/client.json" > "$tmp/client.log" 2>&1 &
client_pid=$!

ok=0
code=""
tries=0
while [ "$tries" -lt 20 ]; do
    if ! kill -0 "$client_pid" 2>/dev/null; then
        break
    fi
    code="$(curl -sS --max-time 5 -o /dev/null -w '%{http_code}' --socks5-hostname "127.0.0.1:$socks_port" "$PROBE_URL" 2>/dev/null || true)"
    case "$code" in
        200|204) ok=1; break ;;
    esac
    sleep 0.25
    tries=$((tries + 1))
done

if [ "$ok" = 1 ]; then
    echo "health=xray-reality service=active config=ok handshake=ok forward=ok probe_http=$code"
    exit 0
fi
echo "health=xray-reality service=active config=ok handshake=failed forward=failed"
exit 1
