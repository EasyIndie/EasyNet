#!/bin/bash
# Unified protocol lifecycle facade.
#
# Protocol modules keep only their differences in deploy/uninstall/render scripts
# and a small lifecycle.sh hook. Pins, capabilities, version reporting, config
# validation, start/stop/status and uninstall dispatch are shared here.

PROTOCOL_CORE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
# shellcheck source=logging.sh
source "$PROTOCOL_CORE_DIR/logging.sh"
# shellcheck source=env.sh
source "$PROTOCOL_CORE_DIR/env.sh"
# shellcheck source=discovery.sh
source "$PROTOCOL_CORE_DIR/discovery.sh"
# shellcheck source=pins.sh
source "$PROTOCOL_CORE_DIR/pins.sh"

protocol_valid_name() {
    local module="${1:-}"
    [ -n "$module" ] || return 1
    case "$module" in
        */*|*..*|*[!a-z0-9-]*) return 1 ;;
    esac
    discovery_module_exists "$module"
}

protocol_modules() {
    discovery_list_modules_by_security
}

protocol_field() {
    local module="$1" field="$2"
    protocol_valid_name "$module" || return 1
    discovery_get_manifest_value "$module" "$field"
}

protocol_capabilities() {
    protocol_field "$1" MODULE_CAPABILITIES
}

protocol_pin_name() {
    protocol_field "$1" MODULE_PIN
}

protocol_services() {
    local module="$1"
    protocol_valid_name "$module" || return 1
    discovery_load_manifest "$module" || return 1
    printf '%s\n' "${MODULE_SYSTEMD_SERVICES[@]:-}" | sed '/^$/d'
}

protocol_config_dir() {
    protocol_field "$1" MODULE_CONFIG_DIR
}

protocol_lifecycle_script() {
    local module="$1"
    protocol_valid_name "$module" || return 1
    printf '%s/protocols/%s/lifecycle.sh\n' "$PROTOCOL_CORE_DIR/.." "$module"
}

protocol_hook() {
    local module="$1" action="$2"
    shift 2
    local hook
    hook="$(protocol_lifecycle_script "$module")" || return 1
    [ -x "$hook" ] || { echo "协议 $module 缺少 lifecycle.sh" >&2; return 1; }
    bash "$hook" "$action" "$@"
}

# Effective pinned version and SHA-256 for a module on the current architecture.
protocol_pin_version() {
    local component pin
    component="$(protocol_pin_name "$1")" || return 1
    [ -n "$component" ] || return 1
    pin="$(easynet_resolve_pin "$component")" || return 1
    printf '%s\n' "${pin%%|*}"
}

protocol_pin_checksum() {
    local component pin
    component="$(protocol_pin_name "$1")" || return 1
    [ -n "$component" ] || return 1
    pin="$(easynet_resolve_pin "$component")" || return 1
    printf '%s\n' "${pin#*|}"
}

protocol_binary_path() {
    protocol_hook "$1" binary 2>/dev/null || protocol_field "$1" MODULE_BINARY
}

protocol_config_path() {
    protocol_hook "$1" config 2>/dev/null || true
}

protocol_installed_version() {
    local module="$1" bin
    bin="$(protocol_binary_path "$module")" || return 0
    [ -n "$bin" ] && [ -x "$bin" ] || return 0
    protocol_hook "$module" version "$bin" 2>/dev/null || true
}

protocol_running_version() {
    local module="$1" service pid exe
    service="$(protocol_services "$module" | head -n 1)"
    [ -n "$service" ] || return 0
    pid="$(systemctl show -p MainPID --value "$service" 2>/dev/null || true)"
    [ -n "$pid" ] && [ "$pid" != "0" ] || return 0
    exe="$(readlink -f "/proc/$pid/exe" 2>/dev/null || true)"
    [ -n "$exe" ] || return 0
    protocol_hook "$module" version "$exe" 2>/dev/null || true
}

protocol_service_status() {
    local module="$1" service state
    while IFS= read -r service; do
        [ -n "$service" ] || continue
        state="$(systemctl is-active "$service" 2>/dev/null || true)"
        printf '%s:%s' "$service" "${state:--}"
    done < <(protocol_services "$module")
}

protocol_validate_config() {
    local module="$1" config
    config="$(protocol_config_path "$module")"
    [ -n "$config" ] && [ -s "$config" ] || { echo "missing" >&2; return 1; }
    protocol_hook "$module" validate
}

protocol_config_state() {
    local module="$1" config
    config="$(protocol_config_path "$module")"
    if [ -z "$config" ] || [ ! -e "$config" ]; then
        printf 'missing'
    elif protocol_validate_config "$module" >/dev/null 2>&1; then
        printf 'ok'
    else
        printf 'invalid'
    fi
}

protocol_status() {
    local module="$1" pin installed running config services caps
    protocol_valid_name "$module" || return 1
    pin="$(protocol_pin_version "$module" 2>/dev/null || true)"
    installed="$(protocol_installed_version "$module")"
    running="$(protocol_running_version "$module")"
    config="$(protocol_config_state "$module")"
    services="$(protocol_service_status "$module")"
    caps="$(protocol_capabilities "$module")"
    printf 'module=%s pin=%s installed=%s running=%s config=%s services=%s capabilities=%s\n' \
        "$module" "${pin:--}" "${installed:--}" "${running:--}" "$config" "${services:--}" "${caps:--}"
}

protocol_install() {
    protocol_valid_name "$1" || return 1
    log_info "安装协议运行时: $1"
    protocol_hook "$1" install
}

protocol_configure() {
    protocol_valid_name "$1" || return 1
    log_info "生成协议配置: $1"
    protocol_hook "$1" configure
}

protocol_start() {
    protocol_valid_name "$1" || return 1
    log_info "启动协议服务: $1"
    protocol_hook "$1" start
}

protocol_stop() {
    local module="$1" service
    protocol_valid_name "$module" || return 1
    while IFS= read -r service; do
        [ -n "$service" ] || continue
        systemctl stop "$service" 2>/dev/null || true
    done < <(protocol_services "$module")
}

protocol_restart() {
    local module="$1" service
    protocol_valid_name "$module" || return 1
    while IFS= read -r service; do
        [ -n "$service" ] || continue
        systemctl restart "$service"
    done < <(protocol_services "$module")
}

protocol_export() {
    local module="$1" script
    script="$(discovery_module_export_script "$module")" || return 1
    bash "$script"
}

protocol_deploy() {
    local module="$1"
    protocol_valid_name "$module" || return 1
    protocol_install "$module"
    protocol_configure "$module"
    protocol_start "$module"
    protocol_hook "$module" show || true
    protocol_export "$module"
}

protocol_uninstall() {
    local module="$1" script
    protocol_valid_name "$module" || return 1
    script="$(discovery_uninstall_entrypoint "$module")" || return 1
    bash "$script"
}

protocol_health() {
    local module="$1" script
    protocol_valid_name "$module" || return 1
    script="$PROTOCOL_CORE_DIR/../protocols/$module/health.sh"
    if [ -x "$script" ]; then
        bash "$script"
        return
    fi
    protocol_status "$module"
    protocol_validate_config "$module"
}
