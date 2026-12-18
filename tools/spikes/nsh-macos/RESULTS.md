# NSH macOS Rust host + sing-box helper spike — 验证结果

> 注：文档与 artifacts 中的真实测试出口/本机直连 IP 已用 RFC 5737 保留地址（203.0.113.x）脱敏。

日期：2026-12-17。NSH `0.10.0`、Rust `1.98.1`、`sing-box 1.14.4`（Homebrew，darwin/arm64）。

## 目标

按 ADR-006 修订，在 macOS 上验证：

1. Rust 宿主用 `nsh-platform-macos` 的 `AppView` 加载共享 TSX bundle；
2. TSX 与 Rust 宿主通过 `host.call` / `host.post` / `host.on` 双向通信；
3. 宿主通过独立 helper 进程启动/停止**真实 sing-box**，并验证数据面与退出清理；
4. TUN 配置可被 `sing-box check` 接受；无特权时明确失败，留给后续特权 helper。

## 组成

- `app/`：TSX UI（Native host / Mode / VPN status / detail + Connect/Disconnect），
  `nsh.json` 声明 `capabilities.host`；`nsh build` 输出到 `bundle/`。
- `host/`：Rust crate `easynet-macos-host`
  - 用 `set_ui_sets(vec![nsh_base::registry()])` 和 `run_app(AppSource::Bundle(...))` 启动 AppKit 窗口；
  - 在 `AppOptions.host`（`HostChannel`）上注册 `vpn.status` / `vpn.start` / `vpn.stop` /
    `bridge.ready` / `bridge.event`；
  - `Tunnel` 状态机：先 `helper --check` 校验配置，再 spawn helper；等待后 `try_wait()` 判断存活；
    `stop` 时 kill + wait；`Drop` 兜底清理；
  - 测试用 `--selftest`：收到 `bridge.ready` 后自动 start → 通过本地 HTTP 代理探测目标 URL →
    `host.send("vpn.status")` 推送状态 → stop → `quit_app()`；后台运行时不需要用户点击。
- `helper/`：Rust crate `easynet-tunnel-helper`（最小特权 helper 空壳）
  - `--check` 调用 `sing-box check`；
  - 正常启动时校验参数后 `exec("sing-box run -c ...")`，宿主只需管理一个 PID；
  - 预期正式版以 root/launchd 运行以创建 TUN；spike 中 proxy 模式以当前用户运行。
- `config/proxy.json`：本地 HTTP(127.0.0.1:17890) + SOCKS5(127.0.0.1:17891) inbound，direct outbound；
- `config/tun.json`：TUN inbound（`auto_route: false`），direct outbound，供 TUN/特权验证。

## 验证结果

### 1. 配置校验

```text
$ ./target/debug/easynet-tunnel-helper --config config/proxy.json --check
helper: sing-box check OK (config/proxy.json)
$ ./target/debug/easynet-tunnel-helper --config config/tun.json --check
helper: sing-box check OK (config/tun.json)
```

### 2. proxy 模式端到端（真实 sing-box 数据面）

命令（本地 `python3 -m http.server 18081` 提供目标页）：

```sh
./target/debug/easynet-macos-host --mode proxy --selftest \
  --http-check 127.0.0.1:18081 --background
```

日志见 `artifacts/proxy-selftest.txt`，关键行：

- `[host] bridge.ready: {"host":"macos-rust"}` — TSX 已加载并 post 到宿主；
- `[host] vpn.status` — TSX 启动时调用宿主接口；
- `[selftest] start result: {"status":"connected","detail":"pid=8090 mode=proxy ..."}` — 真实 sing-box 进程启动；
- `[host] bridge.event: {"event":"vpn.status","status":"connected"}` — 宿主 `send` 事件到达 TSX，TSX 再 post 回来；
- `[selftest] proxy HTTP check OK: HTTP/1.0 200 OK` — 通过 `127.0.0.1:17890` HTTP 代理实际取到目标页面；
- `[selftest] stop result: {"status":"disconnected"}`，随后无残留 `sing-box` 进程、17890 端口关闭。

### 3. TUN 模式（无特权预期失败）

命令：`./target/debug/easynet-macos-host --mode tun --selftest --background`

日志见 `artifacts/tun-nonroot.txt`：`sing-box check` 通过，但启动时报：

```text
configure tun interface: Connect: operation not permitted
```

宿主将其报告为 `status: error` 并给出 detail，再执行 stop 回到 `disconnected`。这证明：

- TUN 配置格式有效；
- 创建 TUN 需要 root/特权 helper（当前 shell 无免密 sudo，未在真实 root 下运行 TUN）；
- 后续只需把 helper 接入特权安装方式（launchd + 授权/审计），宿主侧接口不变。

## 复现

```sh
cd tools/spikes/nsh-macos
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
(cd app && nsh build App.tsx --release --out ../bundle)
cargo build
mkdir -p /tmp/proxy-target && echo ok > /tmp/proxy-target/index.html
(cd /tmp/proxy-target && python3 -m http.server 18081 --bind 127.0.0.1 &)
./target/debug/easynet-macos-host --mode proxy --selftest --http-check 127.0.0.1:18081 --background
# TUN（无 root 应得到 operation not permitted）
./target/debug/easynet-macos-host --mode tun --selftest --background
```

## 限制

- 验证环境 macOS 会话锁屏，无法截取 AppKit 窗口画面；但 `bridge.ready` / `vpn.status` /
  `bridge.event` 与真实进程/代理流量证明 `AppView`、TSX 与宿主桥接已运行。
- 尚未实现正式的特权 helper 安装/授权（launchd、SMAppService、Authorization Services 或
  root helper 安装器）；当前 helper 只是独立可执行文件，TUN 模式需要手工以 root 运行。
- 未接入真实 EasyNet 服务端 profile；配置使用本地最小 sing-box 配置验证生命周期和代理数据面。

## 特权 helper IPC + TUN 路径（2026-12-17 追加）

### 实现

- `helper/` 新增 `serve --socket <path> [--socket-uid N] [--sing-box <path>] [--log <path>]`：
  - Unix socket 上收发逐行 JSON：`status` / `start {config, mode}` / `stop` / `shutdown`；
  - `start` 先把配置写入 root-only 临时文件（600），执行 `sing-box check`，再启动真实
    `sing-box run -c`；`stop`/`shutdown` kill 并清理临时配置；
  - `mode=tun` 要求 helper 以 root 运行，否则返回明确错误；`proxy` 模式允许当前用户运行用于开发；
  - 退出时删除 socket；`--socket-uid` 支持把 root 创建的 socket chown 给桌面用户（mode 600）。
- `host/` 通过 Unix socket 与 helper 通信，不再直接持有 sing-box 子进程：
  - 默认 socket：`/var/run/easynet-helper.sock`（存在时）否则 `tools/spikes/nsh-macos/dev-helper.sock`；
    支持 `--socket` / `EASYNET_HELPER_SOCKET`；
  - `.sock` 不存在且非系统路径时自动启动开发 helper（当前用户），退出时发送 `shutdown` 并清理进程/socket。
- `install-helper.sh`：`sudo` 安装 root launchd daemon（`/Library/PrivilegedHelperTools/com.easynet.tunnelhelper`、
  `/Library/LaunchDaemons/com.easynet.tunnelhelper.plist`、socket `/var/run/easynet-helper.sock`，
  socket owner 设为调用用户 UID）；`--print-plist` 可生成 plist 供 `plutil -lint` 校验（已通过）。
- `helper --config ... --check` 一次性校验模式保留。

### 本机验证结果

- **proxy 模式 full selftest**（`--socket /tmp/easynet-helper-test.sock`，记录于 `artifacts/helper-proxy-ipc.txt`）：
  - host → helper socket → `sing-box check` → 启动 `sing-box run`（pid 61327，root=false）
  - 通过 `127.0.0.1:17890` 代理请求 HTTP 目标返回 `HTTP/1.0 200 OK`
  - stop 后 helper 返回 `disconnected`，host 退出时发送 shutdown，socket 与 helper/sing-box 进程均清理干净。
- **TUN 模式（非 root dev helper）**（`artifacts/helper-tun-nonroot.txt`）：
  - helper 拒绝启动并返回 `privileged helper is not running as root; install/launch the helper with sudo`，
    host 正确展示 `status:error` → stop 恢复 `disconnected`，无残留进程/socket。
- **TUN 模式（未安装系统 helper）**（`artifacts/helper-tun-missing.txt`）：
  - 返回 `privileged helper socket /var/run/easynet-helper.sock is not available; install/launch the helper with sudo`。

### 尚需管理员权限的一步

当前 shell 无免密 sudo（`sudo -n true` 需要密码），因此**尚未在本机以 root 真正运行 launchd helper 并建立 TUN**。
在有管理员权限时执行：

```sh
cd tools/spikes/nsh-macos
sudo ./install-helper.sh
# 然后在另一个终端验证真实 TUN：
./target/debug/easynet-macos-host --mode tun --selftest --background
```

预期：helper socket 出现且 `root=true`，`openTun`/sing-box 成功创建 utun，`--selftest` 应返回
`status=connected`（可进一步加 `--http-check` 通过 TUN 验证出口为测试 VPS）。

### 管理员安装后的 root TUN 验证（2026-12-17）

执行 `sudo ./install-helper.sh` 后：

- launchd：`system/com.easynet.tunnelhelper` `state = running`，helper 日志显示
  `listening on /var/run/easynet-helper.sock (root=true, ...)`，socket 权限 `srw------- joker`。
- host selftest（`--mode tun --selftest --background`，配置 `config/tun.json`，日志
  `artifacts/root-helper-tun.txt`）：
  - `start result: {"detail":"pid=61945 mode=tun root=true","status":"connected"}`
  - 通过 `ifconfig -l` 轮询捕获到新增 `utun7`（连接期间存在，停止后消失）；
  - `stop result: {"status":"disconnected"}`，无残留 sing-box 进程；
  - 随后用测试 profile 生成的 TUN 配置（`route_address: 104.26.12.205/32`，auto_route=false）测试：
    - 路由表连接期间出现 `104.26.12.205/32 -> 172.19.0.1 utun7`，停止后自动移除；
    - 但在本机已有用户 VPN（`utun4` 默认路由）的情况下，该定向 curl 连接超时（未改动默认路由），
      说明本机路由/VPN 干扰了该次 TUN 定向流量测试；真实 TUN 流量端到端验证建议在断开现有 VPN
      或在干净 Mac 上执行（可配合 `--http-check`/`curl --resolve`）。
- 结论：特权 helper 安装、Unix socket IPC、root TUN 创建与清理已验证；完整 TUN 出口 IP 验证
  需在无现有 VPN 冲突的环境完成。

### 完整 TUN 流量验收（断开本机 VPN 后，2026-12-17）

本机原 VPN 断开后（默认路由回到 `en0`），用 `tun-e2e.py`（读取本地测试 profile，转换为
`tun` inbound + `auto_route=true` + 测试服 outbounds）通过已安装的 root helper 验证真实 TUN 流量：

- `helper start: {"detail":"pid=62277 mode=tun root=true","status":"connected"}`
- `curl https://api.ipify.org` → `203.0.113.10`（测试 VPS 出口 IP）
- `helper stop` → `status=disconnected`；停止后无残留 sing-box 进程、`utun7` 消失、默认路由恢复 `en0`
- 日志：`artifacts/tun-e2e-root.txt`

注：在当前网络下断开本机 VPN 后直连 `api.ipify.org` 本身会超时（基线）；走 TUN + 测试服可以正常访问，
停止后恢复基线状态（默认路由 `en0`、无 utun7），说明系统网络未被残留路由劫持。
