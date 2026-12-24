#!/usr/bin/env python3
"""Inspect and sync EasyNet App Store Connect metadata via the official API."""

import argparse
import json
import os
import sys
import urllib.parse

sys.path.insert(0, os.path.dirname(__file__))
from apple_account_maintenance import Client, asc_token  # noqa: E402

BUNDLE_ID = "com.easynet.app"

DESCRIPTION = """EasyNet Connect is a local-first manager for your own VPS and self-hosted server.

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

EasyNet Connect does not provide hosted servers, network nodes or a managed network service. It does not collect analytics, advertising data or account information."""

WHATS_NEW = """EasyNet 0.13.6
- Import HTTPS subscriptions or scan QR codes on iOS, macOS and Android, with strict protocol and certificate checks.
- Connect to your own server using sing-box, with smart/global/direct routing, custom rules, DNS/DoH/Fake-IP and reusable local rule-set cache.
- Live traffic statistics, per-app split guidance, on-demand connection, iOS App Intents and Android Quick Settings shortcuts.
- Verified upgrades with automatic rollback, redacted log export, encrypted backups and recovery, and traffic/cost visibility.
- Android 0.13.6 uses the system document picker for QR images and no longer requests gallery or storage permissions.
- Bug fixes and performance improvements."""

KEYWORDS = "VPS,SSH,server,self-hosted,deploy,backup,DNS,cloud,manager,ops"
PROMO = "Local-first manager for your own VPS: deploy, connect, manage backups, cloud instances and DNS without a central account."
SUPPORT_URL = "https://easynet.jokerhub.cn/support.html"
MARKETING_URL = "https://easynet.jokerhub.cn/"
PRIVACY_URL = "https://easynet.jokerhub.cn/privacy.html"
REVIEW_NOTES = (
    "EasyNet Connect is a local-first VPS management app. There is no app account or hosted "
    "service; all credentials and tunnel configurations stay on the device. To evaluate: "
    "1) Generate the built-in SSH key in Settings and add its public key to a VPS you control. "
    "2) Add the server, trust its host key, and deploy. 3) Fetch the profile and connect with "
    "the built-in tunnel. Optional cloud/DNS and subscription features require the reviewer's "
    "own credentials or an HTTPS subscription URL. A temporary review VPS and SSH key can be "
    "provided on request."
)


def get_client():
    key_path = os.environ.get("ASC_KEY_PATH")
    if not key_path:
        key = os.environ["ASC_KEY"]
        if "BEGIN PRIVATE KEY" not in key:
            import base64

            key = base64.b64decode(key).decode()
        key_path = "/tmp/easynet-asc-metadata-key.p8"
        with open(key_path, "w") as handle:
            handle.write(key)
        os.chmod(key_path, 0o600)
    return Client(
        asc_token(os.environ["ASC_ISSUER_ID"], os.environ["ASC_KEY_ID"], key_path)
    )


def app_for_bundle(client: Client):
    apps = [
        app
        for app in client.get_all("/apps", {"limit": 200})
        if app.get("attributes", {}).get("bundleId") == BUNDLE_ID
    ]
    if len(apps) != 1:
        raise SystemExit(f"expected one app for {BUNDLE_ID}, found {len(apps)}")
    return apps[0]


def version_for(client: Client, app_id: str, platform: str, version: str):
    versions = client.get_all(f"/apps/{app_id}/appStoreVersions", {"limit": 50})
    matches = [
        item
        for item in versions
        if item.get("attributes", {}).get("platform") == platform
        and item.get("attributes", {}).get("versionString") == version
    ]
    if not matches:
        raise SystemExit(f"missing {platform} version {version}")
    return matches[0]


def inspect(client: Client, app_id: str, version: str):
    print(f"app id: {app_id}")
    infos = client.get_all(f"/apps/{app_id}/appInfos", {"limit": 50})
    for info in infos:
        print(f"appInfo {info['id']} state={info['attributes'].get('state')}")
        locs = client.get_all(f"/appInfos/{info['id']}/appInfoLocalizations", {"limit": 50})
        for loc in locs:
            print("  info loc:", json.dumps({"id": loc["id"], **loc["attributes"]}, sort_keys=True))
        try:
            detail = client.request("GET", f"/appInfos/{info['id']}/ageRatingDeclaration")
            print("  age rating:", json.dumps(detail.get("data", {}).get("attributes", {}), sort_keys=True))
        except SystemExit as error:
            print("  age rating error:", error)
    for platform in ("IOS", "MAC_OS"):
        try:
            item = version_for(client, app_id, platform, version)
        except SystemExit as error:
            print("version:", error)
            continue
        attrs = item["attributes"]
        print(
            f"version {platform} {attrs.get('versionString')} id={item['id']} state={attrs.get('appStoreState')}"
        )
        locs = client.get_all(
            f"/appStoreVersions/{item['id']}/appStoreVersionLocalizations", {"limit": 50}
        )
        for loc in locs:
            print("  version loc:", json.dumps({"id": loc["id"], **loc["attributes"]}, sort_keys=True))
        try:
            detail = client.request("GET", f"/appStoreVersions/{item['id']}/appStoreReviewDetail")
            data = detail.get("data") or {}
            attrs = dict(data.get("attributes") or {})
            for key in ("contactEmail", "contactPhone", "contactFirstName", "contactLastName"):
                if attrs.get(key):
                    attrs[key] = "<present>"
            print("  review detail:", json.dumps({"id": data.get("id"), "attributes": attrs}, sort_keys=True))
        except SystemExit as error:
            print("  review detail error:", error)
        try:
            build = client.request("GET", f"/appStoreVersions/{item['id']}/build")
            print("  build:", (build.get("data") or {}).get("id"))
        except SystemExit as error:
            print("  build error:", error)


def update_or_create(client, collection_path, existing, locale, attrs, relationship_name, parent_id, parent_type):
    match = next((item for item in existing if item.get("attributes", {}).get("locale") == locale), None)
    if match:
        body = {"data": {"type": collection_path.rstrip("s").split("/")[-1], "id": match["id"], "attributes": attrs}}
        # type name is passed via collection_path ending; fix below by using explicit type
        return match
    return None


def sync(client: Client, app_id: str, version: str):
    # content rights declaration
    client.request(
        "PATCH",
        f"/apps/{app_id}",
        body={
            "data": {
                "type": "apps",
                "id": app_id,
                "attributes": {"contentRightsDeclaration": "DOES_NOT_USE_THIRD_PARTY_CONTENT"},
            }
        },
    )
    print("updated app content rights declaration")

    infos = client.get_all(f"/apps/{app_id}/appInfos", {"limit": 50})
    for info in infos:
        locs = client.get_all(f"/appInfos/{info['id']}/appInfoLocalizations", {"limit": 50})
        existing = next((x for x in locs if x.get("attributes", {}).get("locale") == "en-US"), None)
        attrs = {
            "name": "EasyNet Connect",
            "subtitle": "Manage your own VPS",
            "privacyPolicyUrl": PRIVACY_URL,
        }
        if existing:
            client.request(
                "PATCH",
                f"/appInfoLocalizations/{existing['id']}",
                body={"data": {"type": "appInfoLocalizations", "id": existing["id"], "attributes": attrs}},
            )
            print(f"updated app info localization {existing['id']}")
        else:
            created = client.request(
                "POST",
                "/appInfoLocalizations",
                body={
                    "data": {
                        "type": "appInfoLocalizations",
                        "attributes": {"locale": "en-US", **attrs},
                        "relationships": {"appInfo": {"data": {"type": "appInfos", "id": info["id"]}}},
                    }
                },
            )["data"]
            print(f"created app info localization {created['id']}")

    for platform in ("IOS", "MAC_OS"):
        item = version_for(client, app_id, platform, version)
        version_id = item["id"]
        client.request(
            "PATCH",
            f"/appStoreVersions/{version_id}",
            body={
                "data": {
                    "type": "appStoreVersions",
                    "id": version_id,
                    "attributes": {"copyright": "2026 EasyIndie"},
                }
            },
        )
        locs = client.get_all(
            f"/appStoreVersions/{version_id}/appStoreVersionLocalizations", {"limit": 50}
        )
        existing = next((x for x in locs if x.get("attributes", {}).get("locale") == "en-US"), None)
        attrs = {
            "description": DESCRIPTION,
            "keywords": KEYWORDS,
            "promotionalText": PROMO,
            "supportUrl": SUPPORT_URL,
            "marketingUrl": MARKETING_URL,
        }
        if existing:
            client.request(
                "PATCH",
                f"/appStoreVersionLocalizations/{existing['id']}",
                body={"data": {"type": "appStoreVersionLocalizations", "id": existing["id"], "attributes": attrs}},
            )
            print(f"updated {platform} version localization {existing['id']}")
        else:
            created = client.request(
                "POST",
                "/appStoreVersionLocalizations",
                body={
                    "data": {
                        "type": "appStoreVersionLocalizations",
                        "attributes": {"locale": "en-US", **attrs},
                        "relationships": {"version": {"data": {"type": "appStoreVersions", "id": version_id}}},
                    }
                },
            )["data"]
            print(f"created {platform} version localization {created['id']}")



def build_summary(client: Client, build):
    attrs = build.get("attributes", {})
    try:
        pre = client.request("GET", f"/builds/{build['id']}/preReleaseVersion").get("data") or {}
        marketing = pre.get("attributes", {}).get("version", "")
        platform = pre.get("attributes", {}).get("platform", "")
    except SystemExit:
        marketing = ""
        platform = ""
    return {
        "id": build["id"],
        "marketing": marketing,
        "platform": platform,
        "build": attrs.get("version", ""),
        "state": attrs.get("processingState", ""),
        "uploaded": attrs.get("uploadedDate", ""),
        "expired": attrs.get("expired"),
        "expiration": attrs.get("expirationDate"),
    }


def list_builds(client: Client, app_id: str):
    builds = client.get_all(f"/apps/{app_id}/builds", {"limit": 50})
    for build in builds:
        info = build_summary(client, build)
        print(
            f"build {info['id']} | platform {info['platform']} | marketing {info['marketing']} | build {info['build']} | state {info['state']} | uploaded {info['uploaded']} | expired {info['expired']} | expires {info['expiration']}"
        )


def attach_build(client: Client, app_id: str, platform: str, version: str, build_number: str = ""):
    item = version_for(client, app_id, platform, version)
    version_id = item["id"]
    builds = client.get_all(f"/apps/{app_id}/builds", {"limit": 50})
    candidates = []
    for build in builds:
        info = build_summary(client, build)
        if (
            info["platform"] != platform
            or info["marketing"] != version
            or info["state"] != "VALID"
        ):
            continue
        if build_number and info["build"] != build_number:
            continue
        candidates.append((info, build))
    if not candidates:
        raise SystemExit(
            f"no VALID build for version {version} build {build_number or '*'} (platform {platform})"
        )
    info, build = candidates[0]
    client.request(
        "PATCH",
        f"/appStoreVersions/{version_id}",
        body={
            "data": {
                "type": "appStoreVersions",
                "id": version_id,
                "relationships": {"build": {"data": {"type": "builds", "id": build["id"]}}},
            }
        },
    )
    print(f"attached build {build['id']} ({version} / {info['build']}) to {platform} {version}")




def prepare_release(client: Client, app_id: str, version: str, build_number: str = ""):
    versions = client.get_all(f"/apps/{app_id}/appStoreVersions", {"limit": 50})
    for platform in ("IOS", "MAC_OS"):
        matching = [
            v for v in versions
            if v.get("attributes", {}).get("platform") == platform
            and v.get("attributes", {}).get("versionString") == version
        ]
        if matching:
            item = matching[0]
            print(f"{platform}: version {version} already exists id={item['id']}")
        else:
            draft = next(
                (
                    v for v in versions
                    if v.get("attributes", {}).get("platform") == platform
                    and v.get("attributes", {}).get("appStoreState") == "PREPARE_FOR_SUBMISSION"
                ),
                None,
            )
            if draft is None:
                raise SystemExit(f"{platform}: no editable draft version found and {version} is missing")
            try:
                updated = client.request(
                    "PATCH",
                    f"/appStoreVersions/{draft['id']}",
                    body={
                        "data": {
                            "type": "appStoreVersions",
                            "id": draft["id"],
                            "attributes": {"versionString": version, "copyright": "2026 EasyIndie"},
                        }
                    },
                )
                item = updated.get("data") or {**draft, "id": draft["id"]}
                print(f"{platform}: updated draft {draft['attributes'].get('versionString')} -> {version}")
            except SystemExit as error:
                print(f"{platform}: rename failed ({error}); creating new version")
                created = client.request(
                    "POST",
                    "/appStoreVersions",
                    body={
                        "data": {
                            "type": "appStoreVersions",
                            "attributes": {
                                "platform": platform,
                                "versionString": version,
                                "copyright": "2026 EasyIndie",
                            },
                            "relationships": {"app": {"data": {"type": "apps", "id": app_id}}},
                        }
                    },
                )
                item = created["data"]
                try:
                    client.request("DELETE", f"/appStoreVersions/{draft['id']}")
                    print(f"{platform}: removed old draft {draft['attributes'].get('versionString')}")
                except SystemExit as delete_error:
                    print(f"{platform}: could not remove old draft ({delete_error})")
            versions.append(item)
        attach_build(client, app_id, platform, version, build_number)
    sync(client, app_id, version)
    for platform in ("IOS", "MAC_OS"):
        item = version_for(client, app_id, platform, version)
        locs = client.get_all(
            f"/appStoreVersions/{item['id']}/appStoreVersionLocalizations", {"limit": 50}
        )
        loc = next((x for x in locs if x.get("attributes", {}).get("locale") == "en-US"), None)
        if loc:
            try:
                client.request(
                    "PATCH",
                    f"/appStoreVersionLocalizations/{loc['id']}",
                    body={
                        "data": {
                            "type": "appStoreVersionLocalizations",
                            "id": loc["id"],
                            "attributes": {"whatsNew": WHATS_NEW},
                        }
                    },
                )
                print(f"{platform}: updated What's New")
            except SystemExit as error:
                message = str(error).splitlines()[0][:180]
                print(f"{platform}: What's New not editable yet ({message})")

    versions = client.get_all(f"/apps/{app_id}/appStoreVersions", {"limit": 50})
    platform_versions = {}
    for platform in ("IOS", "MAC_OS"):
        match = next(
            (
                v for v in versions
                if v.get("attributes", {}).get("platform") == platform
                and v.get("attributes", {}).get("versionString") == version
            ),
            None,
        )
        if match:
            platform_versions[platform] = match["id"]
    details = {}
    for platform, version_id in platform_versions.items():
        detail = client.request("GET", f"/appStoreVersions/{version_id}/appStoreReviewDetail")
        data = detail.get("data") or {}
        details[platform] = data
    contact = {}
    for source in ("IOS", "MAC_OS"):
        attrs = (details.get(source) or {}).get("attributes") or {}
        for key in ("contactEmail", "contactPhone", "contactFirstName", "contactLastName"):
            if attrs.get(key) and key not in contact:
                contact[key] = attrs[key]
    missing = [
        key for key in ("contactEmail", "contactPhone", "contactFirstName", "contactLastName")
        if key not in contact
    ]
    if missing:
        raise SystemExit(f"review contact fields missing in App Store Connect: {', '.join(missing)}")
    for platform, version_id in platform_versions.items():
        data = details.get(platform) or {}
        attrs = {
            **contact,
            "demoAccountRequired": False,
            "notes": REVIEW_NOTES,
        }
        if data.get("id"):
            client.request(
                "PATCH",
                f"/appStoreReviewDetails/{data['id']}",
                body={
                    "data": {
                        "type": "appStoreReviewDetails",
                        "id": data["id"],
                        "attributes": attrs,
                    }
                },
            )
        else:
            client.request(
                "POST",
                "/appStoreReviewDetails",
                body={
                    "data": {
                        "type": "appStoreReviewDetails",
                        "attributes": attrs,
                        "relationships": {
                            "appStoreVersion": {
                                "data": {"type": "appStoreVersions", "id": version_id}
                            }
                        },
                    }
                },
            )
        print(f"{platform}: review contact fields present and notes updated")


def exclude_china(client: Client, app_id: str, territory: str = "CHN"):
    import base64

    raw = json.dumps({"s": app_id, "t": territory}, separators=(",", ":")).encode()
    territory_availability_id = base64.urlsafe_b64encode(raw).rstrip(b"=").decode()
    body = {
        "data": {
            "type": "territoryAvailabilities",
            "id": territory_availability_id,
            "attributes": {"available": False},
        }
    }
    errors = []
    for path in (
        f"/territoryAvailabilities/{territory_availability_id}",
        f"/v2/territoryAvailabilities/{territory_availability_id}",
    ):
        try:
            response = client.request("PATCH", path, body=body)
            print(json.dumps(response, indent=2, sort_keys=True))
            return
        except SystemExit as error:
            errors.append(str(error))
            print(f"warning: {error}")
    raise SystemExit("; ".join(errors))


def availability_v2(client: Client, app_id: str):
    payload = client.request(
        "GET",
        f"/v2/appAvailabilities/{app_id}",
        {
            "include": "territoryAvailabilities",
            "limit[territoryAvailabilities]": 50,
        },
    )
    print(json.dumps(payload, indent=2, sort_keys=True)[:12000])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["inspect", "sync", "builds", "attach-build", "prepare-release", "availability", "exclude-china"])
    parser.add_argument("--version", default=os.environ.get("VERSION_NAME", "0.9.1"))
    parser.add_argument("--build-number", default="")
    args = parser.parse_args()
    client = get_client()
    app = app_for_bundle(client)
    if args.action == "inspect":
        inspect(client, app["id"], args.version)
    elif args.action == "builds":
        list_builds(client, app["id"])
    elif args.action == "exclude-china":
        exclude_china(client, app["id"])
    elif args.action == "availability":
        availability_v2(client, app["id"])
    elif args.action == "attach-build":
        for platform in ("IOS", "MAC_OS"):
            try:
                attach_build(client, app["id"], platform, args.version, args.build_number)
            except SystemExit as error:
                print(f"skip {platform}: {error}")
    elif args.action == "prepare-release":
        prepare_release(client, app["id"], args.version, args.build_number)
    else:
        sync(client, app["id"], args.version)


if __name__ == "__main__":
    main()
