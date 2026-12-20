#!/usr/bin/env bash
set -euo pipefail

APP_ID="${APP_ID:-6849073043}"
TASK="${1:-inspect}"
shift || true

case "$TASK" in
  inspect)
    echo "=== apps ==="
    asc apps list --pretty
    echo "=== versions ==="
    asc versions list --app-id "$APP_ID" --pretty
    echo "=== builds (iOS) ==="
    asc builds list --app-id "$APP_ID" --platform ios --limit 20 --pretty
    echo "=== app infos ==="
    asc app-infos list --app-id "$APP_ID" --pretty
    echo "=== beta app localizations ==="
    asc beta-app-localizations list --app-id "$APP_ID" --pretty || true
    echo "=== review submissions ==="
    asc review-submissions list --app-id "$APP_ID" --pretty 2>/dev/null || true
    ;;
  *)
    echo "unknown task: $TASK" >&2
    exit 2
    ;;
esac
