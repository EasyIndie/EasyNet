#!/bin/bash
# Unified lifecycle hooks for Xray+Reality. Only protocol-specific work lives here.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
# shellcheck source=deploy.sh
source "$SCRIPT_DIR/deploy.sh"

binary_path() {
    printf '%s\n' "${XRAY_BIN:-/usr/local/bin/xray}"
}

config_path() {
    printf '%s\n' "${XRAY_DIR:-/usr/local/etc/xray}/config.json"
}

case "${1:-}" in
    binary) binary_path ;;
    config) config_path ;;
    install) install_xray ;;
    configure) configure_reality; ensure_short_id ;;
    show) show_config ;;
    start) create_systemd_service ;;
    stop) systemctl stop xray ;;
    validate)
        file="$(config_path)"
        [ -s "$file" ] || { echo "缺少 Xray 配置: $file" >&2; exit 1; }
        jq -e '
            (.inbounds | type == "array" and length > 0) and
            (.inbounds[0].port | type == "number" and . >= 1 and . <= 65535) and
            (.inbounds[0].protocol == "vless") and
            (.inbounds[0].streamSettings.security == "reality") and
            (.inbounds[0].settings.clients[0].id | type == "string" and length > 0)
        ' "$file" >/dev/null
        bin="$(binary_path)"
        if [ -x "$bin" ]; then
            "$bin" run -test -config "$file" >/dev/null
        else
            echo "缺少 Xray 可执行文件，仅完成结构校验: $bin" >&2
        fi
        ;;
    version)
        bin="${2:-$(binary_path)}"
        [ -x "$bin" ] || exit 1
        "$bin" version 2>/dev/null | awk 'NR==1 {print $2}' | sed 's/^v//'
        ;;
    *)
        echo "未知 Xray lifecycle 命令: ${1:-}" >&2
        exit 2
        ;;
esac
