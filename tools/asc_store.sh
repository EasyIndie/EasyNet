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
  inspect-detail)
    VERSION_ID=e595792a-9645-42d5-bd7b-d462efdd6647
    APP_INFO_ID=5d32a7e1-4cfb-41e3-9e10-656c57c2ef92
    echo "=== version localizations ==="
    asc version-localizations list --version-id "$VERSION_ID" --pretty
    echo "=== app info localizations ==="
    asc app-info-localizations list --app-info-id "$APP_INFO_ID" --pretty
    echo "=== review detail ==="
    asc version-review-detail get --version-id "$VERSION_ID" --pretty || true
    echo "=== age rating ==="
    asc age-rating get --app-info-id "$APP_INFO_ID" --pretty
    echo "=== asset library ==="
    asc asset-library get --app-id "$APP_ID" --pretty || true
    echo "=== beta groups ==="
    asc testflight groups list --app-id "$APP_ID" --pretty || true
    echo "=== app availability ==="
    asc app-availability get --app-id "$APP_ID" --pretty 2>/dev/null || true
    ;;
  *)
    echo "unknown task: $TASK" >&2
    exit 2
    ;;
esac
