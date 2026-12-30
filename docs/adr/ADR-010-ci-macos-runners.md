# ADR-010 GitHub Actions macOS runner 策略

2026-12-30 · 采用

公共仓库的日常 CI 需要减少 macOS runner 排队和 15 分钟未分配取消，同时保留 Apple Silicon 原生验证和签名发布产物的一致性。GitHub 托管 macOS arm64 池近期存在间歇性容量问题；项目真实的 Apple runner 只有两池：

- `macos-26-intel` / `macos-15-intel`：独立 Intel（x64）标准池；`macos-26-intel` 为当前稳定标签。
- `macos-15` / `macos-26` / `xcode-27` / `macos-latest`：共享 arm64 标准池；`xcode-27` 是 macOS 27 + Xcode 27 arm64 镜像。

实测（2026-12-29 至 2026-12-30 的近期 job 与注解）中，`xcode-27` 等待约 334–1995 秒并有多次 15 分钟未分配取消；`macos-15` 出现多次未分配取消；`macos-26-intel` 未出现未分配取消，等待大多在 12–44 秒。官方 `actions/runner-images#15291` 确认这是 macOS arm64 容量问题（Intel 同批运行不受影响），并说明重跑不稳定；`#15456` 给出 macOS 15 弃用（2027-08-02）和退役（2027-11-29）时间，`#13518` 记录 macOS 14 已于 2026-11-02 退役，`#15397` 记录 Xcode 27 已 GA。

## 决策

- 日常 PR/push 的 Rust Core 检查和 macOS 宿主 `cargo check` 固定使用 `macos-26-intel`。Intel 运行交叉编译/宿主检查，Rust 核心测试仍覆盖 macOS 宿主 crate。
- iOS 模拟器编译与 iOS 发布继续使用 `xcode-27`：NSH 0.10.0 iOS 框架由 Swift 6.4 / Xcode 27 编译，`xcode-27` 是唯一提供该工具链的托管标签；不把该检查降级或跳过。保留 `workflow_dispatch` 的 runner 覆盖输入，便于未来等价 Xcode 27 标签可用时手动切换。
- 每周 schedule 和手动 `scope=macos-arm64` 在 `macos-26`（arm64）运行完整 Rust core 回归（fmt、clippy、workspace tests、sing-box 检查）和 macOS 宿主 `cargo check`，不只是编译检查；schedule 同时运行 Linux、UI 与依赖审计。
- 签名/发布默认使用主架构 arm64：macOS 发布、Mac App Store、notarize preview 默认 `macos-26`，iOS 发布默认 `xcode-27`；保留 `runner` 输入并记录实际 runner、`uname -m` 与 Xcode 版本。手动把 macOS 发布切到 Intel 会改变产物架构，必须在记录中体现。
- 手动 universal libbox 构建默认 `macos-26-intel`（输出为 universal xcframework），支持 `macos_runner` 覆盖。所有工作流使用显式 runner 版本标签，不保留 `macos-latest`、`macos-15` 或 `ubuntu-latest`。
- 保留 `retry-apple.yml` 的一次性恢复策略：仅对确认的 hosted runner 未分配取消重试，不把资源失败误判为代码失败，也不无限重试。

## 后果与回退

日常 PR 的 macOS 检查不再依赖紧缺 arm64 池；Apple Silicon 完整回归由每周 schedule / 手动 `macos-arm64` 保留，iOS 模拟器编译仍受 Xcode 27 容量约束。若 Intel 池不可用或 `macos-26-intel` 不满足某个工具链要求，回退到 `ci_scope.py` 的 `macos-26` arm64 标签并重跑；发布可分别把 `runner` 切回 `xcode-27`/`macos-26`（macOS）或 `xcode-27`（iOS）。macOS 15 已从工作流移除，最迟须在 2027-08-02 前保持迁移到 macOS 26；本决策不引入付费 larger runner 或 self-hosted runner。
