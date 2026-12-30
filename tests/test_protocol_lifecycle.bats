#!/usr/bin/env bats
# Contract tests for the unified protocol lifecycle facade (#26).

load test_helper

setup() {
    ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
    TMP="$BATS_TEST_TMPDIR"
    mkdir -p "$TMP/bin" "$TMP/systemd" "$TMP/state" "$TMP/web" "$TMP/edge" "$TMP/xray" "$TMP/hysteria"
    printf '<html>ok</html>\n' > "$TMP/web/index.html"

    for cmd in systemctl crontab ufw; do
        cat > "$TMP/bin/$cmd" <<'SCRIPT'
#!/bin/bash
name="$(basename "$0")"
case "$name" in
  systemctl)
    if [ "${1:-}" = "show" ]; then
        case "${3:-}" in
          LoadState) echo loaded ;;
          MainPID) echo 0 ;;
        esac
        exit 0
    fi
    if [ "${1:-}" = "cat" ]; then
        echo "[Service]"
        case "${2:-}" in
          xray*) echo "User=root" ;;
          *) echo "User=${HYSTERIA2_SERVICE_USER:-hysteria}" ;;
        esac
        exit 0
    fi
    if [ "${1:-}" = "is-active" ]; then echo active; exit 0; fi
    printf '%s\n' "$*" >> "${SYSTEMCTL_LOG:-/dev/null}"
    exit 0
    ;;
  crontab)
    case "${1:-}" in
      -l) cat "${CRONTAB_FILE:-/dev/null}.tmp" 2>/dev/null || true ;;
      -) cat > "${CRONTAB_FILE:-/dev/null}.tmp" 2>/dev/null || true ;;
    esac
    exit 0
    ;;
  ufw) exit 0 ;;
esac
SCRIPT
        chmod +x "$TMP/bin/$cmd"
    done

    cat > "$TMP/bin/xray" <<'SCRIPT'
#!/bin/bash
case "${1:-}" in
  version) echo "Xray ${EASYNET_TEST_XRAY_VERSION:-26.12.22} (test)" ;;
  x25519) printf 'PrivateKey: test-private-key-value\nPublicKey: test-public-key-value\n' ;;
  run)
    if [ "${2:-}" = "-c" ]; then
      jq -e '.outbounds[0].settings.address == "127.0.0.1" and
             .outbounds[0].settings.id != null and
             .outbounds[0].settings.vnext == null' "${3:-}" >/dev/null
      sleep 30
      exit 0
    fi
    exit 0 ;;
  
  *) exit 0 ;;
esac
SCRIPT
    cat > "$TMP/bin/hysteria" <<'SCRIPT'
#!/bin/bash
if [ "${1:-}" = "version" ]; then
  printf 'banner\nVersion: v%s\n' "${EASYNET_TEST_HYSTERIA_VERSION:-2.14.1}"
fi
if [ "${1:-}" = "client" ]; then sleep 30; fi
exit 0
SCRIPT
    chmod +x "$TMP/bin/xray" "$TMP/bin/hysteria"
    cat > "$TMP/bin/curl" <<'SCRIPT'
#!/bin/bash
if [ "${EASYNET_TEST_CURL_FAIL:-0}" = "1" ]; then
  printf '000'
  exit 7
fi
printf '204'
exit 0
SCRIPT
    chmod +x "$TMP/bin/curl"

    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=example.com" \
        -keyout "$TMP/edge/private.key" -out "$TMP/edge/fullchain.crt" >/dev/null 2>&1

    export PATH="$TMP/bin:$PATH"
    export HOME="$TMP/home"
    mkdir -p "$HOME"
    export EASYNET_STATE_DIR="$TMP/state"
    export EASYNET_WEB_ROOT="$TMP/web"
    export EASYNET_SYSTEMD_UNIT_DIR="$TMP/systemd"
    export EASYNET_DOMAIN="example.com"
    export EASYNET_PUBLIC_IP="203.0.113.10"
    export EASYNET_FLAG="US"
    export SYSTEMCTL_LOG="$TMP/systemctl.log"
    export CRONTAB_FILE="$TMP/crontab"
    export FAKE_SERVICE_USER="$(id -un)"
    export XRAY_DIR="$TMP/xray"
    export XRAY_BIN="$TMP/bin/xray"
    export XRAY_SHARE_DIR="$TMP/xray-share"
    export EASYNET_REALITY_MODE="borrow"
    export EASYNET_REALITY_DEST="example.com:443"
    export EASYNET_REALITY_SERVER_NAME="example.com"
    export HYSTERIA2_CONFIG_DIR="$TMP/hysteria"
    export HYSTERIA2_CONFIG_FILE="$TMP/hysteria/config.yaml"
    export HYSTERIA2_ENV_FILE="$TMP/hysteria/easynet.env"
    export HYSTERIA2_BIN="$TMP/bin/hysteria"
    export HYSTERIA2_STATE_DIR="$TMP/hysteria-state"
    export HYSTERIA2_SERVICE_USER="$(id -un)"
    export HYSTERIA2_SERVICE_GROUP="$(id -gn)"
    export EASYNET_EDGE_CERT_DIR="$TMP/edge"
    export HYSTERIA2_CERT_DIR="$TMP/edge"
    export EASYNET_HYSTERIA2_CERT_FILE="$TMP/edge/fullchain.crt"
    export EASYNET_HYSTERIA2_KEY_FILE="$TMP/edge/private.key"
    export EASYNET_HYSTERIA2_MASQUERADE_DIR="$TMP/web"
    export EASYNET_HYSTERIA2_PORT_HOPPING=""
    export R_SCRIPT="$ROOT/server/core/protocol.sh"
}

lib() {
    bash -c "set -euo pipefail; source '$R_SCRIPT'; $1"
}

@test "unified lifecycle exposes pins, checksums and capabilities for retained modules" {
    run lib 'protocol_modules'
    [ "$status" -eq 0 ]
    [ "$(printf '%s\n' "$output" | xargs)" = "xray-reality hysteria2" ]

    run lib 'protocol_pin_version xray-reality'
    [ "$status" -eq 0 ]
    [ "$output" = "26.12.22" ]
    run lib 'protocol_pin_version hysteria2'
    [ "$status" -eq 0 ]
    [ "$output" = "2.14.1" ]

    for module in xray-reality hysteria2; do
        run lib "protocol_pin_checksum $module"
        [ "$status" -eq 0 ]
        [ "${#output}" -eq 64 ]
        run lib "protocol_capabilities $module"
        [ "$status" -eq 0 ]
        [ -n "$output" ]
    done
    echo "$output" | grep -q 'singbox'
}

@test "Xray lifecycle is idempotent, preserves credentials and uninstalls cleanly" {
    run lib 'protocol_install xray-reality'
    [ "$status" -eq 0 ]
    [ -x "$TMP/bin/xray" ]
    [ -f "$TMP/systemd/xray.service" ]

    run lib 'protocol_configure xray-reality'
    [ "$status" -eq 0 ]
    local first
    first="$(sha256sum "$XRAY_DIR/config.json" | awk '{print $1}')"

    run lib 'protocol_configure xray-reality'
    [ "$status" -eq 0 ]
    [ "$(sha256sum "$XRAY_DIR/config.json" | awk '{print $1}')" = "$first" ]

    run lib 'protocol_start xray-reality'
    [ "$status" -eq 0 ]
    run lib 'protocol_validate_config xray-reality'
    [ "$status" -eq 0 ]
    run lib 'protocol_export xray-reality'
    [ "$status" -eq 0 ]
    [ -f "$EASYNET_STATE_DIR/modules/xray-reality/metadata.json" ]
    local uuid
    uuid="$(jq -r '.client.clash.uuid' "$EASYNET_STATE_DIR/modules/xray-reality/metadata.json")"
    [ -n "$uuid" ]

    run lib 'protocol_health xray-reality'
    [ "$status" -eq 0 ]
    [[ "$output" == *"health=xray-reality"* ]]
    [[ "$output" == *"handshake=ok"* ]]
    [[ "$output" == *"forward=ok"* ]]

    run lib 'protocol_status xray-reality'
    [ "$status" -eq 0 ]
    [[ "$output" == *"module=xray-reality"* ]]
    [[ "$output" == *"pin=26.12.22"* ]]
    [[ "$output" == *"installed=26.12.22"* ]]
    [[ "$output" == *"config=ok"* ]]
    [[ "$output" == *"reality"* ]]

    run lib 'protocol_uninstall xray-reality'
    [ "$status" -eq 0 ]
    [ ! -e "$XRAY_DIR" ]
    [ ! -e "$TMP/bin/xray" ]
    [ ! -e "$TMP/systemd/xray.service" ]
    [ ! -e "$EASYNET_STATE_DIR/modules/xray-reality" ]
    run lib 'protocol_uninstall xray-reality'
    [ "$status" -eq 0 ]
}

@test "Hysteria2 lifecycle is idempotent, preserves secrets and uninstalls cleanly" {
    run lib 'protocol_install hysteria2'
    [ "$status" -eq 0 ]
    [ -x "$TMP/bin/hysteria" ]
    [ -f "$TMP/systemd/hysteria-server.service" ]

    run lib 'protocol_configure hysteria2'
    [ "$status" -eq 0 ]
    local first_config first_env
    first_config="$(sha256sum "$HYSTERIA2_CONFIG_FILE" | awk '{print $1}')"
    first_env="$(sha256sum "$HYSTERIA2_ENV_FILE" | awk '{print $1}')"

    run lib 'protocol_configure hysteria2'
    [ "$status" -eq 0 ]
    [ "$(sha256sum "$HYSTERIA2_CONFIG_FILE" | awk '{print $1}')" = "$first_config" ]
    [ "$(sha256sum "$HYSTERIA2_ENV_FILE" | awk '{print $1}')" = "$first_env" ]

    run lib 'protocol_start hysteria2'
    [ "$status" -eq 0 ]
    run lib 'protocol_validate_config hysteria2'
    [ "$status" -eq 0 ]
    run lib 'protocol_export hysteria2'
    [ "$status" -eq 0 ]
    [ -f "$EASYNET_STATE_DIR/modules/hysteria2/metadata.json" ]

    run lib 'protocol_health hysteria2'
    [ "$status" -eq 0 ]
    [[ "$output" == *"health=hysteria2"* ]]
    [[ "$output" == *"handshake=ok"* ]]
    [[ "$output" == *"forward=ok"* ]]

    run lib 'protocol_status hysteria2'
    [ "$status" -eq 0 ]
    [[ "$output" == *"module=hysteria2"* ]]
    [[ "$output" == *"pin=2.14.1"* ]]
    [[ "$output" == *"installed=2.14.1"* ]]
    [[ "$output" == *"config=ok"* ]]
    [[ "$output" == *"port-hopping"* ]]

    run lib 'protocol_uninstall hysteria2'
    [ "$status" -eq 0 ]
    [ ! -e "$HYSTERIA2_CONFIG_DIR" ]
    [ ! -e "$TMP/bin/hysteria" ]
    [ ! -e "$TMP/systemd/hysteria-server.service" ]
    [ ! -e "$EASYNET_STATE_DIR/modules/hysteria2" ]
    run lib 'protocol_uninstall hysteria2'
    [ "$status" -eq 0 ]
}

@test "protocol health fails when the real probe cannot connect" {
    run lib 'protocol_install xray-reality'
    [ "$status" -eq 0 ]
    run lib 'protocol_configure xray-reality'
    [ "$status" -eq 0 ]
    run lib 'protocol_start xray-reality'
    [ "$status" -eq 0 ]
    export EASYNET_TEST_CURL_FAIL=1
    run lib 'protocol_health xray-reality'
    [ "$status" -ne 0 ]
    [[ "$output" == *"handshake=failed"* ]]
    [[ "$output" == *"forward=failed"* ]]
}

@test "unknown and retired protocol names are rejected" {
    for name in wireguard shadowsocks "../xray-reality" ""; do
        run lib "protocol_status '$name'"
        [ "$status" -ne 0 ]
    done
}

@test "manifest validation requires unified lifecycle metadata" {
    run bash -c "source '$ROOT/server/core/discovery.sh'; discovery_load_manifest xray-reality; discovery_validate_manifest"
    [ "$status" -eq 0 ]
    run bash -c "source '$ROOT/server/core/discovery.sh'; discovery_load_manifest xray-reality; MODULE_BINARY=''; discovery_validate_manifest"
    [ "$status" -ne 0 ]
}
