#!/usr/bin/env bats

load test_helper

setup() {
    DIR="$(cd "$(dirname "${BATS_TEST_FILENAME}")" && pwd)"
    PROJECT_ROOT="$(cd "$DIR/.." && pwd)"
    TMP_DIR=$(mktemp -d)
    export EASYNET_STATE_DIR="$TMP_DIR/state"
    source "$PROJECT_ROOT/scripts/core/cron.sh"

    mkdir -p "$EASYNET_STATE_DIR/modules/example-a" "$EASYNET_STATE_DIR/modules/example-b"
    cat > "$EASYNET_STATE_DIR/modules/example-a/metadata.json" <<'JSON'
{"schemaVersion":1,"module":"example-a","enabled":true,"protocol":"vless","port":8443,"client":{"uri":"vless://example","clash":{}},"systemd":{"services":["xray","xray"]}}
JSON
    cat > "$EASYNET_STATE_DIR/modules/example-b/metadata.json" <<'JSON'
{"schemaVersion":1,"module":"example-b","enabled":true,"protocol":"wireguard","port":51820,"client":{"uri":"wg://example","clash":{}},"systemd":{"services":["awg-quick@wg0"]}}
JSON
}

teardown() {
    rm -rf "$TMP_DIR"
}

@test "Cron service list includes xray" {
    run cron_restart_services
    echo "$output" | grep -qx "xray"
}

@test "Cron service list includes awg-quick@wg0" {
    run cron_restart_services
    echo "$output" | grep -qx "awg-quick@wg0"
}

@test "Cron service list de-duplicates repeated services" {
    run cron_restart_services
    [ "$(echo "$output" | grep -xc "xray")" = "1" ]
}

@test "Cron restart command is generated from metadata" {
    run cron_restart_command
    [ "$output" = "/usr/bin/systemctl restart xray awg-quick@wg0 2>/dev/null" ]
}

@test "Cron restart command excludes undeclared services" {
    run cron_restart_command
    echo "$output" | grep -qv "trojan-go"
}

@test "Cron restart install succeeds with no existing crontab under pipefail" {
    local bin="$TMP_DIR/bin"
    mkdir -p "$bin"
    cat > "$bin/crontab" <<'SH'
#!/usr/bin/env bash
if [ "${1:-}" = "-l" ]; then
    echo "no crontab for root" >&2
    exit 1
fi
if [ "${1:-}" = "-" ]; then
    cat > "$CRONTAB_CAPTURE"
    exit 0
fi
exit 2
SH
    chmod +x "$bin/crontab"
    CRONTAB_CAPTURE="$TMP_DIR/crontab.out" run bash -c "
        set -euo pipefail
        export PATH='$bin:$PATH'
        export EASYNET_STATE_DIR='$EASYNET_STATE_DIR'
        source '$PROJECT_ROOT/scripts/core/cron.sh'
        cron_install_restart_job
    "
    [ "$status" -eq 0 ]
    grep -q "0 4 \* \* \* /usr/bin/systemctl restart xray awg-quick@wg0 2>/dev/null # EASYNET_MANAGED_RESTART" "$TMP_DIR/crontab.out"
}

@test "Cron restart install preserves existing jobs and replaces managed job" {
    local bin="$TMP_DIR/bin"
    mkdir -p "$bin"
    cat > "$bin/crontab" <<'SH'
#!/usr/bin/env bash
if [ "${1:-}" = "-l" ]; then
    cat "$CRONTAB_SOURCE"
    exit 0
fi
if [ "${1:-}" = "-" ]; then
    cat > "$CRONTAB_CAPTURE"
    exit 0
fi
exit 2
SH
    chmod +x "$bin/crontab"
    printf '15 2 * * * /bin/true # keepme\n0 4 * * * /old # EASYNET_MANAGED_RESTART\n' > "$TMP_DIR/crontab.in"
    CRONTAB_SOURCE="$TMP_DIR/crontab.in" CRONTAB_CAPTURE="$TMP_DIR/crontab.out" run bash -c "
        set -euo pipefail
        export PATH='$bin:$PATH'
        export EASYNET_STATE_DIR='$EASYNET_STATE_DIR'
        source '$PROJECT_ROOT/scripts/core/cron.sh'
        cron_install_restart_job
    "
    [ "$status" -eq 0 ]
    grep -q "# keepme" "$TMP_DIR/crontab.out"
    [ "$(grep -c '^0 4 \* \* \* /usr/bin/systemctl restart' "$TMP_DIR/crontab.out")" = "1" ]
    ! grep -q "/old" "$TMP_DIR/crontab.out"
}
