#!/usr/bin/env bash
set -euo pipefail

# UI hot reload on a paired iPhone:
# - serves app/ui with `nsh dev --server-only`
# - launches the installed EasyNet host pointed at the dev server
# - the Swift host and Rust core are NOT rebuilt; only TSX changes hot-reload
#
# Requirements: Mac and iPhone on the same LAN.
# First time / after native changes: ./app/ios/dev-hot.sh --build
# (builds and installs the host with NativeShellDev for dev-server support).
# Override: EASYNET_DEV_HOST=<mac-lan-ip> EASYNET_DEV_PORT=8790 EASYNET_DEVICE_ID=<udid>

ROOT="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
if [[ "${1:-}" == "--build" ]]; then
  "$ROOT/build-ios.sh" --device --dev
fi
DEVICE_ID="${EASYNET_DEVICE_ID:-00008110-0001712226A0401E}"
PORT="${EASYNET_DEV_PORT:-8790}"
HOST="${EASYNET_DEV_HOST:-$(ipconfig getifaddr en0 2>/dev/null || true)}"
if [[ -z "$HOST" ]]; then
  HOST="$(ipconfig getifaddr en1 2>/dev/null || true)"
fi
if [[ -z "$HOST" ]]; then
  echo "无法检测 Mac 局域网 IP；请设置 EASYNET_DEV_HOST" >&2
  exit 1
fi
URL="ws://${HOST}:${PORT}/ws"
LOG="${TMPDIR:-/tmp}/easynet-nsh-dev.log"

echo "启动 NSH dev server: $URL"
(cd "$REPO_ROOT/app/ui" && nsh dev --server-only --host 0.0.0.0 --port "$PORT" --auto-reload >"$LOG" 2>&1) &
DEV_PID=$!
cleanup() {
  kill "$DEV_PID" 2>/dev/null || true
  wait "$DEV_PID" 2>/dev/null || true
}
trap cleanup EXIT INT TERM
for _ in $(seq 1 30); do
  if grep -q 'dev server ws://' "$LOG" 2>/dev/null; then break; fi
  sleep 0.5
done
cat "$LOG"
xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing \
  com.easynet.app -- --easynet-dev-server "$URL" >/dev/null
echo "已启动热重载：修改 app/ui/*.tsx 会自动更新手机界面；Ctrl-C 结束"
tail -f "$LOG"
