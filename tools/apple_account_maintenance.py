#!/usr/bin/env python3
"""Guarded maintenance for Apple Developer / App Store Connect certificate and ID hygiene."""

import argparse
import base64
import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.appstoreconnect.apple.com/v1"
OLD_BUNDLE_IDS = {"com.easynet.ios", "com.easynet.ios.tunnel"}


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
        self.created = time.time()

    def _refresh(self):
        if time.time() - self.created > 900:
            self.token = asc_token(
                os.environ["ASC_ISSUER_ID"], os.environ["ASC_KEY_ID"], os.environ["ASC_KEY_PATH"]
            )
            self.created = time.time()

    def request(self, method: str, path: str, params=None, body=None):
        self._refresh()
        base = API
        if path.startswith("/v2/"):
            base = "https://api.appstoreconnect.apple.com"
        url = base + path
        if params:
            url += "?" + urllib.parse.urlencode(params)
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(
            url,
            method=method,
            data=data,
            headers={
                "Authorization": f"Bearer {self.token}",
                "Content-Type": "application/json",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as resp:
                raw = resp.read()
                return json.loads(raw) if raw else {}
        except urllib.error.HTTPError as error:
            detail = error.read().decode(errors="replace")
            raise SystemExit(f"{method} {path} failed: HTTP {error.code}: {detail[:500]}")

    def get_all(self, path: str, params=None):
        items = []
        base = API
        if path.startswith("/v2/"):
            base = "https://api.appstoreconnect.apple.com"
        url = base + path
        if params:
            url += "?" + urllib.parse.urlencode(params)
        while url:
            self._refresh()
            req = urllib.request.Request(url, headers={"Authorization": f"Bearer {self.token}"})
            try:
                with urllib.request.urlopen(req, timeout=60) as resp:
                    payload = json.loads(resp.read())
            except urllib.error.HTTPError as error:
                detail = error.read().decode(errors="replace")
                raise SystemExit(f"GET {path} failed: HTTP {error.code}: {detail[:500]}")
            items.extend(payload.get("data", []))
            url = payload.get("links", {}).get("next")
        return items


KEEP_DEVELOPER_ID_SHA1 = {"DD270ADBF235D08BCB175AAC27485FC3642B5095"}


def cleanup(client: Client, apply: bool, prune_developer_id: bool = False):
    certs = client.get_all("/certificates", {"limit": 200})
    duplicate_dev = [
        cert
        for cert in certs
        if cert.get("attributes", {}).get("certificateType") == "DEVELOPMENT"
        and "Created via API" in cert.get("attributes", {}).get("name", "")
    ]
    print(f"duplicate Apple Development (Created via API) certificates: {len(duplicate_dev)}")
    for cert in duplicate_dev:
        attrs = cert["attributes"]
        print(f"  revoke {attrs.get('name')} expires {attrs.get('expirationDate')}")
        if apply:
            try:
                client.request("DELETE", f"/certificates/{cert['id']}")
            except SystemExit as error:
                print(f"  warning: {error}")

    if prune_developer_id:
        certs = client.get_all("/certificates", {"limit": 200})
        extra_dev_id = []
        for cert in certs:
            attrs = cert.get("attributes", {})
            kind = attrs.get("certificateType", "")
            if kind not in {"DEVELOPER_ID_APPLICATION", "DEVELOPER_ID_APPLICATION_G2"}:
                continue
            content = base64.b64decode(attrs.get("certificateContent", ""))
            sha1 = __import__("hashlib").sha1(content).hexdigest().upper()
            if sha1 not in KEEP_DEVELOPER_ID_SHA1:
                extra_dev_id.append((cert, sha1))
        print(f"extra Developer ID Application certificates: {len(extra_dev_id)}")
        for cert, sha1 in extra_dev_id:
            print(f"  revoke Developer ID Application sha1 {sha1[:12]}")
            if apply:
                try:
                    client.request("DELETE", f"/certificates/{cert['id']}")
                except SystemExit as error:
                    print(f"  warning: {error}")

    bundles = client.get_all("/bundleIds", {"limit": 200})
    old_bundles = [
        item
        for item in bundles
        if item.get("attributes", {}).get("identifier") in OLD_BUNDLE_IDS
    ]
    print(f"old bundle IDs to delete: {len(old_bundles)}")
    for item in old_bundles:
        identifier = item["attributes"].get("identifier")
        print(f"  delete {identifier}")
        if apply:
            try:
                client.request("DELETE", f"/bundleIds/{item['id']}")
            except SystemExit as error:
                print(f"  warning: {error}")




def inspect_app(client: Client, bundle: str = "com.easynet.app"):
    apps = [
        app
        for app in client.get_all("/apps", {"limit": 200})
        if app.get("attributes", {}).get("bundleId") == bundle
    ]
    for app in apps:
        print(json.dumps(app, indent=2, sort_keys=True))
        app_id = app["id"]
        print("versions:", json.dumps(client.request("GET", f"/apps/{app_id}/appStoreVersions", {"limit": 50}), indent=2, sort_keys=True))
        print("infos:", json.dumps(client.request("GET", f"/apps/{app_id}/appInfos", {"limit": 50}), indent=2, sort_keys=True))


def ensure_versions(client: Client, version: str, bundle: str = "com.easynet.app"):
    apps = [
        app
        for app in client.get_all("/apps", {"limit": 200})
        if app.get("attributes", {}).get("bundleId") == bundle
    ]
    if len(apps) != 1:
        raise SystemExit(f"expected exactly one app with bundle id {bundle}, found {len(apps)}")
    app = apps[0]
    app_id = app["id"]
    print(f"app id: {app_id} | name: {app['attributes'].get('name', '')} | bundle: {bundle}")
    existing = client.get_all(f"/apps/{app_id}/appStoreVersions", {"limit": 50})
    by_platform = {}
    for version_item in existing:
        attrs = version_item.get("attributes", {})
        by_platform[(attrs.get("platform", ""), attrs.get("versionString", ""))] = version_item
    for platform in ("IOS", "MAC_OS"):
        current = by_platform.get((platform, version))
        if current:
            print(
                f"version already exists: {platform} {version} | id {current['id']} | state {current['attributes'].get('appStoreState', '')}"
            )
            continue
        editable = [
            item
            for item in existing
            if item.get("attributes", {}).get("platform") == platform
            and item.get("attributes", {}).get("appStoreState")
            in {"PREPARE_FOR_SUBMISSION", "METADATA_REJECTED", "DEVELOPER_REJECTED"}
        ]
        if editable:
            item = editable[0]
            attrs = item.get("attributes", {})
            body = {
                "data": {
                    "type": "appStoreVersions",
                    "id": item["id"],
                    "attributes": {
                        "versionString": version,
                        "copyright": "2026 EasyIndie",
                    },
                }
            }
            updated = client.request(
                "PATCH", f"/appStoreVersions/{item['id']}", body=body
            )["data"]
            print(
                f"updated version: {platform} {attrs.get('versionString', '')} -> {version} | id {updated['id']} | state {updated['attributes'].get('appStoreState', '')}"
            )
            continue
        body = {
            "data": {
                "type": "appStoreVersions",
                "attributes": {
                    "platform": platform,
                    "versionString": version,
                    "copyright": "2026 EasyIndie",
                },
                "relationships": {
                    "app": {"data": {"type": "apps", "id": app_id}}
                },
            }
        }
        created = client.request("POST", "/appStoreVersions", body=body)["data"]
        print(
            f"created version: {platform} {version} | id {created['id']} | state {created['attributes'].get('appStoreState', '')}"
        )


def create_certificate(client: Client, crs_path: str, out_dir: str):
    existing = [
        cert
        for cert in client.get_all("/certificates", {"limit": 200})
        if cert.get("attributes", {}).get("certificateType") == "MAC_INSTALLER_DISTRIBUTION"
    ]
    if existing:
        print(
            "MAC_INSTALLER_DISTRIBUTION already exists: "
            + ", ".join(c["attributes"].get("name", "") for c in existing)
        )
        cert = existing[0]
    else:
        with open(crs_path, "r", encoding="utf-8") as handle:
            csr = handle.read()
        payload = {
            "data": {
                "type": "certificates",
                "attributes": {
                    "csrContent": csr,
                    "certificateType": "MAC_INSTALLER_DISTRIBUTION",
                },
            }
        }
        response = client.request("POST", "/certificates", body=payload)
        cert = response["data"]
        print(
            "created MAC_INSTALLER_DISTRIBUTION: "
            + cert["attributes"].get("name", "")
            + " expires "
            + cert["attributes"].get("expirationDate", "")
        )
    content = base64.b64decode(cert["attributes"]["certificateContent"])
    os.makedirs(out_dir, exist_ok=True)
    cert_path = os.path.join(out_dir, "mac-installer.cer")
    with open(cert_path, "wb") as handle:
        handle.write(content)
    print(f"wrote {cert_path}")
    with open(os.path.join(out_dir, "mac-installer.cer.b64"), "w", encoding="utf-8") as handle:
        handle.write(base64.b64encode(content).decode())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--apply-cleanup", action="store_true")
    parser.add_argument("--prune-developer-id", action="store_true")
    parser.add_argument("--create-mac-installer-csr")
    parser.add_argument("--create-versions", metavar="VERSION")
    parser.add_argument("--inspect-app", action="store_true")
    parser.add_argument("--out-dir", default="dist/apple-maintenance")
    args = parser.parse_args()

    key_path = os.environ.get("ASC_KEY_PATH")
    if not key_path:
        key = os.environ["ASC_KEY"]
        if "BEGIN PRIVATE KEY" not in key:
            key = base64.b64decode(key).decode()
        key_path = "/tmp/easynet-asc-maint-key.p8"
        with open(key_path, "w") as handle:
            handle.write(key)
        os.chmod(key_path, 0o600)
    client = Client(
        asc_token(os.environ["ASC_ISSUER_ID"], os.environ["ASC_KEY_ID"], key_path)
    )
    cleanup(client, args.apply_cleanup, args.prune_developer_id)
    if args.inspect_app:
        inspect_app(client)
    if args.create_versions:
        ensure_versions(client, args.create_versions)
    if args.create_mac_installer_csr:
        create_certificate(client, args.create_mac_installer_csr, args.out_dir)


if __name__ == "__main__":
    main()
