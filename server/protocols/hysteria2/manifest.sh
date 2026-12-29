#!/bin/bash
# shellcheck disable=SC2034  # sourced by orchestrators
# EasyNet protocol manifest - sourced by orchestrators
# Static metadata for the Hysteria2 module.

MANIFEST_VERSION=1
MODULE_NAME="hysteria2"
MODULE_DISPLAY_NAME="Hysteria2"
MODULE_PROTOCOL="hysteria2"
MODULE_CLASH_TYPE="hysteria2"
MODULE_SINGBOX_TYPE="hysteria2"
MODULE_SECURITY_RANK=20
MODULE_DEFAULT_PORT=443
MODULE_EDGE_MODE="shared_tls"
MODULE_PROFILES="balanced compat"
# Where this protocol keeps its on-disk configuration (indexed by ~/.easynet)
MODULE_CONFIG_DIR="/etc/hysteria"
MODULE_SYSTEMD_SERVICES=("hysteria-server.service")
MODULE_PIN="hysteria2"
MODULE_BINARY="/usr/local/bin/hysteria"
MODULE_CAPABILITIES="udp quic tls salamander port-hopping uri clash singbox"
