# ADR-006：客户端技术栈与可替换引擎

- 日期：2026-11-11，2026-12-17 修订
- 状态：accepted（修订后）

## 背景

需要跨平台一致的客户端（macOS 先行，随后 Android、iOS、Windows/Linux），由一人开发维护。
系统 VPN 集成各平台必须写原生层（iOS/macOS Network Extension、Android `VpnService`、
桌面 TUN），这与 UI 框架选择无关。

2026-11 初版选择 Flutter UI + Go 核心（`controller/`）。2026-12 的调研与 spike 结论：

- 两个 NSH spike 已验证：
  - `tools/spikes/nsh-minimal`：TSX + Rust `nshm` 混合 app 在 macOS、iOS 模拟器、Android 模拟器上构建运行；
  - `tools/spikes/nsh-embed`：共享 TSX 通过 `NshAppView` 嵌入 Swift/UIKit 宿主、通过 `NshView` 嵌入
    Kotlin/Android 宿主，`host.call` / `host.post` 双向桥接工作；Swift 宿主内的 Packet Tunnel
    扩展和 Kotlin 宿主内的 `VpnService` 空壳可编译并嵌入。
- NSH（Native Shell，`longbridge/nsh`，Apache-2.0，v0.10.0）当前官方覆盖 iOS、Android、
  macOS、Windows、Linux、Web、TUI 和 GPUI 后端；Swift/Kotlin 宿主只能加载 TSX bundle。
- macOS/桌面端的 `AppView` 目前只有 Rust API（`nsh-platform-macos` 等），Swift/C#/C++ 宿主
  没有官方 host view。因此 macOS 应用需要 Rust 宿主或纯 Rust NSH app。
- NSH 与 GPUI 都是 Rust 优先；GPUI 桌面成熟但 Android 无官方后端、iOS 实验性，
  移动端依赖社区 `gpui-mobile`，不适合作为官方跨端方案。
- 系统 VPN 外壳仍由各平台原生代码承担；sing-box 仍是 Go 实现（桌面 helper / 移动端
  `libbox`），继续隐藏在可替换的 `engine` 接口之后。

## 决策

1. **UI：NSH（Native Shell）**，只做展示与交互，不含管理业务逻辑。
   - macOS/桌面：Rust 宿主，用 `nsh-platform-macos` 的 `AppView` 加载 TSX bundle（或纯 Rust NSH app）。
   - iOS：Swift 宿主（`NshAppView` + `NativeShell.xcframework`）。
   - Android：Kotlin 宿主（`NshView` + `nsh.aar`）。
   - 嵌入 app 只随包发布 TSX bundle；签名 OTA 包留作后续能力，不作为首版依赖。
2. **核心：Rust**（取代 ADR-004 的 Go 选择）。管理核心与 UI 同语言，可在桌面宿主、iOS/Android
   壳和后续客户端复用；Go `controller/` v0.1 已在 Rust 迁移完成后移除。
3. **客户端引擎：sing-box**，置于 Rust `engine` 接口之后；桌面用 sing-box helper 进程，
   Android 用 `VpnService` + libbox，iOS 用 Packet Tunnel + libbox。核心与 UI 不直接拼接
   引擎专有配置；每个引擎声明自己需要的配置格式与能力。
4. **VPN 集成**：各平台保留原生扩展空壳（Swift Network Extension / Kotlin `VpnService` /
   macOS 特权 helper），只负责系统权限、TUN 与引擎生命周期；UI 通过宿主桥接调用
   `vpn.status` / `vpn.start` / `vpn.stop` 一类接口。
5. NSH 仍在 v0.x，按演进分支小步验证；若 NSH 出现阻断问题，可回到本 ADR 重新评估 GPUI
   或原生 UI，但由于第 2、3 条，替换 UI 不触及管理核心和引擎接口。

## 后果

- 维护语言：Rust（核心 + 桌面宿主）、TSX（NSH UI）、少量 Swift/Kotlin（系统 VPN 外壳与
  移动宿主）、Bash（服务端）。sing-box 组件仍为 Go。
- NSH 的 Swift/Kotlin 宿主只运行 TSX bundle；需要 Rust 核心时，桌面用 Rust 宿主，移动端
  通过宿主桥接或 Rust 静态库/FFI 暴露核心能力。
- sing-box 不支持 AmneziaWG 与 XHTTP，这类节点只导出给对应官方客户端。
- sing-box 为 GPL-3.0-or-later 并附名称使用条款；NSH 为 Apache-2.0；发布前需整理许可证与声明。
- 证据：`tools/spikes/nsh-minimal/RESULTS.md`、`tools/spikes/nsh-embed/RESULTS.md`、`tools/spikes/nsh-macos/RESULTS.md`
  （每项验证的构建命令、截图与未覆盖边界）。
