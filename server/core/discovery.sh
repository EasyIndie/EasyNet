#!/bin/bash
# EasyNet Protocol Discovery Library
# Auto-discovers protocol modules by scanning protocols/*/manifest.sh
# Part of the architecture decoupling: protocols self-declare,
# orchestrators discover rather than hardcode.

EASYNET_DISCOVERY_CORE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"

discovery_protocols_dir() {
    # shellcheck disable=SC2015  # Intentional: pwd on success, empty on failure
    cd "$EASYNET_DISCOVERY_CORE_DIR/../protocols" &>/dev/null && pwd || true
}

# List all discovered module names (one per line, sorted alphabetically)
discovery_list_modules() {
    local protocols_dir manifest_path name
    protocols_dir="$(discovery_protocols_dir)"
    if [ ! -d "$protocols_dir" ]; then
        return 0
    fi
    for manifest_path in "$protocols_dir"/*/manifest.sh; do
        [ -f "$manifest_path" ] || continue
        name="$(basename "$(dirname "$manifest_path")")"
        echo "$name"
    done | sort
}

# List all discovered modules sorted by MODULE_SECURITY_RANK (ascending).
# Lower rank = stronger anti-DPI. This is the canonical sort order for
# all protocol display across the project — use this instead of
# discovery_list_modules when order matters for user-facing output.
discovery_list_modules_by_security() {
    local mod rank
    while IFS= read -r mod; do
        [ -z "$mod" ] && continue
        rank=$(discovery_get_manifest_value "$mod" "MODULE_SECURITY_RANK") || rank=99
        printf '%d\t%s\n' "$rank" "$mod"
    done < <(discovery_list_modules) | sort -n -k1,1 | cut -f2-
}

# Check if a module name has a valid manifest
discovery_module_exists() {
    local module_name="$1"
    local protocols_dir
    protocols_dir="$(discovery_protocols_dir)"
    [ -f "$protocols_dir/$module_name/manifest.sh" ]
}

# Source a module's manifest and export its variables into the calling scope
# Returns 0 on success, 1 if manifest not found
discovery_load_manifest() {
    local module_name="$1"
    local manifest_path
    manifest_path="$(discovery_protocols_dir)/$module_name/manifest.sh"
    if [ ! -f "$manifest_path" ]; then
        return 1
    fi
    # Clear previous manifest variables to avoid stale values
    unset MANIFEST_VERSION
    unset MODULE_NAME MODULE_DISPLAY_NAME MODULE_PROTOCOL
    unset MODULE_CLASH_TYPE MODULE_SINGBOX_TYPE MODULE_SECURITY_RANK
    unset MODULE_DEFAULT_PORT MODULE_DEFAULT_PUBLIC_PORT
    unset MODULE_EDGE_MODE MODULE_PROFILES MODULE_NGINX_ROUTE_TEMPLATE
    unset MODULE_SYSTEMD_SERVICES MODULE_FIREWALL_RULES MODULE_ENV_PREFIX
    unset MODULE_CONFIG_DIR MODULE_PIN MODULE_BINARY MODULE_CAPABILITIES
    # shellcheck source=/dev/null  # dynamic path per module; sourced at runtime
    source "$manifest_path"

    # Validate manifest version (contract protection)
    if [ "${MANIFEST_VERSION:-0}" -lt 1 ]; then
        echo "[ERROR] Manifest for '${MODULE_NAME:-unknown}' has unsupported MANIFEST_VERSION='${MANIFEST_VERSION:-}' (need >= 1)" >&2
        return 1
    fi
}

# Get a specific variable from a module's manifest
# Uses a whitelist of known manifest variable names instead of eval.
discovery_get_manifest_value() {
    local module_name="$1"
    local var_name="$2"
    local value
    if ! discovery_load_manifest "$module_name"; then
        return 1
    fi

    case "$var_name" in
        MANIFEST_VERSION)           value="${MANIFEST_VERSION:-}" ;;
        MODULE_NAME)                value="${MODULE_NAME:-}" ;;
        MODULE_DISPLAY_NAME)        value="${MODULE_DISPLAY_NAME:-}" ;;
        MODULE_PROTOCOL)            value="${MODULE_PROTOCOL:-}" ;;
        MODULE_CLASH_TYPE)          value="${MODULE_CLASH_TYPE:-}" ;;
        MODULE_SINGBOX_TYPE)        value="${MODULE_SINGBOX_TYPE:-}" ;;
        MODULE_SECURITY_RANK)       value="${MODULE_SECURITY_RANK:-}" ;;
        MODULE_DEFAULT_PORT)        value="${MODULE_DEFAULT_PORT:-}" ;;
        MODULE_DEFAULT_PUBLIC_PORT) value="${MODULE_DEFAULT_PUBLIC_PORT:-}" ;;
        MODULE_EDGE_MODE)           value="${MODULE_EDGE_MODE:-}" ;;
        MODULE_PROFILES)            value="${MODULE_PROFILES:-}" ;;
        MODULE_SYSTEMD_SERVICES)    value="${MODULE_SYSTEMD_SERVICES[*]:-}" ;;
        MODULE_ENV_PREFIX)          value="${MODULE_ENV_PREFIX:-}" ;;
        MODULE_CONFIG_DIR)          value="${MODULE_CONFIG_DIR:-}" ;;
        MODULE_PIN)                 value="${MODULE_PIN:-}" ;;
        MODULE_BINARY)              value="${MODULE_BINARY:-}" ;;
        MODULE_CAPABILITIES)        value="${MODULE_CAPABILITIES:-}" ;;
        MODULE_NGINX_ROUTE_TEMPLATE) value="${MODULE_NGINX_ROUTE_TEMPLATE:-}" ;;
        MODULE_TYPE)                value="${MODULE_TYPE:-}" ;;
        *)
            echo "[ERROR] Unknown or unsafe manifest variable: $var_name" >&2
            return 1
            ;;
    esac

    echo "$value"
}

# Validate that a loaded manifest has all required fields
discovery_validate_manifest() {
    local required_vars=(
        MANIFEST_VERSION MODULE_NAME MODULE_DISPLAY_NAME MODULE_CLASH_TYPE
        MODULE_SINGBOX_TYPE MODULE_SECURITY_RANK MODULE_EDGE_MODE
        MODULE_DEFAULT_PORT MODULE_PIN MODULE_BINARY MODULE_CAPABILITIES
    )
    local var
    for var in "${required_vars[@]}"; do
        if [ -z "${!var:-}" ]; then
            echo "[ERROR] Manifest for '${MODULE_NAME:-unknown}' missing required: $var" >&2
            return 1
        fi
    done
    # Validate MODULE_NAME matches directory (sanity check)
    if [ -n "${MODULE_NAME:-}" ] && [ "${MODULE_NAME##*/}" != "$MODULE_NAME" ]; then
        echo "[ERROR] Manifest MODULE_NAME contains path separators: $MODULE_NAME" >&2
        return 1
    fi
    # Validate EDGE_MODE
    case "${MODULE_EDGE_MODE:-}" in
        none|backend|shared_tls) ;;
        *)
            echo "[ERROR] Manifest for '$MODULE_NAME' has invalid MODULE_EDGE_MODE='$MODULE_EDGE_MODE'" >&2
            return 1
            ;;
    esac
    # Validate default port is numeric and within the TCP/UDP range
    case "${MODULE_DEFAULT_PORT:-}" in
        ''|*[!0-9]*)
            echo "[ERROR] Manifest for '${MODULE_NAME:-unknown}' has non-numeric MODULE_DEFAULT_PORT='${MODULE_DEFAULT_PORT:-}'" >&2
            return 1
            ;;
    esac
    if [ "${MODULE_DEFAULT_PORT}" -lt 1 ] || [ "${MODULE_DEFAULT_PORT}" -gt 65535 ]; then
        echo "[ERROR] Manifest for '${MODULE_NAME:-unknown}' MODULE_DEFAULT_PORT out of range: ${MODULE_DEFAULT_PORT}" >&2
        return 1
    fi
    return 0
}

# Check if a module has optional per-protocol render scripts
discovery_has_render_script() {
    local module_name="$1"
    local render_type="$2"  # "clash" or "singbox"
    local protocols_dir
    protocols_dir="$(discovery_protocols_dir)"
    [ -x "$protocols_dir/$module_name/render_${render_type}.sh" ]
}

# Get the deploy entrypoint for a module
discovery_module_entrypoint() {
    local module_name="$1"
    local deploy_path
    deploy_path="$(discovery_protocols_dir)/$module_name/deploy.sh"
    if [ -x "$deploy_path" ]; then
        echo "$deploy_path"
        return 0
    fi
    return 1
}

# Get the metadata export script for a module
discovery_module_export_script() {
    local module_name="$1"
    local export_path
    export_path="$(discovery_protocols_dir)/$module_name/export.sh"
    if [ -x "$export_path" ]; then
        echo "$export_path"
        return 0
    fi
    return 1
}

# Display module menu (index -> name mapping)
# Returns module name for a given 1-based index
discovery_module_by_index() {
    local index="$1"
    discovery_list_modules | sed -n "${index}p"
}

# ============================================================
# Exposure module support — lets uninstall.sh discover the
# Edge Gateway the same way it discovers protocol modules.
# ============================================================

discovery_exposure_dir() {
    # shellcheck disable=SC2015  # Intentional: pwd on success, empty on failure
    cd "$EASYNET_DISCOVERY_CORE_DIR/../exposure" &>/dev/null && pwd || true
}

# List exposure module names (directory basenames under exposure/*/)
discovery_list_exposure_modules() {
    local exposure_dir manifest_path name
    exposure_dir="$(discovery_exposure_dir)"
    if [ ! -d "$exposure_dir" ]; then
        return 0
    fi
    for manifest_path in "$exposure_dir"/*/manifest.sh; do
        [ -f "$manifest_path" ] || continue
        name="$(basename "$(dirname "$manifest_path")")"
        echo "$name"
    done | sort
}

# Combined list for uninstall — protocols by security rank, then exposure modules alphabetically.
# This ordering matches deploy.sh's menu (discovery_list_modules_by_security), ensuring
# EASYNET_SERVICE_CHOICE and EASYNET_UNINSTALL_CHOICE use consistent numeric indices.
discovery_list_uninstallable_modules() {
    # Protocol modules sorted by security rank (same order as deploy menu: 1=xray-reality, 2=hysteria2, ...)
    discovery_list_modules_by_security
    # Exposure modules (e.g. edge) sorted alphabetically, appended after protocol modules
    discovery_list_exposure_modules | sort
}

# Load an exposure module's manifest (analogous to discovery_load_manifest)
discovery_load_exposure_manifest() {
    local module_name="$1"
    local manifest_path
    manifest_path="$(discovery_exposure_dir)/$module_name/manifest.sh"
    if [ ! -f "$manifest_path" ]; then
        return 1
    fi
    unset MANIFEST_VERSION MODULE_NAME MODULE_DISPLAY_NAME MODULE_TYPE
    # shellcheck source=/dev/null  # dynamic path per module; sourced at runtime
    source "$manifest_path"
    if [ "${MANIFEST_VERSION:-0}" -lt 1 ]; then
        echo "[ERROR] Exposure manifest for '${MODULE_NAME:-$module_name}' has unsupported MANIFEST_VERSION" >&2
        return 1
    fi
}

# Try protocol manifest first, then exposure manifest
discovery_load_any_manifest() {
    discovery_load_manifest "$1" 2>/dev/null && return 0
    discovery_load_exposure_manifest "$1" 2>/dev/null && return 0
    return 1
}

# Check if a module exists in either protocols or exposure
discovery_any_module_exists() {
    local module_name="$1"
    discovery_module_exists "$module_name" && return 0
    [ -f "$(discovery_exposure_dir)/$module_name/manifest.sh" ] && return 0
    return 1
}

# Get the uninstall entrypoint — tries protocol first, then exposure
discovery_uninstall_entrypoint() {
    local module_name="$1"
    local uninstall_path

    uninstall_path="$(discovery_protocols_dir)/$module_name/uninstall.sh"
    if [ -x "$uninstall_path" ]; then
        echo "$uninstall_path"
        return 0
    fi

    uninstall_path="$(discovery_exposure_dir)/$module_name/uninstall.sh"
    if [ -x "$uninstall_path" ]; then
        echo "$uninstall_path"
        return 0
    fi

    return 1
}

# Locate a render script for the given module and type ("clash" or "singbox").
# Returns the script path on success, 1 if none found.
discovery_module_render_script() {
    local module_name="$1"
    local render_type="$2"  # "clash" or "singbox"
    local protocols_dir render_path

    protocols_dir="$(discovery_protocols_dir)"

    # Protocol modules: render_clash.sh (executable) or render_singbox.jq
    if [ "$render_type" = "singbox" ]; then
        render_path="$protocols_dir/$module_name/render_singbox.jq"
        [ -f "$render_path" ] && { echo "$render_path"; return 0; }
    else
        render_path="$protocols_dir/$module_name/render_clash.sh"
        [ -x "$render_path" ] && { echo "$render_path"; return 0; }
    fi

    # Exposure modules (same convention)
    local exposure_dir
    exposure_dir="$(discovery_exposure_dir)"
    if [ "$render_type" = "singbox" ]; then
        render_path="$exposure_dir/$module_name/render_singbox.jq"
        [ -f "$render_path" ] && { echo "$render_path"; return 0; }
    else
        render_path="$exposure_dir/$module_name/render_clash.sh"
        [ -x "$render_path" ] && { echo "$render_path"; return 0; }
    fi

    return 1
}
