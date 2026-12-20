#!/usr/bin/env bash
set -euo pipefail

# Installs the root launchd daemon for EasyNet macOS:
#   /Library/PrivilegedHelperTools/com.easynet.tunnelhelper
#   /Library/PrivilegedHelperTools/com.easynet.singbox
#   /Library/LaunchDaemons/com.easynet.tunnelhelper.plist
#   socket /var/run/easynet-helper.sock owned by the invoking/console user (mode 600)
#
# Works both from a packaged EasyNet.app Resources directory (bundled
# easynet-tunnel-helper + sing-box) and from the source checkout.
#
# Run with sudo:  sudo ./install-helper.sh
# Dry-run plist:  ./install-helper.sh --print-plist

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
LABEL="com.easynet.tunnelhelper"
HELPER_DST="/Library/PrivilegedHelperTools/$LABEL"
SING_BOX_DST="/Library/PrivilegedHelperTools/com.easynet.singbox"
PLIST="/Library/LaunchDaemons/$LABEL.plist"
SOCKET="/var/run/easynet-helper.sock"
SOCKET_UID="${EASYNET_SOCKET_UID:-${SUDO_UID:-}}"
if [[ -z "$SOCKET_UID" || "$SOCKET_UID" == "0" ]]; then
  if [[ "$(id -u)" -eq 0 ]]; then
    SOCKET_UID="$(/usr/bin/stat -f %u /dev/console 2>/dev/null || true)"
    if [[ -z "$SOCKET_UID" || "$SOCKET_UID" == "0" ]]; then
      SOCKET_UID="$(dscl . -list /Users UniqueID 2>/dev/null | awk '$2 >= 501 && $2 < 65534 { print $2; exit }' || true)"
    fi
  else
    SOCKET_UID="$(id -u)"
  fi
fi
if [[ -z "$SOCKET_UID" || "$SOCKET_UID" == "0" ]]; then
  echo "cannot determine a non-root console user for the helper socket; set EASYNET_SOCKET_UID" >&2
  exit 1
fi
LOG="/var/log/easynet-helper.log"
REQUIREMENT_FILE="/Library/PrivilegedHelperTools/$LABEL.require"

if [[ -x "$ROOT/easynet-tunnel-helper" && -x "$ROOT/sing-box" ]]; then
  BUNDLED=1
  HELPER_SRC="$ROOT/easynet-tunnel-helper"
  SING_BOX_SRC="$ROOT/sing-box"
else
  BUNDLED=0
  HELPER_SRC="$APP_ROOT/target/release/easynet-tunnel-helper"
  SING_BOX_SRC="${EASYNET_SINGBOX:-/opt/homebrew/bin/sing-box}"
fi

render_plist() {
  cat <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>$HELPER_DST</string>
    <string>serve</string>
    <string>--socket</string><string>$SOCKET</string>
    <string>--socket-uid</string><string>$SOCKET_UID</string>
    <string>--sing-box</string><string>$SING_BOX_DST</string>
    <string>--log</string><string>$LOG</string>
    <string>--host-requirement</string><string>$REQUIREMENT_FILE</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>$LOG</string>
  <key>StandardErrorPath</key><string>$LOG</string>
</dict>
</plist>
PLIST
}

if [[ "${1:-}" == "--print-plist" ]]; then
  render_plist
  exit 0
fi
if [[ "$(id -u)" -ne 0 ]]; then
  echo "run with sudo: sudo $0" >&2
  exit 1
fi
if [[ ! -x "$SING_BOX_SRC" ]]; then
  echo "sing-box not found: $SING_BOX_SRC" >&2
  exit 1
fi

HOST_APP=""
if [[ "$BUNDLED" -eq 1 && -f "$ROOT/../Info.plist" && -f "$ROOT/../../Contents/Info.plist" ]]; then
  HOST_APP="$(cd "$ROOT/../.." && pwd)"
elif [[ "$BUNDLED" -eq 1 && -f "$ROOT/../Info.plist" ]]; then
  HOST_APP="$(cd "$ROOT/.." && pwd)"
fi
HOST_REQUIREMENT="${EASYNET_HOST_REQUIREMENT:-}"
if [[ -z "$HOST_REQUIREMENT" && -n "$HOST_APP" ]]; then
  HOST_REQUIREMENT="$(codesign -d -r- "$HOST_APP" 2>&1 | sed -n 's/^designated => //p' | head -n1 || true)"
fi
if [[ -z "$HOST_REQUIREMENT" && "$BUNDLED" -eq 1 ]]; then
  echo "cannot read host app designated requirement from ${HOST_APP:-unknown}; refusing to install an unrestricted root helper" >&2
  exit 1
fi
if [[ -z "$HOST_REQUIREMENT" ]]; then
  HOST_REQUIREMENT='identifier "com.easynet.macos"'
  echo "warning: dev/source install uses identifier-only host requirement" >&2
fi

if [[ "$BUNDLED" -eq 1 ]]; then
  HELPER_BUILT="$HELPER_SRC"
else
  export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
  (cd "$APP_ROOT" && cargo build --release -p easynet-tunnel-helper)
  HELPER_BUILT="$HELPER_SRC"
fi

install -d -o root -g wheel -m 0755 "/Library/PrivilegedHelperTools"
install -o root -g wheel -m 0755 "$HELPER_BUILT" "$HELPER_DST"
install -o root -g wheel -m 0755 "$SING_BOX_SRC" "$SING_BOX_DST"
printf '%s\n' "$HOST_REQUIREMENT" > "$REQUIREMENT_FILE"
chown root:wheel "$REQUIREMENT_FILE"
chmod 0600 "$REQUIREMENT_FILE"
render_plist > "$PLIST"
chown root:wheel "$PLIST"
chmod 0644 "$PLIST"
plutil -lint "$PLIST"
touch "$LOG"
chown root:wheel "$LOG"
chmod 0600 "$LOG"
rm -f "$SOCKET"
launchctl bootout "system/$LABEL" 2>/dev/null || true
launchctl bootstrap system "$PLIST"
launchctl enable "system/$LABEL"
echo "installed $LABEL (socket $SOCKET, owner uid $SOCKET_UID, sing-box $SING_BOX_DST)"
