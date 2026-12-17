#!/usr/bin/env bash
set -euo pipefail

# Installs the root launchd daemon for EasyNet macOS:
#   /Library/PrivilegedHelperTools/com.easynet.tunnelhelper
#   /Library/LaunchDaemons/com.easynet.tunnelhelper.plist
#   socket /var/run/easynet-helper.sock owned by the invoking user (mode 600)
#
# Run with sudo:  sudo ./install-helper.sh
# Dry-run plist:  ./install-helper.sh --print-plist

ROOT="$(cd "$(dirname "$0")" && pwd)"
APP_ROOT="$(cd "$ROOT/.." && pwd)"
LABEL="com.easynet.tunnelhelper"
HELPER_DST="/Library/PrivilegedHelperTools/$LABEL"
PLIST="/Library/LaunchDaemons/$LABEL.plist"
SOCKET="/var/run/easynet-helper.sock"
SING_BOX="${EASYNET_SINGBOX:-/opt/homebrew/bin/sing-box}"
SOCKET_UID="${SUDO_UID:-$(id -u)}"
LOG="/var/log/easynet-helper.log"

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
    <string>--sing-box</string><string>$SING_BOX</string>
    <string>--log</string><string>$LOG</string>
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

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
(cd "$APP_ROOT" && cargo build --release -p easynet-tunnel-helper)
install -o root -g wheel -m 0755 "$APP_ROOT/target/release/easynet-tunnel-helper" "$HELPER_DST"
render_plist > "$PLIST"
chown root:wheel "$PLIST"
chmod 0644 "$PLIST"
plutil -lint "$PLIST"
touch "$LOG"
chown root:wheel "$LOG"
chmod 0644 "$LOG"
rm -f "$SOCKET"
launchctl bootout "system/$LABEL" 2>/dev/null || true
launchctl bootstrap system "$PLIST"
launchctl enable "system/$LABEL"
echo "installed $LABEL (socket $SOCKET, owner uid $SOCKET_UID)"
