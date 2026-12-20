#!/bin/bash

# EasyNet 订阅生成器
# - /sub: base64 编码的 URI 订阅，适用于 Shadowrocket / v2rayN / v2rayNG
# - /clash: Mihomo YAML 订阅，适用于 Clash Verge Rev / Mihomo
# - /singbox: sing-box JSON 配置，适用于低资源无界面客户端

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
source "$PROJECT_ROOT/scripts/core/logging.sh"
source "$PROJECT_ROOT/scripts/core/metadata.sh"
source "$PROJECT_ROOT/scripts/core/env.sh"
source "$PROJECT_ROOT/scripts/core/subscription.sh"
source "$PROJECT_ROOT/scripts/core/display.sh"
source "$PROJECT_ROOT/scripts/core/discovery.sh"
source "$PROJECT_ROOT/scripts/core/subscription_clash.sh"
source "$PROJECT_ROOT/scripts/core/client_binaries.sh"

WEB_ROOT="${EASYNET_WEB_ROOT:-/var/www/html}"
SUB_FILE="${WEB_ROOT}/sub"
CLASH_FILE="${WEB_ROOT}/clash"
SB_FILE="${WEB_ROOT}/singbox"
SB_CLIENT_INSTALLER_SOURCE="$PROJECT_ROOT/scripts/clients/install_singbox_client.sh"
SB_CLIENT_INSTALLER_FILE="${WEB_ROOT}/easynet-singbox-client.sh"

SUBSCRIPTION_TMP_DIR="$(mktemp -d /tmp/easynet-subscription.XXXXXX)"
cleanup_subscription_tmp() {
    rm -rf "$SUBSCRIPTION_TMP_DIR"
}
trap cleanup_subscription_tmp EXIT

LINKS_FILE_SAFE="$SUBSCRIPTION_TMP_DIR/links_safe.txt"
CLASH_PROXIES_SAFE="$SUBSCRIPTION_TMP_DIR/clash_proxies_safe.yaml"
CLASH_NAMES_SAFE="$SUBSCRIPTION_TMP_DIR/clash_names_safe.txt"
SB_OUTBOUNDS_SAFE="$SUBSCRIPTION_TMP_DIR/singbox_outbounds_safe.jsonl"
SB_ENDPOINTS_SAFE="$SUBSCRIPTION_TMP_DIR/singbox_endpoints_safe.jsonl"
SB_NAMES_SAFE="$SUBSCRIPTION_TMP_DIR/singbox_names_safe.txt"

for file in \
    "$LINKS_FILE_SAFE" \
    "$CLASH_PROXIES_SAFE" \
    "$CLASH_NAMES_SAFE" \
    "$SB_OUTBOUNDS_SAFE" \
    "$SB_ENDPOINTS_SAFE" \
    "$SB_NAMES_SAFE"; do
    : > "$file"
done

append_proxy_name() {
    local file="$1"
    local name="$2"
    printf '%s\n' "$name" >> "$file"
}

base64_no_wrap() {
    if base64 --help 2>&1 | grep -q -- "-w"; then
        base64 -w 0
    else
        base64 | tr -d '\n'
    fi
}

generate_singbox_config() {
    local output_file="$1"
    local outbounds_file="$2"
    local endpoints_file="$3"
    local names_file="$4"

    [ ! -s "$names_file" ] && return 0

    local rule_sets policy_rules http_clients default_http_client
    rule_sets="$(easynet_singbox_rule_sets_json)"
    policy_rules="$(easynet_singbox_policy_rules_json)"
    http_clients="$(easynet_singbox_http_clients_json)"
    default_http_client="$(easynet_singbox_rules_http_client_tag)"
    [ -n "$rule_sets" ] || rule_sets="[]"
    [ -n "$policy_rules" ] || policy_rules="[]"
    [ -n "$http_clients" ] || http_clients="[]"

    jq -n \
        --argjson rule_sets "$rule_sets" \
        --argjson policy_rules "$policy_rules" \
        --argjson http_clients "$http_clients" \
        --arg default_http_client "$default_http_client" \
        --slurpfile node_outbounds "$outbounds_file" \
        --slurpfile node_endpoints "$endpoints_file" \
        --rawfile names_raw "$names_file" \
        '
        ($names_raw | split("\n") | map(select(length > 0))) as $names
        | ({
            log: {
                level: "info",
                timestamp: true
            },
            inbounds: [
                {
                    type: "mixed",
                    tag: "mixed-in",
                    listen: "0.0.0.0",
                    listen_port: 7890
                }
            ],
            outbounds: (
                [
                    {
                        type: "selector",
                        tag: "Proxy",
                        outbounds: (["Auto", "DIRECT"] + $names),
                        default: "Auto"
                    },
                    {
                        type: "urltest",
                        tag: "Auto",
                        outbounds: $names,
                        url: "https://www.gstatic.com/generate_204",
                        interval: "5m",
                        tolerance: 50
                    }
                ]
                + $node_outbounds
                + [
                    # udp_fragment 与默认值相同（行为不变），但能让 DIRECT 成为
                    # 「非空」出站，否则 sing-box 会拒绝 http_client 的 detour：
                    # "detour to an empty direct outbound makes no sense"。
                    { type: "direct", tag: "DIRECT", udp_fragment: true },
                    { type: "block", tag: "REJECT" }
                ]
            ),
            route: (
                {
                    rules: (
                        [
                            {
                                inbound: "mixed-in",
                                action: "sniff"
                            },
                            {
                                action: "route",
                                outbound: "DIRECT",
                                ip_is_private: true
                            }
                        ]
                        + $policy_rules
                    ),
                    auto_detect_interface: true,
                    final: "Proxy"
                }
                + (if ($rule_sets | length) > 0
                   then { rule_set: $rule_sets, default_http_client: $default_http_client }
                   else {} end)
            )
        }
        + (if ($node_endpoints | length) > 0 then { endpoints: $node_endpoints } else {} end)
        + (if ($rule_sets | length) > 0 then { http_clients: $http_clients } else {} end))' > "$output_file"

    secure_subscription_file "$output_file"
}

secure_subscription_file() {
    local file="$1"
    chmod 0640 "$file" 2>/dev/null || true
    if getent group www-data >/dev/null 2>&1; then
        chown root:www-data "$file" 2>/dev/null || true
    fi
}

publish_singbox_client_installer() {
    if [ ! -f "$SB_CLIENT_INSTALLER_SOURCE" ]; then
        log_warn "未找到 sing-box 客户端安装脚本: $SB_CLIENT_INSTALLER_SOURCE"
        return 0
    fi

    install -m 0644 "$SB_CLIENT_INSTALLER_SOURCE" "$SB_CLIENT_INSTALLER_FILE"
}


append_metadata_singbox_outbound() {
    local metadata_file="$1"
    local output_file="$2"
    local endpoint_file="$3"
    local module render_jq type target_file rendered

    module=$(jq -r '.module // empty' "$metadata_file")
    [ -z "$module" ] && return 1

    render_jq=$(discovery_module_render_script "$module" "singbox") || return 1

    type=$(jq -r '.client.clash.type // empty' "$metadata_file")
    if [ "$type" = "wireguard" ]; then
        target_file="$endpoint_file"
    else
        target_file="$output_file"
    fi

    # A node that sing-box cannot represent (AmneziaWG, Reality over XHTTP)
    # renders nothing; skip it entirely so it is not referenced by the
    # selector/urltest either, and say so — it is still in URI/Clash.
    rendered="$(jq -c -f "$render_jq" "$metadata_file")" || return 1
    if [ -z "$rendered" ]; then
        local name network reason
        name=$(jq -r '.client.clash.name // .module' "$metadata_file")
        network=$(jq -r '.client.clash.network // empty' "$metadata_file")
        if [ "$network" = "xhttp" ]; then
            reason="XHTTP 传输仅 Xray-core 支持，sing-box 无法连接"
        else
            reason="sing-box 不支持该协议"
        fi
        log_warn "sing-box 订阅已省略节点 ${name}（${reason}）；该节点仍在 URI / Clash 订阅中" >&2
        return 1
    fi
    printf '%s\n' "$rendered" >> "$target_file"
}

metadata_files_by_security() {
    local metadata_file module rank

    while IFS= read -r metadata_file; do
        [ -z "$metadata_file" ] && continue
        if ! metadata_validate_file "$metadata_file"; then
            log_warn "跳过无效 metadata: $metadata_file" >&2
            continue
        fi
        module=$(jq -r '.module' "$metadata_file")
        rank=$(discovery_get_manifest_value "$module" "MODULE_SECURITY_RANK") || rank=99
        printf '%s\t%s\n' "$rank" "$metadata_file"
    done < <(metadata_list_files) | sort -n -k1,1 | cut -f2-
}

load_metadata_nodes() {
    local metadata_file module uri name

    while IFS= read -r metadata_file; do
        [ -z "$metadata_file" ] && continue

        module=$(jq -r '.module' "$metadata_file")
        uri=$(jq -r '.client.uri' "$metadata_file")
        name=$(jq -r '.client.clash.name // .module' "$metadata_file")

        log_info "从 metadata 提取节点: $module"
        echo "$uri" >> "$LINKS_FILE_SAFE"

        if append_metadata_clash_proxy "$metadata_file" "$CLASH_PROXIES_SAFE"; then
            append_proxy_name "$CLASH_NAMES_SAFE" "$name"
        fi
        if append_metadata_singbox_outbound "$metadata_file" "$SB_OUTBOUNDS_SAFE" "$SB_ENDPOINTS_SAFE"; then
            append_proxy_name "$SB_NAMES_SAFE" "$name"
        fi

    done < <(metadata_files_by_security)
}

show_subscription_links() {
    local sub_domain="$1"
    local sub_scheme="$2"
    local sub_port="$3"
    local origin sub_path clash_path singbox_path installer_path sub_url clash_url singbox_url installer_url
    if [ "${EASYNET_SUBSCRIPTION_QUIET:-false}" = "true" ]; then
        if [ -n "$sub_domain" ]; then
            echo "订阅链接与二维码已生成并隐藏（请在 EasyNet 客户端中查看或运行 easynet sub）。"
        fi
        return 0
    fi
    if [ -z "$sub_domain" ]; then
        echo ""
        log_warn "订阅文件已生成，但没有可公开访问的订阅域名，因此不打印订阅链接和订阅二维码。"
        echo "说明："
        echo "- 配置 EASYNET_DOMAIN 或 EASYNET_SUBSCRIPTION_DOMAIN 后，部署流程会自动启用独立订阅承载。"
        echo "- 如果订阅文件由外部 Web 服务托管，可显式设置 EASYNET_SUBSCRIPTION_DOMAIN。"
        return 0
    fi

    origin=$(easynet_subscription_origin "$sub_domain" "$sub_scheme" "$sub_port")
    sub_path="$(easynet_subscription_endpoint "sub")"
    clash_path="$(easynet_subscription_endpoint "clash")"
    singbox_path="$(easynet_subscription_endpoint "singbox")"
    installer_path="$(easynet_subscription_endpoint "singbox-client.sh")"
    sub_url="${origin}${sub_path}"
    clash_url="${origin}${clash_path}"
    singbox_url="${origin}${singbox_path}"
    installer_url="${origin}${installer_path}"

    echo ""
    echo "========================================"
    echo "  节点订阅链接生成成功！"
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
    echo ""
    echo "说明："
    echo "- ${sub_path} 为 URI 聚合订阅"
    echo "- ${clash_path} 为 Mihomo YAML 订阅"
    echo "- ${singbox_path} 为 sing-box JSON 配置"
    echo "- ${installer_path} 为 sing-box 客户端安装脚本"
    echo "========================================"
}

load_metadata_nodes

if [ ! -s "$LINKS_FILE_SAFE" ] && [ ! -s "$CLASH_NAMES_SAFE" ]; then
    log_warn "没有找到任何有效的节点配置。"
    exit 0
fi

log_info "生成订阅文件..."
mkdir -p "$WEB_ROOT"
publish_singbox_client_installer

if [ -s "$LINKS_FILE_SAFE" ]; then
    base64_no_wrap < "$LINKS_FILE_SAFE" > "$SUB_FILE"
    secure_subscription_file "$SUB_FILE"
fi

generate_clash_config "$CLASH_FILE" "$CLASH_PROXIES_SAFE" "$CLASH_NAMES_SAFE"
generate_singbox_config "$SB_FILE" "$SB_OUTBOUNDS_SAFE" "$SB_ENDPOINTS_SAFE" "$SB_NAMES_SAFE"

# The sing-box subscription references remote rule sets served from the Edge web
# root. They are a manual build step; if they were never published, sing-box
# clients silently lose split routing (or fail to start on /singbox import), so
# warn loudly here instead of leaving the operator guessing.
# 客户端二进制镜像（设备代理失效时从这里自愈下载）。best-effort：失败只 WARN。
easynet_client_binaries_publish "$WEB_ROOT"
if [ ! -f "${WEB_ROOT}/bin/manifest.json" ]; then
    log_warn "客户端二进制未发布：${WEB_ROOT}/bin/manifest.json 不存在。"
    log_warn "  → 设备代理失效时无法从订阅站下载 sing-box 自愈（只能回落到 GitHub，国内常失败）。"
    log_warn "  → 补齐：在服务器上运行 easynet clients"
fi

if [ ! -f "${WEB_ROOT}/rules/manifest.json" ]; then
    log_warn "sing-box 分流规则集尚未发布：${WEB_ROOT}/rules/manifest.json 不存在。"
    log_warn "  → /singbox 订阅已自动省去远程规则集（客户端能正常启动并代理，但没有国内直连/广告拦截）。"
    log_warn "  → 补齐：在服务器上运行 easynet rules（等价于 ./scripts/generate_singbox_rules.sh）"
fi

# The (random) subscription path lives in the state dir and is the only secret
# protecting every node credential: keep the tree root-only.
easynet_secure_state_dir

show_subscription_links "$(easynet_subscription_domain)" "$(easynet_subscription_scheme)" "$(easynet_subscription_port)"
