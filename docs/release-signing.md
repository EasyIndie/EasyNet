# Release signing and verification

GitHub Releases contain the install tarball, checksum file and bootstrap installer,
plus keyless Sigstore bundles (`.sigstore.json`, containing signature and
short-lived certificate) produced by the `Tests` workflow using GitHub Actions OIDC.

## Verify a release asset

Install [cosign](https://docs.sigstore.dev/cosign/installation/) and run:

```sh
TAG=0.9.0
curl -fsSLO "https://github.com/EasyIndie/EasyNet/releases/download/${TAG}/easynet.tar.gz"
curl -fsSLO "https://github.com/EasyIndie/EasyNet/releases/download/${TAG}/easynet.tar.gz.sigstore.json"
curl -fsSLO "https://github.com/EasyIndie/EasyNet/releases/download/${TAG}/easynet.tar.gz.sha256"

sha256sum -c easynet.tar.gz.sha256
cosign verify-blob easynet.tar.gz \
  --bundle easynet.tar.gz.sigstore.json \
  --certificate-identity-regexp "https://github.com/EasyIndie/EasyNet/.github/workflows/tests.yml@refs/tags/.*" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com"
```

For an extra independent pin, set `EASYNET_TARBALL_SHA256=<hex>` when running
`install.sh`; verification then uses that value instead of the sidecar checksum file.
`EASYNET_TARBALL_SHA256` can also be combined with cosign verification in CI/deployment
scripts. The bootstrap installer is unsigned by itself; verify its signature before
running it if you need end-to-end provenance.
