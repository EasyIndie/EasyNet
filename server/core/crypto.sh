#!/bin/bash
# EasyNet Crypto Module
# Cryptographic helpers: secure random generation, UUID, arch detection.
# Source this file, then call:
#   generate_uuid
#   random_secret
#   detect_arch          -> "x86_64" | "aarch64" | "armv7l"

generate_uuid() {
    if [ -r /proc/sys/kernel/random/uuid ]; then
        cat /proc/sys/kernel/random/uuid
        return 0
    fi
    local hex
    hex="$(openssl rand -hex 16)"
    printf '%s-%s-4%s-8%s-%s\n' \
        "${hex:0:8}" "${hex:8:4}" "${hex:13:3}" "${hex:17:3}" "${hex:20:12}"
}

random_secret() {
    # 256-bit (32 bytes) random secret — used by Hysteria2 for password & obfs password
    openssl rand -hex 32
}

# Normalize architecture name: returns "x86_64" | "aarch64" | "armv7l" | "unknown"
detect_arch() {
    local arch
    arch=$(uname -m)
    case "$arch" in
        x86_64|amd64)       echo "x86_64" ;;
        aarch64|arm64)      echo "aarch64" ;;
        armv7l|armv7*)      echo "armv7l" ;;
        armv6l|armv6*)      echo "armv6l" ;;
        *)                  echo "unknown" ;;
    esac
}

# Go-style architecture target (for sing-box binary downloads)
detect_go_arch() {
    local arch
    arch=$(detect_arch)
    case "$arch" in
        x86_64)  echo "linux-amd64" ;;
        aarch64) echo "linux-arm64" ;;
        armv7l)  echo "linux-armv7" ;;
        armv6l)  echo "linux-armv6" ;;
        *)       echo "unknown" ;;
    esac
}
