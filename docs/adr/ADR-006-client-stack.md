# ADR-006：客户端技术栈与可替换引擎

- 日期：2026-11-11
- 状态：accepted

## 背景

需要跨平台一致的客户端（macOS 先行，随后 Android、iOS、Windows/Linux），由一人开发维护。
系统 VPN 集成各平台必须写原生层（iOS/macOS Network Extension、Android `VpnService`、
桌面 TUN），这与 UI 框架选择无关。管理核心已是 Go（ADR-004）。

候选（2026-11 评估，仅依据各项目公开说明，未实际构建）：

| 方案 | 结论 |
|---|---|
| MyGo（Go，桌面） | 无移动端，不满足跨平台 |
| GPUI（Rust，Zed） | 官方仅桌面，移动端靠社区分支 |
| NSH（Rust/TSX，全平台原生控件） | 方向契合，但 2026-10 才发布、v0.x；引入 Rust 及 Rust↔Go 桥 |
| nsgo（Go，全平台原生） | 同样过新 |
| **Flutter** | 全平台、成熟，已有基于 sing-box 的 VPN 客户端先例 |

## 决策

1. **UI：Flutter**，只做展示与交互，不含业务逻辑。
2. **核心：Go**（`controller/`），对 UI 暴露 JSON 消息式 API；桌面通过本地进程/FFI，
   移动端通过 gomobile 绑定。CLI 与 UI 调用同一套核心。
3. **客户端引擎：sing-box（libbox）**，置于 Go `engine` 接口之后。
   核心与 UI 不直接拼接引擎专有配置；每个引擎声明自己需要的配置格式与能力。
   将来加入 Xray（libXray）只需新增一个引擎实现及对应配置渲染。
4. NSH / nsgo 在 1.0 稳定后可重新评估；由于第 2、3 条，替换 UI 不触及核心。

## 后果

- 维护语言：Go（核心）、Dart（UI）、少量 Swift/Kotlin（VPN 外壳）、Bash（服务端）。
- sing-box 不支持 AmneziaWG 与 XHTTP，这类节点只导出给对应官方客户端。
- sing-box 为 GPL-3.0-or-later 并附名称使用条款；发布前需整理许可证与声明。
