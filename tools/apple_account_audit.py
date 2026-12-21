#!/usr/bin/env python3
"""Read-only audit of Apple Developer / App Store Connect resources via the official API."""

import base64
import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.appstoreconnect.apple.com/v1"


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def asc_token(issuer: str, key_id: str, key_path: str) -> str:
    header = b64url(json.dumps({"alg": "ES256", "kid": key_id, "typ": "JWT"}).encode())
    now = int(time.time())
    payload = b64url(
        json.dumps(
            {"iss": issuer, "iat": now, "exp": now + 1200, "aud": "appstoreconnect-v1"}
        ).encode()
    )
    message = f"{header}.{payload}".encode()
    der = subprocess.run(
        ["openssl", "dgst", "-sha256", "-sign", key_path],
        input=message,
        capture_output=True,
        check=True,
    ).stdout
    pos = 2
    parts = []
    for _ in range(2):
        length = der[pos + 1]
        value = der[pos + 2 : pos + 2 + length]
        parts.append(value.lstrip(b"\0").rjust(32, b"\0"))
        pos += 2 + length
    return f"{header}.{payload}.{b64url(parts[0] + parts[1])}"


class Client:
    def __init__(self, token: str):
        self.token = token
        self.token_created = time.time()

    def _refresh_if_needed(self):
        if time.time() - self.token_created > 900:
            key_path = os.environ["ASC_KEY_PATH"]
            self.token = asc_token(
                os.environ["ASC_ISSUER_ID"], os.environ["ASC_KEY_ID"], key_path
            )
            self.token_created = time.time()

    def get_all(self, path: str, params=None):
        items = []
        included = []
        url = API + path
        if params:
            url += "?" + urllib.parse.urlencode(params)
        while url:
            self._refresh_if_needed()
            request = urllib.request.Request(
                url, headers={"Authorization": f"Bearer {self.token}"}
            )
            try:
                with urllib.request.urlopen(request, timeout=60) as response:
                    payload = json.loads(response.read())
            except urllib.error.HTTPError as error:
                detail = error.read().decode(errors="replace")
                raise SystemExit(f"GET {path} failed: HTTP {error.code}: {detail[:500]}")
            items.extend(payload.get("data", []))
            included.extend(payload.get("included", []))
            url = payload.get("links", {}).get("next")
        return items, included


def main():
    key_path = os.environ.get("ASC_KEY_PATH")
    if not key_path:
        key = os.environ["ASC_KEY"]
        if "BEGIN PRIVATE KEY" not in key:
            key = base64.b64decode(key).decode()
        key_path = "/tmp/easynet-asc-audit-key.p8"
        with open(key_path, "w") as handle:
            handle.write(key)
        os.chmod(key_path, 0o600)
    client = Client(
        asc_token(os.environ["ASC_ISSUER_ID"], os.environ["ASC_KEY_ID"], key_path)
    )

    certs, _ = client.get_all("/certificates", {"limit": 200})
    print("== Certificates ==")
    for item in sorted(
        certs, key=lambda x: (x["attributes"].get("certificateType", ""), x["attributes"].get("name", ""))
    ):
        attrs = item["attributes"]
        print(
            "  "
            + " | ".join(
                [
                    str(attrs.get("certificateType", "")),
                    str(attrs.get("name", "")),
                    "expires " + str(attrs.get("expirationDate", "")),
                    "platform " + str(attrs.get("platform", "")),
                ]
            )
        )

    bundles, bundle_caps = client.get_all(
        "/bundleIds", {"limit": 200, "include": "bundleIdCapabilities"}
    )
    caps_by_bundle = {}
    for item in bundle_caps:
        if item.get("type") == "bundleIdCapabilities":
            caps_by_bundle.setdefault(item.get("id"), []).append(
                item.get("attributes", {}).get("capabilityType", "")
            )
    print("\n== Bundle IDs (com.easynet.*) ==")
    for item in bundles:
        attrs = item["attributes"]
        identifier = attrs.get("identifier", "")
        if not identifier.startswith("com.easynet."):
            continue
        print(
            f"  {identifier} | platform {attrs.get('platform', '')} | name {attrs.get('name', '')}"
        )
        for cap in sorted(item.get("relationships", {}).get("bundleIdCapabilities", {}).get("data", [])):
            pass
    # capability list via direct fetch per bundle for compatibility
    for item in bundles:
        attrs = item["attributes"]
        identifier = attrs.get("identifier", "")
        if not identifier.startswith("com.easynet."):
            continue
        caps, _ = client.get_all(f"/bundleIds/{item['id']}/bundleIdCapabilities", {"limit": 200})
        names = sorted(c["attributes"]["capabilityType"] for c in caps)
        print(f"    capabilities: {', '.join(names) if names else '(none)'}")

    profiles, profile_bundles = client.get_all(
        "/profiles", {"limit": 200, "include": "bundleId"}
    )
    bundle_lookup = {
        item["id"]: item.get("attributes", {}).get("identifier", "")
        for item in profile_bundles
        if item.get("type") == "bundleIds"
    }
    print("\n== Profiles (com.easynet.*) ==")
    for item in sorted(profiles, key=lambda x: x["attributes"].get("name", "")):
        attrs = item["attributes"]
        bundle_ref = (
            item.get("relationships", {})
            .get("bundleId", {})
            .get("data", {})
            .get("id", "")
        )
        bundle_id = bundle_lookup.get(bundle_ref, bundle_ref)
        if not str(bundle_id).startswith("com.easynet."):
            continue
        print(
            "  "
            + " | ".join(
                [
                    str(attrs.get("name", "")),
                    str(attrs.get("profileType", "")),
                    str(attrs.get("profileState", "")),
                    "expires " + str(attrs.get("expirationDate", "")),
                    str(bundle_id),
                ]
            )
        )

    apps, app_versions = client.get_all(
        "/apps", {"limit": 200, "include": "appStoreVersions", "limit[appStoreVersions]": 20}
    )
    versions_by_app = {}
    for item in app_versions:
        if item.get("type") == "appStoreVersions":
            parent = item.get("relationships", {}).get("app", {}).get("data", {}).get("id", "")
            versions_by_app.setdefault(parent, []).append(item.get("attributes", {}))
    print("\n== Apps ==")
    for item in apps:
        attrs = item["attributes"]
        bundle_id = attrs.get("bundleId", "")
        if not bundle_id.startswith("com.easynet."):
            continue
        versions = versions_by_app.get(item["id"], [])
        summary = ", ".join(
            f"{v.get('platform', '')}:{v.get('versionString', '')}:{v.get('appStoreState', '')}"
            for v in versions
        )
        print(
            f"  {attrs.get('name', '')} | bundle {bundle_id} | sku {attrs.get('sku', '')} | versions: {summary or '(none)'}"
        )


if __name__ == "__main__":
    main()
