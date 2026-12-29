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
