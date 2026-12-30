# EasyNet 路线图

更新：2026-12-24。取代 `docs/planning/` 下的 G0–G6 计划与任务卡（保存在标签
`archive/chatgpt-g0-2026-10-18`）。

## 当前状态（2026-12-30）

协议收敛里程碑（#32）已完成：

- **M1 下线**（#22、#23、#27）：停止新增 AmneziaWG/Shadowsocks，提供只读盘点、备份预览/选择迁移与显式停用；移除退役模块和订阅输出。临时测试 VPS 验证了旧备份迁移、回滚和保留节点连接。
- **M2 统一部署**（#24、#28）：新装使用唯一标准部署（Xray+Reality + Hysteria2），旧 CLI/profile 保持解析兼容；App 向导/设置移除策略和协议选择，控制器合并 `.env` 保留未管理字段，UI 完成多视口断言。
- **M3 客户端先行升级**（#25、#29、#30）：sing-box/libbox 1.14.12、Mihomo 1.19.36 候选与预编译 `libbox-v1.14.12-r1` 发布；内测上传 iOS 0.13.6 (31)、macOS 0.13.6 (31) 至 TestFlight/App Store Connect，Android 0.13.8 (1308) 至 Play internal（真机安装未验证，见[移动端发布记录](mobile-release.md)）；Hysteria2 服务端升级 2.14.1 完成真实连接、UDP/DNS、重启和回滚验证；REALITY 服务端升级 Xray 26.12.22（客户端尚未对外发布；最低要求 sing-box/libbox 1.14.12 或启用兼容选项的 Mihomo 1.19.36，旧 1.14.2 与默认 Mihomo 不再支持）；临时 VPS 实测两个协议健康检查、sing-box/Mihomo TCP+UDP、升级成功与强制健康失败回滚通过，详见[协议升级兼容性验证](research/2026-12-protocol-upgrade-validation.md)。
- **M4 统一生命周期**（#26、#31）：`server/core/protocol.sh` 统一 manifest pin/能力、配置校验、安装/启停/重启/状态/卸载与真实握手健康探测；`server/core/upgrade.sh`（服务端与 Rust 控制器共用）执行预检、项目/二进制/配置快照、逐协议更新与验证、失败恢复及 `--rollback` 重试。临时测试 VPS 完成标准部署、真实健康探测、升级成功、强制健康失败自动回滚；测试实例和临时密钥已销毁，生产实例未触碰。

## 当前状态（2026-12-24）

[0.13.1](https://github.com/EasyIndie/EasyNet/releases/tag/0.13.1) 修复客户端远程 Shell 兼容性、升级结果误报、失败时可能提前退出，以及原有 `.env` 丢失时未触发回滚的问题。0.13.0 标签未包含提交 `40f5ed7` 的两处脚本修复，之前临时 VPS 的记录不能替代 0.13.1 正式包验收。

发布提交 `2dc8237` 的五个标签工作流均已通过，GitHub Release 共 14 个资产。服务端压缩包、APK、AAB、IPA 和 PKG 的 SHA-256 均匹配。APK 版本码 1301，IPA 主应用和 VPN 扩展均为 0.13.1（build 26），PKG 已验证签名、公证与 stapler。商店构建成功不代表已提交审核。

| 事项 | 已验证 | 后续 |
| --- | --- | --- |
| [#6 客户端](https://github.com/EasyIndie/EasyNet/issues/6) | 0.12.0 已验证 macOS 扩展与按需重连、iPhone 分流与 DNS、Android 按 App 分流。iOS 调试构建已直接执行 App Intents。 | 本地双节点 Auto 切换通过。正式签名快捷指令、真实网络切换见 [#12](https://github.com/EasyIndie/EasyNet/issues/12)。 |
| [#8 运维](https://github.com/EasyIndie/EasyNet/issues/8) | 0.13.1 隔离测试覆盖正常升级、安装失败、版本不符、服务异常、配置变更和丢失。 | 临时 VPS 升级、错误摘要回滚、流量通过。断连恢复和正式包导出见 [#12](https://github.com/EasyIndie/EasyNet/issues/12)。Windows/Linux 延至 [#11](https://github.com/EasyIndie/EasyNet/issues/11)，管理 Agent 与 SSH 救援不做。 |
| [#9 商店](https://github.com/EasyIndie/EasyNet/issues/9) | Apple 和 Google 开发者账号均已开通。 | 验证 TestFlight 与 Google Play 内测安装，再完成商店资料和审核。 |
| [#7 云管理](https://github.com/EasyIndie/EasyNet/issues/7) | Vultr 已支持实例管理、账单和用量查询。 | 真实成本对账、云防火墙变更、第二云厂商。 |

### 2026-12-24 验收补充

- Android 0.13.6（1306）已替代 1305，Play 内测轨道回读为 `completed`。本地 APK、AAB 和 Play 签名通用 APK 均无相册或存储读取权限。Play APK 的签名、targetSdk 36 与 16 KB 对齐检查通过。PICO 4 能解析系统选图请求，尚待实测选择、解码与取消。未提交正式审核。

- Android 新构建统一为 `com.easynet.app`。API 35 ARM64 只读模拟器验证旧版 0.13.1 和迁移后签名 APK 可并存，UID 不同。新包冷启动、桥接就绪、VPN 服务与磁贴注册、快捷指令目标解析通过。Play 已接受新包名，仍待验证真机隧道与 Play 商店安装升级。见[迁移说明](mobile-release.md#包名迁移与互操作)。
- Play App Signing 已切换为导入现有应用签名密钥，独立 AAB 上传密钥证书已登记；内部测试 0.13.3 (1303) 已发布，Play 签名通用 APK 证书与本地应用签名证书一致。0.13.5 / 1305 已发布至 Play 内部测试轨道。[Android 发布工作流](https://github.com/EasyIndie/EasyNet/actions/runs/51509134367) 已验证签名构建和重复上传跳过逻辑。GitHub 最新正式版仍为 0.13.1。Android 15 API 35 Google Play 模拟器验证 GitHub 0.13.2 (1302) → Play 签名 0.13.3 (1303) → GitHub 0.13.5 (1305) 覆盖升级：简体中文设置保留，`firstInstallTime` 与 UID 不变；相机运行时权限、扫码 Activity、CONNECT/DISCONNECT/TOGGLE intent 与快捷方式注册通过。Play 通用 APK 含 PairIP 许可证保护，侧载不能替代 Play 商店安装；真实 Play 商店更新和 VPN 真机重连仍待带 Play 账号设备或远程真机额度恢复。Windows 上 Android 17 / API 37 模拟器存在系统服务不稳定问题。

- 自建订阅的 `Proxy → Auto` 组合使用固定版本 sing-box 1.14.2 做本地回环测试。两个模拟 HTTP 节点使用 2 秒探测间隔，较快的 A 停用后新请求切到 B。正式配置间隔为 5 分钟。导入订阅的「测速并自动选择」是手动触发的 TCP 测速。
- 临时 Ubuntu 24.04 VPS（compat）从 0.13.0 开始，错误 SHA-256 回滚至 0.13.0，正确摘要升级至 0.13.1。三次检查均为 6 个服务 active、配置哈希一致、权限 600、快照无残留。两次流量读取收发均增长。实例和临时 SSH 密钥已销毁。
- 0.13.1 验收暴露 CLI 日志阻塞。修复后用本地模拟 SSH 服务验证默认、hy2、deploy 三条命令均脱敏并退出。NSH 测试验证传给 `file.save` 的文件名与脱敏正文，未操作系统文件选择器。
- 临时 Vultr Debian 13 `compat` VPS（`vc2-1c-1gb`/ewr；测试后实例、临时 SSH 密钥和本地状态已清理，生产实例未触碰）完成 #12 需要在 VPS 上验证的部分：
  - `logs` 默认、`hy2`、`deploy` 三类命令均在约 5–6 秒内退出并脱敏。
  - macOS 27.2.1 arm64 + `sing-box 1.14.4`：停止 Xray 后新连接在 Auto 组尝试 Reality 失败并切换到 Shadowsocks，出口为临时 VPS。
  - 客户端远程升级中 `SIGKILL` 本地进程断开 SSH：远端升级检测到失败后自动回滚，版本保持 `0.13.6`、`.env` SHA-256 不变、六个服务 active、快照清空。验收发现输出管道关闭会触发 `SIGPIPE` 中止回滚，已修复并补回归测试。
  - 正常升级 `0.13.6 → 0.13.1` 成功，`.env` 不变、六个服务 active、快照清空。

下文按时间保留历史验收记录，早期的待办以本节为准。

## 目标

**You own your VPN**：用户在自己的电脑上，用自己的 VPS 完成
检测 → 部署 → 连接 → 运维，之后再扩展到成本、备份、迁移和云厂商开机（BYOC）。

原则保持不变（见 [ADR-001](adr/ADR-001-local-first.md)、[ADR-003](adr/ADR-003-ssh-first.md)）：
本地优先、无中央服务、SSH 为管理通道、Agent 可选、数据面独立运行、配置可随时导出给第三方客户端。

## 架构

```
NSH UI（TSX）        ── macOS: Rust 宿主 / iOS: Swift NshAppView / Android: Kotlin NshView
CLI（过渡期 Go CLI）  ──> Rust 核心 core/（已迁移；现有 Go v0.1 保留作行为参考）
                              ├─ inventory   服务器清单（SQLite）
                              ├─ remote      SSH（agent / known_hosts 信任）
                              ├─ deploy      上传 server/ + .env，远程执行 deploy.sh
                              ├─ profile     拉取服务端生成的客户端配置
                              └─ engine      客户端内核接口（sing-box 首个实现）
                                     │
                            VPS 上现有 Bash 工具（server/）
```

技术栈见 [ADR-004](adr/ADR-004-controller-language.md)（历史 Go 选择；2026-12-17 修订为新核心用 Rust）、
[ADR-005](adr/ADR-005-local-state-storage.md)（SQLite）、
[ADR-006](adr/ADR-006-client-stack.md)（NSH UI + Rust 核心 + 可替换引擎）。

## 里程碑

| 版本 | 内容 | 验收 |
|---|---|---|
| **v0.1 CLI 闭环** | 添加服务器、确认主机指纹、只读检查、远程部署（`compat`/`balanced`）、拉取 sing-box 配置、本机 `connect`、远程 status/logs/restart | 测试 VPS 上：首次部署、重复部署不轮换密钥、拉取的配置 `sing-box check` 通过并能真实连接；管理器退出后数据面继续工作 |
| v0.2 macOS 应用 | NSH UI（TSX）+ Rust macOS 宿主；服务器列表、部署与日志、一键连接/断开；VPN 走 sing-box TUN + 特权辅助程序 | 干净 Mac 上安装、部署、连接、断开、恢复网络 |
| v0.3 Android | 同一 NSH UI + Kotlin 宿主（`NshView`）+ `VpnService` + libbox | 真机连接与断开 |
| v0.4 运维 | 配置备份/恢复到另一台 VPS、手工成本记录 | 第二台 VPS 恢复演练 |
| **v0.5 iOS**（验收通过） | Swift 宿主 + `NshAppView` + Network Extension + libbox；共享 NSH UI/Rust 移动桥 | iPhone SE3 真机安装、连接、断开与真实流量 |
| **v0.6 BYOC**（Vultr 验收通过） | 可扩展 Provider + Vultr 开机/销毁 + 备份恢复/成本联动 | 创建、恢复、DNS、真实代理验收 |
| **v0.7 共享 UI / DNS**（验收通过） | 共享 UI 云厂商/成本/备份/DNS 入口 + Cloudflare DNS 自动化 | `nsh test` + macOS 打包启动 + iOS 真机 bridge 冒烟 + Android 模拟器面板 + Cloudflare 实测 |
| **v0.8 移动端发布**（验收通过） | iOS TestFlight/App Store 打包、Android AAB/Play 打包、真机完整运维流程验收 | 本地 Distribution IPA/AAB 构建 + CI release 产物 + 真机完整 cloud/cost/backup/DNS 流程 |

每个里程碑验收通过后合并到 `main`。

## 已完成的客户端栈 spike（2026-12）

- `tools/spikes/nsh-minimal`：NSH `0.10.0` 的 TSX + Rust `nshm` app 在 macOS、iOS 模拟器、Android 模拟器上验证。
- `tools/spikes/nsh-embed`：NSH 嵌入 Swift/Kotlin 宿主与 VPN 扩展验证（`host.call`/`host.post` 桥接、
  Packet Tunnel 扩展编译嵌入；Android 已跑通 `VpnService.prepare` 系统授权 + 真实 TUN，
  并接入 sing-box v1.14.2 libbox：Android 模拟器内流量经测试服出口 `203.0.113.10`，断开后恢复直连；
  Android 已在 Pico A8110（Android 10）真机验证：`VpnService` 前台服务 + libbox 连接经测试服出口
  `203.0.113.10`，断开后恢复直连；iOS 已在 iPhone SE3 真机完成 Packet Tunnel + libbox：真实连接经
  测试服出口 `203.0.113.10`，断开后状态恢复 disconnected）。
- `tools/spikes/nsh-macos`：Rust 宿主（`nsh-platform-macos` `AppView`）加载 TSX + 真实 `sing-box` helper；
  helper 已改为 Unix socket daemon（JSON 协议、配置校验、root/TUN 守卫），proxy 模式 IPC 端到端
  HTTP 200 通过；已安装 root launchd helper，并在断开本机 VPN 后完成完整 TUN 流量验收：
  `tun-e2e.py` 经 root helper 建立 utun + auto_route，`https://api.ipify.org` 返回测试服出口
  `203.0.113.10`，断开后 utun/路由清理干净。

## Rust 核心迁移（v0.2 依赖，2026-12-17 完成）

- `core/` 为 Rust 核心工作区（包名 `easynet-core`），已迁移原 Go 核心全部模块：
  `inventory`、`privatepath`、`state`、`remote`（SSH trust/agent/key 认证与命令执行）、
  `deploy`（预检、bundle、env、上传/部署/拉取）、`engine`（sing-box 代理与 TUN 配置）以及
  CLI 命令（server/deploy/status/logs/restart/profile/connect）。
- Rust 测试覆盖 inventory 兼容性/ACL/CAS、env/bundle/preflight、sing-box 配置准备与真实
  `sing-box check`、CLI 生命周期；并已在测试 VPS 完成 trust/check/deploy/profile fetch/
  connect/status/restart 验收，重复 deploy 生成的客户端配置与之前字节一致，代理流量经测试服出口。
- Go `controller/` v0.1 已移除，Rust 核心为唯一实现。

## v0.2 macOS 应用（验收通过）

- `app/`：NSH TSX UI（`app/ui`）+ Rust 宿主（`app/macos/host`）+ root helper
  （`app/macos/helper`），已接入 `core` 的 inventory/SSH/deploy/profile/engine。
- UI 已支持服务器添加/移除/选择、主机密钥探测与指纹确认、只读预检、profile 拉取、
  部署（流式日志）、状态/日志、一键连接/断开。
- 已验证：`nsh check`/`nsh test`（UI 桥接全流程）、host proxy selftest（测试 VPS 部署、
  拉取配置、sing-box 代理启动、HTTP 出口检查、断开清理）；断开本机 VPN 后完成 host TUN
  selftest：root helper 创建 utun、HTTP 出口检查返回测试服地址，断开后 utun 消失、
  默认路由恢复 en0、无残留 sing-box。
- 已新增 `app/macos/package.sh` 生成 ad-hoc 签名 `EasyNet.app`（内含宿主、UI bundle、
  `server/`、helper 与 sing-box）；Rust 核心全部测试在 macOS 13.7.8 x86_64 通过，并修复
  Intel 上私有路径检查的 `lstatx_np$INODE64` ABI。干净 Intel Mac 上已分别走到部署/拉取配置
  和 bundled helper 代理连接，但 NSH 0.10.0 要求 macOS 14+，该机（macOS 13.7.8）在 NSH 视图
  `displayLink` 处中止。
- 已在干净 arm64 Mac（macOS 27.2.1）验证 ad-hoc `EasyNet.app` 安装、GUI 启动、仅系统库依赖
  （vendored OpenSSL）、打包资源解析、profile 拉取及 bundled helper/sing-box 代理连接/出口
  检查/断开；部署上传并运行到服务端 `deploy.sh`（该次因测试 VPS 的 Ubuntu apt 镜像包 404
  中断，同一打包部署在此前 arm64/x86_64 宿主已完成）。
- 已在一台干净 arm64 Mac（macOS 27.2.1）上由管理员安装 root helper，并完成打包 app TUN
  端到端验收：root helper 创建 `utun11`、HTTP 出口检查返回测试服地址、断开后 `utun11`
  消失、默认路由恢复 `en0`、无残留 sing-box。TUN 改用 sing-box `gvisor` 栈（该机 `system`
  栈在存在其他 utun/Network Extension 状态下不回包，gVisor 在 arm64/Intel 均正常）。
- 发布包装已补齐应用图标、LICENSE/THIRD_PARTY_NOTICES/sing-box GPL 文本；`package.sh` 支持 Developer ID + hardened runtime 签名；仓库级 Apple secrets 已接入 `notarize-preview` workflow，并完成一次 Apple 公证（status Accepted、staple 校验通过、`spctl` 报告 Notarized Developer ID），产物作为 Actions artifact 上传。

## v0.3 Android（验收通过）

- `app/android/`：复用共享 `app/ui`（NSH TSX），Kotlin `NshView` 宿主实现同一
  `server.*` / `deploy.start` / `profile.fetch` / `vpn.*` bridge；Rust 核心经
  `core/android-jni`（JNI JSON bridge）复用，Android 平台已补齐
  inventory/privatepath 支持（应用沙箱祖先路径信任）。
- 构建：`app/android/build-android.sh`（无 Gradle，Android SDK/NDK + NSH/libbox/kotlinc
  vendor）；生成 `EasyNetAndroid.apk`。
- 已在 Android 15 arm64 模拟器验证：UI bridge 加载、添加服务器、主机指纹信任、远程部署、
  配置拉取、libbox `tun0` 建立与经测试 VPS 出口访问、断开清理。
- 应用内 SSH 密钥/凭据管理已完成：共享 UI `SSH 凭据` 区域 + `ssh.status` / `ssh.import_key` /
  `ssh.remove_key` bridge（macOS host 与 Android JNI 均写入 `state/ssh/id_ed25519` mode 600；
  macOS 仍支持 agent/`~/.ssh` 回退）。
- Pico A8110（Android 10，arm64-v8a）真机验收通过：前台服务 `VpnService` + libbox 建立
  `tun0`，真实 HTTPS 经测试服出口返回测试 VPS 地址，断开后恢复 `disconnected`、`tun0`
  移除且无残留；测试后应用数据已清理。
- 发布签名：`app/android/build-android.sh --release` 支持非 debuggable release APK、
  release keystore 签名与 v2/v3 签名校验；新增 `android-release` workflow
  （`workflow_dispatch` 与版本 tag 触发，上传 APK/SHA-256，tag 时附加到 GitHub Release）；
  仓库级 Android 签名 secrets 已配置，签名 APK 已在 Pico A8110 安装启动验证。

## v0.4 运维（验收通过）

- Rust 核心 + CLI 已加入：
  - `backup create/list/restore`：备份归档包含 `/opt/easynet/.env`、`/var/lib/easynet`
    （排除回滚备份目录）、`/etc/ssl/easynet-edge`、`/root/.acme.sh`；保存在本机
    `<state>/backups/<server>/<timestamp>.tar.gz`（0600）并附 SHA-256/size/env keys manifest；
    restore 校验归档条目/校验和、上传最新 scripts、远端解包、执行 `easynet deploy` 并拉取配置。
  - `cost add/list/remove`：本机 `<state>/costs.json`（0600）手工成本记录，金额用十进制字符串
    避免浮点误差，按币种汇总。
- 已在测试 VPS 完成备份 → 原地恢复演练：备份约 522 KB，恢复后 `singbox`/`clash`/`sub`
  与恢复前字节一致，部署健康。
- 恢复演练（重装后的测试 VPS 作为干净第二目标，并在删除全部受管状态/配置/证书、停止服务后再次演练）：
  - 修复演练发现的两个问题：新主机无 crontab 时 `cron_install_restart_job` 在 `pipefail` 下失败；
    备份初版缺少协议运行配置/密钥（`/usr/local/etc/xray`、`/etc/hysteria`、`/etc/shadowsocks-rust`、
    `/etc/amnezia/amneziawg`）
  - 最终恢复成功：`singbox`/`clash`/`sub` 与恢复前字节一致，四个协议服务/nginx/fail2ban 全部
    active，HTTPS 200，经恢复 VPS 的真实代理出口校验通过；本地 `cost add/list/remove` 验证通过
- 应用 UI 的备份/成本入口仍可作为后续增强（当前通过 `easynet-controller` CLI 使用）。

## 已知限制

- sing-box 不支持 AmneziaWG 和 XHTTP；这类节点只出现在对应官方客户端订阅中
  （XHTTP 的 sing-box 渲染省略与警告已由 PR #15 修复）。
- v0.1 仅支持 Ubuntu/Debian + systemd 的已有 VPS，管理端为 macOS。
- NSH 仍在 v0.x；Swift/Kotlin 宿主只加载 TSX bundle，macOS/桌面宿主必须是 Rust。


## v0.5 iOS（验收通过）

- 新增 `app/ios/` 生产宿主：`EmbedViewController`（NSH bridge 全方法）、`CoreBridge`
  （Swift 调用 C ABI）、`SystemVPNController`（真机 `NETunnelProviderManager` / 模拟器
  mock）、`VPNExtension`（Packet Tunnel + libbox）、`project.yml`、`build-ios.sh`。
- 共享 `app/ui` bundle 和内嵌 `server/` 随 app 打包；状态/源码目录在应用沙箱
  `Application Support/EasyNet/`，保持 0700。
- `build-ios.sh` 生成 Rust iOS XCFramework、Xcode 工程并构建/安装；已在 iPhone SE3 完成
  Release 自动签名安装（`com.easynet.app`，`VPNExtension.appex` 已嵌入），
  模拟器产物构建成功。
- iPhone SE3 真机验收通过：生产 app 加载共享 NSH UI（`bridge.ready from ios-swift`），
  导入 SSH 私钥、信任主机密钥、拉取 `singbox`/`clash`/`sub` profile，经
  `NETunnelProviderManager` + Packet Tunnel + libbox 建立连接，HTTPS 出口由手机直连地址切换为
  测试 VPS 地址，断开后恢复 `disconnected`；`--easynet-autotest` 驱动完整流程。
- 仍需后续：App Store/TestFlight 正式打包、iOS 上备份/成本入口、多平台统一发布流水线。

## iOS 核心桥接可行性（2026-12-17）

- 抽取共享 `core/mobile-bridge`（JSON-in/JSON-out，同一组 `servers.*` /
  `server.*` / `profile.fetch` / `deploy.start` / `vpn.prepare` / `ssh.*` 方法），
  Android JNI 与新增 iOS FFI 共用。
- `core/ios-ffi` 以 `staticlib` 构建 `libeasynet_core_ios.a`，导出 C ABI
  `easynet_call` / `easynet_free_string`（头文件 `ios-ffi/include/easynet_core_ios.h`）。
- 验证：`aarch64-apple-ios` 与 `aarch64-apple-ios-sim` 均编译通过，确认 vendored
  OpenSSL/`ssh2` 与 bundled SQLite 可用于 iOS 真机与模拟器；C ABI 单元测试通过；
  Android release APK 经共享 bridge 重构后重新构建并在 Pico A8110 启动验证。
- 限制：`cargo build --target aarch64-apple-ios` 对 `easynet-controller` CLI 可执行文件
  做最终链接时缺少 `___chkstk_darwin`，不影响库/静态库；iOS 应用直接链接静态库。
- 下一步：Swift 宿主 + `NshAppView` + `CoreBridge`、SSH 私钥导入与真实 profile 拉取/
  部署，以及 Network Extension + libbox 真机验收。


## v0.6 BYOC（Vultr 验收通过）

- 设计：`core/src/cloud/` 提供 `Provider` 抽象与注册表（后续可扩展
  DigitalOcean/Hetzner 等 provider），provider 凭据保存于本机
  `<state>/providers/<provider>.key`（mode 600）或环境变量，禁止进入仓库。
- 首批命令：`cloud auth`、`cloud plans/regions/os/instances`（只读）、`cloud create`
  （创建前打印月费/小时费并要求确认，默认关闭 provider backups，保存本地 cloud
  metadata + 加入 inventory + 等待 SSH/信任主机密钥，可选 `--env/--profile` 部署或
  `--restore-backup SOURCE` 恢复旧备份，`--record-cost` 记成本）、`cloud destroy`
  （只允许删除有 EasyNet 元数据且实例 ID/label 匹配的实例，拒绝删除已有/生产实例）。
- 验收：最终备份完成后删除旧 旧测试 VPS；用 `cloud create` 创建 `byoc`
  （`vc2-1c-0.5gb` + `ewr`，$3.50/月，backups disabled，Debian 13；Ubuntu 24/26 需要
  1000MB 被 Vultr 拒绝）；`backup restore byoc latest --backup-server test` 恢复部署成功，
  全部服务 active、profile 重新拉取、订阅 HTTPS 200、真实代理出口为新 VPS；Cloudflare
  `test-world.example.com` A 记录指向新 IP 且无 AAAA，production VPS 未触碰。云厂商销毁安全
  保护（仅本地 cloud metadata 匹配的实例可删）也已实测；期间修复 Debian 13 AmneziaWG
  安装与恢复后 Shadowsocks 配置组权限两处 Bash 问题（已合入 main）。
- 后续：按需扩展更多 provider；BYOC 的实际账单成本录入与客户端 UI 入口后置。


## v0.7 共享 UI 运维入口与 DNS 自动化（验收通过）

- 结构：`server/`（服务端 Bash 数据面，`scripts -> server` 兼容）、`core/`（Rust 核心 +
  CLI + mobile-bridge/JNI/iOS FFI + cloud/dns）、`app/`（共享 UI + 三平台宿主）、
  `tools/spikes/`；Go `controller/` 已删除。
- 后端：mobile-bridge 新增 cloud/cost/backup/dns bridge 方法；macOS host 注册共享
  bridge；`dns` 模块支持 Cloudflare token/zone 本地 600 配置、精确 A 记录更新和 AAAA
  清理；CLI `dns auth/status/records/set` 与 `cloud create --dns-host`。
- UI：共享 `app/ui` 新增 BYOC（API Key、套餐、价格确认、创建、安全销毁）、成本、备份/
  恢复、Cloudflare DNS 配置与更新（均带确认步骤）；`nsh check` 与 `nsh test` 通过。
- 验收：macOS `package.sh` 生成 `EasyNet.app` 并成功启动渲染，Resources 包含 `server/` 与新
  capabilities；iPhone SE3 真机加载共享 UI 并验证 cloud/cost/dns/backup bridge 空状态；
  Android arm64 模拟器安装 release APK、`bridge.ready` 且新成本/备份等面板渲染正常；
  Cloudflare 真实 API 使用临时最小权限 Token 完成 `dns auth/records/set` 实测（精确主机
  A 记录不变确认、无 AAAA、其他主机未改动、公共 DNS 与 HTTPS 200），测试后删除本地 Token。
- 后续：iOS/Android 正式 TestFlight/商店打包、云厂商第二 provider、Windows/Linux 桌面端。

## v0.8 移动端发布（验收通过）

- 应用标识统一：macOS `com.easynet.app`、iOS `com.easynet.app` / `com.easynet.app.tunnel`、
  Android `com.easynet.android`、共享 NSH UI `com.easynet.app`。
- 修复移动端云端/DNS 操作：iOS/Android 宿主注册共享 `cloud.*`/`cost.*`/`backup.*`/`dns.*`
  bridge 方法；核心 HTTP 从外部 curl 改为原生 Rust HTTP（ureq + native-tls）。
- iOS 发布链：无 alpha 1024 图标、主 app/扩展 PrivacyInfo、版本变量、archive/export/TestFlight
  脚本、`iOS release` CI（Xcode 27、Apple Distribution 证书、App Store profiles、Libbox 缓存、
  IPA artifact）。
- Android 发布链：launcher 图标、`build-android.sh --release --aab`（bundletool 1.18.3）、
  `Android release` CI 同时产出签名 APK/AAB，支持配置 Play 服务账号后自动上传 internal track。
- 真机验收（iPhone SE3，干净新 bundle id 首次授权后）：共享 UI `bridge.ready`，Vultr
  `cloud.status/auth/plans/instances/managed`、Cloudflare `dns.auth/status/records/set`
  （测试主机 A 记录保持指向临时测试实例、DNS-only、无 AAAA、生产记录未动）、`cost.add/list/remove`、
  SSH 密钥导入/主机信任/profile 拉取、`backup.create/list`、真实 Packet Tunnel 连接（出口切换为
  `TestVPN-BYOC` 地址）与断开恢复均通过；测试后重装干净应用并删除本地临时 Cloudflare Token。
- Android 模拟器：签名 AAB 生成 universal APK 安装启动，完成 Vultr cloud auth/plans/instances、
  cost 增删、SSH profile 拉取与 backup 创建/列表。
- 验收：Bats 459 测试通过（5 skipped）、Core workspace 测试、macOS host `cargo check`、
  `nsh check`/`nsh test`、ShellCheck 与 identifier guard 通过；iOS/Android release CI 均成功。
- 后续：用户准备 App Store Connect / Play Console 账号后创建应用记录并执行 TestFlight/Play
  上传与商店资料提交。


## v0.9 Beta UX（iOS 优先，进行中）

- 目标：让没有 SSH/服务器经验的用户也能用 Vultr 一键创建 → 域名解析 → 部署并连接，默认界面
  只保留 3 步向导，原有高级功能收纳在“高级”视图中。
- 核心：新增应用内本地 Ed25519 SSH 密钥生成（`ssh.generate_key`）和无需 `.env`/源码目录输入的
  `deploy.quick`（默认 `balanced`，严格 FQDN 域名校验）；Vultr 创建在未提供公钥时自动使用
  应用本机公钥，仍保持 backups disabled 与价格确认。
- 向导稳健性：首次查询套餐先保存 API Key；创建失败重试复用同一服务器 ID 避免重复创建；
  应用重启后可恢复未完成的域名解析/部署步骤；部署与连接失败分级重试，不重复部署；
  部署前自动确认主机指纹；中文错误提示和顶部状态/按钮统一中文。
- 真实验收：iOS 模拟器使用 Vultr 单台临时测试实例完成应用内生成密钥 → 自动公钥创建 →
  Cloudflare MCP 免费 DNS 记录确认 → `deploy.quick` 部署/profile 拉取 → `vpn.prepare`；
  测试约 3 分钟结束即销毁实例、删除测试 DNS/本地 Key/测试 App，生产实例未受影响。
- TestFlight：0.9.0 (8) 已上传并处理为 VALID，内部测试员已加入“内测”组，写入中文/英文 What to Test；
  仓库已转为公开（新公开仓库历史已清理敏感运行标识/个人邮箱，旧私有仓库仅作为本地备份保留）。
- 无域名兜底：域名步骤默认提供基于服务器 IP 的 `sslip.io` 免费临时域名（无需注册/DNS），
  自动部署并签发 HTTPS 证书；自己的域名（Cloudflare 自动解析/手动）收在可展开区域，长期
  使用建议绑定自有域名。
- 仍需：TestFlight 新 Build/真机 UI 走查（首次无线数据/VPN 权限）、Cloudflare OAuth
  （需先在 Cloudflare 创建 OAuth client）、Android/macOS 复用验证、Beta 用户反馈迭代。

## v0.9.0 通用客户端与发布治理（验收通过）

- 共享 UI 从 `App.tsx` 拆分为 `types.ts` / `env.ts` / `state.ts` / `actions.ts` / `components.tsx` /
  `navigation.tsx` / `terminal.tsx` / `profiles.tsx`，NSH 类型检查与 29 个 UI 测试通过；无 reactivity 回归。
- 本地小型元数据（costs、access domains、server DNS bindings、cloud/account metadata）迁移到
  SQLite `state.db`（0600，`BEGIN IMMEDIATE` 事务），旧 JSON 首次读取自动导入并删除；敏感文件继续
  XChaCha20-Poly1305 加密文件存储；inventory SQLite 与 subscriptions/profile 契约不变。
- macOS host 删除重复的 server/profile/deploy 编排，统一调用共享 `easynet-mobile-bridge`；
  `call_json_with_events` 为部署提供实时日志流，macOS host 仅保留 helper/VPN/QR/clipboard 平台适配。
- iOS/Android/macOS 均支持订阅二维码导入：Android 使用 ZXing core 3.5.3（SHA256 固定，Camera API）
  并在模拟器上验证扫码 Activity 打开/相机预览/取消回退；macOS 打包 Swift `easynet-qr-scan`
  （AVFoundation + CoreImage，相机权限说明 + 图片解码验证）；UI 扫码按钮三端显示。
- Cloudflare OAuth 刷新逻辑抽取并新增过期刷新/持久化/缺 refresh token 失败关闭测试。
- 0.9.0 发布：PR #3 合并到 `main`，tag `0.9.0` 触发 GitHub Release（cosign v3 sigstore bundle
  签名）、iOS IPA（Apple Distribution）与 Android APK/AAB 构建并附带；TestFlight 0.9.0 (12)
  上传成功；Android versionCode 900 与本地/CI 统一；macOS `package.sh` 每次重新构建 UI bundle
  并打包 QR helper。
- 本地/CI 验证：Core 103 tests + clippy `-D warnings`、app host/helper clippy + 2 tests、
  UI 29 tests、Fast Bats 492 passed、ShellCheck、版本一致性、YAML、gitleaks 688 commits 无泄漏；
  iOS/Android tag release workflow success；macOS 打包产物的 QR helper 图片解码验证通过。

仍待外部/人工完成：Cloudflare OAuth 需用户重新授权一次验证 refresh token；
App Store 商店截图/版本关联/价格/隐私问卷/审核测试服务器与提交；Google Play 开发者验证与服务账号上传。

## Epic #1 补充验收（2026-12-22）

操作与限制见[备份、迁移与运维](runbooks/recovery.md)及 [ADR-008](adr/ADR-008-encrypted-backups.md)。本节更新 v0.4 的备份格式说明。[0.10.1 已发布](https://github.com/EasyIndie/EasyNet/releases/tag/0.10.1)（新设备可直接导入加密备份和恢复密钥），[0.10.0 已发布](https://github.com/EasyIndie/EasyNet/releases/tag/0.10.0)。macOS 与 iOS 均使用 Network Extension，macOS 安装器清理旧版特权隧道助手。

| 验收项 | 结果 | 证据或限制 |
|---|---|---|
| 已有服务器 | PASS | 临时 Ubuntu 24.04 VPS 通过 SSH 信任、只读预检、compat 部署、三种配置拉取 |
| 原生客户端 | PASS | sing-box 1.14.4 与 Hysteria2 2.12.3 均通过代理 HTTPS 出口校验 |
| 加密跨机恢复 | PASS | 导出恢复密钥，使用空白状态目录导入并验证，删除源机后新建目标机，更新临时 DNS 并恢复 |
| 配置一致性 | PASS | 解码 sub 后，仅将源与目标 IP 归一化，singbox、clash、sub 分别字节一致。两个客户端均使用新出口 |
| 服务端运行时 | PASS | 两台机器各 39 通过、1 预期警告、0 失败。未配置推送渠道，未启用监控 cron |
| 维护 | PASS | 共享 bridge 重启服务，错误 SHA-256 拒绝安装，正确摘要安装 0.9.1，版本与 .env 权限通过，六个服务 active。正式包 0.9.1 → 0.10.0 安装升级实测通过，配置摘要不变，运行审计 39 通过、1 警告、0 失败 |
| 资源清理 | PASS | 同时最多一台临时实例，两台依次删除。复查实例、临时公钥及 DNS 测试记录均无残留 |
| 云用量和账单 | PARTIAL | API 可访问，短时实例未产生可供对账的按日数据。按日用量与账户账单分别读取，以厂商为准 |
| 云防火墙 | 只读 | 模拟接口验证组查询。暂缓切换，避免误封 SSH 和 VPN |
| 三端回归 | PASS（测试构建） | 2026-12-22 在临时 compat VPS 完成三端真机 VPN 回归：iPhone SE 3（0.10.1 开发签名 Release 构建）、PICO 4（0.10.1 隔离测试包）与 macOS（0.10.0 宿主 + 0.10.1 UI）均完成订阅导入/刷新/导出/配置生成、真实连接出口匹配与断开；正式 0.10.1 签名安装包复验仍待补 |

后续验收须覆盖厂商用量与账单显示一致性、不同发布版本间升级和正式发布包三端真机复验。Windows、Linux 桌面宿主及可选管理 Agent 仍为独立扩展方向。

### App 恢复与费用入口补充

三端已加入本机文件保存与配对导入、跨机恢复选择、原生 YAML 导出及受管实例流量查询。手工账本只保留 CLI 兼容，旧版自动记录月度标价已停用。操作步骤及 App 文件大小限制见[恢复手册](runbooks/recovery.md)。

Rust 核心验证配对导入、错误密钥拒绝和重复导入。NSH 无头测试覆盖选择归档、导入导出、跨机确认和流量读取。macOS cargo check、iOS 模拟器 SDK Swift 类型检查及 Android Kotlin 编译通过。

### 0.10.1 三端 VPN 回归与后续拆分

2026-12-22 使用临时 `compat` VPS（部署 0.10.1，测试后删除实例、DNS 记录和临时 SSH 密钥；生产 `ProxyVPN` 未触碰）完成：

- iPhone SE 3（0.10.1 开发签名 Release 构建）：导入 4 节点（支持 3）、刷新、导出、生成 2799 bytes 配置、连接出口匹配、断开、删除订阅后剩余 0；
- PICO 4（0.10.1 隔离测试包）：同样流程通过，连接出口匹配、断开并清理，测试包已移除；
- macOS（0.10.0 公证宿主加载 0.10.1 UI，两版原生 VPN 代码一致）：首次系统扩展批准后连接出口匹配并断开，测试期间停用 Shadowrocket 后已恢复。

限制：macOS 使用 0.10.0 宿主 + 0.10.1 UI，尚未用正式 0.10.1 签名 PKG 做干净安装/首次授权/连接验收；正式发布包三端复验仍待补。

### 0.10.1 正式包干净安装与分流真机验收（2026-12-23）

- **macOS 0.10.1 正式包**：原 0.9.0 app、旧 VPN 配置已移除，`EasyNet-0.10.1.pkg` 干净安装成功；host 与 `com.easynet.app.tunnel` System Extension 均为 0.10.1，签名/公证/stapler 校验通过，新扩展首次激活成功，真实连接出口匹配测试 VPS。
- **新旧分流功能**（临时 `compat` VPS，临时 `sslip.io` 域名；测试完成后实例与临时本地状态已清理，生产 `ProxyVPN` 未触碰）：
  - 规则集未发布时：`smart` 按预期降级为回退行为（无 `rule_set`，全部流量走代理）；
  - 规则集发布后：macOS 与 PICO 4 上 `smart` 均实现 CN 域名/IP 直连（本地出口）、国外出口走 VPS、`cn-domains` 本地 DNS 分流、广告规则拒绝；`global` 全部走 VPS + 远端 DNS；`direct` 全部直连 + 本地 DNS；
  - 发现并修复：`easynet rules` 构建成功后未刷新 `/singbox` 订阅；Android libbox 缺少本地 DNS 导致远程规则集与本地 DNS 失败（需在 0.10.2 发布包含修复的客户端与服务端脚本）。
- 限制：PICO 4 使用 0.10.1 测试构建（含 Android 本地 DNS 修复），正式 0.10.1 APK 已在清理后重新安装；本机 SIP 开启导致旧 system extension 历史记录（0.9.0/0.10.0）无法用 `systemextensionsctl` 删除，新 0.10.1 扩展已激活；iPhone 本轮未复验分流。

### 0.10.2 发布（2026-12-23）

[0.10.2 已发布](https://github.com/EasyIndie/EasyNet/releases/tag/0.10.2)，包含分流验收中发现并修复的两个问题：`easynet rules` 后刷新 `/singbox` 订阅、Android libbox 使用物理 DNS 解决本地 DNS 与远程规则集初始化。Tag 触发的 Tests、Android、iOS、macOS Release 工作流均成功；macOS App Store 与 Core 的 xcode-27 工作流受 runner 排队影响另行跟踪。

### 0.10.2 收尾验收（2026-12-23）

- **iPhone SE 3 分流验收 PASS**（0.10.2 开发签名 Debug 构建 + 临时 `compat` VPS，自托管 `/singbox` 配置，默认 `smart`）：
  - 连接后出口为临时 VPS；`smart` 下国内目标返回本地出口、国外目标与 Cloudflare trace 返回 VPS、广告域名被拒绝；
  - 扩展日志确认 `libbox started`，断开成功；临时实例、临时子域名、临时 SSH 密钥、测试状态与调试安装均已清理，生产实例未触碰。
- **发现并修复导入 `/singbox` 订阅启动失败**：服务端发布分流规则集后，导入配置的清洗逻辑移除了远端 `rule_set` 与顶层 `http_clients`，却遗留 `route.default_http_client`，libbox 报 `http_client not found: ruleset`。已在 main（`6f840bd`）移除该字段并补充引擎测试，iPhone 真机复验订阅导入连接 PASS；该修复尚未包含在 0.10.2 发布包中，待 0.10.3。
- **PICO 4 / CI**：PICO 4 已安装并启动正式 0.10.2 APK（versionCode 1002）；正式包真实连接验证未重复执行（分流曾用 0.10.2 测试构建验证）。`Core` 的 xcode-27 工作流重跑成功；`macOS App Store release` 重跑仍被 runner 取消，待后续补跑。
- 本机 macOS 保持 0.10.1 干净安装版本（0.10.2 仅服务端/Android 改动，PKG 签名/公证/版本已校验）。

### 0.10.3 发布（2026-12-23）

[0.10.3 已发布](https://github.com/EasyIndie/EasyNet/releases/tag/0.10.3)，将导入 `/singbox` 订阅的 `default_http_client` 修复带入发布包；iPhone SE 3 已复验导入/连接/断开。Tag 触发的 Tests、Android、iOS、macOS 与 macOS App Store 工作流均成功；`Core` main 工作流中 xcode-27 与 iOS simulator 任务被 runner 取消，其余本地检查（Core fmt/clippy/tests、`app/cargo check`、NSH 47 项、Fast Bats 502 项）通过。发布资产 SHA-256、PKG 签名/公证/stapler 与 iOS build 20 已本地校验。

### 客户端增强第一批（#6，2026-12-23）

- **节点延迟测速与自动选择**：导入订阅新增 `profiles.test_latency`（并发 TCP 连接探测，不发送节点凭据），共享 UI 提供「测速并自动选择」并显示当前节点延迟；自建服务器继续使用服务端 `Auto` urltest 故障转移。
- **网络切换 DNS 刷新**：Android 注册物理网络回调，DNS 变化时热重载 libbox；修复回调把 VPN `tun0` 当作默认接口导致出站失败的问题（始终选择非 VPN 物理网络）；iOS 路径变化后重置隧道 DNS 设置。
- **规则集本地缓存**：自建 `smart` 配置连接前按 `manifest.json` SHA-256 预取 `.srs`，未变化的规则集只请求清单、不重复下载；离线或下载失败回退缓存，缓存不可用时降级为无分流配置。Android 服务与 macOS/iOS 扩展把规则集写入私有容器并替换配置中的占位目录。
- **PICO 4 真机验证（调试构建 + 临时 `compat` VPS）**：规则集下载并落盘 3 个文件，配置改写为本地路径且移除 `http_clients` / `default_http_client`；libbox 启动并连接出口为临时 VPS；第二次连接只请求 `manifest.json`（增量命中缓存）；停止 nginx 后仍使用缓存规则集并成功连接；验证后临时实例、临时 DNS、临时 SSH 密钥与测试状态全部删除，生产实例未触碰。
- **正式包**：PICO 4 已安装并启动正式 0.10.3 APK（versionCode 1003）；正式包真实连接未重复执行。
- 未在真机复验：iOS 规则集落盘/连接（Swift 已编译通过，Rust/iOS FFI 由 workspace 检查覆盖）、节点测速 UI 交互、WiFi/蜂窝实际切换（Android 网络回调路径已通过 PICO 连接冒烟）。

### 客户端增强第二批（#6，2026-12-23）

- **自定义分流规则**：新增 bridge `routing.set_rules`，按域名后缀、精确域名、IP/CIDR 配置直连/代理/拒绝规则；规则仅保存本机，不改服务端规则集，在 `smart/global/direct` 中优先于内置规则执行（`sniff` 之后），UI 支持增删与类型/动作选择。
- **DNS / DoH / Fake-IP**：新增 bridge `routing.set_dns`，按服务器保存 DNS 模式（自动 / 远程 DoH / 本地 / Fake-IP）和自定义 HTTPS DoH 地址；引擎生成对应 DNS 服务器与规则，Fake-IP 使用 `198.18.0.0/15` 与 `fc00::/18` 并将非国内 A/AAAA 指向 fakeip 服务器；Android 仍将 `local` DNS 替换为物理网络 DNS。DoH 地址校验仅允许 HTTPS、无凭据/查询参数/片段。
- 本地检查：Core fmt/clippy/tests（core 96、engine 14、mobile-bridge 17 等）、`app/cargo check`、NSH 47 项、Fast Bats 505 项通过；新增规则与 Fake-IP 配置均通过真实 `sing-box 1.14.4 check`。
- 尚未真机复验：自定义规则与 DNS 模式的实际连接效果（含 Fake-IP 在 iOS/Android 的域名还原）；剩余 #6 项为按 App 分流、本地代理/系统代理、按需连接/快捷指令/自动化入口与流量统计。

### #6 两批改动 PICO 4 真机验收（2026-12-23）

使用当前 main 调试构建 + 临时 `compat` VPS（临时域名；验收后实例、DNS、SSH 密钥与测试状态全部删除，生产实例未触碰）：

- **智能分流基线**：3 个规则集预取落盘并改写本地路径；`myip.ipip.net` 返回本地出口、`api.ipify.org` 返回临时 VPS、广告域名被拒绝、百度正常；默认接口保持 `wlan0`。
- **自定义规则 + DNS/Fake-IP**：添加 `domain_suffix=ipip.net → proxy` 后，`myip.ipip.net` 改为返回 VPS 出口（覆盖内置 CN 直连）；DNS 设为 `fakeip` + 自定义 DoH `https://dns.google/dns-query` 后配置包含 `remote/fakeip/local` 服务器与 `query_type A/AAAA → fakeip` 规则，连接、国内外探测与广告拒绝均正常；DoH 地址通过 HTTPS 校验。
- **规则集缓存**：第二次连接 nginx 仅收到 `manifest.json` 请求（未重复下载 `.srs`）；停止 nginx 后仍使用本地缓存规则集完成连接与分流探测。
- **节点测速/自动选择**：导入 `/singbox` 订阅得到 3 个节点，测速并自动选择 `EasyNet-Reality`（233 ms），真实连接出口为 VPS，删除订阅后剩余 0。
- PICO 4 已恢复正式 0.10.3 APK（versionCode 1003）；未复验项仍为 iOS/macOS 真机规则集落盘与 UI 交互、真实 WiFi/蜂窝切换。

### 0.11.0 发布（2026-12-23）

[0.11.0 已发布](https://github.com/EasyIndie/EasyNet/releases/tag/0.11.0)，汇总 #6 两批客户端增强：节点延迟测速/自动选择、Android/iOS 网络切换 DNS 刷新、规则集本地预取缓存与离线回退、自定义分流规则、DNS/DoH/Fake-IP 模式；PICO 4 真机验收通过。Tag 触发的 Tests、Android、iOS、macOS 与 macOS App Store Release 工作流均成功。发布资产 SHA-256、PKG 签名/公证/stapler、版本与 iOS build 21 已本地校验；发布说明来自 CHANGELOG。PICO 4 已安装并启动正式 0.11.0 APK（versionCode 1100）。


### 客户端增强第三批：流量统计（#6，2026-12-23）

- 新增共享 UI `TrafficSummary` 与 `traffic.status` 宿主接口；连接后在连接页每秒展示实时速率与累计上下行流量，断开清空。
- Android `EasyNetVpnService` 创建 libbox `CommandClient` 订阅 `CommandStatus` 状态；macOS/iOS `PacketTunnelProvider` 通过 `CommandClient` 接收 `StatusMessage` 并在 `handleAppMessage("traffic")` 返回，宿主通过 `sendProviderMessage` 查询。
- 本地验证：Android debug APK 构建成功、iOS Swift 编译成功、`app/cargo check` 通过、NSH 47 项通过、Bats 通过。尚未做流量统计真机复验。
- 剩余 #6 项：按需连接 / 快捷指令/自动化入口、按 App 分流、本地代理/系统代理模式。
### 客户端增强第四批：设备级设置、自动化与代理模式（#6，2026-12-23）

- 共享 UI 新增 `DeviceControls` 与 `vpn.device` / `vpn.set_app_split` / `vpn.set_on_demand` 宿主接口，三端实现能力说明与操作。
- 按 App 分流：Android 在 `VpnService.Builder` 中按本机选择应用调用 `addAllowedApplication` / `addDisallowedApplication`，持久化到应用偏好；iOS/macOS 受系统限制不支持普通应用按 App 分流（UI 说明需托管配置）。
- 按需连接与快捷入口：iOS/macOS 使用 Network Extension `NEOnDemandRuleConnect` 持久化按需设置；iOS 新增 App Intents 快捷指令（连接/断开）；Android 新增 Quick Settings Tile 与静态应用快捷方式（连接/断开最近服务器）。
- 本地/系统代理：桌面 CLI `connect --system-proxy` 在 macOS 上设置 HTTP/HTTPS/SOCKS 系统代理并在退出时还原，`--port` 本地代理模式保持；移动端仅说明系统限制。
- 验证：
  - 本地：Android debug APK、iOS Swift（含 App Intents）、`app/cargo check`、NSH 47 项、Core fmt/clippy/tests（含 CLI 系统代理解析测试）与 Fast Bats 通过。
  - PICO 4 真机（临时 compat VPS；验收后实例、临时 SSH 密钥与状态已删除，生产实例未触碰）：流量统计 `available=true` 且累计上下行非零；按 App 分流设为仅代理 PICO 浏览器后，EasyNet 自身探测源地址回到物理 Wi-Fi，流量统计仅剩隧道控制流量；快捷方式 CONNECT / DISCONNECT 可启动 / 停止 libbox；Quick Settings Tile 与静态快捷方式已注册。测试后已恢复官方 0.11.0 APK（versionCode 1100）。
  - 未验证：iOS/macOS 按需连接与 App Intents 真机/Store 签名流程；`--system-proxy` 未在本机实际改写系统代理（仅解析与应用层单元测试）。

### 0.12.0 发布前真机复验（2026-12-23）

- **iPhone SE 3 真机 PASS**（0.12.0 开发签名 Debug 构建 + 临时 compat VPS，临时 VPS/SSH 密钥/状态/测试 App 已清理，生产实例未触碰）：
  - 服务端发布 3 个规则集后，`vpn.prepare` 返回 3 个规则集，扩展日志 `materialized 3 rule set(s)`；
  - 智能分流 + Fake-IP + 自定义 DoH `https://dns.google/dns-query` 连接成功；
  - 自定义规则 `domain_suffix=myip.ipip.net → proxy` 覆盖内置 CN 直连，探测出口为临时 VPS；
  - 流量统计 `available=1` 且累计上下行非零；按需连接 `on`/`off` 切换成功；断开清理正常；
  - 真机发现并修复 iOS 网络路径监控与 `clearDNSCache()` 互相触发导致的状态抖动循环（忽略虚拟接口并加 5s 冷却）；
  - iOS App Intents 已编译并确认二进制包含符号，未在快捷指令 App 中实际执行。
- **macOS CLI 真机 PASS**：`connect --system-proxy` 实际修改 Wi-Fi 服务的 HTTP/HTTPS/SOCKS 代理为 `127.0.0.1:17891`，Ctrl-C 后恢复原值并关闭；默认路由为 VPN 隧道（Shadowrocket）时正确回退到物理 Wi-Fi 服务；补充 NWI 接口解析测试（4 项）。
- **未完成**：macOS 宿主 0.12.0 Network Extension 整包的真机/签名安装验收（本机已有 Shadowrocket VPN，未切换网络）；发布工作流与 0.12.0 资产校验。



### 0.12.0 已发布（2026-12-23）

[0.12.0](https://github.com/EasyIndie/EasyNet/releases/tag/0.12.0) 汇总流量统计、按 App 分流、按需连接/快捷指令/自动化入口、本地系统代理模式及 iOS 网络路径抖动修复。

- iPhone SE 3 真机验收 PASS（开发签名 Debug 构建 + 临时 compat VPS，已清理测试资源）：规则集落盘、Fake-IP + DoH、自定义规则覆盖 CN 直连并走 VPS 出口、流量统计、按需连接开关、断开清理。
- macOS CLI `connect --system-proxy` 真机验证 PASS（Wi-Fi 服务代理设置与 Ctrl-C 还原）；macOS 宿主 0.12.0 Network Extension 整包真机安装仍待本机无活动 VPN 时验收。
- 发布资产 14 个全部校验通过：tarball/APK/AAB/IPA/PKG SHA-256 OK；PKG  Developer ID 签名、公证与 stapler 校验通过，宿主与扩展版本 0.12.0；IPA 0.12.0 build 23，包含 App Intents 符号；Android versionCode 1200；PICO 4 已安装并启动正式 0.12.0 APK。
- Tag 工作流：Android / iOS / macOS / macOS App Store 发布成功；Tests tag 任务因旧 tag 已创建 Release 的竞态失败（资产由旧 tag 的 Tests 运行创建），已修复 `tests.yml` 使发布资产上传幂等（`358ea47`），后续 tag 不再复发。



### macOS 0.12.0 真机复验（2026-12-23）

- 安装 GitHub Release `EasyNet-0.12.0.pkg` 提取的 0.12.0 App（旧 0.10.1 备份为 `/Applications/EasyNet-0.10.1.app`），系统扩展激活为 `com.easynet.app.tunnel (0.12.0/23)`。
- Release 宿主 `--selftest` 连接/断开临时 compat VPS 成功；真实 UI 连接后：
  - 规则集状态检测为已发布；自定义规则 `domain_suffix=myip.ipip.net → proxy` 生效，出口为临时 VPS；
  - 连接页实时速率与累计流量正常显示；
  - 打开按需连接后系统写入 `OnDemandEnabled=true`；手动断开后系统按需自动重连成功；通过系统设置关闭按需连接。
- 发现 2 个 macOS 宿主问题并在后续修复复验通过：
  1. 按需状态读取：`freshOnDemandEnabledLocked` 每次通过 `loadAllFromPreferences` 读取系统真实 `onDemandEnabled`；开启/关闭按需连接后 UI 状态即时正确，重启保持一致。
  2. 按需自动重连后状态：`stopLocked` 不再强制写 disconnected，改为刷新 manager 实际连接状态并保留协议中的 server id；手动断开后系统按需自动重连，App 正确显示已连接与流量统计。
  - 回归用开发宿主（复用已激活 0.12.0 扩展）复验：连接、按需开启/关闭、断开触发自动重连、UI 状态均通过；临时 VPS/SSH 密钥/临时状态已清理。
- 临时 VPS、SSH 密钥、临时状态已清理，生产实例未触碰；验收后恢复 Shadowrocket 连接。


- **iPhone SE 3 App Intents 实际运行验证 PASS**：调试构建 `--easynet-intent-autotest` 依次执行 `EasyNetConnectIntent().perform()` 与 `EasyNetDisconnectIntent().perform()`：
  - `EASYNET_INTENT connect=ok`，扩展状态随后进入 `connected`；
  - `EASYNET_INTENT disconnect=ok`，扩展状态回到 `disconnected`，`intent-check` 宿主读到 `status=disconnected / server=accept-intent2`；
  - 临时 VPS/SSH 密钥/状态与测试 App 已清理，生产实例未触碰。



### 0.13.0 运维闭环（#8-A/B，2026-12-23）

- **#8-A 验证升级与自动回滚**：客户端生成自包含升级脚本（不依赖旧版 `easynet` 脚本），升级前对 `/opt/easynet` 快照并记录 `.env` SHA-256；升级后校验版本、`.env`、重启并确认核心服务 active；失败自动回滚并重启旧版本。服务端 `easynet upgrade` 同步具备相同快照/验证/回滚逻辑；CLI 新增 `upgrade NAME --tag TAG --sha256 SHA`。
- **#8-B 流量/使用量观测与脱敏日志导出**：新增 `server.traffic`（托管实例走云厂商按日流量；普通服务器走 `easynet traffic` 网卡计数器）；UI 新增流量/使用量展示与“导出脱敏日志”，CLI 新增 `traffic NAME`。
- 临时 VPS 验收 PASS：0.12.0 → 0.13.0 校验/重启/服务 active/配置哈希一致；错误 SHA 触发自动回滚并恢复 0.13.0；`traffic` 解析正常；`status` 输出脱敏；资源已清理，生产未触碰。
- 验证：Core 97 项、NSH 47 项、Fast Bats 509 项、`app/cargo check` 通过。



### 0.13.0 已发布（2026-12-23）

[0.13.0](https://github.com/EasyIndie/EasyNet/releases/tag/0.13.0) 已发布：#8-A 验证升级/自动回滚与 #8-B 流量观测/脱敏日志导出，并携带 macOS 按需状态修复与 iOS App Intents 调试验证钩子。

- 发布资产 14 个全部校验通过：tarball/APK/AAB/IPA/PKG SHA-256 OK；PKG Developer ID 签名、公证与 stapler 校验通过，宿主与扩展均为 `0.13.0`；IPA `0.13.0` build 25；Android versionCode `1300`；PICO 4 已安装并启动正式 0.13.0 APK。
- Tag 工作流 Tests / Android / iOS / macOS / macOS App Store 全部成功（macOS release 因 hosted runner 容量重跑一次）。
- 临时 VPS 验收（0.12.0 → 0.13.0 升级、错误 SHA 自动回滚、traffic 输出、status 脱敏）通过，资源已清理，生产实例未触碰。


Phase 3 剩余工作拆分跟踪：#6 通用客户端增强、#7 BYOC 扩展与 TCO、#8 运维闭环与平台扩展、#9 商店正式发布。
