#!/bin/bash

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
CORE_DIR="$(cd "$SCRIPT_DIR/../../core" &>/dev/null && pwd)"
source "$CORE_DIR/uninstall.sh"

MODULE_NAME="hysteria2"
HYSTERIA2_CONFIG_DIR="${HYSTERIA2_CONFIG_DIR:-/etc/hysteria}"
HYSTERIA2_SERVICE="${HYSTERIA2_SERVICE:-hysteria-server.service}"
HYSTERIA2_BIN="${HYSTERIA2_BIN:-/usr/local/bin/hysteria}"
UNIT_DIR="${EASYNET_SYSTEMD_UNIT_DIR:-/etc/systemd/system}"

main() {
    uninstall_services_for_module "$MODULE_NAME" "${HYSTERIA2_SERVICE:-}"
    uninstall_delete_firewall_rules "$MODULE_NAME"
    uninstall_remove_path "${HYSTERIA2_CONFIG_DIR:-}" "Hysteria2 配置目录"
    uninstall_remove_file "${HYSTERIA2_BIN:-}" "Hysteria2 可执行文件"
    uninstall_remove_file "$UNIT_DIR/${HYSTERIA2_SERVICE:-}" "Hysteria2 systemd unit"
    uninstall_remove_hardening_dropin "${HYSTERIA2_SERVICE:-}"
    # Legacy upstream-installer template unit (get.hy2.sh created this before we
    # started writing hysteria-server.service ourselves).
    uninstall_remove_file "$UNIT_DIR/hysteria-server@.service" "旧版 Hysteria2 模板单元"
    uninstall_remove_module_metadata "$MODULE_NAME"
    uninstall_refresh_runtime_state
    log_info "Hysteria2 卸载完成"
}

main "$@"
