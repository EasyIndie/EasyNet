#!/usr/bin/env bats
setup() {
    root="$BATS_TEST_DIRNAME/../server"
    source "$root/core/env.sh"
    source "$root/core/migration.sh"
    export EASYNET_STATE_DIR="$BATS_TEST_TMPDIR/state"
}
fixture() {
    local file
    file=$(easynet_module_metadata_path "$1")
    mkdir -p "$(dirname "$file")"
    printf '{"module":"%s","enabled":%s,"secret":"NEVER_PRINT"}' "$1" "$2" >"$file"
}
@test "inventory reads enabled metadata only and preserves secrets" {
    fixture shadowsocks false
    run migration_inventory
    [ "$output" = inventory=empty ]
    fixture wireguard true
    run migration_inventory
    [[ "$output" == *inventory=legacy-only ]]
    fixture hysteria2 true
    run bash "$root/easynet" migration-status
    [ "$status" = 0 ]
    [[ "$output" == *inventory=mixed* && "$output" != *NEVER_PRINT* ]]
    fixture wireguard false
    run migration_inventory
    [[ "$output" == *inventory=supported-only ]]
    fixture shadowsocks broken
    run migration_inventory
    [ "$status" != 0 ]
    [[ "$output" != *NEVER_PRINT* ]]
}
@test "AWG unknown and missing versions never claim a fix" {
    run migration_awg_status "$BATS_TEST_TMPDIR/missing"
    [[ "$output" == *not-loaded* ]]
    run migration_awg_status "$BATS_TEST_TMPDIR"
    [[ "$output" == *unknown* ]]
    dpkg() { [[ "$2" == 3.1.20261113-02 && "$3" == ge && "$4" == 3.1.20261113-02 ]]; }
    echo v3.1.20261113-01 >"$BATS_TEST_TMPDIR/version"
    run migration_awg_status "$BATS_TEST_TMPDIR"
    [[ "$output" == *affected* ]]
    echo v3.1.20261113-02 >"$BATS_TEST_TMPDIR/version"
    run migration_awg_status "$BATS_TEST_TMPDIR"
    [[ "$output" == *patched* ]]
}
