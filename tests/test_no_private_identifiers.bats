#!/usr/bin/env bats
# 本仓库是公开的：运行标识（真实域名 / 服务器 IP / 订阅路径前缀）与凭据不得入库。
#
# 为避免测试文件自身泄露真实标识，这里不保存任何真实域名/IP/订阅前缀，而是做通用检查：
# 1. 禁止提交私钥/密钥/环境文件及常见 Token 形态；
# 2. 禁止在文档/代码中出现非保留网段的公网 IPv4（保留网段与必要公共 DNS 地址除外）；
# 3. 部署示例只能使用 RFC 2606 保留域名。
#
# 哨兵断言：先证明搜索机制确实能命中一个已知存在的字符串，再相信禁止项结果。

load test_helper

setup() {
    DIR="$(cd "$(dirname "$BATS_TEST_FILENAME")" && pwd)"
    PROJECT_ROOT="$(cd "$DIR/.." && pwd)"
}

tracked_files() {
    git -C "$PROJECT_ROOT" ls-files
}

@test "identifier scan itself works (canary)" {
    [ -d "$PROJECT_ROOT" ] || { echo "# PROJECT_ROOT 未定义或不存在: '$PROJECT_ROOT'" >&3; return 1; }
    local hit
    hit="$(git -C "$PROJECT_ROOT" grep -Il 'EASYNET_PROFILE' -- . 2>/dev/null | head -1 || true)"
    [ -n "$hit" ] || {
        echo "# 哨兵 'EASYNET_PROFILE' 未命中 —— 搜索机制失效" >&3
        return 1
    }
}

@test "no credential files or private key material are tracked" {
    local bad
    bad="$(tracked_files | grep -Ei '(^|/)(\.env($|\.)|[^/]*\.(p8|key|pem|p12|mobileprovision|keystore|jks))$' || true)"
    if [ -n "$bad" ]; then
        echo "# 禁止入库的密钥/凭据文件:" >&3
        printf '#   %s\n' $bad >&3
        return 1
    fi
    bad="$(git -C "$PROJECT_ROOT" grep -IlE '^-----BEGIN ([A-Z]+ )?PRIVATE KEY-----$' -- . ':!tests/test_no_private_identifiers.bats' 2>/dev/null || true)"
    if [ -n "$bad" ]; then
        echo "# 仓库中出现私钥块:" >&3
        printf '#   %s\n' $bad >&3
        return 1
    fi
}

@test "no likely credentials or tokens are committed" {
    local hit
    hit="$(git -C "$PROJECT_ROOT" grep -IEnE \
        '(cfut_[A-Za-z0-9_-]{10,}|gh[pousr]_[A-Za-z0-9]{20,}|sk-[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16})' \
        -- . ':!tests/test_no_private_identifiers.bats' 2>/dev/null || true)"
    if [ -n "$hit" ]; then
        echo "# 发现疑似凭据/Token:" >&3
        printf '#   %s\n' "$hit" | cut -c1-160 >&3
        return 1
    fi
}

@test "no real public IPv4 addresses are committed outside documentation ranges" {
    python3 - "$PROJECT_ROOT" <<'PY'
import ipaddress
import pathlib
import subprocess
import sys

root = pathlib.Path(sys.argv[1])
allowed_networks = [
    ipaddress.ip_network("0.0.0.0/8"),
    ipaddress.ip_network("10.0.0.0/8"),
    ipaddress.ip_network("127.0.0.0/8"),
    ipaddress.ip_network("169.254.0.0/16"),
    ipaddress.ip_network("172.16.0.0/12"),
    ipaddress.ip_network("192.168.0.0/16"),
    ipaddress.ip_network("192.0.2.0/24"),
    ipaddress.ip_network("198.51.100.0/24"),
    ipaddress.ip_network("203.0.113.0/24"),
    ipaddress.ip_network("224.0.0.0/4"),
    ipaddress.ip_network("240.0.0.0/4"),
]
# Public DNS resolvers / historical spike result addresses that are not operational secrets.
allowed_hosts = {"1.1.1.1", "8.8.8.8", "208.8.8.8", "104.26.12.205"}

tracked = subprocess.check_output(["git", "-C", str(root), "ls-files"], text=True).splitlines()
hits = []
for rel in tracked:
    path = root / rel
    if not path.is_file():
        continue
    try:
        text = path.read_text(errors="ignore")
    except OSError:
        continue
    for token in text.replace("\n", " ").split():
        token = token.strip("`'\"()[]{}<>,;:")
        if token.count(".") != 3:
            continue
        try:
            ip = ipaddress.ip_address(token)
        except ValueError:
            continue
        if ip.version != 4:
            continue
        if token in allowed_hosts:
            continue
        if any(ip in net for net in allowed_networks):
            continue
        hits.append((rel, token))
if hits:
    sys.stderr.write("发现非文档网段的公网 IPv4（疑似真实运行标识）：\n")
    for rel, ip in hits[:20]:
        sys.stderr.write(f"  {rel}: {ip}\n")
    raise SystemExit(1)
PY
}

@test "deployment examples only use reserved example domains" {
    local line value bad=""
    while IFS= read -r line; do
        [ -n "$line" ] || continue
        value="${line#*=}"
        value="$(printf '%s' "$value" | tr -d '"' | sed 's/[[:space:]]*#.*$//')"
        case "$value" in
            *example.com*|*example.org*|*example.net*) ;;
            *'$'*|'') ;;
            *) bad="${bad}${line}"$'\n' ;;
        esac
    done < <(grep -rInE '^[[:space:]]*#?[[:space:]]*(export[[:space:]]+)?EASYNET_DOMAIN=' \
        --include='*.md' --include='*.sh' --include='*.example' --include='*.bats' \
        --exclude-dir=.git "$PROJECT_ROOT" 2>/dev/null || true)
    if [ -n "$bad" ]; then
        echo "# 部署示例里出现非保留域名（示例请用 example.com）:" >&3
        printf '%s' "$bad" >&3
        return 1
    fi
}
