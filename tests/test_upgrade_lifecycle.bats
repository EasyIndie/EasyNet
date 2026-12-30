#!/usr/bin/env bats
# Verification and rollback coverage for the unified upgrade flow (#31).

load test_helper

setup() {
    REPO_ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
    ROOT="$BATS_TEST_TMPDIR/upgrade"
    mkdir -p "$ROOT/project/scripts" "$ROOT/backups" "$ROOT/bin" \
        "$ROOT/sys/usr/local/bin" "$ROOT/sys/usr/local/etc/xray" \
        "$ROOT/sys/var/lib/easynet/modules/xray-reality"
    cp -R "$REPO_ROOT/server/core" "$ROOT/project/scripts/core"
    printf '1.0.0\n' > "$ROOT/project/VERSION"
    printf 'SECRET=do-not-print\n' > "$ROOT/project/.env"
    chmod 600 "$ROOT/project/.env"
    printf 'old-config\n' > "$ROOT/sys/usr/local/etc/xray/config.json"
    cat > "$ROOT/sys/usr/local/bin/xray" <<'SCRIPT'
#!/bin/bash
if [ "${1:-}" = "run" ] && [ "${2:-}" = "-test" ]; then
    [ "${EASYNET_FAKE_PREFLIGHT_INVALID:-0}" = "1" ] && exit 1
    exit 0
fi
exit 0
SCRIPT
    chmod +x "$ROOT/sys/usr/local/bin/xray"
    printf '{"schemaVersion":1,"module":"xray-reality","enabled":true}\n' \
        > "$ROOT/sys/var/lib/easynet/modules/xray-reality/metadata.json"

    cat > "$ROOT/bin/systemctl" <<'SCRIPT'
#!/bin/bash
if [ "${1:-}" = "show" ]; then
    echo "loaded"
    exit 0
fi
if [ "${1:-}" = "is-active" ]; then
    [ "${EASYNET_FAKE_SERVICE_INACTIVE:-0}" = "1" ] && { echo "inactive"; exit 3; }
    echo "active"
    exit 0
fi
exit 0
SCRIPT
    chmod +x "$ROOT/bin/systemctl"

    cat > "$ROOT/project/scripts/install.sh" <<'SCRIPT'
#!/bin/bash
set -euo pipefail
printf 'install %s\n' "$EASYNET_VERSION" >> "${UPGRADE_MARKER:?}"
if [ "${EASYNET_FAKE_INSTALL_FAIL:-0}" = "1" ]; then
    printf 'partial\n' > "$EASYNET_PROJECT_DIR/VERSION"
    exit 1
fi
printf '%s\n' "$EASYNET_VERSION" > "$EASYNET_PROJECT_DIR/VERSION"
printf 'new-config\n' > "$EASYNET_UPGRADE_SYSTEM_ROOT/usr/local/etc/xray/config.json"
printf 'new-binary\n' > "$EASYNET_UPGRADE_SYSTEM_ROOT/usr/local/bin/xray"
chmod +x "$EASYNET_UPGRADE_SYSTEM_ROOT/usr/local/bin/xray"
SCRIPT
    chmod +x "$ROOT/project/scripts/install.sh"

    cat > "$ROOT/project/scripts/easynet" <<'SCRIPT'
#!/bin/bash
set -euo pipefail
if [ "${1:-}" = "restart" ]; then
    printf '%s\n' "$*" >> "${UPGRADE_MARKER:?}"
    exit 0
fi
if [ "${1:-}" = "protocol" ]; then
    printf '%s\n' "$*" >> "${UPGRADE_MARKER:?}"
    module="${2:-}"
    action="${3:-}"
    case "$action" in
        health)
            if [ "${EASYNET_FAKE_HEALTH_FAIL:-0}" = "1" ]; then
                echo "health=$module service=active config=ok handshake=failed forward=failed"
                exit 1
            fi
            echo "health=$module service=active config=ok handshake=ok forward=ok probe_http=204"
            ;;
        validate)
            if [ "${EASYNET_FAKE_VALIDATE_FAIL:-0}" = "1" ]; then
                echo "config invalid" >&2
                exit 1
            fi
            ;;
        status)
            echo "module=$module pin=26.12.22 installed=26.12.22 running=26.12.22 config=ok services=xray.service:active capabilities=tcp reality"
            ;;
    esac
    exit 0
fi
exit 0
SCRIPT
    chmod +x "$ROOT/project/scripts/easynet"

    export PATH="$ROOT/bin:$PATH"
    export EASYNET_PROJECT_DIR="$ROOT/project"
    export EASYNET_UPGRADE_BACKUP_ROOT="$ROOT/backups"
    export EASYNET_UPGRADE_SYSTEM_ROOT="$ROOT/sys"
    export UPGRADE_MARKER="$ROOT/marker.log"
    RUNNER="$REPO_ROOT/server/easynet"
}

@test "upgrade preflight rejects invalid current config before modifying anything" {
    export EASYNET_FAKE_PREFLIGHT_INVALID=1
    run bash "$RUNNER" upgrade 1.2.3
    [ "$status" -ne 0 ]
    [[ "$output" == *"config_invalid:xray-reality"* ]]
    [ "$(cat "$ROOT/project/VERSION")" = "1.0.0" ]
    [ ! -e "$UPGRADE_MARKER" ]
    [ -z "$(find "$ROOT/backups" -mindepth 1 -print -quit)" ]
}

@test "upgrade updates and verifies each protocol separately without printing secrets" {
    run bash "$RUNNER" upgrade 1.2.3
    [ "$status" -eq 0 ]
    [[ "$output" == *"升级完成: 1.2.3"* ]]
    [[ "$output" == *"health=xray-reality"* ]]
    [[ "$output" == *"handshake=ok"* ]]
    [[ "$output" == *"forward=ok"* ]]
    [[ "$output" != *"SECRET=do-not-print"* ]]
    [ "$(cat "$ROOT/project/VERSION")" = "1.2.3" ]
    [ "$(cat "$ROOT/sys/usr/local/etc/xray/config.json")" = "new-config" ]
    grep -q '^protocol xray-reality install$' "$UPGRADE_MARKER"
    grep -q '^protocol xray-reality restart$' "$UPGRADE_MARKER"
    grep -q '^protocol xray-reality validate$' "$UPGRADE_MARKER"
    grep -q '^protocol xray-reality health$' "$UPGRADE_MARKER"
    grep -q '^protocol xray-reality status$' "$UPGRADE_MARKER"
    [ -z "$(find "$ROOT/backups" -mindepth 1 -print -quit)" ]
}

@test "active services with failed handshake roll back project, binaries and config" {
    export EASYNET_FAKE_HEALTH_FAIL=1
    run bash "$RUNNER" upgrade 1.2.3
    [ "$status" -ne 0 ]
    [[ "$output" == *"回滚"* ]]
    [[ "$output" == *"health_failed:xray-reality"* ]]
    [[ "$output" != *"SECRET=do-not-print"* ]]
    [ "$(cat "$ROOT/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$ROOT/project/.env")" = "SECRET=do-not-print" ]
    [ "$(cat "$ROOT/sys/usr/local/etc/xray/config.json")" = "old-config" ]
    [ "$(cat "$ROOT/sys/usr/local/bin/xray" | head -1)" = '#!/bin/bash' ]
    grep -q '^restart all$' "$UPGRADE_MARKER"
    [ -z "$(find "$ROOT/backups" -mindepth 1 -print -quit)" ]
}

@test "install failure and corrupted protocol config both roll back and clean snapshots" {
    export EASYNET_FAKE_INSTALL_FAIL=1
    run bash "$RUNNER" upgrade 1.2.3
    [ "$status" -ne 0 ]
    [[ "$output" == *"install"* ]]
    [ "$(cat "$ROOT/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$ROOT/sys/usr/local/etc/xray/config.json")" = "old-config" ]
    [ -z "$(find "$ROOT/backups" -mindepth 1 -print -quit)" ]

    unset EASYNET_FAKE_INSTALL_FAIL
    export EASYNET_FAKE_VALIDATE_FAIL=1
    run bash "$RUNNER" upgrade 1.2.3
    [ "$status" -ne 0 ]
    [[ "$output" == *"config_invalid:xray-reality"* ]]
    [ "$(cat "$ROOT/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$ROOT/sys/usr/local/etc/xray/config.json")" = "old-config" ]
    [ -z "$(find "$ROOT/backups" -mindepth 1 -print -quit)" ]
}

@test "versions and protocol commands expose script, installed and running versions" {
    run bash "$REPO_ROOT/server/easynet" versions
    [ "$status" -eq 0 ]
    [[ "$output" == *"scripts="* ]]
    [[ "$output" == *"module=xray-reality"* ]]
    [[ "$output" == *"module=hysteria2"* ]]
    grep -q 'protocol_valid_name' "$REPO_ROOT/server/core/protocol.sh"
}
