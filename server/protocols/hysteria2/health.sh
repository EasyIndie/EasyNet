#!/bin/bash
# Real handshake/forwarding probe for Hysteria2 using the installed binary as a local client.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
HYSTERIA2_CONFIG_FILE="${HYSTERIA2_CONFIG_FILE:-${HYSTERIA2_CONFIG_DIR:-/etc/hysteria}/config.yaml}"
HYSTERIA2_ENV_FILE="${HYSTERIA2_ENV_FILE:-$(dirname "${HYSTERIA2_CONFIG_FILE:-}")/easynet.env}"
HYSTERIA2_BIN="${HYSTERIA2_BIN:-/usr/local/bin/hysteria}"
HYSTERIA2_SERVICE="${HYSTERIA2_SERVICE:-hysteria-server.service}"
PROBE_URL="${EASYNET_HEALTH_PROBE_URL:-https://www.gstatic.com/generate_204}"

if ! systemctl is-active --quiet "${HYSTERIA2_SERVICE:-}" 2>/dev/null; then
    echo "health=hysteria2 service=inactive config=unknown handshake=unknown forward=unknown"
    exit 1
fi
if ! bash "$SCRIPT_DIR/lifecycle.sh" validate >/dev/null 2>&1; then
    echo "health=hysteria2 service=active config=invalid handshake=failed forward=failed"
    exit 1
fi
if [ ! -x "${HYSTERIA2_BIN:-}" ] || [ ! -r "${HYSTERIA2_ENV_FILE:-}" ]; then
    echo "health=hysteria2 service=active config=ok handshake=failed forward=failed"
    exit 1
fi

# shellcheck disable=SC1090
. "${HYSTERIA2_ENV_FILE:-}"
domain="${HYSTERIA2_SNI:-${HYSTERIA2_DOMAIN:-}}"
port="${HYSTERIA2_PORT:-443}"
password="${HYSTERIA2_PASSWORD:-}"
obfs_password="${HYSTERIA2_OBFS_PASSWORD:-}"
cert="$(awk -F': *' '/^[[:space:]]+cert:/{print $2; exit}' "${HYSTERIA2_CONFIG_FILE:-}")"
if [ -z "$domain" ] || [ -z "$password" ] || [ -z "$obfs_password" ] || [ -z "$cert" ] || [ ! -r "$cert" ]; then
    echo "health=hysteria2 service=active config=invalid handshake=failed forward=failed"
    exit 1
fi

sq() {
    printf "'%s'" "$(printf '%s' "$1" | sed "s/'/''/g")"
}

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

cat > "$tmp/client.yaml" <<YAML
server: 127.0.0.1:${port}
auth: $(sq "$password")
tls:
  sni: $(sq "$domain")
  insecure: false
  ca: $(sq "$cert")
obfs:
  type: salamander
  salamander:
    password: $(sq "$obfs_password")
socks5:
  listen: 127.0.0.1:${socks_port}
YAML
chmod 600 "$tmp/client.yaml"

"${HYSTERIA2_BIN:-}" client -c "$tmp/client.yaml" > "$tmp/client.log" 2>&1 &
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
    echo "health=hysteria2 service=active config=ok handshake=ok forward=ok probe_http=$code"
    exit 0
fi
echo "health=hysteria2 service=active config=ok handshake=failed forward=failed"
exit 1
