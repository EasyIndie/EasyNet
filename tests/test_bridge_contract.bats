#!/usr/bin/env bats

load test_helper

setup() {
    DIR="$(cd "$(dirname "$BATS_TEST_FILENAME")" && pwd)"
    PROJECT_ROOT="$(cd "$DIR/.." && pwd)"
    BRIDGE="$PROJECT_ROOT/core/mobile-bridge/src/lib.rs"
    CAPS="$PROJECT_ROOT/app/ui/nsh.json"
}

@test "every mobile bridge method is declared as a UI capability or is internal" {
    local method
    while IFS= read -r method; do
        [ -z "$method" ] && continue
        case "$method" in
            vpn.prepare|dns.oauth_exchange|state.migrate_secrets) continue ;;
        esac
        run jq -e --arg m "$method" '.capabilities.host | index($m) != null' "$CAPS"
        [ "$status" -eq 0 ] || {
            echo "missing capability for bridge method: $method" >&3
            return 1
        }
    done < <(sed -n '35,170p' "$BRIDGE" | rg -o '"[a-z]+\.[a-z_]+"' | tr -d '"' | sort -u)
}

@test "iOS, Android and macOS hosts implement all shared UI capabilities" {
    local method
    while IFS= read -r method; do
        [ -z "$method" ] && continue
        case "$method" in
            qr.scan|dns.oauth_login) continue ;;
        esac
        rg -q "\"${method//./\\.}\"" "$PROJECT_ROOT/app/ios/EasyNetHost/EmbedViewController.swift" || {
            echo "iOS host missing $method" >&3; return 1;
        }
        rg -q "\"${method//./\\.}\"" "$PROJECT_ROOT/app/android/src/com/easynet/android/MainActivity.kt" || {
            echo "Android host missing $method" >&3; return 1;
        }
    done < <(jq -r '.capabilities.host[]' "$CAPS")
    while IFS= read -r method; do
        [ -z "$method" ] && continue
        case "$method" in
            qr.scan|dns.oauth_login) continue ;;
        esac
        rg -q "\"${method//./\\.}\"" "$PROJECT_ROOT/app/macos/host/src/main.rs" || {
            echo "macOS host missing $method" >&3; return 1;
        }
    done < <(jq -r '.capabilities.host[]' "$CAPS")
}
