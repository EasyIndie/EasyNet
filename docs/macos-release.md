# macOS Network Extension 与双渠道发布（GitHub Release / Mac App Store）

EasyNet 的 Apple 平台（iOS / macOS）共用同一套 Network Extension 实现：
`app/shared/apple/PacketTunnelProvider.swift` + libbox（sing-box），由系统
`NEPacketTunnelProvider` 管理 TUN、路由和 DNS。macOS 不再安装或运行 root helper，
也不再打包 `sing-box` 命令行二进制。

## 架构

- `app/shared/apple/PacketTunnelProvider.swift`：iOS Packet Tunnel 与 macOS
  System Extension 共用的 provider 实现；
- `app/macos/ne/`：macOS System Extension 的 `main.swift`、`Info.plist` 与
  entitlements 模板；
- `app/macos/build-extension.sh`：编译
  `Contents/Library/SystemExtensions/com.easynet.app.tunnel.systemextension`，
  嵌入 macOS 版 `Libbox.framework`；
- `app/macos/host/ne_bridge.m` + `build.rs`：Rust host 通过 Objective-C bridge
  调用 `NETunnelProviderManager`，并通过 `OSSystemExtensionManager` 激活/更新
  System Extension；
- `app/macos/package.sh`：按 `--distribution developer-id|appstore` 打包 app
  （含 extension、UI bundle、服务器脚本、隐私清单）、写入并签名 embedded provisioning profile；
- `app/macos/host/oauth_ui.m`、`qr_ui.m`：Cloudflare OAuth 与二维码扫描均在 host
  进程内用 AppKit/WebKit/AVFoundation 实现，不再启动外部 helper 可执行文件，兼容
  App Sandbox 与 App Review；
- `app/macos/ne/Host.entitlements.in` / `Extension.entitlements.in`：Developer ID
  分发 entitlements；
- `app/macos/ne/Host.entitlements.appstore.in` / `Extension.entitlements.appstore.in`：
  Mac App Store 沙盒 entitlements（App Sandbox、network client、camera、
  Network Extension、System Extension Install 等）；
- `app/macos/build-pkg.sh`：GitHub Release 用的 Developer ID Installer PKG（含清理
  旧版 helper 的 postinstall）；
- `app/macos/build-appstore-pkg.sh`：Mac App Store 用的 `productbuild --component`
  产品归档（无 postinstall 脚本）；
- `app/shared/apple/PrivacyInfo.xcprivacy`：app 与 extension 共用的隐私清单。

Bundle ID（iOS 与 macOS 统一，使用同一个 App Store Connect App 记录）：

- host：`com.easynet.app`
- Tunnel 扩展（iOS App Extension / macOS System Extension）：`com.easynet.app.tunnel`
- 两个 bundle ID 均启用 Network Extensions capability；host 额外启用
  System Extension Install capability。
- Developer ID 渠道使用 `MAC_APP_DIRECT` profile、Developer ID Application/Installer
  证书、公证 + PKG；
- Mac App Store 渠道使用 `MAC_APP_STORE` profile、Apple Distribution +
  Mac Installer Distribution 证书、App Sandbox + `productbuild --component` PKG；
- iOS 渠道使用 `IOS_APP_STORE` profile、Apple Distribution 证书，上传同一个双平台
  App Store Connect App 记录的 iOS 平台。

System Extension 首次连接时，macOS 会要求用户在“系统设置 > 隐私与安全性”中允许
EasyNet 的网络扩展；授权后后续连接无需重复操作。升级扩展版本时系统会提示替换。

## 产物

GitHub Release（Developer ID）渠道：

- `app/dist/EasyNet.app`：Developer ID Application + hardened runtime 签名；
- `dist/EasyNet-<VERSION>.pkg`：Developer ID Installer 签名，包含
  `/Applications/EasyNet.app`（含 System Extension 与 embedded profiles）；
- `dist/EasyNet-<VERSION>.pkg.sha256`；
- 可选：`dist/EasyNet-<VERSION>-notarized.zip`（公证并 staple 的 app 备份）；
- `dist/EasyNet-<VERSION>-app-manifest.json` / `-pkg-manifest.json`（EasyRelease 公证与校验记录）。

Mac App Store 渠道：

- `app/dist/EasyNet.app`：Apple Distribution 签名 + App Sandbox，app 与 extension 分别写入
  `embedded.provisionprofile` 与 `PrivacyInfo.xcprivacy`；
- `dist/EasyNet-<VERSION>-appstore.pkg`：Mac Installer Distribution 签名的 App Store
  产品归档（component 模式，无 postinstall）；
- `dist/EasyNet-<VERSION>-appstore.pkg.sha256`。

## 本地构建

要求：macOS + Xcode、Rust、NSH 0.10.0、Python 3.9+、macOS 版
Libbox（`tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework`）。
Developer ID 渠道需要 Developer ID Application/Installer 证书与两个 `MAC_APP_DIRECT`
profile；App Store 渠道需要 Apple Distribution + Mac Installer Distribution 证书与
两个 `MAC_APP_STORE` profile。

```sh
# 下载并校验 macOS Libbox（首次或升级 sing-box 时）
python3 tools/libbox.py macos

export EASYNET_MACOS_PROFILE=/path/to/EasyNet-macos-app.provisionprofile
export EASYNET_MACOS_TUNNEL_PROFILE=/path/to/EasyNet-macos-tunnel.provisionprofile

cd app/macos
# GitHub Release 渠道
./package.sh \
  --distribution developer-id \
  --identity "Developer ID Application: ... (2N62934Y28)" \
  --profile "$EASYNET_MACOS_PROFILE" \
  --tunnel-profile "$EASYNET_MACOS_TUNNEL_PROFILE"

cd ../..
app/macos/build-pkg.sh \
  --app app/dist/EasyNet.app \
  --identity "Developer ID Installer: ... (2N62934Y28)" \
  --version "$(cat VERSION)" \
  --out dist
```

App Store 渠道（使用 App Store 证书和 `MAC_APP_STORE` profile）：

```sh
export EASYNET_MACOS_PROFILE=/path/to/EasyNet-macos-app-appstore.provisionprofile
export EASYNET_MACOS_TUNNEL_PROFILE=/path/to/EasyNet-macos-tunnel-appstore.provisionprofile

cd app/macos
./package.sh \
  --distribution appstore \
  --identity "Apple Distribution: ... (2N62934Y28)" \
  --profile "$EASYNET_MACOS_PROFILE" \
  --tunnel-profile "$EASYNET_MACOS_TUNNEL_PROFILE"

cd ../..
app/macos/build-appstore-pkg.sh \
  --app app/dist/EasyNet.app \
  --identity "Mac Installer Distribution: ... (2N62934Y28)" \
  --version "$(cat VERSION)" \
  --out dist
```

不带 `--identity` / `--identity none` 会生成 ad-hoc/未签名包，仅供本地检查结构；
System Extension 激活与上架需要对应渠道的正式签名和匹配 profile。

## Provisioning profiles（双渠道）

仓库通过 `release/apple-bundles.json` 配合 EasyRelease `apple-profiles@apple-v0.9.0`，使用 App Store Connect API 幂等创建/复用到：

- `com.easynet.app`（capability：`SYSTEM_EXTENSION_INSTALL`、`NETWORK_EXTENSIONS`）
- `com.easynet.app.tunnel`（capability：`NETWORK_EXTENSIONS`）

统一 Bundle ID 以 `UNIVERSAL` 平台注册，同时服务于 iOS 和 macOS。用
`--distribution developer-id|appstore|ios` 选择 profile 类型（不同渠道使用不同证书，需分别运行）：

```sh
# 通过 GitHub Actions 运行 .github/workflows/apple-profiles.yml，或本地在 EasyRelease checkout 中：
EASYRELEASE_PROFILES_CONFIG=release/apple-bundles.json \
EASYRELEASE_PROFILES_DISTRIBUTION=developer-id \
EASYRELEASE_SIGN_SHA1=<Developer-ID-Application-SHA1> \
EASYRELEASE_ASC_KEY_ID=... EASYRELEASE_ASC_ISSUER_ID=... EASYRELEASE_ASC_KEY_P8=... \
EASYRELEASE_PROFILES_OUT=/tmp/macos-profiles \
  python3 ../EasyRelease/apple-profiles/scripts/profiles.py

EASYRELEASE_PROFILES_CONFIG=release/apple-bundles.json \
EASYRELEASE_PROFILES_DISTRIBUTION=appstore \
EASYRELEASE_SIGN_SHA1=<Apple-Distribution-SHA1> \
EASYRELEASE_ASC_KEY_ID=... EASYRELEASE_ASC_ISSUER_ID=... EASYRELEASE_ASC_KEY_P8=... \
EASYRELEASE_PROFILES_OUT=/tmp/macos-profiles \
  python3 ../EasyRelease/apple-profiles/scripts/profiles.py
```

输出文件：

- `EasyNet-macos-app.provisionprofile` / `EasyNet-macos-tunnel.provisionprofile`（`MAC_APP_DIRECT`）
- `EasyNet-macos-app-appstore.provisionprofile` /
  `EasyNet-macos-tunnel-appstore.provisionprofile`（`MAC_APP_STORE`）
- `EasyNet-ios-app.provisionprofile` / `EasyNet-ios-tunnel.provisionprofile`（`IOS_APP_STORE`）

所需环境变量：`ASC_KEY` / `ASC_KEY_ID` / `ASC_ISSUER_ID`（或 `ASC_KEY_PATH`）、
`SIGN_SHA1`。也可以通过 `.github/workflows/apple-profiles.yml` 在 CI 中使用仓库的 App Store Connect API secrets 自动注册/复用 Bundle ID、能力并生成全部 profiles（工作流用传入的 RSA 公钥加密产物，下载解密后再更新仓库 Secrets）。

生成的 `.provisionprofile` 不进入 git；保存为仓库 Secrets：

- `APPLE_PROFILE_MACOS_APP_BASE64`
- `APPLE_PROFILE_MACOS_TUNNEL_BASE64`
- `APPLE_PROFILE_MACOS_APPSTORE_APP_BASE64`
- `APPLE_PROFILE_MACOS_APPSTORE_TUNNEL_BASE64`

## CI：双渠道工作流

### `macos-release.yml`（GitHub Release / Developer ID）

- 支持 `workflow_dispatch`（`ref`、`version`、`build_number`、`release_tag`、`runner`，默认 `macos-26` arm64）和版本 tag 触发。切换 `runner` 到 Intel 会改变产物的 CPU 架构，日志会记录 runner/架构/Xcode 版本。
- 准备/缓存 `LibboxMac.xcframework`。
- 导入 Developer ID Application、Developer ID Installer 证书与两个 `MAC_APP_DIRECT` profile；
- 构建并签名 app（含 System Extension）与 Developer ID pkg；
- 校验 host/extension entitlements 与 embedded profiles；
- 先对 app 公证并 staple，再对 pkg 公证并 staple，校验 `spctl`、
  `pkgutil --check-signature`；
- 上传 pkg、sha256、EasyRelease manifest 及公证后的 app zip；
- tag 触发或指定 `release_tag` 时，把 `EasyNet-<VERSION>.pkg` 与 `.pkg.sha256`
  附加到 GitHub Release。

### `macos-appstore.yml`（Mac App Store）

- 支持 `workflow_dispatch`（`ref`、`version`、`build_number`、`upload_appstore`、`runner`，默认 `macos-26` arm64）和版本 tag 触发。
- 导入 Apple Distribution 与 Mac Installer Distribution 证书；
- 使用两个 `MAC_APP_STORE` profile 执行 `package.sh --distribution appstore`；
- 校验 App Sandbox / Network Extension / System Extension / camera entitlements、
  embedded profiles、隐私清单，以及不存在外部 helper 可执行文件；
- 使用 `build-appstore-pkg.sh` 生成无脚本的 App Store PKG 并上传 artifact；
- 勾选 `upload_appstore` 时调用 EasyRelease `apple-upload@apple-v0.7.0`（先 validate 再
  upload）上传到 App Store Connect（不会自动提交审核，需在 App Store Connect 中手动选择构建并提交）。

需要的仓库 Secrets：

| Secret | 用途 |
|---|---|
| `APPLE_CERTIFICATE_P12_BASE64` / `APPLE_CERTIFICATE_P12_PASSWORD` | Developer ID Application 证书及私钥 |
| `APPLE_INSTALLER_CERTIFICATE_P12_BASE64` / `APPLE_INSTALLER_CERTIFICATE_P12_PASSWORD` | Developer ID Installer 证书及私钥 |
| `APPLE_PROFILE_MACOS_APP_BASE64` | host `MAC_APP_DIRECT` profile |
| `APPLE_PROFILE_MACOS_TUNNEL_BASE64` | System Extension `MAC_APP_DIRECT` profile |
| `APPLE_DISTRIBUTION_P12_BASE64` / `APPLE_DISTRIBUTION_P12_PASSWORD` | Apple Distribution 证书及私钥（App Store app/extension 签名） |
| `APPLE_MAC_INSTALLER_P12_BASE64` / `APPLE_MAC_INSTALLER_P12_PASSWORD` | Mac Installer Distribution 证书及私钥（App Store pkg 签名） |
| `APPLE_PROFILE_MACOS_APPSTORE_APP_BASE64` | host `MAC_APP_STORE` profile |
| `APPLE_PROFILE_MACOS_APPSTORE_TUNNEL_BASE64` | System Extension `MAC_APP_STORE` profile |
| `APPLE_PROFILE_APP_BASE64` | iOS host `IOS_APP_STORE` profile |
| `APPLE_PROFILE_TUNNEL_BASE64` | iOS VPN Extension `IOS_APP_STORE` profile |
| `APPLE_ASC_API_KEY` / `APPLE_ASC_API_KEY_ID` / `APPLE_ASC_ISSUER_ID` | notarytool 公证、Altool 上传/验证凭据 |

`notarize-preview.yml` 只构建/公证 app zip 预览，不发布安装包；同样需要上述
macOS profiles 和 Libbox 缓存。

## App Store 上架前检查

1. 在 App Store Connect 创建一个统一的 EasyNet App 记录（Bundle ID 为 `com.easynet.app`，
   同时启用 iOS 和 macOS 平台；旧 `com.easynet.ios`/`com.easynet.macos` 记录不再保留），
   并配置两平台截图、元数据、隐私政策、App Privacy（不收集数据）、出口合规；
2. 运行 `.github/workflows/apple-profiles.yml`（使用 EasyRelease `apple-profiles` 与
   `release/apple-bundles.json`）生成 `MAC_APP_STORE` 与 `IOS_APP_STORE` profiles；
3. 更新仓库 Secrets（见上表），既包括 macOS profiles，也包括 iOS profiles；
4. 运行 `macos-appstore.yml`，先不勾选上传，确认签名/PKG artifact；再勾选
   `upload_appstore` 上传到 App Store Connect；
5. 在 App Store Connect 选取构建进行 TestFlight / 提交审核；首次连接仍需用户在
   “系统设置 > 隐私与安全性”允许 EasyNet Network Extension。

## 安装包验证

```sh
shasum -a 256 -c EasyNet-<VERSION>.pkg.sha256
pkgutil --check-signature EasyNet-<VERSION>.pkg
spctl -a -vv --type install EasyNet-<VERSION>.pkg
sudo installer -pkg EasyNet-<VERSION>.pkg -target /
codesign --verify --deep --strict /Applications/EasyNet.app
plutil -p /Applications/EasyNet.app/Contents/Library/SystemExtensions/com.easynet.app.tunnel.systemextension/Contents/Info.plist
```

确认旧 helper 已被清理（应不存在）：

```sh
launchctl print system/com.easynet.tunnelhelper 2>&1 || true
ls /Library/LaunchDaemons/com.easynet.tunnelhelper.plist 2>/dev/null || true
```

首次连接后在“系统设置 > 隐私与安全性”允许 EasyNet 网络扩展；检查连接时系统 DNS
由 Network Extension 自动接管，不再需要手工设置 `networksetup`。

## 本地开发迭代（不走公证）

日常 UI / 宿主 / 扫码迭代使用 `app/macos/dev.sh`，避免每次等待 PKG 签名与公证：

```sh
app/macos/dev.sh            # 构建 debug UI + debug host，复用已安装扩展，签名后启动
app/macos/dev.sh --no-run   # 只构建 dev app
app/macos/dev.sh --release  # 使用 release host binary
```

- dev app 位于 `/Applications/EasyNetDev.app`，与正式 app 使用相同 bundle id
  `com.easynet.app`、host profile 与 Network Extension，但不公证；
- 复用 `/Applications/EasyNet.app` 中已公证的 System Extension 与 embedded profiles；
- 通过 LaunchServices（`open -n`）启动，保证 TCC 相机权限归属于 EasyNet；
- 共享正式 app 的 `~/Library/Application Support/EasyNet` 状态；
- 会把 `server/` 一并复制进 dev app 的 `Contents/Resources/server`，部署时使用内置脚本，不再回退访问仓库目录或触发 macOS Documents/TCC 权限弹窗；
- 仅当准备发布/交付安装包时再运行 `macos-release.yml` 或 `build-pkg.sh`。

## Cloudflare OAuth 与二维码扫描（macOS 进程内）

Cloudflare OAuth 的 PKCE、配置常量（client id、loopback redirect、
`zone.read dns.read dns.write offline_access`）、state/回调校验与 token 交换都在
共享 Rust 移动桥中：`dns.oauth_begin` 返回授权 URL/redirect，
`dns.oauth_complete` 完成校验与连接。macOS host 通过 `host/oauth_ui.m` 在进程内弹出
临时 non-persistent `WKWebView` 登录窗口并返回回调 URL。二维码扫描通过
`host/qr_ui.m` 使用 AVFoundation + CIDetector 在进程内完成。两者都不再启动外部
helper 可执行文件，因此无需额外 helper entitlement，符合 App Sandbox 要求。

## 菜单栏与高频日志

macOS host 通过 `app/macos/host/menubar.m` 创建 `NSStatusItem`：

- 自绘模板盾牌图标随 VPN 状态变化（已连接：填充对勾；正在连接：三个渐进圆点；正在断开：填充盾牌加镂空短横；
  失败：感叹号；未连接：短横），并带短状态文字；
- 菜单头部显示状态以及当前目标/订阅和具体节点；不单独提供“断开连接”菜单项，
  服务器和订阅节点条目本身就是连接开关（勾选为当前连接：点击已连接项断开，
  点击其它服务器/节点则在断开或已连接状态下直接切换并重连）；订阅节点平铺在
  主菜单中按订阅名缩进分组，避免多层子菜单；
- 菜单数据来自实时 `servers.list` / `profiles.list`（节点选择、订阅删除、服务器增删都会
  触发刷新），失效的“上次目标”会被忽略，不再出现删除订阅后仍残留或误连旧订阅的问题；
- “打开 EasyNet”紧邻菜单头部，“退出 EasyNet”单独放在菜单底部并用分隔线隔离，降低误触；UI 当前选中的服务器通过 `bridge.event` 的
  `menu.selection` 事件同步到 host；
- 主窗口关闭后，点击“打开 EasyNet”会通过 NSH 的 reopen 事件重新打开并聚焦；只触发一次
  reopen，不会创建重复窗口；
- 状态栏菜单启动即有初始内容；菜单打开期间延迟后台刷新（`NSMenuDelegate`），关闭后再更新，避免其它应用前台时点击图标无法弹出或被异步重建立即关闭；
- host 的 400ms 状态轮询只在状态键变化时更新菜单和发送 `vpn.status`；部署日志在 host
  侧按 60ms/16KB 合并，UI 侧继续按 50ms 合并并把终端渲染结果缓存，避免高频日志导致卡顿。
- 剪贴板通过主机进程内 `NSPasteboard` 写入，不再启动外部 `pbcopy`。

### 双渠道差异摘要

| 项目 | GitHub Release | Mac App Store |
|---|---|---|
| 签名 | Developer ID Application + Installer | Apple Distribution + Mac Installer Distribution |
| Profile | `MAC_APP_DIRECT` | `MAC_APP_STORE` |
| Sandbox | 否 | 是（App Sandbox + network/camera/NE） |
| 打包 | `build-pkg.sh`（postinstall 清理旧 helper） | `build-appstore-pkg.sh`（`productbuild --component`，无脚本） |
| 校验 | notarytool 公证 + staple + `spctl` | App Store Connect 审核/处理 |
| 工作流 | `macos-release.yml` | `macos-appstore.yml` |
