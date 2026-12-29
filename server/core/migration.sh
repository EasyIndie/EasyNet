#!/bin/bash
# Read only metadata flags. Never print metadata, client URLs or credentials.
migration_inventory() {
    local module file active=0 legacy=0 state
    for module in xray-reality hysteria2 shadowsocks wireguard; do
        file=$(easynet_module_metadata_path "$module")
        [ -e "$file" ] || continue
        if ! jq -e -s --arg name "$module" 'length == 1 and (.[0] | .["module"] == $name and (.enabled | type == "boolean"))' "$file" >/dev/null 2>&1; then
            echo "metadata_error=$module" >&2
            return 1
        fi
        if jq -e '.enabled' "$file" >/dev/null; then
            case "$module" in
                wireguard|shadowsocks) legacy=1 ;;
                *) active=1 ;;
            esac
            printf 'enabled=%s\n' "$module"
        fi
    done
    case "$active$legacy" in
        00) state=empty ;;
        01) state="legacy-only" ;;
        10) state="supported-only" ;;
        11) state=mixed ;;
    esac
    printf 'inventory=%s\n' "$state"
}

migration_awg_status() {
    local dir="$1" version="" status=unknown
    if [ ! -d "$dir" ]; then
        echo 'amneziawg=not-loaded'
        return
    fi
    if [ -r "$dir/version" ]; then
        IFS= read -r version < "$dir/version" || true
    fi
    version=${version#v}
    # Compare the loaded module, never a newer package awaiting reboot.
    if [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]{8}-[0-9]+$ ]] && command -v dpkg >/dev/null; then
        if dpkg --compare-versions "$version" ge 3.1.20261113-02; then
            status=patched
        else
            status=affected
        fi
        printf 'loaded_version=%s\n' "$version"
    fi
    printf 'amneziawg=%s (GHSA-xw5v-mhq7-h2w7)\n' "$status"
}

# Only retire an explicitly selected EasyNet service. The operator confirms the
# backup and a real client connection; service liveness alone is insufficient.
migration_retire() {
    local module="${1:-}" mode="${2:---preview}" file unit state snapshot rule inventory
    case "$module" in
        shadowsocks) unit=shadowsocks-rust-server ;;
        wireguard) unit=awg-quick@wg0 ;;
        *) echo "请选择 shadowsocks 或 wireguard" >&2; return 1 ;;
    esac
    file=$(easynet_module_metadata_path "$module")
    [ -e "$file" ] || { echo "没有该模块的受管记录，无需处理"; return 0; }
    inventory=$(migration_inventory) || return 1
    metadata_validate_file "$file" || return 1
    jq -e --arg unit "$unit" '.schemaVersion == 1 and .systemd.services == [$unit]
        and (.port | type == "number") and .port > 0 and .port <= 65535
        and (.port == (.port | floor))
        and (.port as $port | all(.firewall[]?; .port == $port and (.proto == "tcp" or .proto == "udp")))' "$file" >/dev/null || return 1
    printf '停用 %s，归档节点记录，保留软件包及配置。候选 UFW 规则如下，请确认没有外部服务共用。\n' "$unit"
    uninstall_firewall_rules_to_delete "$module"
    [ "$mode" != --preview ] || return 0
    if [ "$mode" != --verified-backup-and-connection ] || [[ "$inventory" != *"inventory=mixed" ]]; then
        echo "需要已验证的备份和可用替代连接" >&2
        return 1
    fi
    if ! { [[ "$inventory" == *"enabled=xray-reality"* ]] && systemctl is-active --quiet xray; } &&
       ! { [[ "$inventory" == *"enabled=hysteria2"* ]] && systemctl is-active --quiet hysteria-server; }; then
        echo "替代服务未运行" >&2
        return 1
    fi
    state=$(easynet_state_dir)
    mkdir -p "$state/backups" || return 1
    snapshot=$(mktemp -d "$state/backups/retired-$module.XXXXXXXX") || return 1
    cp -p "$file" "$snapshot/metadata.json" || return 1
    systemctl disable --now "$unit" || return 1
    if command -v ufw >/dev/null; then
        while IFS= read -r rule; do
            [ -n "$rule" ] || continue
            ufw delete allow "$rule" || return 1
        done < <(uninstall_firewall_rules_to_delete "$module")
    fi
    mv "$file" "$snapshot/retired.json" || return 1
    cron_install_restart_job
}
