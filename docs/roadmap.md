# EasyNet 路线图

更新：2026-11-11。取代 `docs/planning/` 下的 G0–G6 计划与任务卡（保存在标签
`archive/chatgpt-g0-2026-10-18`）。

## 目标

**You own your VPN**：用户在自己的电脑上，用自己的 VPS 完成
检测 → 部署 → 连接 → 运维，之后再扩展到成本、备份、迁移和云厂商开机（BYOC）。

原则保持不变（见 [ADR-001](adr/ADR-001-local-first.md)、[ADR-003](adr/ADR-003-ssh-first.md)）：
本地优先、无中央服务、SSH 为管理通道、Agent 可选、数据面独立运行、配置可随时导出给第三方客户端。

## 架构

```
UI（Flutter，后续）  ──┐
CLI（easynet-controller）┴─> Go 核心 controller/
                              ├─ inventory   服务器清单（SQLite）
                              ├─ remote      SSH（agent / known_hosts 信任）
                              ├─ deploy      上传 scripts/ + .env，远程执行 deploy.sh
                              ├─ profile     拉取服务端生成的客户端配置
                              └─ engine      客户端内核接口（sing-box 首个实现）
                                     │
                            VPS 上现有 Bash 工具（scripts/）
```

技术栈见 [ADR-004](adr/ADR-004-controller-language.md)（Go）、
[ADR-005](adr/ADR-005-local-state-storage.md)（SQLite）、
[ADR-006](adr/ADR-006-client-stack.md)（Flutter UI + Go 核心 + 可替换引擎）。

## 里程碑

| 版本 | 内容 | 验收 |
|---|---|---|
| **v0.1 CLI 闭环** | 添加服务器、确认主机指纹、只读检查、远程部署（`compat`/`balanced`）、拉取 sing-box 配置、本机 `connect`、远程 status/logs/restart | 测试 VPS 上：首次部署、重复部署不轮换密钥、拉取的配置 `sing-box check` 通过并能真实连接；管理器退出后数据面继续工作 |
| v0.2 macOS 应用 | Flutter 界面：服务器列表、部署与日志、一键连接/断开；VPN 走 sing-box TUN + 特权辅助程序 | 干净 Mac 上安装、部署、连接、断开、恢复网络 |
| v0.3 Android | 同一 UI + `VpnService` + libbox | 真机连接与断开 |
| v0.4 运维 | 配置备份/恢复到另一台 VPS、手工成本记录 | 第二台 VPS 恢复演练 |
| 之后 | iOS / macOS Network Extension（需 Apple 开发者账号）、BYOC、Windows/Linux | 按平台单独验收 |

每个里程碑验收通过后合并到 `main`。

## 已知限制

- sing-box 不支持 AmneziaWG 和 XHTTP；这类节点只能导出给对应官方客户端
  （XHTTP 导出问题在 `main` 上单独修复）。
- v0.1 仅支持 Ubuntu/Debian + systemd 的已有 VPS，管理端为 macOS。
