#!/bin/sh
# Unified EasyNet release upgrade with preflight, per-component verification,
# snapshot/rollback and explicit rollback retry.
#
# Environment (set by server/easynet or the Rust controller):
#   EASYNET_UPGRADE_PROJECT       install dir (default /opt/easynet)
#   EASYNET_UPGRADE_BACKUP_ROOT   snapshot root (default /root/.easynet/upgrade-rollback)
#   EASYNET_UPGRADE_TAG           release tag or latest
#   EASYNET_UPGRADE_SHA256        optional pinned tarball SHA-256
#   EASYNET_UPGRADE_ROLLBACK      snapshot directory for retry-rollback mode
#   EASYNET_UPGRADE_SYSTEM_ROOT   test hook for managed system paths (default /)

set -eu
cd /
trap '' PIPE 2>/dev/null || true

project="${EASYNET_UPGRADE_PROJECT:-/opt/easynet}"
backup_root="${EASYNET_UPGRADE_BACKUP_ROOT:-/root/.easynet/upgrade-rollback}"
tag="${EASYNET_UPGRADE_TAG:-latest}"
want_sha="${EASYNET_UPGRADE_SHA256:-}"
rollback_only="${EASYNET_UPGRADE_ROLLBACK:-}"
system_root="${EASYNET_UPGRADE_SYSTEM_ROOT:-}"
[ -n "$system_root" ] && system_root="${system_root%/}"

SYS_PATHS='usr/local/bin/xray usr/local/bin/hysteria usr/local/etc/xray etc/hysteria etc/systemd/system/xray.service etc/systemd/system/xray.service.d etc/systemd/system/hysteria-server.service etc/systemd/system/hysteria-server.service.d var/lib/easynet/modules'

backup=""
tmp_dir=""
install_pid=""
snapshot_ready=0
finished=0

err() { printf '%s\n' "$*" >&2 || true; }
say() { printf '%s\n' "$*" || true; }

abs_path() {
    if [ -n "$system_root" ]; then
        printf '%s/%s' "$system_root" "$1"
    else
        printf '/%s' "$1"
    fi
}

safe_rm() {
    case "${1:-}" in
        ''|/|/bin|/boot|/dev|/etc|/home|/lib|/lib64|/opt|/proc|/root|/run|/sbin|/srv|/sys|/tmp|/usr|/var)
            return 1 ;;
    esac
    return 0
}

sha_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        return 1
    fi
}

system_paths_enabled() {
    [ -n "$system_root" ] || [ "$(id -u)" = "0" ]
}

enabled_modules() {
    meta_root="$(abs_path 'var/lib/easynet/modules')"
    for module in xray-reality hysteria2; do
        meta="$meta_root/$module/metadata.json"
        [ -f "$meta" ] || continue
        if command -v jq >/dev/null 2>&1; then
            if jq -e '.enabled == true' "$meta" >/dev/null 2>&1; then
                printf '%s\n' "$module"
            fi
        elif grep -q '"enabled"[[:space:]]*:[[:space:]]*true' "$meta"; then
            printf '%s\n' "$module"
        fi
    done
}

validate_current_configs() {
    modules="$(enabled_modules 2>/dev/null || true)"
    for module in $modules; do
        case "$module" in
            xray-reality)
                conf="$(abs_path 'usr/local/etc/xray/config.json')"
                bin="$(abs_path 'usr/local/bin/xray')"
                [ -s "$conf" ] || { failed_reason="config_missing:$module"; return 1; }
                [ -x "$bin" ] || { failed_reason="binary_missing:$module"; return 1; }
                if ! "$bin" run -test -config "$conf" >/dev/null 2>&1; then
                    failed_reason="config_invalid:$module"
                    return 1
                fi
                ;;
            hysteria2)
                conf="$(abs_path 'etc/hysteria/config.yaml')"
                [ -s "$conf" ] || { failed_reason="config_missing:$module"; return 1; }
                cert="$(awk -F': *' '/^[[:space:]]+cert:/{print $2; exit}' "$conf")"
                key="$(awk -F': *' '/^[[:space:]]+key:/{print $2; exit}' "$conf")"
                if [ -z "$cert" ] || [ -z "$key" ] || [ ! -r "$cert" ] || [ ! -r "$key" ]; then
                    failed_reason="config_invalid:$module"
                    return 1
                fi
                if command -v openssl >/dev/null 2>&1 && ! openssl x509 -in "$cert" -noout >/dev/null 2>&1; then
                    failed_reason="config_invalid:$module"
                    return 1
                fi
                ;;
        esac
    done
    return 0
}

copy_system_paths() {
    snap="$1"
    mkdir -p "$snap/system"
    : > "$snap/paths"
    system_paths_enabled || return 0
    for logical in $SYS_PATHS; do
        src="$(abs_path "$logical")"
        if [ -e "$src" ] || [ -L "$src" ]; then
            mkdir -p "$snap/system/$(dirname "$logical")" || return 1
            cp -a "$src" "$snap/system/$logical" || return 1
            printf '%s\n' "$logical" >> "$snap/paths" || return 1
        fi
    done
    return 0
}

restore_system_paths() {
    snap="$1"
    system_paths_enabled || return 0
    for logical in $SYS_PATHS; do
        dst="$(abs_path "$logical")"
        if [ -e "$dst" ] || [ -L "$dst" ]; then
            rm -rf "$dst" || return 1
        fi
        src="$snap/system/$logical"
        if [ -e "$src" ] || [ -L "$src" ]; then
            mkdir -p "$(dirname "$dst")" || return 1
            cp -a "$src" "$dst" || return 1
        fi
    done
    return 0
}

stop_install() {
    if [ -n "$install_pid" ] && kill -0 "$install_pid" 2>/dev/null; then
        kill -TERM -- "-$install_pid" 2>/dev/null || kill -TERM "$install_pid" 2>/dev/null || true
        tries=0
        while kill -0 "$install_pid" 2>/dev/null && [ "$tries" -lt 20 ]; do
            sleep 0.1
            tries=$((tries + 1))
        done
        kill -KILL -- "-$install_pid" 2>/dev/null || kill -KILL "$install_pid" 2>/dev/null || true
    fi
    install_pid=""
}

verify_services() {
    for unit in xray.service hysteria-server.service nginx.service fail2ban.service; do
        if [ "$(systemctl show -p LoadState --value "$unit" 2>/dev/null || true)" = "loaded" ] &&
           [ "$(systemctl is-active "$unit" 2>/dev/null || true)" != "active" ]; then
            return 1
        fi
    done
    return 0
}

do_rollback() {
    reason="$1"
    manual="${2:-0}"
    trap '' HUP INT TERM PIPE 2>/dev/null || true
    if [ "$finished" = 1 ]; then
        return 0
    fi
    finished=1
    stop_install
    if [ "$manual" = 1 ]; then
        say "继续回滚到升级前快照 ..."
    else
        err "升级失败（${reason}），回滚到升级前快照 ..."
    fi
    rollback_ok=1
    restore_stage="${project}.restore.$$"
    rm -rf "$restore_stage" 2>/dev/null || true
    if ! { cp -a "$backup/project" "$restore_stage" && safe_rm "$project" && rm -rf "$project" && mv "$restore_stage" "$project"; }; then
        rm -rf "$restore_stage" 2>/dev/null || true
        rollback_ok=0
    fi
    if ! restore_system_paths "$backup"; then
        rollback_ok=0
    fi
    if [ "$rollback_ok" = 1 ]; then
        if [ -f "$project/scripts/easynet" ]; then
            bash "$project/scripts/easynet" restart all >/dev/null 2>&1 || rollback_ok=0
        fi
    fi
    if [ "$rollback_ok" = 1 ] && ! verify_services; then
        rollback_ok=0
    fi
    if [ "$rollback_ok" = 1 ]; then
        after="$(cat "$project/VERSION" 2>/dev/null | tr -d '\r\n' || true)"
        say "已回滚: ${after:-unknown}"
        rm -rf "$backup" || true
        backup=""
        return 0
    fi
    if [ -n "$backup" ]; then
        err "自动回滚失败，升级前快照保留在: $backup"
        err "重试回滚: easynet upgrade --rollback $backup"
    fi
    return 1
}

on_exit() {
    status=$?
    trap '' HUP INT TERM 2>/dev/null || true
    if [ "$status" -ne 0 ] && [ "$finished" = 0 ]; then
        stop_install
        if [ "$snapshot_ready" = 1 ]; then
            do_rollback interrupted 0 || true
        elif [ -n "$backup" ]; then
            rm -rf "$backup" || true
            backup=""
        fi
        finished=1
    fi
    if [ -n "$tmp_dir" ]; then
        rm -rf "$tmp_dir"
        tmp_dir=""
    fi
}

trap on_exit EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [ -n "$rollback_only" ]; then
    [ -d "$rollback_only/project" ] || { err "无效的升级快照: $rollback_only"; exit 1; }
    backup="$rollback_only"
    if do_rollback manual_retry 1; then
        trap - EXIT HUP INT TERM
        exit 0
    fi
    trap - EXIT HUP INT TERM
    exit 1
fi

failed_reason=""
case "$tag" in
    latest) ;;
    *)
        if [ "${#tag}" -gt 64 ] || ! printf '%s' "$tag" | grep -Eq '^v?[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)*$'; then
            err "无效的发布版本标签: $tag"
            exit 1
        fi
        ;;
esac
if [ -n "$want_sha" ]; then
    if [ "${#want_sha}" -ne 64 ] || ! printf '%s' "$want_sha" | grep -Eq '^[0-9a-fA-F]{64}$'; then
        err "无效的发布包 SHA-256"
        exit 1
    fi
fi
if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
    err "缺少 SHA-256 校验工具"
    exit 1
fi
[ -f "$project/scripts/install.sh" ] || { err "找不到安装器: $project/scripts/install.sh"; exit 1; }
if ! bash -n "$project/scripts/install.sh" >/dev/null 2>&1; then
    err "安装器语法校验失败"
    exit 1
fi
if ! validate_current_configs; then
    err "升级前配置校验失败: $failed_reason"
    exit 1
fi
failed_reason=""

before="$(cat "$project/VERSION" 2>/dev/null | tr -d '\r\n' || true)"
if [ -f "$project/.env" ]; then
    env_before="$(sha_file "$project/.env")" || { err "无法校验 .env"; exit 1; }
else
    env_before=""
fi

if ! mkdir -p "$backup_root"; then
    err "无法创建升级回滚目录: $backup_root"
    exit 1
fi
backup="$backup_root/$(date +%Y%m%d-%H%M%S)-$$"
umask 077
if ! mkdir -p "$backup/project"; then
    err "无法创建升级快照"
    exit 1
fi
if ! cp -a "$project/." "$backup/project/"; then
    rm -rf "$backup" || true
    backup=""
    err "无法创建升级快照，拒绝升级"
    exit 1
fi
if [ -n "$env_before" ] && [ "$(sha_file "$backup/project/.env" 2>/dev/null || true)" != "$env_before" ]; then
    rm -rf "$backup" || true
    backup=""
    err "升级快照校验失败"
    exit 1
fi
if ! copy_system_paths "$backup"; then
    rm -rf "$backup" || true
    backup=""
    err "无法备份协议二进制或配置"
    exit 1
fi
: > "$backup/ready"
chmod 600 "$backup/ready" 2>/dev/null || true
snapshot_ready=1
say "升级前快照已校验: $backup"

tmp_dir="$(mktemp -d)"
cp "$project/scripts/install.sh" "$tmp_dir/install.sh"
export EASYNET_PROJECT_DIR="$project"
export EASYNET_INSTALL_DIR="$project"
if command -v setsid >/dev/null 2>&1; then
    if [ -n "$want_sha" ]; then
        EASYNET_VERSION="$tag" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false EASYNET_TARBALL_SHA256="$want_sha" setsid bash "$tmp_dir/install.sh" &
    else
        EASYNET_VERSION="$tag" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false setsid bash "$tmp_dir/install.sh" &
    fi
else
    if [ -n "$want_sha" ]; then
        EASYNET_VERSION="$tag" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false EASYNET_TARBALL_SHA256="$want_sha" bash "$tmp_dir/install.sh" &
    else
        EASYNET_VERSION="$tag" EASYNET_INSTALL_ONLY=true EASYNET_SKIP_SHA256=false bash "$tmp_dir/install.sh" &
    fi
fi
install_pid=$!
if ! wait "$install_pid"; then
    failed_reason="install"
fi
install_pid=""
rm -rf "$tmp_dir"
tmp_dir=""

if [ -z "$failed_reason" ]; then
    after="$(cat "$project/VERSION" 2>/dev/null | tr -d '\r\n' || true)"
    expected="$tag"
    if [ "$tag" = "latest" ]; then
        expected="$after"
    fi
    if [ -z "$after" ] || [ "$after" != "$expected" ]; then
        failed_reason="version_mismatch"
    fi
fi
if [ -z "$failed_reason" ] && [ -n "$env_before" ] && [ ! -f "$project/.env" ]; then
    failed_reason="env_missing"
elif [ -z "$failed_reason" ] && [ -n "$env_before" ] && [ -f "$project/.env" ]; then
    env_after="$(sha_file "$project/.env" 2>/dev/null || true)"
    if [ "$env_after" != "$env_before" ]; then
        failed_reason="env_changed"
    fi
fi
if [ -z "$failed_reason" ] && [ -f "$project/scripts/easynet" ]; then
    if ! bash -n "$project/scripts/easynet" >/dev/null 2>&1; then
        failed_reason="scripts_invalid"
    fi
fi

if [ -z "$failed_reason" ]; then
    modules="$(enabled_modules 2>/dev/null || true)"
    if [ -z "$modules" ]; then
        if [ -f "$project/scripts/easynet" ]; then
            bash "$project/scripts/easynet" restart all >/dev/null 2>&1 || failed_reason="restart_failed"
        fi
    else
        for module in $modules; do
            if ! bash "$project/scripts/easynet" protocol "$module" install; then
                failed_reason="protocol_install_failed:$module"
                break
            fi
            if ! bash "$project/scripts/easynet" protocol "$module" restart; then
                failed_reason="restart_failed:$module"
                break
            fi
            if ! bash "$project/scripts/easynet" protocol "$module" validate >/dev/null; then
                failed_reason="config_invalid:$module"
                break
            fi
            if ! bash "$project/scripts/easynet" protocol "$module" health; then
                failed_reason="health_failed:$module"
                break
            fi
            bash "$project/scripts/easynet" protocol "$module" status || true
        done
    fi
fi
if [ -z "$failed_reason" ] && ! verify_services; then
    failed_reason="service_inactive"
fi

if [ -n "$failed_reason" ]; then
    do_rollback "$failed_reason" 0 || true
    finished=1
    trap - EXIT HUP INT TERM
    if [ -n "$backup" ]; then
        exit 1
    fi
    exit 1
fi

finished=1
trap '' HUP INT TERM PIPE 2>/dev/null || true
rm -rf "$backup" || true
backup=""
trap - EXIT HUP INT TERM
after="$(cat "$project/VERSION" 2>/dev/null | tr -d '\r\n' || true)"
say "升级完成: ${after:-unknown}（${before:-unknown} → ${after:-unknown}，服务与协议实测通过，配置保持一致）"
