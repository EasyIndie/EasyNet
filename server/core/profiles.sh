#!/bin/bash
# Standard install plus compatibility names accepted by existing clients.
profile_list_names() {
    printf '%s\n' balanced compat strict
}

profile_resolve() {
    case "$1" in
        balanced|compat) printf '%s\n' xray-reality hysteria2 ;;
        strict) echo xray-reality ;;
        *) return 1 ;;
    esac
}

profile_exists() {
    profile_resolve "$1" >/dev/null
}

profile_module_belongs() {
    profile_resolve "$1" | grep -Fxq -- "$2"
}

profile_validate() {
    profile_exists "$1" && return 0
    echo "未知部署策略，支持 balanced、compat、strict" >&2
    return 1
}
