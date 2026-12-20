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
  inspect-assets)
    VERSION_LOC=4c675699-ccde-470e-a224-64580c3ebc11
    echo "=== screenshot placement groups ==="
    asc asset-placement-groups list --placement-type APP_SCREENSHOT --pretty
    echo "=== current placements ==="
    asc asset-placements list --localization-id "$VERSION_LOC" --pretty || true
    echo "=== current images ==="
    asc asset-images list --library-id "$APP_ID" --pretty || true
    ;;
  attach-build-13)
    VERSION_ID=e595792a-9645-42d5-bd7b-d462efdd6647
    BUILDS=$(asc builds list --app-id "$APP_ID" --platform ios --limit 10 --output json)
    printf '%s' "$BUILDS" | jq -r '.data[] | [.buildNumber, .version, .processingState, .id] | @tsv'
    BUILD_ID=$(printf '%s' "$BUILDS" | jq -r '.data[] | select(.buildNumber=="13" and .version=="0.9.0") | .id' | head -n1)
    echo "BUILD_ID=$BUILD_ID"
    test -n "$BUILD_ID"
    asc versions set-build --version-id "$VERSION_ID" --build-id "$BUILD_ID" --pretty
    echo "=== readiness ==="
    asc versions check-readiness --version-id "$VERSION_ID" --pretty || true
    ;;
  upload-screenshots)
    VERSION_LOC=4c675699-ccde-470e-a224-64580c3ebc11
    OUT=$(asc asset-images upload --library-id "$APP_ID" --file docs/assets/store/ios/01-connect.png --reference-name "connect-home" --wait --pretty)
    echo "$OUT"
    IMAGE_ID=$(printf '%s' "$OUT" | jq -r '.data[0].id // .id // empty' 2>/dev/null || true)
    if [[ -z "$IMAGE_ID" || "$IMAGE_ID" == "$APP_ID" ]]; then
      IMAGE_ID=$(printf '%s' "$OUT" | grep -o '"id" *: *"[^"]*"' | sed 's/.*"id" *: *"//;s/"$//' | grep -v "^$APP_ID$" | head -n1)
    fi
    echo "IMAGE_ID=$IMAGE_ID"
    test -n "$IMAGE_ID"
    asc asset-placements create --localization-id "$VERSION_LOC" --image-id "$IMAGE_ID" --placement-type APP_SCREENSHOT --placement-group IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE --pretty
    echo "=== readiness ==="
    asc versions check-readiness --version-id e595792a-9645-42d5-bd7b-d462efdd6647 --pretty || true
    ;;
  sync)
    VERSION_ID=e595792a-9645-42d5-bd7b-d462efdd6647
    APP_INFO_ID=5d32a7e1-4cfb-41e3-9e10-656c57c2ef92
    APP_INFO_LOC=920370b3-0d27-4e2e-bdae-0ab05ebf42ee
    VERSION_LOC=4c675699-ccde-470e-a224-64580c3ebc11
    BUILD_ID=2bf2f745-8757-4908-a118-f08112c9d177
    BETA_GROUP_ID=eab16cf3-cb3a-428c-9d74-b7b2401b6582

    asc versions update --version-id "$VERSION_ID" --version 0.9.0 --copyright "2026 EasyIndie"
    asc app-info-localizations update       --localization-id "$APP_INFO_LOC"       --name "EasyNet Connect"       --subtitle "Manage your own VPS"       --privacy-policy-url "https://easynet.jokerhub.cn/privacy.html"
    asc apps update --app-id "$APP_ID" --content-rights-declaration DOES_NOT_USE_THIRD_PARTY_CONTENT

    read -r -d '' DESC <<'DESC' || true
EasyNet Connect is a local-first manager for your own VPS and self-hosted server.

Features:
- Add your own server with SSH key authentication and host-key verification
- Check server readiness, deploy the EasyNet server, view status and logs
- Import compatible subscription links or scan their QR codes (HTTPS only), with strict protocol and certificate checks and safety filtering
- Fetch client profiles and connect to your server using sing-box
- Create, restore and manage server backups
- Track cloud costs
- Provision and manage a Vultr instance (BYOC) and automate Cloudflare DNS records (free DNS permissions only)
- Keep credentials, profiles, backups and cost data on your device with no EasyNet account
- Keys and sensitive local data are encrypted with Keychain/Keystore-backed keys

Requirements:
- A VPS or server that you control and run the EasyNet server on
- SSH access to that server
- Optional cloud/DNS features require your own Vultr/Cloudflare API credentials or an HTTPS subscription URL

EasyNet Connect does not provide hosted servers, network nodes or a managed network service. It does not collect analytics, advertising data or account information.
DESC

    read -r -d '' WHATS <<'WHATSNEW' || true
EasyNet 0.9.0
- Universal client profiles: import HTTPS subscriptions or scan QR codes on iOS, Android and macOS, with protocol safety checks and sanitized configurations.
- New guided setup for creating and connecting to your own VPS.
- Encrypted local state with Keychain/Keystore-backed keys.
- Backup/restore improvements, Cloudflare OAuth refresh and safer deployment.
- Bug fixes and performance improvements.
WHATSNEW

    asc version-localizations update \
      --localization-id "$VERSION_LOC" \
      --description "$DESC" \
      --keywords "VPS,SSH,server,self-hosted,deploy,backup,DNS,cloud,manager,ops" \
      --promotional-text "Local-first manager for your own VPS: deploy, connect, import subscriptions, manage backups, cloud instances and DNS without a central account." \
      --support-url "https://easynet.jokerhub.cn/support.html" \
      --marketing-url "https://easynet.jokerhub.cn/"

    asc versions set-build --version-id "$VERSION_ID" --build-id "$BUILD_ID"
    # Internal TestFlight group automatically receives all valid builds; no assignment needed.
    asc version-localizations update --localization-id "$VERSION_LOC" --whats-new "$WHATS" || true

    asc beta-app-localizations create --app-id "$APP_ID" --locale en-US \
      --description "EasyNet Connect beta. Local-first manager for your own VPS and self-hosted server. Build 12 adds QR subscription scanning on all platforms, encrypted local state and guided setup." \
      --marketing-url "https://easynet.jokerhub.cn/" \
      --privacy-policy-url "https://easynet.jokerhub.cn/privacy.html" || true
    asc builds update-beta-notes --build-id "$BUILD_ID" --locale en-US \
      --notes "0.9.0 (12): subscription import and QR scanning on iOS, Android and macOS; guided VPS setup; encrypted local state; backup/restore and deployment fixes." || true

    read -r -d '' REVIEW_NOTES <<'NOTES' || true
EasyNet Connect is a local-first VPS management app. There is no app account or hosted service; all credentials stay on the device. To evaluate: 1) Generate the built-in SSH key in Settings and add its public key to a VPS you control. 2) Add or create a server, trust its host key, and deploy. 3) Connect with the built-in tunnel. Cloud/DNS and subscription features are optional and require the reviewer's own credentials or an HTTPS subscription URL. A temporary review VPS can be provided on request.
NOTES

    asc version-review-detail update --version-id "$VERSION_ID" \
      --demo-account-required false --notes "$REVIEW_NOTES" || true

    echo "=== readiness ==="
    asc versions check-readiness --version-id "$VERSION_ID" --pretty || true
    ;;
  *)
    echo "unknown task: $TASK" >&2
    exit 2
    ;;
esac
