#!/bin/bash

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
source "$PROJECT_ROOT/scripts/core/logging.sh"
source "$PROJECT_ROOT/scripts/core/subscription.sh"
source "$PROJECT_ROOT/scripts/core/display.sh"

main() {
    local sub_url clash_url singbox_url installer_url json_mode=0
    case "${1:-}" in
        --json) json_mode=1 ;;
        "") ;;
        *)
            echo "usage: show_subscription.sh [--json]" >&2
            exit 2
            ;;
    esac

    if ! sub_url="$(easynet_subscription_url "sub")"; then
        if [ "$json_mode" = 1 ]; then
            echo "没有找到可公开访问的订阅域名；请先配置域名并部署 Edge Gateway" >&2
            exit 1
        fi
        log_warn "没有找到可公开访问的订阅域名。请先配置 EASYNET_DOMAIN 或 EASYNET_SUBSCRIPTION_DOMAIN 并部署 Edge Gateway。"
        exit 1
    fi
    clash_url="$(easynet_subscription_url "clash")"
    singbox_url="$(easynet_subscription_url "singbox")"
    installer_url="$(easynet_subscription_url "singbox-client.sh")"

    if [ "$json_mode" = 1 ]; then
        jq -n             --arg uri "$sub_url"             --arg clash "$clash_url"             --arg singbox "$singbox_url" \
            '{links: [
                {format: "uri", url: $uri},
                {format: "clash", url: $clash},
                {format: "singbox", url: $singbox}
            ]}'
        exit 0
    fi

    echo ""
    echo "========================================"
    echo "  EasyNet 订阅链接"
    echo "========================================"
    echo "【URI 订阅】适用于 Shadowrocket / v2rayN / v2rayNG："
    echo -e "${GREEN}${sub_url}${NC}"
    show_qrcode "$sub_url" "URI 订阅二维码"

    echo ""
    echo "【Clash/Mihomo 订阅】适用于 Clash Verge Rev / Mihomo："
    echo -e "${GREEN}${clash_url}${NC}"
    show_qrcode "$clash_url" "Clash/Mihomo 订阅二维码"
    echo ""
    echo "【sing-box 配置】适用于 Raspberry Pi / 卡片机 / 无界面 Linux："
    echo -e "${GREEN}${singbox_url}${NC}"
    show_qrcode "$singbox_url" "sing-box 配置二维码"
    echo ""
    echo "树莓派快速安装："
    echo "curl -fsSL \"${installer_url}\" -o easynet-singbox-client.sh"
    echo "sudo bash easynet-singbox-client.sh --config-url \"${singbox_url}\""
    echo "========================================"
}

main "$@"
