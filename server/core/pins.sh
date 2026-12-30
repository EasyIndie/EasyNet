#!/bin/bash
# Upstream dependency pins: exact version + SHA256 of the artifact EasyNet installs.
#
# Why this exists
# ---------------
# Every installer downloads a binary or a script from a third party and then runs
# it as root. Without a pin, a compromised or silently-changed upstream artifact
# is executed with full privileges. The pins below live in the repository (so a
# change is visible in a PR/review) and are verified by default.
#
# Where each hash comes from (always the vendor's own release metadata):
#   Xray     -> <asset>.zip.dgst   `SHA2-256=` line of the official release asset
#   Hysteria -> hashes.txt         shipped in the release
#   SS-rust  -> <asset>.tar.xz.sha256
#   acme.sh  -> sha256 of get.acme.sh at the pinned version
#
# Policy
# ------
#   * No override        -> pinned version + pinned SHA256, always verified.
#   * Version override   -> must also supply the checksum, otherwise the install
#                           aborts (set EASYNET_ALLOW_UNPINNED=1 to downgrade to a
#                           warning when you really need to).
#
# Refresh procedure (see scripts/check_upstream_pins.sh for the "is it stale?" check):
#   1. bump the version + hash constants below
#   2. run the test suite and deploy to a throwaway VPS
#   3. commit with the upstream release notes linked

# shellcheck disable=SC2034  # constants are read by accessors below / sourced by callers

# `easynet_pin_sha256` / `easynet_pin_asset` call detect_arch (core/crypto.sh).
# pins.sh is also sourced on its own (edge deploy, client checks), so load it
# when the caller did not.
if ! declare -F detect_arch >/dev/null 2>&1; then
    # shellcheck source=core/crypto.sh
    . "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/crypto.sh"
fi
EASYNET_PIN_XRAY_VERSION="26.12.22"
EASYNET_PIN_XRAY_SHA256_X86_64="70d9c5eaee8950b117c1a00ee118ae1e65d3bfd4217c7447a4b37b0cb9d7d34e"
EASYNET_PIN_XRAY_SHA256_AARCH64="8285bb6947cd549abdee391ec022860bdf1230a410b4fc57bd2ecbedbe9c4bd6"

EASYNET_PIN_HYSTERIA2_VERSION="2.14.1"
EASYNET_PIN_HYSTERIA2_SHA256_X86_64="365d2ad2c8c3c5318930ed85f9ed2c204154af4159da327d44253f66fc200115"
EASYNET_PIN_HYSTERIA2_SHA256_AARCH64="01dc94b66fbe0b59e8ccfcc9884bf86436f705aa85d5ad91b41e4392edc2ac18"

EASYNET_PIN_ACME_VERSION="3.1.6"
EASYNET_PIN_ACME_SHA256="8681df828f7765a351a4fc708a46fc3f7f383c0155fe4b19002d20e5c4ee5431"

# ---------------------------------------------------------------------------
# 客户端校验工具（**不参与部署**：服务端不装它们）
# ---------------------------------------------------------------------------
# 用途：发布前用**真实客户端二进制**校验我们生成的订阅能不能被接受。
# 为什么必须 pin：不 pin 就不可复现——"用最新版验过了"无法回答"验的是哪个版本"，
# 而客户端方言变化恰恰会打穿我们生成的配置（0.0.13 的 mihomo `hop-interval` 事故）。
# 哈希来自官方 release 资产本身（两项目都不发布校验文件，故为本仓库实测并记录）。
#
# 刷新步骤：改版本 + 三个平台的哈希 → 同步
# scripts/clients/install_singbox_client.sh 里内联的 sing-box 常量
# （tests/test_singbox_client_installer.bats 有防漂移断言）→ 跑一遍真二进制校验。
# shellcheck disable=SC2034  # 常量由下面的访问器读取
EASYNET_PIN_MIHOMO_VERSION="1.19.36"
EASYNET_PIN_MIHOMO_SHA256_LINUX_AMD64="05b3d60ccfd828ce62f5b70e1e24f15b8e4cda312e4795d82775ed3ce0c0ffcf"
EASYNET_PIN_MIHOMO_SHA256_LINUX_ARM64="8ded8c0519e8c10cecdc0e41f1317e798c47947f7337c91a562600ab3ce60925"
EASYNET_PIN_MIHOMO_SHA256_DARWIN_ARM64="49ef7ee8877093f645c1c3b233af7846411591fca2c02c95e9626ae558536acb"
EASYNET_PIN_MIHOMO_SHA256_DARWIN_AMD64="d6a4947b68651be583b503eac1e7bd1f5e3e735e338c373738c6673a423cac95"

# shellcheck disable=SC2034  # 同上，参见 install_singbox_client.sh 的防漂移测试
EASYNET_PIN_SINGBOX_VERSION="1.14.12"
EASYNET_PIN_SINGBOX_SHA256_LINUX_AMD64="46c37c49897680f296d2af2b142ddc02fce6f9db139ffbf51b61389f6c22be2a"
EASYNET_PIN_SINGBOX_SHA256_LINUX_ARM64="7dcf7445d816d8a0069255625a70836bb1ff5750c7422d8a13ce74c0a3a19ff6"
EASYNET_PIN_SINGBOX_SHA256_DARWIN_ARM64="3adef96d98ba1801b4f6af092a43f98d72bfffd773ce5b8a1e1f3b6f055c5e82"
EASYNET_PIN_SINGBOX_SHA256_DARWIN_AMD64="e98badddfa0b9fb19dd877dcf2c880cdd8c45974372abd4ef14b747643e6610b"

# 我们 pin 的客户端平台（用于校验工具；与运行机器无关）。
easynet_client_platforms() {
    printf 'linux_amd64\nlinux_arm64\ndarwin_amd64\ndarwin_arm64\n'
}

# 需要**发布到 Edge** 供设备下载的平台。只含 Linux：客户端安装器本身只支持
# Linux（systemd/apt），把 macOS 包也放上去纯属浪费带宽与磁盘。
easynet_client_binary_platforms() {
    printf 'linux_amd64\nlinux_arm64\n'
}

# 当前平台标识：linux_amd64 / linux_arm64 / darwin_amd64 / darwin_arm64（不支持则无输出）
easynet_client_platform() {
    local os arch
    case "$(uname -s)" in
        Linux)  os="linux" ;;
        Darwin) os="darwin" ;;
        *)      return 0 ;;
    esac
    case "$(uname -m)" in
        x86_64|amd64)  arch="amd64" ;;
        aarch64|arm64) arch="arm64" ;;
        *)             return 0 ;;
    esac
    printf '%s_%s' "$os" "$arch"
}

# 指定平台上某个客户端工具的 pin 哈希（未 pin 该平台则无输出）
easynet_client_pin_sha256_for() {
    local tool="${1:-}" platform="${2:-}"
    case "${tool}:${platform}" in
        mihomo:linux_amd64)   printf '%s' "$EASYNET_PIN_MIHOMO_SHA256_LINUX_AMD64" ;;
        mihomo:linux_arm64)   printf '%s' "$EASYNET_PIN_MIHOMO_SHA256_LINUX_ARM64" ;;
        mihomo:darwin_amd64)  printf '%s' "$EASYNET_PIN_MIHOMO_SHA256_DARWIN_AMD64" ;;
        mihomo:darwin_arm64)  printf '%s' "$EASYNET_PIN_MIHOMO_SHA256_DARWIN_ARM64" ;;
        singbox:linux_amd64)  printf '%s' "$EASYNET_PIN_SINGBOX_SHA256_LINUX_AMD64" ;;
        singbox:linux_arm64)  printf '%s' "$EASYNET_PIN_SINGBOX_SHA256_LINUX_ARM64" ;;
        singbox:darwin_amd64) printf '%s' "$EASYNET_PIN_SINGBOX_SHA256_DARWIN_AMD64" ;;
        singbox:darwin_arm64) printf '%s' "$EASYNET_PIN_SINGBOX_SHA256_DARWIN_ARM64" ;;
        *)                    return 0 ;;
    esac
}

# 指定平台的官方 release 资产名（mihomo 是 .gz，sing-box 是 .tar.gz）
easynet_client_pin_asset_for() {
    local tool="${1:-}" platform="${2:-}"
    case "$tool" in
        mihomo)
            case "$platform" in
                linux_amd64)  printf 'mihomo-linux-amd64-v%s.gz' "$EASYNET_PIN_MIHOMO_VERSION" ;;
                linux_arm64)  printf 'mihomo-linux-arm64-v%s.gz' "$EASYNET_PIN_MIHOMO_VERSION" ;;
                darwin_amd64) printf 'mihomo-darwin-amd64-v%s.gz' "$EASYNET_PIN_MIHOMO_VERSION" ;;
                darwin_arm64) printf 'mihomo-darwin-arm64-v%s.gz' "$EASYNET_PIN_MIHOMO_VERSION" ;;
            esac
            ;;
        singbox)
            case "$platform" in
                linux_amd64)  printf 'sing-box-%s-linux-amd64.tar.gz' "$EASYNET_PIN_SINGBOX_VERSION" ;;
                linux_arm64)  printf 'sing-box-%s-linux-arm64.tar.gz' "$EASYNET_PIN_SINGBOX_VERSION" ;;
                darwin_amd64) printf 'sing-box-%s-darwin-amd64.tar.gz' "$EASYNET_PIN_SINGBOX_VERSION" ;;
                darwin_arm64) printf 'sing-box-%s-darwin-arm64.tar.gz' "$EASYNET_PIN_SINGBOX_VERSION" ;;
            esac
            ;;
    esac
}

# 指定平台的官方 release 下载 URL（未 pin 该平台则无输出）
easynet_client_pin_url_for() {
    local tool="${1:-}" platform="${2:-}" asset
    asset="$(easynet_client_pin_asset_for "$tool" "$platform")"
    [ -n "$asset" ] || return 0
    case "$tool" in
        mihomo)  printf 'https://github.com/MetaCubeX/mihomo/releases/download/v%s/%s' "$EASYNET_PIN_MIHOMO_VERSION" "$asset" ;;
        singbox) printf 'https://github.com/SagerNet/sing-box/releases/download/v%s/%s' "$EASYNET_PIN_SINGBOX_VERSION" "$asset" ;;
    esac
}

# ── 以下三个是"当前运行平台"的便捷封装（工具/校验脚本用） ──
easynet_client_pin_sha256() {
    easynet_client_pin_sha256_for "${1:-}" "$(easynet_client_platform)"
}

easynet_client_pin_asset() {
    easynet_client_pin_asset_for "${1:-}" "$(easynet_client_platform)"
}

easynet_client_pin_url() {
    easynet_client_pin_url_for "${1:-}" "$(easynet_client_platform)"
}

# Pinned SHA256 for a component on the current architecture.
# Prints nothing when the architecture is unsupported (caller decides).
easynet_pin_sha256() {
    local component="$1"
    local arch
    arch="$(detect_arch)"

    case "${component}:${arch}" in
        xray:x86_64)           printf '%s' "$EASYNET_PIN_XRAY_SHA256_X86_64" ;;
        xray:aarch64)          printf '%s' "$EASYNET_PIN_XRAY_SHA256_AARCH64" ;;
        hysteria2:x86_64)      printf '%s' "$EASYNET_PIN_HYSTERIA2_SHA256_X86_64" ;;
        hysteria2:aarch64)     printf '%s' "$EASYNET_PIN_HYSTERIA2_SHA256_AARCH64" ;;
        acme:*)                printf '%s' "$EASYNET_PIN_ACME_SHA256" ;;
        *)                     return 0 ;;
    esac
}

# Pinned release asset name for a component on the current architecture.
easynet_pin_asset() {
    local component="$1"
    local arch
    arch="$(detect_arch)"

    case "$component" in
        xray)
            case "$arch" in
                x86_64)  printf 'Xray-linux-64.zip' ;;
                aarch64) printf 'Xray-linux-arm64-v8a.zip' ;;
            esac
            ;;
        hysteria2)
            case "$arch" in
                x86_64)  printf 'hysteria-linux-amd64' ;;
                aarch64) printf 'hysteria-linux-arm64' ;;
            esac
            ;;
    esac
}

# easynet_resolve_pin <xray|hysteria2|acme>
# Resolves the effective "<version>|<sha256>" for a component, honouring user
# overrides, and refuses to continue when a version was overridden without a
# checksum (unless EASYNET_ALLOW_UNPINNED=1).
easynet_resolve_pin() {
    local component="$1"
    local version="" sha256=""

    case "$component" in
        xray)
            version="${EASYNET_XRAY_VERSION:-$EASYNET_PIN_XRAY_VERSION}"
            if [ "$version" = "$EASYNET_PIN_XRAY_VERSION" ]; then
                sha256="$(easynet_pin_sha256 xray)"
            else
                sha256="${EASYNET_XRAY_SHA256:-}"
            fi
            ;;
        hysteria2)
            version="${EASYNET_HYSTERIA2_VERSION:-$EASYNET_PIN_HYSTERIA2_VERSION}"
            if [ "$version" = "$EASYNET_PIN_HYSTERIA2_VERSION" ]; then
                sha256="$(easynet_pin_sha256 hysteria2)"
            else
                sha256="${EASYNET_HYSTERIA2_SHA256:-}"
            fi
            ;;
        acme)
            version="${EASYNET_ACME_VERSION:-$EASYNET_PIN_ACME_VERSION}"
            if [ "$version" = "$EASYNET_PIN_ACME_VERSION" ]; then
                sha256="$(easynet_pin_sha256 acme)"
            else
                sha256="${EASYNET_ACME_SHA256:-}"
            fi
            ;;
        *)
            if command -v log_error >/dev/null 2>&1; then
                log_error "未知的依赖组件: $component"
            fi
            return 1
            ;;
    esac

    if [ -z "$sha256" ]; then
        local hint="设置 EASYNET_ALLOW_UNPINNED=1 可跳过校验（不建议）"
        case "$component" in
            xray)        hint="请同时设置 EASYNET_XRAY_SHA256=<sha256>；$hint" ;;
            hysteria2)   hint="请同时设置 EASYNET_HYSTERIA2_SHA256=<sha256>；$hint" ;;
            acme)        hint="请同时设置 EASYNET_ACME_SHA256=<sha256>；$hint" ;;
        esac
        local message="无法校验 ${component} ${version} 的完整性（未提供 SHA256）。${hint}"
        if [ "${EASYNET_ALLOW_UNPINNED:-}" = "1" ]; then
            if command -v log_warn >/dev/null 2>&1; then
                log_warn "$message"
            fi
        else
            if command -v log_error >/dev/null 2>&1; then
                log_error "$message"
            fi
            return 1
        fi
    fi

    printf '%s|%s' "$version" "$sha256"
}

# Print the human-readable pin table (used by scripts/check_upstream_pins.sh and docs).
easynet_pin_table() {
    printf 'xray|%s|%s\n'        "$EASYNET_PIN_XRAY_VERSION" "${EASYNET_PIN_XRAY_SHA256_X86_64:0:12}"
    printf 'hysteria2|%s|%s\n'   "$EASYNET_PIN_HYSTERIA2_VERSION" "${EASYNET_PIN_HYSTERIA2_SHA256_X86_64:0:12}"
    printf 'acme|%s|%s\n'        "$EASYNET_PIN_ACME_VERSION" "${EASYNET_PIN_ACME_SHA256:0:12}"
    printf 'mihomo|%s|%s\n'      "$EASYNET_PIN_MIHOMO_VERSION" "${EASYNET_PIN_MIHOMO_SHA256_LINUX_AMD64:0:12}"
    printf 'sing-box|%s|%s\n'    "$EASYNET_PIN_SINGBOX_VERSION" "${EASYNET_PIN_SINGBOX_SHA256_LINUX_AMD64:0:12}"
}
