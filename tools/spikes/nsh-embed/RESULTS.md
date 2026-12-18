# NSH 嵌入宿主 + 最小 VPN 扩展接口 — 验证结果

> 注：文档与 artifacts 中的真实测试出口/本机直连 IP 已用 RFC 5737 保留地址（203.0.113.x）脱敏。

日期：2026-12-17。NSH `0.10.0`、Xcode `27.3`、iPhone 18 Pro 模拟器（iOS 27.2）、
Android 15（API 35）arm64 模拟器、OpenJDK 17、Kotlin 2.5.0。

## 做了什么

共享的 `app/App.tsx` 是纯 TSX（不依赖 Rust nshm），通过 `nsh/host` 与宿主通信：

- 启动时 `host.call("vpn.status")` 获取状态，`host.post("bridge.ready")` 通知宿主；
- `Connect` / `Disconnect` 调用 `host.call("vpn.start")` / `host.call("vpn.stop")`；
- 宿主收到调用后更新原生顶部栏，并把状态返回给 NSH 更新界面。

`app/nsh.json` 声明了 `capabilities.host: ["vpn.status", "vpn.start", "vpn.stop", "bridge.ready"]`。

### iOS（Swift）

- `ios/EasyNetHost`：UIKit 宿主（SceneDelegate 生命周期），原生 header 下方嵌入 `NshAppView`，
  `NshAppView.loadBundle(at:)` 加载 `ios/nsh/bundle.nshc`；
- 通过 `NshAppView.handle/send` 实现 `vpn.*` 调用与 `bridge.ready` post；
- `ios/VPNExtension`：`PacketTunnelProvider: NEPacketTunnelProvider` 空壳，包含
  `startTunnel`（设置无默认路由的 TUN 配置）、`stopTunnel`、`handleAppMessage` echo，
  Info.plist 声明 `com.apple.networkextension.packet-tunnel`，带
  `VPNExtension.entitlements`（`packet-tunnel-provider`）；
- `Shared/VPNTunnelContract.swift`：provider bundle id、状态常量、`VPNControlling` 接口与
  `MockVPNController`（spike 用，不真正启动系统隧道）。

**结果**：`xcodebuild` 构建成功，`EasyNetHost.app` 内嵌 `PlugIns/VPNExtension.appex`；
安装到模拟器并启动成功。截图 `artifacts/ios-host.png` 显示：
- 原生 header：`EasyNet Host (Swift) · VPN: disconnected`
- 原生 header 第二行：`NSH bridge: ready (ios-swift)`（证明 TSX → 原生 post 已到达）
- 嵌入 NSH 区域：`Native host: ios-swift`、`VPN status: disconnected`（证明原生 → TSX call 已返回）

### Android（Kotlin）

- `android/src/.../MainActivity.kt`：Kotlin Activity，原生 `TextView` header + `NshView`，
  `loadAssetBundle("nsh")` 加载 `assets/nsh/bundle.nshc`；
- 同样用 `handle` 实现 `vpn.status/start/stop` 与 `bridge.ready`；
- `EasyNetVpnService : VpnService`：`AndroidVPNController.start()` 先调用 `VpnService.prepare()`
  触发系统授权对话框，授权成功后启动 service，用 `Builder().addAddress("10.8.0.2", 32)` 真正建立
  TUN（不设置默认路由/DNS，不会静默接管流量）；停止时 service 关闭 TUN 并退出；
- Manifest 中声明 `<service ... android:permission="android.permission.BIND_VPN_SERVICE">` 与
  `android.net.VpnService` intent-filter；
- 使用 `build-android.sh` 直接调用 Android SDK 工具（`aapt2` / `kotlinc` / `d8` / `zipalign` /
  `apksigner`）构建，不依赖 Gradle；`nsh.aar` 提供 `com.longbridge.nsh.NshView` 与 `libnsh.so`。

**结果**：APK（arm64-v8a，约 83 MB）安装并启动成功。`artifacts/android-host.png` 显示
`NSH bridge: ready (android-kotlin)` 与 `VPN status: disconnected`。点击 `Connect` 弹出系统
`Connection request` 授权对话框（`artifacts/android-vpn-consent.png`）；点击 `OK` 后
`dumpsys connectivity` 显示 `VPN CONNECTED`、`InterfaceName: tun0`、`LinkAddresses: [10.8.0.2/32]`，
原生 header 与 NSH 均显示 `connected` / `TUN active`（`artifacts/android-vpn-connected.png`）；
点击 `Disconnect` 后 TUN 移除、状态恢复 `disconnected`（`artifacts/android-vpn-after-stop.png`）。
`dumpsys package` 确认 `EasyNetVpnService` 以 `android.permission.BIND_VPN_SERVICE` 注册。

## 截图

- `artifacts/ios-host.png`
- `artifacts/android-host.png`
- `artifacts/android-connected.png`（旧 Mock 桥接）
- `artifacts/android-vpn-consent.png` / `artifacts/android-vpn-connected.png` / `artifacts/android-vpn-after-stop.png`

## 复现

```sh
# 1) embed SDK（校验 SHA-256）
cd tools/spikes/nsh-embed/.vendor
for f in nsh-embed-ios.zip nsh-embed-android.zip; do
  curl -fLO "https://github.com/longbridge/nsh/releases/download/v0.10.0/$f"
  curl -fsSLO "https://github.com/longbridge/nsh/releases/download/v0.10.0/$f.sha256"
  echo "$(cat $f.sha256)" | shasum -a 256 -c -
done
unzip -q nsh-embed-ios.zip -d ios
unzip -q nsh-embed-android.zip -d android

# 2) iOS（先启动一个 iOS 模拟器）
./ios/build-ios.sh
xcrun simctl install booted ios/build/Build/Products/Debug-iphonesimulator/EasyNetHost.app
xcrun simctl launch booted com.example.easynet.host

# 3) Android（先启动模拟器/连接设备）
JAVA_HOME=/opt/homebrew/opt/openjdk@17 ./android/build-android.sh
adb install -r android/EasyNetHost.apk
adb shell am start -n com.example.easynet.host/.MainActivity
```

## 结论与限制

- **NSH 嵌入原生宿主可行**：iOS `NshAppView`（Swift/UIKit）和 Android `NshView`（Kotlin/View）
  都能在真实原生布局中渲染 TSX，并与宿主双向通信（`host.call` / `host.post`）。
- **VPN 扩展空壳可以共存**：iOS 的 Packet Tunnel 扩展 target 能编译并嵌入 `.appex`；
  Android 的 `VpnService` 能编译、打包进 APK 并在 PackageManager 中注册。真实业务只需在空壳内
  接入 sing-box / libbox，把 UI 通过 host bridge 接到控制器。
- **本次未验证 / 有意留空**：
  - iOS 真机 Network Extension + libbox 验证结果见下方追加章节（已完成）；
  - Android 的 `onActivityResult` 使用已废弃但无需 AndroidX 的平台 API；
  - iOS 模拟器 ad-hoc 签名下没有写入 Network Extension entitlement，扩展进程未被系统加载，
    只验证了编译、嵌入和 NSH ↔ 宿主桥接；
  - Android 的 `EasyNetVpnService` 只建立无路由 TUN，未接入 libbox/真实远程节点。
- **工程细节**：
  - NativeShell.xcframework 是静态框架，宿主需要自己链接 `Network.framework`（否则缺 `nw_path_*` 符号）；
  - iOS 使用 Xcode 27 时必须采用 Scene 生命周期（`UIApplicationSceneManifest` + `SceneDelegate`）；
  - 手工 Android 构建用 Kotlin 2.5 编译器 + build-tools 36 的 d8 会有 Kotlin metadata 版本警告
    （R8 支持到 2.2），但不影响 APK 安装和运行；正式项目建议改用 Gradle/AGP 或固定 Kotlin 2.2。
  - `.vendor/` 体积约 900 MB（iOS xcframework + Android aar + Kotlin 编译器），已加入 `.gitignore`。

## Android libbox 真流量验证（2026-12-17 追加）

### 构建 libbox

- 源码：`SagerNet/sing-box` `v1.14.2`（与 `scripts/core/pins.sh` 的 sing-box pin 一致）
- 构建：`android/build-libbox.sh`（`go run ./cmd/internal/build_libbox -target android -platform android/arm64`，
  gomobile/gobind `v0.1.12`，JDK 17，NDK `28.1.13356709`）
- **Go 版本注意**：宿主 Go 1.27.4 构建失败（`invalid flag in #cgo LDFLAGS: -l:libcronet.a`）；
  使用 `GOTOOLCHAIN=go1.26.10` 构建成功。产物 `libbox.aar`（arm64-v8a，28 MB）放在 `.vendor/android/`（git 忽略）。

### Android 端接入

- `build-android.sh` 现在同时打包 NSH `nsh.aar` 与 `libbox.aar` 的 `classes.jar`/`libbox.so`，
  并从 `EASYNET_TEST_CONFIG`（默认 `~/easynet-acceptance-test/profiles/test-proxy/singbox`）生成
  `assets/easynet-config.json`：把 `mixed` inbound 替换为 `tun` inbound，补充 DNS 与
  `route.default_domain_resolver`；若配置文件不存在则退回 `tun + direct` 最小配置。
  **生成的 APK 含测试服配置/凭据，仅存在于本地 gitignored 产物中，不提交。**
- `EasyNetVpnService` 实现 `libbox.PlatformInterface` 与 `CommandServerHandler`：
  - `Libbox.setup` 设置 `filesDir` / working / temp 路径；
  - `CommandServer.start()` → `startOrReloadService(config, OverrideOptions())`；
  - `openTun` 用 `VpnService.Builder` 按 libbox 给出的地址/MTU/DNS/路由建立 `tun0`；
  - `autoDetectInterfaceControl` 调用 `VpnService.protect(fd)`；实现默认接口监听与 `getInterfaces()`；
  - 停止时 `closeService()` + `close()` 并关闭 TUN；Manifest 增加 `ACCESS_NETWORK_STATE` 权限。
- 调试中修复的问题：
  - 缺少 `Libbox.setup` 时 `CommandServer.start()` 卡住；
  - `Libbox.setup` 之前需要工作目录；Android Go 线程需与主线程分离；
  - `getInterfaces()` 的 IPv6 链路本地地址带 `%zone`，导致 libbox `netip.MustParsePrefix` panic，已去除 zone；
  - 缺少 `ACCESS_NETWORK_STATE` 时默认接口监听报权限错误。

### 验证结果

- 点击 `Connect` → 系统 VPN 授权（首次）→ `libbox started active=true`；
  `dumpsys connectivity`：`VPN CONNECTED`、`tun0`、`172.19.0.1/30`、DNS `172.19.0.2`、`0.0.0.0/0 -> tun0`。
- 通过模拟器内 `nc` 发起 HTTP 请求（`api.ipify.org`）返回 `203.0.113.10`（测试 VPS 出口 IP），
  证明流量经 `tun0 → libbox → 测试服协议 → 外网`；见 `artifacts/android-libbox-traffic.txt` 与
  `artifacts/android-libbox-connected.png`。
- 点击 `Disconnect`：UI 恢复 `disconnected`，`tun0` 与 VPN 网络移除；随后直连外网返回 `203.0.113.20`
  （非测试服 IP），证明 VPN 已干净关闭。
- 仅验证 Android 模拟器（arm64-v8a）；真机验收仍待做。

## iOS 真机 Network Extension + libbox（2026-12-17 追加）

### 构建与配置

- `ios/build-libbox.sh`：从 sing-box `v1.14.2` 构建 `Libbox.xcframework`（`go run ./cmd/internal/build_libbox
  -target apple -platform ios,iossimulator`，Go 1.26.10，gomobile v0.1.12）；产物放
  `.vendor/ios/Libbox.xcframework`（gitignored）。
- `ios/project.yml`：使用团队 `2N62934Y28`，Bundle ID 改为 `com.joker.easynet.host` /
  `com.joker.easynet.host.tunnel`，主 App 与扩展都声明 `com.apple.developer.networking.networkextension`
  (`packet-tunnel-provider`)；Xcode Automatic Signing + `-allowProvisioningUpdates` 自动创建了带
  Network Extension 权限的 App ID 与开发描述文件。
- 主机 `EasyNetHost`：`SystemVPNController` 用 `NETunnelProviderManager` 保存/启动 Packet Tunnel，
  从 `nsh/easynet-config.json`（`build-ios.sh` 由本地测试 profile 生成，含测试凭据，gitignored）
  读取配置并写入 `providerConfiguration`；NSH 通过 `host.call("vpn.start|stop|status")` 驱动真实 VPN，
  状态变化通过 `vpn.status` 事件回传 UI。模拟器目标保留 `MockVPNController`。
- 扩展 `VPNExtension/PacketTunnelProvider.swift`：实现 `LibboxPlatformInterfaceProtocol` 与
  `LibboxCommandServerHandlerProtocol`；`startTunnel` 在后台队列启动 libbox，`openTun` 构造
  `NEPacketTunnelNetworkSettings`（IPv4/IPv6 地址、DNS、路由、MTU），调用
  `setTunnelNetworkSettings` 后从 `packetFlow` KVC 或 `LibboxGetTunnelFileDescriptor()` 取得 TUN fd；
  实现 `NWPathMonitor` 默认接口监听、`getInterfaces` 等最小方法。
- `ios/build-device.sh`：自动签名构建并安装到 `EASYNET_DEVICE_ID`（默认 iPhone SE3），支持
  `--easynet-autotest` 启动参数做自动连接/请求/断开验证。

### 调试中修复

1. libbox `CommandServer.Start` 创建 `command.sock` 时，扩展容器内完整路径超过 macOS/BSD
   `sun_path` 104 字节限制导致 `bind: invalid argument`；改用容器 tmp 并用 `/var/...`（去掉
   `/private` 前缀）缩短路径后成功（正式项目建议使用 App Group 短路径）。
2. `startTunnel` 在后台队列运行 libbox，`setTunnelNetworkSettings` 回到主队列，避免
   `openTun` 等待时与主线程互相阻塞（`open interface take too much time to finish!`）。
3. 旧版 gomobile 生成的 Swift 协议名带 `Protocol` 后缀（`LibboxPlatformInterfaceProtocol` 等）且有
   Swift 重命名（`autoDetectControl`、`usePlatformAutoDetectControl`、`send(_:)`）；扩展按实际接口实现。
4. 静态 Libbox 需要扩展链接 `UIKit.framework` 和 `-lresolv`（`UIApplication` / `res_9_*` 符号）。

### 验证结果（iPhone SE3 真机）

- Xcode 自动签名、安装到 `iPhoneSE3`（`00008110-0001712226A0401E`）成功，设备上显示 NSH 宿主界面
  （`artifacts/ios-device-ui.png`）。
- `xcrun devicectl device process launch ... -- --easynet-autotest` 日志
  （`artifacts/ios-device-autotest.txt`）：
  - `status=connecting` → `status=connected`；
  - 通过真机 URLSession 访问 `https://api.ipify.org` 返回 **`203.0.113.10`**（测试 VPS 出口 IP）；
  - `vpn.stop` 后状态依次 `disconnecting` → `disconnected`。
- 扩展日志（`artifacts/ios-device-tunnel.txt`）：`libbox started`、`TUN fd=6 (libbox)`、
  `outbound/vless[EasyNet-Reality]: outbound connection ...`。
- 测试结束后 VPN 已断开；App 仍安装在 iPhone SE3 上，可在设置中看到 VPN 配置（如需卸载可手动删除）。

## Android 真机（PICO 一体机）验证（2026-12-17 追加）

- 设备：Pico `A8110`（PICO VR 一体机），Android 10（API 29），`arm64-v8a`，USB adb 连接。
- 首次在真机上启动 App 时发现：App 的 2D 窗口位于 PICO 虚拟显示 `NS_APP[com.easynet.host]`，当
  头显未佩戴/虚拟屏 OFF 时 App 处于后台，Android 10 禁止后台 `startService()`；
- 修复：`EasyNetVpnService` 改为标准前台服务（`FOREGROUND_SERVICE` /
  `FOREGROUND_SERVICE_SPECIAL_USE` 权限，通知渠道 + `startForeground`，`startForegroundService` 启动，
  `ACTION_STOP` 停止并 `stopForeground/stopSelf`）；`MainActivity` 支持
  `--ez easynet_autotest true` 启动参数自动执行连接/请求/断开。
- 自动化验证（头显未佩戴时用 adb 预授权 `cmd appops set com.example.easynet.host ACTIVATE_VPN allow`
  跳过系统 VPN 弹窗）：
  - `EASYNET_AUTOTEST status=connected detail=TUN active`
  - `EASYNET_AUTOTEST ip=203.0.113.10`（通过 PICO 的 `tun0 → libbox → 测试服` 访问外网）
  - `EASYNET_AUTOTEST stopping` → `libbox stopped` → `status=disconnected detail=VpnService idle`
  - 停止后 `dumpsys connectivity` 无 VPN/tun0，服务已退出。
- 日志：`artifacts/pico-autotest.txt`。普通用户流程仍会通过 `VpnService.prepare()` 弹出系统授权
  （Android 模拟器已单独验证）；PICO 头显未佩戴时虚拟显示 OFF，未截取到应用画面，但 NSH `bridge.ready`
  与真实 VPN 收发均有日志证明。
