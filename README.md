<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/branding/easynet-logo-dark-rounded.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/branding/easynet-logo-light-rounded.png">
    <img src="docs/assets/branding/easynet-logo-light-rounded.png" alt="EasyNet logo" width="180">
  </picture>
</p>

# EasyNet — 自托管 VPN 客户端与 VPS 管理工具

[![Tests](https://github.com/EasyIndie/EasyNet/actions/workflows/tests.yml/badge.svg)](https://github.com/EasyIndie/EasyNet/actions/workflows/tests.yml)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPL%20v3-blue.svg)](https://www.gnu.org/licenses/agpl-3.0)
[![Keep a Changelog](https://img.shields.io/badge/Keep%20a%20Changelog-2.0.0-%23E05735)](CHANGELOG.md)

## 项目概述

EasyNet 让你在 macOS、iOS 和 Android 上连接自己的 VPS，也可以直接导入已有订阅。客户端通过 SSH 管理服务器，关闭客户端后，服务端仍可独立运行。

| 你想做什么 | 从哪里开始 |
| --- | --- |
| 使用已有订阅 | 从 [GitHub Releases](https://github.com/EasyIndie/EasyNet/releases/latest) 获取 macOS 签名 PKG 或 Android APK，导入订阅链接或二维码。iOS 的安装与签名见[移动端发布说明](docs/mobile-release.md)。 |
| 部署自己的 VPS | 参考[快速开始](#快速开始)或[部署指南](docs/deployment.md)。已有 VPS 可通过 SSH 管理，也支持通过 Vultr 创建实例。 |
| 维护服务器 | 在服务器详情查看流量、导出脱敏日志，或按版本和 SHA-256 校验升级。使用客户端发起升级前，请先将客户端更新到 0.13.1 或更高版本。 |
| 使用第三方客户端 | 参考[订阅与客户端说明](docs/clients.md)。 |

## 核心特性

- 🚀 支持 4 种代理协议，全部内置混淆对抗 DPI：
  - **Xray+Reality** — TLS 指纹模仿 + REALITY 自偷（对抗 SNI→DNS 一致性检查）+ XHTTP/HTTP3 + XMUX
  - **Hysteria2** — QUIC/UDP + Salamander 混淆 + Port Hopping 端口跳变
  - **Shadowsocks 2022** — BLAKE3-AES-256-GCM 加密，完整重放保护
  - **AmneziaWG** — WireGuard + AmneziaWG 混淆（Jc/Jmin/Jmax/S1/S2/H1-H4），默认启用，消除 UDP 指纹
- 🔒 强安全架构：REALITY 无证书 TLS、Edge Gateway 反代伪装
- ⚡ 性能优化：BBR 拥塞控制、XHTTP 多路复用 (XMUX)、QUIC 0-RTT
- 🔄 自动化运维：系统更新、证书续期 hook（自动修正权限并重启服务）、日志限额与 logrotate、运行监控告警（每日心跳 + email/ntfy/telegram 推送）
- 🤖 无交互部署：支持 `.env` 或环境变量进行一键安装
- 🔗 节点订阅：配置域名后自动生成 URI / Clash / sing-box 订阅链接和二维码
- 📱 全平台客户端支持（推荐：Clash Verge Rev / Clash Meta for Android / Shadowrocket / sing-box）
- 💰 成本可控（$5–$15/月）
- 🛡️ 安全稳定，自带 455 个测试用例（34 套件）保护核心逻辑

## 协议对比与防探测等级

如果你想快速决策：

- 日常优先 `Xray+Reality`；需要 UDP/QUIC 补充时用 `balanced`
- 订阅承载与协议部署解耦；配置 `EASYNET_DOMAIN` 或 `EASYNET_SUBSCRIPTION_DOMAIN` 后会自动生成订阅链接和订阅二维码
- `AmneziaWG` 默认启用混淆（Jc/Jmin/Jmax/S1/S2/H1-H4，随机生成并持久化）

简要对比：

| 协议 | 传输/混淆 | 优点 | 防探测等级 |
|------|-----------|------|-----------|
| **Xray+Reality** | TCP/XHTTP + REALITY(自偷) + XMUX | 复用自有域名伪装（抗 SNI→DNS 检查），TLS 指纹模仿，多路复用 | 🥇 极高（推荐） |
| **Hysteria2** | QUIC/UDP + Salamander + Port Hopping | 端口跳变抗封锁，HTTP/3 伪装 | 🥇 高（推荐补充） |
| **Shadowsocks 2022** | TCP+UDP / BLAKE3-AES-256-GCM | 2022 Edition 强加密，重放保护 | 🥈 中等+ |
| **AmneziaWG** | UDP + Jc/Jmin/Jmax/S1/S2/H1-H4 | 默认混淆消除 UDP 指纹 | 🥈 中等+ |


## 支持的协议
<!-- EasyNet 协议支持表 — 由 docs/generate-protocol-table.sh 自动生成 -->
<!-- 手动修改无效，请通过修改 protocols/*/manifest.sh 后重新生成 -->

| 协议 | 安全等级 | 默认端口 | Edge 模式 | 部署策略 |
|------|:--------:|:--------:|:---------:|----------|
| Xray+Reality | 10 | 8443 | — | strict, balanced, compat |
| Hysteria2 | 20 | 443 | 共享 TLS | balanced, compat |
| Shadowsocks 2022 | 40 | 8388 | — | compat |
| AmneziaWG | 50 | 51820 | — | compat |

## 项目结构

```text
EasyNet/
├── server/              # 服务端 Bash 数据面（在 VPS 上以 root 运行）
│   ├── core/            #   公共函数、metadata、订阅、防火墙、cron、hub
│   ├── protocols/       #   协议插件：xray-reality / hysteria2 / shadowsocks / wireguard(AmneziaWG)
│   ├── exposure/edge/   #   Edge Gateway（Nginx + acme + 订阅 + 证书续期）
│   ├── clients/         #   终端客户端安装脚本
│   ├── deploy.sh        #   一键部署入口
│   ├── install.sh       #   release 自举安装器（下载 + 校验 + 部署）
│   ├── easynet          #   服务端统一运维命令
│   └── ...
├── scripts -> server/   # 兼容符号链接（远端布局固定为 /opt/easynet/scripts）
├── core/                # Rust 管理核心 + easynet-controller CLI
│   ├── src/             #   inventory/remote/deploy/engine/backup/costs/cloud/dns
│   ├── mobile-bridge/   #   macOS/Android/iOS 共享 JSON bridge
│   ├── android-jni/     #   Android JNI 包装
│   └── ios-ffi/         #   iOS 静态库 + C ABI
├── app/                 # 客户端
│   ├── ui/              #   共享 NSH TSX UI
│   ├── shared/apple/    #   iOS/macOS 共用 PacketTunnelProvider.swift
│   ├── macos/           #   Rust NSH 宿主 + Network Extension System Extension + package.sh
│   ├── ios/             #   Swift NshAppView 宿主 + Packet Tunnel 扩展
│   └── android/         #   Kotlin NshView 宿主 + VpnService/libbox
├── tools/spikes/        # 历史 spike 与 NSH/libbox vendor 构建辅助
├── tests/               # 服务端 Bash Bats 测试
├── docs/                # 路线图、ADR、部署/客户端文档与 runbook
├── .github/workflows/   # Tests / Core / Android release / Notarize preview
├── CHANGELOG.md
└── README.md
```

## 快速开始

- 环境：
  - 系统：`Ubuntu 22.04+` / `Debian 11+`
  - CPU 及内存：`1C1G` 起步
  - 端口：至少开放 `22/tcp`、`80/tcp`、`443/tcp`；按需增加各协议默认端口
- 推荐协议：日常优先 `Xray+Reality`；需要 UDP/QUIC 补充时使用 `balanced` 策略
- 客户端：
  - Windows/macOS/Linux 用 `Clash Verge Rev`
  - Android 用 `Clash Meta for Android`
  - iOS 用 `Shadowrocket`
  - Raspberry Pi / 卡片机用 `sing-box`

### 一键部署（推荐）

无需 `git clone`，下载自举安装器并执行即可（自动下载 release 包、校验 SHA256、解压到 `/opt/easynet` 后启动部署）：

```bash
curl -fsSL https://github.com/EasyIndie/EasyNet/releases/latest/download/easynet-install.sh -o install.sh
sudo bash install.sh
```

自动化部署（`EASYNET_*` 变量原样透传给 `deploy.sh`）：

```bash
sudo EASYNET_PROFILE=balanced EASYNET_DOMAIN=world.example.com bash install.sh
```

指定版本或安装目录：

```bash
sudo EASYNET_VERSION=<版本 tag> EASYNET_INSTALL_DIR=/opt/easynet bash install.sh
```

升级（release 安装的机器，保留现有 `.env`；也可用 `easynet upgrade`）：

```bash
sudo EASYNET_VERSION=<新版本 tag> bash install.sh
```

> 安装器遵循项目「无 `curl | bash`」规范：先落地、校验 SHA256、通过后才执行；失败即中止。
> 目标机要求 root 权限的 `Ubuntu 22.04+` / `Debian 11+`。

### 从源码部署（**仅开发 / 审计**，生产请用上面的 release 安装）

```bash
git clone https://github.com/EasyIndie/EasyNet.git
cd EasyNet
./server/deploy.sh
```

最短流程：

1. 运行脚本并按提示选择协议（交互菜单按抗 DPI 能力从高到低排列）
2. 保存部署输出的密码、密钥参数和订阅链接
3. 运行 `./server/smoke_test.sh` 快速检查服务、端口、防火墙和订阅入口
4. 在客户端中按类型导入订阅：
   - `Clash Verge Rev` 使用部署输出中的 Clash 订阅（`clash` 端点）
   - `Shadowrocket` / `v2rayN` / `v2rayNG` 使用 URI 订阅（`sub` 端点）
   - `sing-box` 使用 sing-box 配置（`singbox` 端点）
   - Raspberry Pi / 卡片机使用 sing-box 配置 + 两行安装命令
   - 忘记链接时运行 `./server/show_subscription.sh` 重新显示订阅链接和二维码
   - 怀疑订阅链接泄露时运行 `./server/rotate_subscription.sh` 主动轮换

### 自动部署

```bash
# 按策略部署（推荐）
EASYNET_PROFILE=balanced EASYNET_DOMAIN=world.example.com ./server/deploy.sh

# 按模块名称部署
EASYNET_MODULE=xray-reality ./server/deploy.sh

# 按编号部署（0 = 全部）
EASYNET_SERVICE_CHOICE=0 EASYNET_DOMAIN=world.example.com ./server/deploy.sh

# 最强抗 DPI 配置示例（Reality 自偷 + 端口跳变；XHTTP 节点不进 sing-box 订阅）
EASYNET_PROFILE=balanced \
  EASYNET_DOMAIN=world.example.com \
  EASYNET_REALITY_MODE=self \
  EASYNET_REALITY_TRANSPORT=xhttp \
  EASYNET_REALITY_XMUX_CONCURRENCY=4 \
  EASYNET_HYSTERIA2_PORT_HOPPING=20000-30000 \
  ./server/deploy.sh
```

所有环境变量详见 [`.env.example`](./.env.example) 和[部署说明](./docs/deployment.md)。

### 卸载部署

```bash
# 全部卸载
EASYNET_UNINSTALL_CHOICE=0 ./server/uninstall.sh

# 按模块卸载
EASYNET_UNINSTALL_MODULE=xray-reality ./server/uninstall.sh
EASYNET_UNINSTALL_MODULE=edge ./server/uninstall.sh
```

> 交互菜单中的编号由模块发现自动生成（卸载按字母序排列），当前顺序：edge → hysteria2 → shadowsocks → wireguard → xray-reality → 退出。

## 文档

- [备份、迁移与运维](./docs/runbooks/recovery.md) — 恢复密钥、跨机恢复、原生配置导出和云用量
- [架构与模块边界](./docs/architecture.md) — 目录分层、依赖规则与扩展方式
- [移动端发布](./docs/mobile-release.md) — iOS TestFlight / Android Play 打包与发布检查清单
- [发布签名与校验](./docs/release-signing.md) — cosign 无密钥签名、校验步骤与固定 SHA256 用法
- [App Store 上架资料](./docs/app-store-listing.md) — EasyNet Connect 商店文案、隐私/审核设置与公开页面
- [隐私说明](./PRIVACY.md) — 本地优先、不收集用户数据
- [路线图](./docs/roadmap.md) — 本地管理应用（Rust 核心 + 客户端）路线与里程碑；技术决策见 [docs/adr](./docs/adr/)

- [部署说明](./docs/deployment.md) — 部署、协议选择、订阅承载、完整配置项清单
- [客户端说明](./docs/clients.md) — 全平台客户端安装、导入与常见问题
- [故障排查指南](./docs/troubleshooting-guide.md) — 分协议、分场景的排障流程
- [架构评估报告（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/architecture-review.md) — 代码质量与架构改进建议
- [安全审计报告（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/security-audit.md) — 协议抗 DPI 与实现层安全评估
- [统一服务端方案分析（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/unified-backend-analysis.md) — sing-box / Xray-core 收敛可行性与趋势（结论：维持现状，优先评估 Xray-core）
- [服务端演进路线图（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/server-roadmap.md) — 现状盘点 + 业内趋势 + 演进方向（近期加固 → xray-unified PoC → 长期触发器）
- [统一跨平台客户端方案（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/unified-client-analysis.md) — Flutter + sing-box 核心的 7 平台方案（仅方案）
- [第三轮全面审计（2026-09-27）（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/audit-round3.md) — 重置后复验 + 历史问题闭环核验（31 项）
- [第二轮全面审计（2026-09-27）（历史归档）](https://github.com/EasyIndie/EasyNet/blob/08da5f40f093a59bb0dfb2c1fd6260b6f0e1e942/docs/audit-2026-09-27.md) — 重置后全新部署验收 + 安全/稳定/性能/客户端体验
- [SSH 加固](./server/security/harden_ssh.sh) — 部署默认应用（`EASYNET_HARDEN_SSH=false` 可关闭），部署成功后自动确认，失败保留 10 分钟自动回滚保险
- [运维 Runbook](./docs/runbooks/) — [VPS 运行时审计](./docs/runbooks/vps-audit.md)、[SSH 加固手册](./docs/runbooks/ssh-hardening.md)、[监控告警配置](./docs/runbooks/monitoring.md)

## 贡献指南

欢迎贡献！请阅读[贡献指南](CONTRIBUTING.md)开始。

- [行为准则](CODE_OF_CONDUCT.md)
- [安全策略](SECURITY.md)
- [变更日志](CHANGELOG.md)

## 许可证

Copyright © 2026 EasyIndie

本项目采用 **GNU Affero General Public License v3.0 (AGPL v3)** 发布。

AGPL v3 是一个强 copyleft 许可证，它要求：
- ✅ 任何人可以自由使用、修改、分享本软件
- ✅ 修改后的版本如果通过网络提供服务，**必须向用户公开修改后的完整源码**
- ❌ 不得将本软件或其修改版本闭源商业化

这意味着任何基于本项目的二次开发、衍生产品或 SaaS 服务都必须以 AGPL v3 开源发布。这是标准开源许可证中对"被商用抄袭"防御力最强的选择。

完整的许可证文本见 [LICENSE](./LICENSE) 文件。
