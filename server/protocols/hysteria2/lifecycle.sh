#!/bin/bash
# Unified lifecycle hooks for Hysteria2. Only protocol-specific work lives here.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
# shellcheck source=deploy.sh
source "$SCRIPT_DIR/deploy.sh"

binary_path() {
    printf '%s\n' "${HYSTERIA2_BIN:-/usr/local/bin/hysteria}"
}

config_path() {
    printf '%s\n' "${HYSTERIA2_CONFIG_FILE:-${HYSTERIA2_CONFIG_DIR:-/etc/hysteria}/config.yaml}"
}

case "${1:-}" in
    binary) binary_path ;;
    config) config_path ;;
    install) install_hysteria2 ;;
    configure) configure_hysteria2 ;;
    show) show_config ;;
    start) restart_hysteria2 ;;
    stop) systemctl stop "${HYSTERIA2_SERVICE:-hysteria-server.service}" ;;
    validate)
        file="$(config_path)"
        [ -s "$file" ] || { echo "缺少 Hysteria2 配置: $file" >&2; exit 1; }
        grep -qE '^listen:[[:space:]]*:[0-9]+' "$file"
        grep -qE '^tls:' "$file"
        grep -qE '^auth:' "$file"
        grep -qE '^obfs:' "$file"
        cert="$(awk -F': *' '/^[[:space:]]+cert:/{print $2; exit}' "$file")"
        key="$(awk -F': *' '/^[[:space:]]+key:/{print $2; exit}' "$file")"
        [ -n "$cert" ] && [ -r "$cert" ] || { echo "Hysteria2 证书不可读: ${cert:-未配置}" >&2; exit 1; }
        [ -n "$key" ] && [ -r "$key" ] || { echo "Hysteria2 私钥不可读: ${key:-未配置}" >&2; exit 1; }
        openssl x509 -in "$cert" -noout >/dev/null 2>&1
        ;;
    version)
        bin="${2:-$(binary_path)}"
        [ -x "$bin" ] || exit 1
        "$bin" version 2>/dev/null | grep -oE 'v[0-9]+\.[0-9]+\.[0-9]+' | awk 'NR==1' | sed 's/^v//'
        ;;
    *)
        echo "未知 Hysteria2 lifecycle 命令: ${1:-}" >&2
        exit 2
        ;;
esac
