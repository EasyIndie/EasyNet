#!/bin/bash
# shellcheck disable=SC2034  # sourced by orchestrators
# EasyNet protocol manifest - sourced by orchestrators
# Static metadata for the Xray + Reality module.

MANIFEST_VERSION=1
MODULE_NAME="xray-reality"
MODULE_DISPLAY_NAME="Xray+Reality"
MODULE_PROTOCOL="vless"
MODULE_CLASH_TYPE="vless"
MODULE_SINGBOX_TYPE="vless"
MODULE_SECURITY_RANK=10
MODULE_DEFAULT_PORT=8443
MODULE_EDGE_MODE="none"
MODULE_PROFILES="strict balanced compat"
# Where this protocol keeps its on-disk configuration (indexed by ~/.easynet)
MODULE_CONFIG_DIR="/usr/local/etc/xray"
MODULE_SYSTEMD_SERVICES=("xray")
MODULE_PIN="xray"
MODULE_BINARY="/usr/local/bin/xray"
MODULE_CAPABILITIES="tcp reality xhttp uri clash"
