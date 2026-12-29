#!/bin/bash

DEPLOY_SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
PROJECT_ROOT="$(dirname "$DEPLOY_SCRIPT_DIR")"
source "$PROJECT_ROOT/scripts/core/logging.sh"
# shellcheck source=core/hub.sh
source "$PROJECT_ROOT/scripts/core/hub.sh"
source "$PROJECT_ROOT/scripts/core/firewall.sh"
source "$PROJECT_ROOT/scripts/core/cron.sh"
source "$PROJECT_ROOT/scripts/core/env.sh"
source "$PROJECT_ROOT/scripts/core/env_file.sh"
source "$PROJECT_ROOT/scripts/core/maintenance.sh"
source "$PROJECT_ROOT/scripts/core/monitor.sh"
source "$PROJECT_ROOT/scripts/core/discovery.sh"
source "$PROJECT_ROOT/scripts/core/profiles.sh"
source "$PROJECT_ROOT/scripts/core/validate.sh"
source "$PROJECT_ROOT/scripts/core/bootstrap.sh"
source "$PROJECT_ROOT/scripts/exposure/edge/routes.sh"

# Error trap for set -eE: provides context on unexpected failures
_easynet_error_handler() {
    local exit_code=$?
    log_error "非预期错误 (退出码: $exit_code) at ${BASH_SOURCE[0]##*/}:${BASH_LINENO[0]}"
    exit "$exit_code"
}

# ALL_MODULES auto-discovered from protocols/*/manifest.sh,
# sorted by MODULE_SECURITY_RANK (lower rank = stronger anti-DPI)
ALL_MODULES=()
while IFS= read -r mod; do
    ALL_MODULES+=("$mod")
done < <(profile_resolve compat)
DEPLOY_SELECTION_MODULES=()

# Backup file path for auto-rollback
BACKUP_FILE=""

load_env_file_path() {
    load_easynet_env_file "$1"
}

load_env_file() {
    if [ -f "$PROJECT_ROOT/.env" ]; then
        log_info "发现 .env 文件，加载 EASYNET_* 环境变量..."
        load_env_file_path "$PROJECT_ROOT/.env"
    fi
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        log_error "请使用 root 权限运行此脚本"
        exit 1
    fi
}

check_os() {
    if [[ -f /etc/os-release ]]; then
        . /etc/os-release
        OS=$ID
        VERSION=$VERSION_ID
    else
        log_error "无法检测操作系统"
        exit 1
    fi

    if [[ ! "$OS" =~ ^(ubuntu|debian)$ ]]; then
        log_error "此脚本仅支持 Ubuntu 和 Debian 系统"
        exit 1
    fi

    log_info "检测到操作系统: $OS $VERSION"
}

bootstrap_marker_path() {
    echo "$(easynet_state_dir)/.bootstrap-v1"
}

system_bootstrapped() {
    [ "${EASYNET_UPDATE_SYSTEM:-false}" != "true" ] && [ -f "$(bootstrap_marker_path)" ]
}

mark_system_bootstrapped() {
    local state_dir marker
    state_dir="$(easynet_state_dir)"
    marker="$(bootstrap_marker_path)"
    mkdir -p "$state_dir"
    chmod 700 "$state_dir" 2>/dev/null || true
    : > "$marker"
    chmod 600 "$marker" 2>/dev/null || true
}

update_system() {
    if system_bootstrapped; then
        log_info "系统已完成首次引导，跳过全量 apt upgrade（设置 EASYNET_UPDATE_SYSTEM=true 可强制更新）"
        return 0
    fi
    log_info "更新系统软件包..."
    apt update -y
    apt upgrade -y
}

install_dependencies() {
    local cmd missing=()
    for cmd in curl wget unzip gpg lsb_release qrencode jq envsubst; do
        command -v "$cmd" >/dev/null 2>&1 || missing+=("$cmd")
    done
    if [ "${#missing[@]}" -eq 0 ] && command -v apt-get >/dev/null 2>&1; then
        log_info "基础依赖已安装，跳过重复安装"
        return 0
    fi
    log_info "安装基础依赖..."
    # 不装 git：release 安装（唯一推荐路径）不需要它，`easynet update` 对非 git
    # 安装会明确报错并指引用 `easynet upgrade`。仓库文档里的 git clone 仅供贡献者使用。
    DEBIAN_FRONTEND=noninteractive apt-get update -y >/dev/null
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        curl wget unzip ca-certificates gnupg2 lsb-release qrencode jq gettext-base
}

apply_ssh_hardening() {
    if [ "${EASYNET_HARDEN_SSH:-true}" != "true" ]; then
        log_info "已禁用 SSH 自动加固（EASYNET_HARDEN_SSH=false）"
        return 0
    fi
    local script="$DEPLOY_SCRIPT_DIR/security/harden_ssh.sh"
    if [ ! -f "$script" ]; then
        log_warn "未找到 SSH 加固脚本，跳过"
        return 0
    fi
    if bash "$script" apply; then
        SSH_HARDENING_APPLIED=true
        log_info "SSH 加固已应用，部署成功后自动确认（失败时保留自动回滚定时器）"
    else
        log_warn "SSH 加固未应用（缺少可用公钥或当前会话不是公钥认证），已跳过；可稍后运行 easynet harden-ssh apply"
    fi
}

confirm_ssh_hardening() {
    if [ "${SSH_HARDENING_APPLIED:-false}" = "true" ]; then
        local script="$DEPLOY_SCRIPT_DIR/security/harden_ssh.sh"
        if [ -f "$script" ] && bash "$script" confirm; then
            SSH_HARDENING_APPLIED=false
        else
            log_warn "SSH 加固自动确认失败；请尽快在另一个终端验证登录后运行 easynet harden-ssh confirm"
        fi
    fi
}

enable_bbr() {
    log_info "启用 BBR 拥塞控制..."
    
    if ! sysctl net.ipv4.tcp_available_congestion_control | grep -q "bbr"; then
        log_warn "系统不支持 BBR，跳过"
        return
    fi

    cat > /etc/sysctl.d/bbr.conf << 'EOF'
net.core.default_qdisc=fq
net.ipv4.tcp_congestion_control=bbr
EOF

    sysctl -p /etc/sysctl.d/bbr.conf
    log_info "BBR 已启用"
}

setup_firewall() {
    log_info "配置防火墙..."
    firewall_apply_rules
    log_info "UFW 防火墙已按基础端口与已启用模块配置"
}

setup_auto_update() {
    if system_bootstrapped; then
        log_info "自动更新已配置，跳过重复安装"
        return 0
    fi
    log_info "配置自动更新..."
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends unattended-upgrades
    dpkg-reconfigure -f noninteractive unattended-upgrades
}

setup_fail2ban() {
    maintenance_configure_fail2ban
}

setup_cron_jobs() {
    log_info "配置定时任务与系统日志限制..."
    maintenance_configure_logs
    cron_install_restart_job
    monitor_install_cron
}

select_from_env() {
    if [ -n "${EASYNET_PROFILE:-}" ]; then
        choice="profile:${EASYNET_PROFILE:-}"
        log_info "从环境变量 EASYNET_PROFILE 读取部署策略: ${EASYNET_PROFILE:-}"
        return 0
    fi

    if [ -n "${EASYNET_MODULE:-}" ]; then
        choice="${EASYNET_MODULE:-}"
        log_info "从环境变量 EASYNET_MODULE 读取部署模块: ${EASYNET_MODULE:-}"
        return 0
    fi

    if [ -n "${EASYNET_SERVICE_CHOICE:-}" ]; then
        choice="${EASYNET_SERVICE_CHOICE:-}"
        log_info "从环境变量 EASYNET_SERVICE_CHOICE 读取部署选择: $choice"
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
    echo "  EasyNet 代理服务器部署"
    echo "========================================"
    echo "0. 全部部署"
    for module_name in "${ALL_MODULES[@]}"; do
        if discovery_load_manifest "$module_name" 2>/dev/null; then
            printf "%d. 部署 %s\n" "$idx" "$MODULE_DISPLAY_NAME"
        else
            printf "%d. 部署 %s\n" "$idx" "$module_name"
        fi
        ((idx++))
    done
    echo "5. 退出"
    echo "========================================"
    echo -e "${YELLOW}提示: 编号 1-${#ALL_MODULES[@]} 按抗 DPI 能力从高到低排序。完成后请选择 5 退出。${NC}"
    read -r -p "请选择要部署的服务: " choice
}

module_is_known() {
    discovery_module_exists "$1"
}

module_display_name() {
    if discovery_load_manifest "$1" 2>/dev/null; then
        echo "$MODULE_DISPLAY_NAME"
    else
        echo "$1"
    fi
}

module_entrypoint() {
    discovery_module_entrypoint "$1"
}

module_export_script() {
    discovery_module_export_script "$1"
}

# Load and structurally validate a module's manifest before deploying it.
# Fails fast on missing/invalid manifest fields instead of silently failing later.
validate_module_manifest() {
    local module="$1"
    if ! discovery_load_manifest "$module" 2>/dev/null; then
        log_error "无法加载模块 manifest: $module"
        return 1
    fi
    if ! discovery_validate_manifest; then
        log_error "模块 manifest 校验失败: $module"
        return 1
    fi
}

deploy_edge_gateway() {
    bash "$DEPLOY_SCRIPT_DIR/exposure/edge/deploy.sh"
}

module_requires_edge() {
    local module="$1"
    if ! discovery_load_manifest "$module" 2>/dev/null; then
        return 1
    fi
    [ "$MODULE_EDGE_MODE" = "backend" ] || [ "$MODULE_EDGE_MODE" = "shared_tls" ]
}

edge_gateway_enabled() {
    local module

    if [ -n "${EASYNET_SUBSCRIPTION_DOMAIN:-}" ] || [ -n "${EASYNET_DOMAIN:-}" ]; then
        return 0
    fi

    for module in "${DEPLOY_SELECTION_MODULES[@]}"; do
        if module_requires_edge "$module"; then
            return 0
        fi
    done

    return 1
}

ensure_edge_domain() {
    if ! edge_gateway_enabled; then
        return 0
    fi

    if [ -n "${EASYNET_DOMAIN:-}" ] || [ -n "${EASYNET_SUBSCRIPTION_DOMAIN:-}" ]; then
        return 0
    fi

    read -r -p "请输入 Edge Gateway 绑定域名: " EASYNET_DOMAIN
    if [ -z "${EASYNET_DOMAIN:-}" ]; then
        log_error "Edge Gateway 域名不能为空"
        return 1
    fi
    # Validate domain format
    if ! [[ "${EASYNET_DOMAIN:-}" =~ ^[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(\.[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$ ]]; then
        log_error "域名格式无效: ${EASYNET_DOMAIN:-}"
        return 1
    fi
    export EASYNET_DOMAIN
}

export_route_env_for_module() {
    local module="$1"

    if ! discovery_load_manifest "$module" 2>/dev/null; then
        return 1
    fi

    # Backend-mode protocols need an nginx reverse-proxy route
    if [ "$MODULE_EDGE_MODE" = "backend" ]; then
        ensure_edge_backend_route "$module"
    fi
}

prepare_module_dependencies() {
    export_route_env_for_module "$1"
}

resolve_profile_modules() {
    profile_resolve "$1"
}

resolve_modules() {
    local selection="$1"

    case "$selection" in
        profile:*) resolve_profile_modules "${selection#profile:}" ;;
        0) printf '%s\n' "${ALL_MODULES[@]}" ;;
        1|xray-reality) echo xray-reality ;;
        2|hysteria2) echo hysteria2 ;;
        5|__exit__) echo "__exit__" ;;
        3|4|wireguard|amneziawg|shadowsocks)
            echo "该协议已停止新增部署。请先运行 easynet migration-status 并验证替代节点，再迁移旧服务。" >&2
            return 1 ;;
        *) return 1 ;;
    esac
}

create_backup() {
    local state_dir backup_dir
    state_dir="$(easynet_state_dir)"
    if [ -d "$state_dir" ]; then
        backup_dir="/var/lib/easynet/backups"
        mkdir -p "$backup_dir" && chmod 700 "$backup_dir"
        BACKUP_FILE=$(mktemp "$backup_dir/easynet_backup.XXXXXX.tar.gz")
        if tar czf "$BACKUP_FILE" -C "$(dirname "$state_dir")" "$(basename "$state_dir")" 2>/dev/null; then
            chmod 600 "$BACKUP_FILE"
            log_info "已备份当前状态: $BACKUP_FILE"
        else
            log_warn "状态目录备份失败，跳过回滚保护"
            rm -f "$BACKUP_FILE" 2>/dev/null || true
            BACKUP_FILE=""
        fi
    else
        log_info "无已部署状态，跳过备份"
    fi
}

rollback() {
    local exit_code=$?
    if [ "${EASYNET_AUTO_ROLLBACK:-false}" = "true" ] && [ -n "$BACKUP_FILE" ] && [ -f "$BACKUP_FILE" ]; then
        log_warn "部署失败 (退出码: $exit_code)，正在自动回滚..."
        local state_dir
        state_dir="$(easynet_state_dir)"
        if ! easynet_assert_safe_rm_path "$state_dir"; then
            log_error "回滚中止：状态目录路径不安全，拒绝删除: ${state_dir}（请手动恢复: ${BACKUP_FILE}）"
        else
            rm -rf "$state_dir" 2>/dev/null || true
            if tar xzf "$BACKUP_FILE" -C "$(dirname "$state_dir")" 2>/dev/null; then
                rm -f "$BACKUP_FILE" 2>/dev/null || true
                log_info "回滚完成，状态已恢复至部署前"
            else
                log_error "回滚失败，请手动恢复: $BACKUP_FILE"
            fi
        fi
    fi
}

deploy_module() {
    local module="$1"
    local entrypoint

    entrypoint=$(module_entrypoint "$module") || {
        log_error "未知模块: $module"
        return 1
    }

    if ! validate_module_manifest "$module"; then
        return 1
    fi

    log_info "开始部署 $(module_display_name "$module")..."
    prepare_module_dependencies "$module"
    bash "$entrypoint"

    # Export metadata after deployment (orchestrator responsibility)
    local export_script
    export_script=$(module_export_script "$module") || true
    if [ -n "$export_script" ]; then
        bash "$export_script"
    fi
}

deploy_modules() {
    local module
    DEPLOY_SELECTION_MODULES=("$@")

    # Pre-flight validation (non-fatal by default; set EASYNET_STRICT_PRECHECK=true to abort on failure)
    if ! validate_easynet_config "$@"; then
        if [ "${EASYNET_STRICT_PRECHECK:-false}" = "true" ]; then
            log_error "预检失败，部署中止。设置 EASYNET_STRICT_PRECHECK=false 可跳过预检继续部署。"
            exit 1
        fi
        log_warn "预检发现警告项，继续部署..."
    fi

    if [ "${EASYNET_AUTO_ROLLBACK:-false}" = "true" ]; then
        create_backup
    fi

    apply_ssh_hardening
    ensure_edge_domain
    if edge_gateway_enabled; then
        deploy_edge_gateway
    fi
    for module in "$@"; do
        deploy_module "$module"
    done
    if edge_gateway_enabled; then
        # Reload, not restart: subscription files and TLS connections stay alive.
        systemctl reload nginx >/dev/null 2>&1 || systemctl restart nginx >/dev/null 2>&1 || true
    fi
    bash "$DEPLOY_SCRIPT_DIR/generate_subscription.sh"
    setup_firewall
    setup_cron_jobs
    # Keep the state tree root-only (it holds the subscription path secret).
    easynet_secure_state_dir
    # Refresh the operational hub (~/.easynet) so every path stays indexed.
    ensure_easynet_hub
    confirm_ssh_hardening
}

main() {
    load_env_file
    check_root
    check_os

    local resolved selector bootstrapped=false
    for selector in "$@" "${EASYNET_PROFILE:-}" "${EASYNET_MODULE:-}" "${EASYNET_SERVICE_CHOICE:-}"; do
        case "$selector" in
            3|4|wireguard|amneziawg|shadowsocks) resolve_modules "$selector" || return 1 ;;
        esac
    done
    if [ "$#" -gt 1 ]; then
        case "$*" in
            "xray-reality hysteria2"|"hysteria2 xray-reality") set -- 0 ;;
            *) log_error "无效的模块组合"; return 1 ;;
        esac
    fi
    while true; do
        if [ "$#" -eq 1 ]; then choice="$1"; else show_menu; fi
        if ! resolved=$(resolve_modules "$choice") || [ -z "$resolved" ]; then
            log_error "无效选择"
            return 1
        fi
        mapfile -t selected_modules <<< "$resolved"
        if [ "${selected_modules[0]}" = "__exit__" ]; then
            return 0
        fi
        if [ "$bootstrapped" = false ]; then
            bootstrap_system
            bootstrap_security
            mark_system_bootstrapped
            bootstrapped=true
        fi

        if [ "${EASYNET_AUTO_ROLLBACK:-false}" = "true" ]; then
            trap 'rollback' ERR
        fi
        deploy_modules "${selected_modules[@]}"
        if [ "${EASYNET_AUTO_ROLLBACK:-false}" = "true" ]; then
            trap - ERR
            rm -f "$BACKUP_FILE" 2>/dev/null || true
        fi
        
        # 如果使用环境变量进行自动化部署，执行一次后自动退出，避免死循环
        if [ "$#" -gt 0 ] || [ -n "${EASYNET_SERVICE_CHOICE:-}" ] || [ -n "${EASYNET_MODULE:-}" ] || [ -n "${EASYNET_PROFILE:-}" ]; then
            log_info "自动化部署完成，退出脚本。"
            exit 0
        fi
        
        echo ""
    done
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    set -ueE
    trap '_easynet_error_handler' ERR
    main "$@"
fi
