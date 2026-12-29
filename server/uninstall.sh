#!/bin/bash

UNINSTALL_SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
PROJECT_ROOT="$(dirname "$UNINSTALL_SCRIPT_DIR")"
source "$PROJECT_ROOT/scripts/core/logging.sh"
source "$PROJECT_ROOT/scripts/core/env.sh"
source "$PROJECT_ROOT/scripts/core/env_file.sh"
source "$PROJECT_ROOT/scripts/core/cron.sh"
source "$PROJECT_ROOT/scripts/core/discovery.sh"
source "$PROJECT_ROOT/scripts/core/protocol.sh"
# shellcheck source=core/uninstall.sh
# refresh_after_uninstall() calls helpers defined here; without this source the
# orchestration aborts with "command not found" (exit 127) under set -e.
source "$PROJECT_ROOT/scripts/core/uninstall.sh"
# shellcheck source=core/hub.sh
source "$PROJECT_ROOT/scripts/core/hub.sh"

# Error trap for set -eE: provides context on unexpected failures
_easynet_error_handler() {
    local exit_code=$?
    log_error "非预期错误 (退出码: $exit_code) at ${BASH_SOURCE[0]##*/}:${BASH_LINENO[0]}"
    exit "$exit_code"
}

# ALL_MODULES combines protocol modules + exposure modules (e.g. Edge Gateway)
ALL_MODULES=()
while IFS= read -r mod; do
    ALL_MODULES+=("$mod")
done < <(discovery_list_uninstallable_modules)

load_env_file() {
    if [ -f "$PROJECT_ROOT/.env" ]; then
        log_info "发现 .env 文件，加载 EASYNET_* 环境变量..."
        load_easynet_env_file "$PROJECT_ROOT/.env"
    fi
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        log_error "请使用 root 权限运行卸载脚本"
        exit 1
    fi
}

module_is_known() {
    # Check both protocol and exposure modules
    discovery_any_module_exists "$1"
}

module_display_name() {
    if discovery_load_any_manifest "$1" 2>/dev/null; then
        echo "$MODULE_DISPLAY_NAME"
    else
        echo "$1"
    fi
}

select_from_env() {
    if [ -n "${EASYNET_UNINSTALL_MODULE:-}" ]; then
        choice="${EASYNET_UNINSTALL_MODULE:-}"
        log_info "从环境变量 EASYNET_UNINSTALL_MODULE 读取卸载模块: $choice"
        return 0
    fi

    if [ -n "${EASYNET_UNINSTALL_CHOICE:-}" ]; then
        choice="${EASYNET_UNINSTALL_CHOICE:-}"
        log_info "从环境变量 EASYNET_UNINSTALL_CHOICE 读取卸载选择: $choice"
        return 0
    fi

    return 1
}

show_menu() {
    if select_from_env; then
        return
    fi

    local idx=1
    echo "========================================"
    echo "  EasyNet 代理服务器卸载"
    echo "========================================"
    echo "0. 卸载全部"
    for module_name in "${ALL_MODULES[@]}"; do
        if [ "$module_name" = edge ]; then idx=5; fi
        if discovery_load_any_manifest "$module_name" 2>/dev/null; then
            printf "%d. 卸载 %s\n" "$idx" "$MODULE_DISPLAY_NAME"
        else
            printf "%d. 卸载 %s\n" "$idx" "$module_name"
        fi
        ((idx++))
    done
    printf "%d. 退出\n" "$idx"
    echo "========================================"
    echo -e "${YELLOW}提示: 默认会删除 EasyNet 生成的配置、服务文件、metadata 与订阅文件；包卸载需显式设置 EASYNET_UNINSTALL_PURGE_PACKAGES=true。${NC}"
    read -r -p "请选择要卸载的服务: " choice
}

resolve_uninstall_modules() {
    local selection="$1"


    case "$selection" in
        1) echo xray-reality ;;
        2) echo hysteria2 ;;
        3|4|wireguard|shadowsocks) echo "旧模块请按迁移文档清理" >&2; return 1 ;;
        5) echo edge ;;
        6) echo __exit__ ;;
        0) printf '%s\n' "${ALL_MODULES[@]}" ;;
        *)
            if module_is_known "$selection"; then
                echo "$selection"
            else
                return 1
            fi
            ;;
    esac
}

uninstall_entrypoint() {
    local module="$1"
    discovery_uninstall_entrypoint "$module"
}

uninstall_module() {
    local module="$1"
    local entrypoint

    entrypoint=$(uninstall_entrypoint "$module") || {
        log_error "未知或不可卸载模块: $module"
        return 1
    }

    log_info "开始卸载 $(module_display_name "$module")..."
    if protocol_valid_name "$module"; then
        protocol_uninstall "$module"
    else
        bash "$entrypoint"
    fi
}

refresh_after_uninstall() {
    if [ -x "$UNINSTALL_SCRIPT_DIR/generate_subscription.sh" ]; then
        bash "$UNINSTALL_SCRIPT_DIR/generate_subscription.sh" >/dev/null 2>&1 || true
    fi
    cron_install_restart_job
    # Some modules (e.g. the Edge Gateway) do not refresh runtime state themselves,
    # so prune empty state directories once the whole flow is done.
    uninstall_prune_empty_state_dirs
    # Keep the ~/.easynet index in sync with whatever remains installed.
    ensure_easynet_hub --quiet >/dev/null 2>&1 || true
}

main() {
    load_env_file
    check_root

    show_menu
    local resolved
    resolved=$(resolve_uninstall_modules "$choice") || {
        log_error "无效选择"
        exit 1
    }

    mapfile -t selected_modules <<< "$resolved"
    if [ "${selected_modules[0]}" = "__exit__" ]; then
        log_info "退出卸载"
        exit 0
    fi

    local module
    for module in "${selected_modules[@]}"; do
        uninstall_module "$module"
    done

    refresh_after_uninstall
    log_info "卸载流程完成"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    set -ueE
    trap '_easynet_error_handler' ERR
    main "$@"
fi
