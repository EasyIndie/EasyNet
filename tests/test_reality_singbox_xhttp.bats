#!/usr/bin/env bats
# Reality over XHTTP must never reach the sing-box subscription.
#
# The Xray inbound listens on exactly ONE transport (xhttp OR tcp), and sing-box
# has no XHTTP transport. Earlier releases "downgraded" XHTTP nodes to
# `network: "tcp"` (an outbound that can never connect to an xhttp-only server)
# and leaked an `xmux` key that sing-box's strict decoder rejects. These tests
# pin the fix: TCP nodes render unchanged, XHTTP nodes are omitted with a
# warning, and the remaining sing-box subscription stays valid.

load test_helper

REALITY_TCP_JSON='{"schemaVersion":1,"module":"xray-reality","enabled":true,"protocol":"vless","port":8443,"client":{"uri":"vless://11111111-1111-1111-1111-111111111111@example.com:8443?encryption=none&security=reality&sni=example.com&fp=chrome&pbk=pk&sid=sid&type=tcp&flow=xtls-rprx-vision#EasyNet-Reality","clash":{"name":"EasyNet-Reality","type":"vless","server":"example.com","port":8443,"uuid":"11111111-1111-1111-1111-111111111111","network":"tcp","flow":"xtls-rprx-vision","servername":"example.com","client-fingerprint":"chrome","reality-opts":{"public-key":"pk","short-id":"sid"}}}}'

# XHTTP node exactly as export.sh writes it (no flow; xhttp-opts with xmux).
REALITY_XHTTP_JSON='{"schemaVersion":1,"module":"xray-reality","enabled":true,"protocol":"vless","port":8443,"client":{"uri":"vless://11111111-1111-1111-1111-111111111111@example.com:8443?encryption=none&security=reality&sni=example.com&fp=chrome&pbk=pk&sid=sid&type=xhttp&mode=stream-one#EasyNet-Reality","clash":{"name":"EasyNet-Reality","type":"vless","server":"example.com","port":8443,"uuid":"11111111-1111-1111-1111-111111111111","network":"xhttp","servername":"example.com","client-fingerprint":"chrome","reality-opts":{"public-key":"pk","short-id":"sid"},"xhttp-opts":{"mode":"stream-one","xmux":{"concurrency":4}}}}}'

setup() {
    PROJECT_ROOT="$(cd "$(dirname "${BATS_TEST_FILENAME}")/.." && pwd)"
    export PROJECT_ROOT
    RENDER_JQ="$PROJECT_ROOT/scripts/protocols/xray-reality/render_singbox.jq"
    export EASYNET_CLIENT_BIN_DIR="${EASYNET_CLIENT_BIN_DIR:-${HOME:-/root}/.cache/easynet/client-bin}"
}

write_meta() {
    printf '%s\n' "$2" > "$1"
}

# Mixed deployment: Reality(xhttp) + Shadowsocks + Hysteria2.
generate_mixed_subscription() {
    STATE_DIR="$BATS_TEST_TMPDIR/state"
    WEB_ROOT="$BATS_TEST_TMPDIR/web"
    mkdir -p "$STATE_DIR/exposure/edge" "$STATE_DIR/modules/xray-reality" \
        "$STATE_DIR/modules/shadowsocks" "$STATE_DIR/modules/hysteria2"
    echo "example.com" > "$STATE_DIR/exposure/edge/domain.txt"
    echo "https" > "$STATE_DIR/exposure/edge/scheme.txt"
    echo "443" > "$STATE_DIR/exposure/edge/port.txt"
    echo "/s/aaaa1111bbbb2222cccc3333dddd4444" > "$STATE_DIR/exposure/edge/subscription_path_prefix.txt"

    write_meta "$STATE_DIR/modules/xray-reality/metadata.json" "$REALITY_XHTTP_JSON"
    write_meta "$STATE_DIR/modules/shadowsocks/metadata.json" \
        '{"schemaVersion":1,"module":"shadowsocks","enabled":true,"protocol":"ss","port":8388,"client":{"uri":"ss://YWVzLTI1Ni1nY206cGFzc3dvcmQxMTExMTExMTEx@example.com:8388#EasyNet-SS","clash":{"name":"EasyNet-SS","type":"ss","server":"example.com","port":8388,"cipher":"aes-256-gcm","password":"password1111111111"}}}'
    write_meta "$STATE_DIR/modules/hysteria2/metadata.json" \
        '{"schemaVersion":1,"module":"hysteria2","enabled":true,"protocol":"hysteria2","port":443,"client":{"uri":"hysteria2://password1111111111@example.com:443/?sni=example.com#EasyNet-Hysteria2","clash":{"name":"EasyNet-Hysteria2","type":"hysteria2","server":"example.com","port":443,"password":"password1111111111","sni":"example.com","obfs":"salamander","obfs-password":"obfspass","up":"100 Mbps","down":"100 Mbps"}}}'

    run env EASYNET_STATE_DIR="$STATE_DIR" EASYNET_WEB_ROOT="$WEB_ROOT" \
        bash "$PROJECT_ROOT/scripts/generate_subscription.sh"
}

@test "Reality TCP node renders sing-box outbound with TCP and UDP" {
    local meta="$BATS_TEST_TMPDIR/tcp.json"
    write_meta "$meta" "$REALITY_TCP_JSON"
    run jq -cS -f "$RENDER_JQ" "$meta"
    [ "$status" -eq 0 ]
    local expected
    expected=$(jq -cS -n '{
        type: "vless", tag: "EasyNet-Reality", server: "example.com", server_port: 8443,
        uuid: "11111111-1111-1111-1111-111111111111", flow: "xtls-rprx-vision", network: ["tcp", "udp"],
        tls: { enabled: true, server_name: "example.com",
               utls: { enabled: true, fingerprint: "chrome" },
               reality: { enabled: true, public_key: "pk", short_id: "sid" } } }')
    [ "$output" = "$expected" ]
}

@test "Reality TCP node without metadata network still allows TCP and UDP in sing-box" {
    local meta="$BATS_TEST_TMPDIR/tcp-nonet.json"
    write_meta "$meta" "$(jq -c 'del(.client.clash.network)' <<< "$REALITY_TCP_JSON")"
    run jq -r -f "$RENDER_JQ" "$meta"
    [ "$status" -eq 0 ]
    [ "$(jq -c '.network' <<< "$output")" = '["tcp","udp"]' ]
}

@test "Reality XHTTP node (with xmux) renders nothing for sing-box" {
    local meta="$BATS_TEST_TMPDIR/xhttp.json"
    write_meta "$meta" "$REALITY_XHTTP_JSON"
    run jq -c -f "$RENDER_JQ" "$meta"
    [ "$status" -eq 0 ]
    [ -z "$output" ]
}

@test "Reality XHTTP node (without xmux) renders nothing for sing-box" {
    local meta="$BATS_TEST_TMPDIR/xhttp-noxmux.json"
    write_meta "$meta" "$(jq -c 'del(.client.clash["xhttp-opts"].xmux)' <<< "$REALITY_XHTTP_JSON")"
    run jq -c -f "$RENDER_JQ" "$meta"
    [ "$status" -eq 0 ]
    [ -z "$output" ]
}

@test "sing-box renderer never emits an xmux key nor downgrades xhttp to tcp" {
    ! grep -q 'xmux' "$RENDER_JQ"
    local meta out
    for fixture in "$REALITY_TCP_JSON" "$REALITY_XHTTP_JSON"; do
        meta="$BATS_TEST_TMPDIR/any.json"
        write_meta "$meta" "$fixture"
        out=$(jq -c -f "$RENDER_JQ" "$meta")
        [[ "$out" != *xmux* ]]
    done
}

@test "mixed subscription: XHTTP Reality omitted from sing-box with a warning" {
    generate_mixed_subscription
    [ "$status" -eq 0 ]
    [[ "$output" == *"sing-box 订阅已省略节点 EasyNet-Reality"* ]]
    [[ "$output" == *"XHTTP"* ]]

    local sb="$WEB_ROOT/singbox"
    jq -e . "$sb" >/dev/null
    ! jq -e '.outbounds[] | select(.type == "vless")' "$sb" >/dev/null
    ! jq -e '.. | objects | select(has("xmux"))' "$sb" >/dev/null
    # selector / urltest must not reference the omitted node
    [ "$(jq -c '.outbounds[] | select(.tag == "Proxy") | .outbounds' "$sb")" = '["Auto","DIRECT","EasyNet-Hysteria2"]' ]
    [ "$(jq -c '.outbounds[] | select(.tag == "Auto") | .outbounds' "$sb")" = '["EasyNet-Hysteria2"]' ]
    ! jq -e '.outbounds[] | select(.type == "shadowsocks")' "$sb" >/dev/null
    jq -e '.outbounds[] | select(.type == "hysteria2")' "$sb" >/dev/null
}

@test "mixed subscription: XHTTP Reality stays in URI and Clash outputs" {
    generate_mixed_subscription
    [ "$status" -eq 0 ]
    grep -q 'name: "EasyNet-Reality"' "$WEB_ROOT/clash"
    grep -q 'network: "xhttp"' "$WEB_ROOT/clash"
    local uris
    uris=$(base64 -d < "$WEB_ROOT/sub" 2>/dev/null || base64 -D < "$WEB_ROOT/sub")
    [[ "$uris" == *"type=xhttp"* ]]
}

# bats test_tags=client
@test "mixed XHTTP subscription is accepted by real sing-box (when available)" {
    if ! bash "$PROJECT_ROOT/scripts/client_check.sh" require singbox >/dev/null 2>&1; then
        if [ "${EASYNET_REQUIRE_CLIENT_CHECK:-}" = "1" ]; then
            echo "# EASYNET_REQUIRE_CLIENT_CHECK=1 但 singbox 不可用" >&3
            return 1
        fi
        skip "本机无 sing-box 二进制（可运行 scripts/client_check.sh fetch singbox 准备）"
    fi
    generate_mixed_subscription
    run bash "$PROJECT_ROOT/scripts/client_check.sh" check-singbox "$WEB_ROOT/singbox"
    [ "$status" -eq 0 ]
}
