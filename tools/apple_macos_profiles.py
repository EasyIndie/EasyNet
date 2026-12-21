#!/usr/bin/env python3
"""Create/reuse unified EasyNet Apple bundle capabilities and profiles (Developer ID / App Store / iOS).

Requires APPLE_ASC_API_KEY(_ISSUER_ID/_KEY_ID) or ASC_* env vars and the
signing identity SHA-1 in SIGN_SHA1. Profiles are written outside git and
must be stored as repository secrets, never committed.
"""

import argparse
import base64
import hashlib
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

API = "https://api.appstoreconnect.apple.com/v1"
BUNDLES = {
    "com.easynet.app": {
        "stems": {
            "developer-id": "EasyNet-macos-app",
            "appstore": "EasyNet-macos-app-appstore",
            "ios": "EasyNet-ios-app",
        },
        "name": "EasyNet App",
        "capabilities": ["SYSTEM_EXTENSION_INSTALL", "NETWORK_EXTENSIONS"],
    },
    "com.easynet.app.tunnel": {
        "stems": {
            "developer-id": "EasyNet-macos-tunnel",
            "appstore": "EasyNet-macos-tunnel-appstore",
            "ios": "EasyNet-ios-tunnel",
        },
        "name": "EasyNet Tunnel",
        "capabilities": ["NETWORK_EXTENSIONS"],
    },
}
DISTRIBUTIONS = {
    "developer-id": {
        "profile_type": "MAC_APP_DIRECT",
        "label": "Developer ID",
    },
    "appstore": {
        "profile_type": "MAC_APP_STORE",
        "label": "App Store",
    },
    "ios": {
        "profile_type": "IOS_APP_STORE",
        "label": "iOS App Store",
    },
}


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
    # Convert DER SEQUENCE(INTEGER r, INTEGER s) to JWT raw r||s.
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

    def call(self, method: str, path: str, body=None):
        request = urllib.request.Request(
            API + path,
            method=method,
            data=json.dumps(body).encode() if body is not None else None,
            headers={
                "Authorization": f"Bearer {self.token}",
                "Content-Type": "application/json",
            },
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                raw = response.read()
                return json.loads(raw) if raw else {}
        except urllib.error.HTTPError as error:
            detail = error.read().decode(errors="replace")
            raise SystemExit(
                f"{method} {path.split('?')[0]} failed: HTTP {error.code}: {detail[:600]}"
            ) from error


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument(
        "--distribution",
        choices=["developer-id", "appstore", "ios"],
        default="developer-id",
        help="Which macOS distribution profile type to create/reuse",
    )
    args = parser.parse_args()
    out = os.path.abspath(os.path.expanduser(args.out))
    os.makedirs(out, mode=0o700, exist_ok=True)

    key_path = os.environ.get("ASC_KEY_PATH")
    if not key_path:
        key = os.environ["ASC_KEY"]
        if "BEGIN PRIVATE KEY" not in key:
            key = base64.b64decode(key).decode()
        key_path = "/tmp/easynet-asc-key.p8"
        with open(key_path, "w") as handle:
            handle.write(key)
        os.chmod(key_path, 0o600)
    client = Client(
        asc_token(
            os.environ["ASC_ISSUER_ID"],
            os.environ["ASC_KEY_ID"],
            key_path,
        )
    )

    sign_sha1 = os.environ["SIGN_SHA1"].upper()
    cert = None
    for item in client.call("GET", "/certificates?limit=200")["data"]:
        der = base64.b64decode(item["attributes"]["certificateContent"])
        if hashlib.sha1(der).hexdigest().upper() == sign_sha1:
            cert = item
            break
    if not cert:
        raise SystemExit("no App Store Connect certificate matches SIGN_SHA1")
    cert_id = cert["id"]
    print(f"signing certificate: {cert_id} {cert['attributes']['name']}")

    selected = [args.distribution]
    for dist_name in selected:
        dist = DISTRIBUTIONS[dist_name]
        for identifier, spec in BUNDLES.items():
            profile_name = f"{spec['name']} {dist['label']}"
            found = client.call(
                "GET", f"/bundleIds?limit=200&filter%5Bidentifier%5D={identifier}"
            )["data"]
            found = [item for item in found if item["attributes"]["identifier"] == identifier]
            if found:
                bundle_id = found[0]["id"]
                print(f"{identifier}: existing bundle id {bundle_id}")
            else:
                created = client.call(
                    "POST",
                    "/bundleIds",
                    {
                        "data": {
                            "type": "bundleIds",
                            "attributes": {
                                "identifier": identifier,
                                "name": spec["name"],
                                "platform": "UNIVERSAL",
                            },
                        }
                    },
                )
                bundle_id = created["data"]["id"]
                print(f"{identifier}: created bundle id {bundle_id}")

            capabilities = {
                item["attributes"]["capabilityType"]
                for item in client.call(
                    "GET", f"/bundleIds/{bundle_id}/bundleIdCapabilities"
                )["data"]
            }
            for capability in spec["capabilities"]:
                if capability in capabilities:
                    print(f"  capability {capability}: already enabled")
                    continue
                client.call(
                    "POST",
                    "/bundleIdCapabilities",
                    {
                        "data": {
                            "type": "bundleIdCapabilities",
                            "attributes": {"capabilityType": capability},
                            "relationships": {
                                "bundleId": {
                                    "data": {"type": "bundleIds", "id": bundle_id}
                                }
                            },
                        }
                    },
                )
                print(f"  capability {capability}: enabled")

            profiles = client.call("GET", f"/bundleIds/{bundle_id}/profiles")["data"]
            profile = next(
                (
                    item
                    for item in profiles
                    if item["attributes"]["name"] == profile_name
                    and item["attributes"]["profileState"] == "ACTIVE"
                    and item["attributes"]["profileType"] == dist["profile_type"]
                ),
                None,
            )
            if profile:
                certs = client.call(
                    "GET", f"/profiles/{profile['id']}/certificates"
                )["data"]
                if cert_id not in [item["id"] for item in certs]:
                    raise SystemExit(
                        f"profile {profile['id']} exists without signing certificate; delete it first"
                    )
                profile = client.call("GET", f"/profiles/{profile['id']}")["data"]
                print(f"  profile {profile['id']} ({profile_name}): reused")
            else:
                created = client.call(
                    "POST",
                    "/profiles",
                    {
                        "data": {
                            "type": "profiles",
                            "attributes": {
                                "name": profile_name,
                                "profileType": dist["profile_type"],
                            },
                            "relationships": {
                                "bundleId": {
                                    "data": {"type": "bundleIds", "id": bundle_id}
                                },
                                "certificates": {
                                    "data": [{"type": "certificates", "id": cert_id}]
                                },
                            },
                        }
                    },
                )
                profile = created["data"]
                print(f"  profile {profile['id']} ({profile_name}): created")

            content = base64.b64decode(profile["attributes"]["profileContent"])
            with tempfile.NamedTemporaryFile(delete=False) as handle:
                handle.write(content)
                profile_tmp = handle.name
            try:
                if shutil.which("security"):
                    decoded = subprocess.run(
                        ["security", "cms", "-D", "-i", profile_tmp],
                        capture_output=True,
                    )
                else:
                    decoded = subprocess.run(
                        ["openssl", "cms", "-verify", "-noverify", "-inform", "DER", "-in", profile_tmp],
                        capture_output=True,
                    )
                if decoded.returncode == 0:
                    try:
                        plist = plistlib.loads(decoded.stdout)
                        print(
                            "  entitlements:",
                            json.dumps(plist.get("Entitlements", {}), sort_keys=True),
                        )
                    except Exception as error:
                        print(f"  could not parse profile: {error}")
            finally:
                os.unlink(profile_tmp)
            path = os.path.join(out, f"{spec['stems'][dist_name]}.provisionprofile")
            with open(path, "wb") as handle:
                handle.write(content)
            os.chmod(path, 0o600)
            print(f"  wrote {path}")

if __name__ == "__main__":
    main()
