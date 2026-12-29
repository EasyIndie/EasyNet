#!/usr/bin/env bats

load test_helper

setup() {
    REPO_ROOT="$(cd "$(dirname "$BATS_TEST_FILENAME")/.." && pwd)"
}

@test "upgrade snapshots files, verifies services and rolls back on config or version mismatch" {
    local root="$BATS_TEST_TMPDIR/upgrade"
    mkdir -p "$root/project/scripts" "$root/backups"
    cp -R "$REPO_ROOT/server/core" "$root/project/scripts/core"
    cat > "$root/project/scripts/easynet" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "restart" ]; then
    printf '%s\n' "$*" >> "${EASYNET_RESTART_MARKER:?}"
    exit 0
fi
SCRIPT
    # Use the real update helper body from server/easynet with a direct call to
    # cmd_upgrade so the test does not need systemd on macOS.
    local source="$root/project/scripts/easynet-upgrader"
    sed '/^main "\$@"$/d' "$REPO_ROOT/server/easynet" > "$source"
    cat >> "$source" <<'APPEND'
cmd_upgrade "$@"
APPEND
    printf '1.0.0\n' > "$root/project/VERSION"
    printf 'KEEP=1\n' > "$root/project/.env"
    chmod 600 "$root/project/.env"
    cat > "$root/project/scripts/install.sh" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "${EASYNET_VERSION:-unknown}" > "${EASYNET_PROJECT_DIR:?}/VERSION"
if [ "${EASYNET_FAKE_CHANGE_ENV:-0}" = "remove" ]; then
    rm -f "${EASYNET_PROJECT_DIR:?}/.env"
fi
if [ "${EASYNET_FAKE_CHANGE_ENV:-0}" = "1" ]; then
    printf 'KEEP=changed\n' > "${EASYNET_PROJECT_DIR:?}/.env"
fi
SCRIPT
    chmod 755 "$root/project/scripts/install.sh"
    mkdir -p "$root/bin"
    cat > "$root/bin/systemctl" <<'SCRIPT'
#!/usr/bin/env bash
if [ "${1:-}" = "show" ]; then echo "not-found"; exit 0; fi
if [ "${1:-}" = "is-active" ]; then echo "active"; exit 0; fi
exit 0
SCRIPT
    chmod 755 "$root/bin/systemctl"

    # Success path: version updated and services restarted.
    export PATH="$root/bin:$PATH"
    export EASYNET_PROJECT_DIR="$root/project"
    export EASYNET_UPGRADE_SYSTEM_ROOT="$root/system"
    export EASYNET_UPGRADE_BACKUP_ROOT="$root/backups"
    export EASYNET_RESTART_MARKER="$root/restart.log"
    run bash "$source" 1.2.3
    [ "$status" -eq 0 ]
    [[ "$output" == *"升级完成"* ]]
    [ "$(cat "$root/project/VERSION")" = "1.2.3" ]
    [ "$(cat "$root/project/.env")" = "KEEP=1" ]
    grep -q 'restart all' "$root/restart.log"
    [ -z "$(find "$root/backups" -mindepth 1 -print -quit)" ]

    # Rollback path: install changes .env -> verification fails -> snapshot restored.
    rm -f "$root/restart.log"
    printf 'KEEP=fresh\n' > "$root/project/.env"
    chmod 600 "$root/project/.env"
    export EASYNET_FAKE_CHANGE_ENV=1
    run bash "$source" 1.3.0
    [ "$status" -ne 0 ]
    [[ "$output" == *"回滚"* ]]
    [ "$(cat "$root/project/VERSION")" = "1.2.3" ]
    [ "$(cat "$root/project/.env")" = "KEEP=fresh" ]
    grep -q 'restart all' "$root/restart.log"
    export EASYNET_FAKE_CHANGE_ENV=remove
    run bash "$source" 1.3.1
    [ "$status" -ne 0 ]
    [[ "$output" == *"env_missing"* ]]
    [ "$(cat "$root/project/VERSION")" = "1.2.3" ]
    [ "$(cat "$root/project/.env")" = "KEEP=fresh" ]
}

@test "server traffic command prints parseable counters and redaction is wired through UI/CLI" {
    run bash "$REPO_ROOT/server/easynet" traffic
    [ "$status" -eq 0 ]
    [[ "$output" == *"interface="* ]]
    [[ "$output" == *"rx_bytes="* ]]
    [[ "$output" == *"tx_bytes="* ]]
    grep -q 'server.traffic' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'parse_shell_traffic' "$REPO_ROOT/core/src/operations.rs"
    grep -q 'server.traffic' "$REPO_ROOT/app/ui/nsh.json"
    grep -q 'loadServerTraffic' "$REPO_ROOT/app/ui/App.tsx"
    grep -q 'logs-export' "$REPO_ROOT/app/ui/App.tsx"
    grep -q 'redact_logs' "$REPO_ROOT/core/mobile-bridge/src/lib.rs"
    grep -q 'upgrade NAME --tag TAG --sha256 SHA' "$REPO_ROOT/core/src/bin/easynet-controller.rs"
    grep -q 'server.traffic' "$REPO_ROOT/app/android/src/com/easynet/app/MainActivity.kt"
    grep -q 'server.traffic' "$REPO_ROOT/app/ios/EasyNetHost/EmbedViewController.swift"
    grep -q 'server.traffic' "$REPO_ROOT/app/macos/host/src/main.rs"
}

@test "upgrade rolls back and removes snapshot when SSH disconnects mid-install" {
    local root="$BATS_TEST_TMPDIR/upgrade-signal"
    mkdir -p "$root/project/scripts" "$root/backups"
    cp -R "$REPO_ROOT/server/core" "$root/project/scripts/core"
    cat > "$root/project/scripts/easynet" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "restart" ]; then
    printf '%s\n' "$*" >> "${EASYNET_RESTART_MARKER:?}"
    exit 0
fi
SCRIPT
    local source="$root/project/scripts/easynet-upgrader"
    sed '/^main "\$@"$/d' "$REPO_ROOT/server/easynet" > "$source"
    cat >> "$source" <<'APPEND'
cmd_upgrade "$@"
APPEND
    printf '1.0.0\n' > "$root/project/VERSION"
    printf 'KEEP=1\n' > "$root/project/.env"
    chmod 600 "$root/project/.env"
    cat > "$root/project/scripts/install.sh" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${EASYNET_FAKE_HANG:-0}" = "1" ]; then
    printf 'partial\n' > "${EASYNET_PROJECT_DIR:?}/VERSION"
    printf 'KEEP=broken\n' > "${EASYNET_PROJECT_DIR:?}/.env"
    printf 'started\n' > "${EASYNET_HANG_MARKER:?}"
    exec sleep 30
fi
printf '%s\n' "${EASYNET_VERSION:-unknown}" > "${EASYNET_PROJECT_DIR:?}/VERSION"
SCRIPT
    chmod 755 "$root/project/scripts/install.sh"
    mkdir -p "$root/bin"
    cat > "$root/bin/systemctl" <<'SCRIPT'
#!/usr/bin/env bash
if [ "${1:-}" = "show" ]; then echo "not-found"; exit 0; fi
if [ "${1:-}" = "is-active" ]; then echo "active"; exit 0; fi
exit 0
SCRIPT
    chmod 755 "$root/bin/systemctl"

    export PATH="$root/bin:$PATH"
    export EASYNET_PROJECT_DIR="$root/project"
    export EASYNET_UPGRADE_SYSTEM_ROOT="$root/system"
    export EASYNET_UPGRADE_BACKUP_ROOT="$root/backups"
    export EASYNET_RESTART_MARKER="$root/restart.log"
    export EASYNET_HANG_MARKER="$root/hang.marker"
    EASYNET_FAKE_HANG=1 bash "$source" 1.2.3 >"$root/output.log" 2>&1 &
    local pid=$!
    for _ in $(seq 1 100); do
        [[ -f "$root/hang.marker" ]] && break
        sleep 0.05
    done
    [ -f "$root/hang.marker" ]
    [ "$(cat "$root/project/VERSION")" = "partial" ]
    kill -HUP "$pid"
    local rc=0
    wait "$pid" || rc=$?
    [ "$rc" -ne 0 ]
    grep -q '回滚' "$root/output.log"
    [ "$(cat "$root/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$root/project/.env")" = "KEEP=1" ]
    grep -q 'restart all' "$root/restart.log"
    [ -z "$(find "$root/backups" -mindepth 1 -print -quit)" ]
}

@test "failed rollback keeps the upgrade snapshot and reports its path" {
    local root="$BATS_TEST_TMPDIR/upgrade-retain"
    mkdir -p "$root/project/scripts" "$root/backups" "$root/bin"
    cp -R "$REPO_ROOT/server/core" "$root/project/scripts/core"
    cat > "$root/project/scripts/easynet" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "restart" ]; then
    printf '%s\n' "$*" >> "${EASYNET_RESTART_MARKER:?}"
    exit 0
fi
SCRIPT
    local source="$root/project/scripts/easynet-upgrader"
    sed '/^main "\$@"$/d' "$REPO_ROOT/server/easynet" > "$source"
    cat >> "$source" <<'APPEND'
cmd_upgrade "$@"
APPEND
    printf '1.0.0\n' > "$root/project/VERSION"
    printf 'KEEP=1\n' > "$root/project/.env"
    chmod 600 "$root/project/.env"
    cat > "$root/project/scripts/install.sh" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "${EASYNET_VERSION:-unknown}" > "${EASYNET_PROJECT_DIR:?}/VERSION"
printf 'KEEP=changed\n' > "${EASYNET_PROJECT_DIR:?}/.env"
SCRIPT
    chmod 755 "$root/project/scripts/install.sh"
    cat > "$root/bin/systemctl" <<'SCRIPT'
#!/usr/bin/env bash
if [ "${1:-}" = "show" ]; then echo "not-found"; exit 0; fi
if [ "${1:-}" = "is-active" ]; then echo "active"; exit 0; fi
exit 0
SCRIPT
    chmod 755 "$root/bin/systemctl"
    cat > "$root/bin/cp" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "-a" ] && [[ "${2:-}" == */backups/* ]]; then
    exit 1
fi
exec /bin/cp "$@"
SCRIPT
    chmod 755 "$root/bin/cp"

    export PATH="$root/bin:$PATH"
    export EASYNET_PROJECT_DIR="$root/project"
    export EASYNET_UPGRADE_SYSTEM_ROOT="$root/system"
    export EASYNET_UPGRADE_BACKUP_ROOT="$root/backups"
    export EASYNET_RESTART_MARKER="$root/restart.log"
    run bash "$source" 1.2.3
    [ "$status" -ne 0 ]
    [[ "$output" == *"自动回滚失败，升级前快照保留在:"* ]]
    local snapshots
    snapshots="$(find "$root/backups" -mindepth 1 -maxdepth 1 -type d)"
    [ "$(printf '%s\n' "$snapshots" | grep -c .)" -eq 1 ]
    [ "$(cat "$snapshots/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$snapshots/project/.env")" = "KEEP=1" ]
    [ "$(cat "$root/project/VERSION")" = "1.2.3" ]

    # Retry the retained snapshot once the filesystem problem is gone.
    rm -f "$root/bin/cp"
    run bash "$source" --rollback "$snapshots"
    [ "$status" -eq 0 ]
    [ "$(cat "$root/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$root/project/.env")" = "KEEP=1" ]
    [ ! -e "$snapshots" ]
}

@test "upgrade rolls back when the SSH output pipe closes" {
    local root="$BATS_TEST_TMPDIR/upgrade-closed-pipe"
    mkdir -p "$root/project/scripts" "$root/backups"
    cp -R "$REPO_ROOT/server/core" "$root/project/scripts/core"
    cat > "$root/project/scripts/easynet" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "restart" ]; then
    printf '%s\n' "$*" >> "${EASYNET_RESTART_MARKER:?}"
    exit 0
fi
SCRIPT
    local source="$root/project/scripts/easynet-upgrader"
    sed '/^main "\$@"$/d' "$REPO_ROOT/server/easynet" > "$source"
    cat >> "$source" <<'APPEND'
cmd_upgrade "$@"
APPEND
    printf '1.0.0\n' > "$root/project/VERSION"
    printf 'KEEP=1\n' > "$root/project/.env"
    chmod 600 "$root/project/.env"
    cat > "$root/project/scripts/install.sh" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "${EASYNET_VERSION:-unknown}" > "${EASYNET_PROJECT_DIR:?}/VERSION"
printf 'KEEP=changed\n' > "${EASYNET_PROJECT_DIR:?}/.env"
printf 'installing %s\n' "${EASYNET_VERSION:-unknown}"
SCRIPT
    chmod 755 "$root/project/scripts/install.sh"
    mkdir -p "$root/bin"
    cat > "$root/bin/systemctl" <<'SCRIPT'
#!/usr/bin/env bash
if [ "${1:-}" = "show" ]; then echo "not-found"; exit 0; fi
if [ "${1:-}" = "is-active" ]; then echo "active"; exit 0; fi
exit 0
SCRIPT
    chmod 755 "$root/bin/systemctl"

    export PATH="$root/bin:$PATH"
    export EASYNET_PROJECT_DIR="$root/project"
    export EASYNET_UPGRADE_SYSTEM_ROOT="$root/system"
    export EASYNET_UPGRADE_BACKUP_ROOT="$root/backups"
    export EASYNET_RESTART_MARKER="$root/restart.log"
    local rc=0
    bash -c 'bash "$1" 1.2.3 2>&1 | { IFS= read -r _ || true; }; exit "${PIPESTATUS[0]}"' _ "$source" || rc=$?
    [ "$rc" -ne 0 ]
    [ "$(cat "$root/project/VERSION")" = "1.0.0" ]
    [ "$(cat "$root/project/.env")" = "KEEP=1" ]
    grep -q 'restart all' "$root/restart.log"
    [ -z "$(find "$root/backups" -mindepth 1 -print -quit)" ]
}
