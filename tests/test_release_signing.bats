#!/usr/bin/env bats

load test_helper

setup() {
    DIR="$(cd "$(dirname "$BATS_TEST_FILENAME")" && pwd)"
    PROJECT_ROOT="$(cd "$DIR/.." && pwd)"
}

@test "release workflow signs all release assets with keyless cosign" {
    local workflow="$PROJECT_ROOT/.github/workflows/tests.yml"
    rg -q "sigstore/cosign-installer@[0-9a-f]{40}" "$workflow"
    rg -q "cosign-release: v3\." "$workflow"
    rg -q "cosign sign-blob --yes" "$workflow"
    rg -q -- "--bundle" "$workflow"
    rg -q "sigstore\.json" "$workflow"
    rg -q "id-token: write" "$workflow"
    rg -q "easynet-install\.sh\.sigstore\.json" "$workflow"
    rg -q "easynet\.tar\.gz\.sigstore\.json" "$workflow"
    rg -q "Validate config generation" "$workflow"
    rg -q "needs: \[automated-tests, client-config-validation, secret-scan\]" "$workflow"
}

@test "setup installer supports independent pinned tarball checksum" {
    rg -q "EASYNET_TARBALL_SHA256" "$PROJECT_ROOT/server/install.sh"
    rg -q "EASYNET_TARBALL_SHA256" "$PROJECT_ROOT/.env.example"
    rg -q "cosign verify-blob" "$PROJECT_ROOT/docs/release-signing.md"
    rg -q -- "--bundle easynet.tar.gz.sigstore.json" "$PROJECT_ROOT/docs/release-signing.md"
}

@test "CI runs mobile compile checks" {
    rg -q "android-compile:" "$PROJECT_ROOT/.github/workflows/core.yml"
    rg -q "ios-compile:" "$PROJECT_ROOT/.github/workflows/core.yml"
    rg -q "app/android/build-android.sh" "$PROJECT_ROOT/.github/workflows/core.yml"
    rg -q "app/ios/build-ios.sh --simulator --debug" "$PROJECT_ROOT/.github/workflows/core.yml"
}
