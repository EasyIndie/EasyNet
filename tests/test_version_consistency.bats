#!/usr/bin/env bats

load test_helper

setup() {
    DIR="$(cd "$(dirname "$BATS_TEST_FILENAME")" && pwd)"
    PROJECT_ROOT="$(cd "$DIR/.." && pwd)"
}

@test "VERSION is consistent across Rust, UI, iOS, Android and workflows" {
    run bash "$PROJECT_ROOT/server/check_version_consistency.sh"
    [ "$status" -eq 0 ]
}
