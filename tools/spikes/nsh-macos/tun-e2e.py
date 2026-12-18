#!/usr/bin/env python3
"""End-to-end macOS TUN check through the installed root helper.

Reads the fetched test profile (EASYNET_TEST_CONFIG), converts its mixed
inbound to a tun inbound with auto_route, asks the helper daemon to start it,
requests https://api.ipify.org through the system network, then stops the
tunnel. Exits non-zero if the request fails.
"""
import json
import os
import socket
import subprocess
import sys
import time
from pathlib import Path

SOCKET = os.environ.get("EASYNET_HELPER_SOCKET", "/var/run/easynet-helper.sock")
PROFILE = Path(
    os.environ.get(
        "EASYNET_TEST_CONFIG",
        os.path.expanduser("~/easynet-acceptance-test/profiles/test-proxy/singbox"),
    )
)


def request(payload):
    stream = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    stream.settimeout(20)
    stream.connect(SOCKET)
    stream.sendall((json.dumps(payload) + "\n").encode())
    data = b""
    while not data.endswith(b"\n"):
        chunk = stream.recv(65536)
        if not chunk:
            break
        data += chunk
    stream.close()
    return json.loads(data.decode().strip())


def build_config():
    config = json.loads(PROFILE.read_text())
    config["inbounds"] = [
        {
            "type": "tun",
            "tag": "tun-in",
            "address": ["172.19.0.1/30"],
            "auto_route": True,
            "strict_route": False,
            "stack": "system",
            "mtu": 1500,
        }
    ]
    route = config.setdefault("route", {})
    for rule in route.get("rules", []):
        if rule.get("inbound") == "mixed-in":
            rule["inbound"] = "tun-in"
    route["auto_detect_interface"] = True
    route["default_domain_resolver"] = "local"
    config["dns"] = {
        "servers": [
            {"type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "Proxy"},
            {"type": "local", "tag": "local"},
        ],
        "final": "remote",
    }
    return config


def main():
    print("helper status before:", request({"action": "status"}))
    started = False
    exit_code = 1
    try:
        response = request(
            {
                "action": "start",
                "config": json.dumps(build_config()),
                "mode": "tun",
            }
        )
        print("helper start:", response)
        started = response.get("status") == "connected"
        if started:
            time.sleep(1)
            result = subprocess.run(
                ["curl", "-sS", "--max-time", "15", "https://api.ipify.org"],
                capture_output=True,
                text=True,
            )
            print(
                f"curl rc={result.returncode} body={result.stdout.strip()!r} "
                f"err={result.stderr.strip()[:120]!r}"
            )
            exit_code = 0 if result.returncode == 0 and result.stdout.strip() else 1
    finally:
        if started:
            print("helper stop:", request({"action": "stop"}))
        print("helper status after:", request({"action": "status"}))
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
