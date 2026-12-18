# NSH Spike — macOS / iOS / Android 验证结果

日期：2026-12-16。工具：NSH `0.10.0 (138a434)`、Rust `1.98.1`、Xcode `27.3`、
iPhone 18 Pro 模拟器（iOS 27.2）、Android 15（API 35）arm64 模拟器、
OpenJDK 17、Android NDK `28.1.13356709`。

## 验证内容

这是一个 `mixed` 模板的最小工程：`App.tsx`（TSX）通过 NSH 的原生视图渲染界面，
业务值来自 Rust crate `ext/nsh-spike-native`（`nshm`）：

- `Platform.os()/arch()`：由 Rust 在编译期目标平台返回，用来确认每个平台加载的是各自的原生 Rust 库；
- `Counter` / `Format.times()`：计数状态在 Rust，TSX 只负责展示和触发；
- `Badge`：Rust 组件，注册为原生可点击控件。

`nsh test` 在无头 runner 中验证：初始文案为 `Not pressed yet`，Rust 平台为 `macos/aarch64`，
按两次后文案变为 `Pressed twice`。

## 三端结果

| 平台 | 结果 | 证据 |
|---|---|---|
| macOS (AppKit) | 通过 | `nsh check`、`nsh test` 通过；`nsh run --target macos` 构建 development host（13m 18s）并显示 `macOS (MacBook-Air) connected, build 1`。**注**：验证时 macOS 会话处于锁屏状态（`CGSSessionScreenIsLocked=true`），无法截取窗口画面，因此未做 native window 截图；headless runner 已验证同一套 TSX + Rust 逻辑。 |
| iOS (UIKit) | 通过 | `nsh run --target ios` 构建 iOS simulator host（13m 59s），安装 `com.example.nshspike` 并连接。模拟器截图显示：`NSH Spike`、`Rust core: ios/aarch64`、`Not pressed yet`、`Press me`。 |
| Android (原生 View) | 通过 | `nsh run --target android` 构建 `libnsh.so` arm64-v8a（11m 37s），安装 development host 并连接。截图显示 `Rust core: android/aarch64`；用 `adb shell input tap` 点击按钮后，通过 uiautomator dump 读到文案变为 `Pressed once`（Rust `Counter` 更新并刷新到原生视图）。 |

## 复现命令

```sh
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

cd tools/spikes/nsh-minimal

# 逻辑 + Rust nshm 桥接（无头）
nsh test

# macOS
nsh run --target macos

# iOS（需要 rustup target add aarch64-apple-ios-sim aarch64-apple-ios）
nsh run --target ios

# Android（需要 JDK 17、SDK platforms;android-35、NDK、一个运行中的模拟器/设备）
rustup target add aarch64-linux-android
export JAVA_HOME=/opt/homebrew/opt/openjdk@17
export ANDROID_HOME="$HOME/Library/Android/sdk"
nsh run --target android
```

## 观察与注意事项

- **首次构建成本高**：每个平台的 Rust 依赖首次编译约 11–14 分钟，`target/` 约 5–6 GB；三端连续验证时本机磁盘余量一度不足，清理了构建缓存并删除各平台的 `target/` 后才完成。正式采用时建议使用共享 Cargo 构建缓存（如 NSH 推荐的 `huacnlee/cargo`）并预留至少 15 GB 磁盘。
- **Android 环境**：本机原先没有 Android Emulator 与 system image，验证过程中安装了 `platforms/android-35`、`emulator`、`system-images/android-35/default/arm64-v8a`，并创建了 AVD `nsh_spike`（`disk.dataPartition.size=3G`）。
- **未验证部分**：本次未测试 VPN 系统扩展（macOS Network Extension / Android VpnService / iOS Packet Tunnel）的原生宿主嵌入，也未测试真机签名打包（`.ipa`/`.apk`）。按 ADR-006 的设想，下一步是在 Swift/Kotlin 宿主中嵌入 `NshAppView`/`NshView` 并接入原生 VPN 扩展。
- `nsh.json` 的 `id` 仍是占位值 `com.example.nshspike`，发布前需替换。
