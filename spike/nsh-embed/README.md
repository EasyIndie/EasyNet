# NSH embed spike — Swift/Kotlin host + minimal VPN extension shell

验证 NSH 作为 UI 层嵌入现有原生 App 的路线：

- `app/`：一份纯 TSX 的 NSH app，通过 `nsh/host` 与原生宿主通信（`vpn.status` / `vpn.start` / `vpn.stop`，以及 `bridge.ready` post）。
- `ios/`：Swift UIKit 宿主，用 `NshAppView` 嵌入 NSH；包含一个最小的 Packet Tunnel 扩展目标（`NEPacketTunnelProvider` 空壳）。
- `android/`：Kotlin 宿主，用 `NshView` 嵌入 NSH；包含一个声明为 `VpnService` 的最小空壳（`EasyNetVpnService`）。

验证结果见 [RESULTS.md](RESULTS.md)，截图见 `artifacts/`。

## 目录

```text
app/                    共享 TSX app（nsh.json 声明 capabilities.host）
ios/
  project.yml           xcodegen 工程定义（宿主 + VPNExtension 两个 target）
  Shared/               宿主与扩展共享的 VPN 接口契约
  EasyNetHost/          Swift 宿主（NshAppView + host bridge）
  VPNExtension/         NEPacketTunnelProvider + libbox PlatformInterface
  build-libbox.sh       构建 Libbox.xcframework（sing-box v1.14.2）
  build-device.sh       自动签名构建并安装到 iPhone 真机
android/
  AndroidManifest.xml
  src/.../MainActivity.kt          Kotlin 宿主（NshView + host bridge）
  src/.../VPNController.kt         VPNControlling 接口 + AndroidVPNController
  src/.../EasyNetVpnService.kt     VpnService + libbox PlatformInterface
  build-android.sh                 不依赖 Gradle 的最小 APK 构建脚本
  build-libbox.sh                  从 sing-box v1.14.2 构建 libbox.aar 的脚本
                                   启动参数 --ez easynet_autotest true 可自动连接/请求/断开
scripts: ios/build-ios.sh
.vendor/                下载的 embed SDK / Kotlin 编译器（git 忽略）
```

## 依赖

- NSH `0.10.0` CLI
- iOS：Xcode、iOS Simulator、`xcodegen`
- Android：JDK 17、Android SDK（`platforms/android-35`、build-tools 36.0.0）、`adb` + 模拟器/设备、
  NDK 28.1 + Go 1.26.10 + gomobile（构建 libbox.aar；或直接提供编译好的 `.vendor/android/libbox.aar`）
- `nsh-embed-ios.zip`、`nsh-embed-android.zip`（来自 NSH v0.10.0 GitHub Release，校验 SHA-256 后解压到 `.vendor/`）
- `libbox.aar`（由 `android/build-libbox.sh` 从 sing-box v1.14.2 构建，放到 `.vendor/android/libbox.aar`）
- `Libbox.xcframework`（由 `ios/build-libbox.sh` 从 sing-box v1.14.2 构建，放到 `.vendor/ios/`）
- Kotlin 编译器（用来手工构建 Kotlin 宿主，避免引入 Gradle/AGP）

重新下载 embed SDK 的命令见 `RESULTS.md`。
