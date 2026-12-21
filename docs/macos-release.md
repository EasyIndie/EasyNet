# macOS Network Extension 与 PKG 发布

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
  `Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension`，
  嵌入 macOS 版 `Libbox.framework`；
- `app/macos/host/ne_bridge.m` + `build.rs`：Rust host 通过 Objective-C bridge
  调用 `NETunnelProviderManager`，并通过 `OSSystemExtensionManager` 激活/更新
  System Extension；
- `app/macos/package.sh`：打包 app（含 extension、UI bundle、服务器脚本、二维码
  扫码组件）、写入并签名 embedded provisioning profile；
- `app/macos/pkg/postinstall`：仅用于升级时清理旧版（<= 0.9.0）的
  `/Library/PrivilegedHelperTools/com.easynet.tunnelhelper` 与 LaunchDaemon，
  不安装任何 root helper。

Bundle ID：

- host：`com.easynet.macos`
- System Extension：`com.easynet.macos.tunnel`
- 两个 bundle ID 均启用 Network Extensions capability；host 额外启用
  System Extension Install capability。macOS profile 类型为 `MAC_APP_DIRECT`
  （Developer ID 直接分发）。

System Extension 首次连接时，macOS 会要求用户在“系统设置 > 隐私与安全性”中允许
EasyNet 的网络扩展；授权后后续连接无需重复操作。升级扩展版本时系统会提示替换。

## 产物

- `app/dist/EasyNet.app`：Developer ID Application + hardened runtime 签名；
- `dist/EasyNet-<VERSION>.pkg`：Developer ID Installer 签名，包含
  `/Applications/EasyNet.app`（含 System Extension 与 embedded profiles）；
- `dist/EasyNet-<VERSION>.pkg.sha256`；
- 可选：`dist/EasyNet-<VERSION>-notarized.zip`（公证并 staple 的 app 备份）。

## 本地构建

要求：macOS + Xcode、Rust、NSH 0.10.0、Go 1.26.10、macOS 版
Libbox（`tools/spikes/nsh-embed/.vendor/macos/Libbox.xcframework`）、
Developer ID Application 证书以及两个 Developer ID provisioning profile。

```sh
# 构建 macOS Libbox（首次或升级 sing-box 时）
bash tools/spikes/nsh-embed/macos/build-libbox-macos.sh

export EASYNET_MACOS_PROFILE=/path/to/EasyNet-macos-app.provisionprofile
export EASYNET_MACOS_TUNNEL_PROFILE=/path/to/EasyNet-macos-tunnel.provisionprofile

cd app/macos
./package.sh \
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

不带 `--identity` 会生成 ad-hoc/未签名包，仅供本地检查结构；System Extension
激活需要正式 Developer ID 签名和匹配的 profile。

## Provisioning profiles

仓库提供 `tools/apple_macos_profiles.py`，使用 App Store Connect API 幂等创建/复用到：

- `com.easynet.macos`（capability：`SYSTEM_EXTENSION_INSTALL`、`NETWORK_EXTENSIONS`）
- `com.easynet.macos.tunnel`（capability：`NETWORK_EXTENSIONS`）

以及使用 Developer ID Application 证书的 `MAC_APP_DIRECT` profiles。所需环境变量：

- `ASC_KEY` / `ASC_KEY_ID` / `ASC_ISSUER_ID`（或 `ASC_KEY_PATH`）
- `SIGN_SHA1`：签名证书 SHA-1 指纹

生成的 `.provisionprofile` 不进入 git；应保存为仓库 Secrets：

- `APPLE_PROFILE_MACOS_APP_BASE64`
- `APPLE_PROFILE_MACOS_TUNNEL_BASE64`

## CI：`macos-release.yml`

- 支持 `workflow_dispatch`（`ref`、`version`、`release_tag`）和版本 tag 触发。
- 准备/缓存 `LibboxMac.xcframework`。
- 导入 Developer ID Application、Developer ID Installer 证书与两个 macOS profile；
- 构建并签名 app（含 System Extension）与 pkg；
- 校验 host/extension entitlements 与 embedded profiles；
- 先对 app 公证并 staple，再对 pkg 公证并 staple，校验 `spctl`、
  `pkgutil --check-signature`；
- 上传 pkg、sha256、公证结果及公证后的 app zip；
- tag 触发或指定 `release_tag` 时，把 `EasyNet-<VERSION>.pkg` 与 `.pkg.sha256`
  附加到 GitHub Release。

需要的仓库 Secrets：

| Secret | 用途 |
|---|---|
| `APPLE_CERTIFICATE_P12_BASE64` / `APPLE_CERTIFICATE_P12_PASSWORD` | Developer ID Application 证书及私钥 |
| `APPLE_INSTALLER_CERTIFICATE_P12_BASE64` / `APPLE_INSTALLER_CERTIFICATE_P12_PASSWORD` | Developer ID Installer 证书及私钥 |
| `APPLE_PROFILE_MACOS_APP_BASE64` | host `MAC_APP_DIRECT` profile |
| `APPLE_PROFILE_MACOS_TUNNEL_BASE64` | System Extension `MAC_APP_DIRECT` profile |
| `APPLE_ASC_API_KEY` / `APPLE_ASC_API_KEY_ID` / `APPLE_ASC_ISSUER_ID` | notarytool 公证凭据 |

`notarize-preview.yml` 只构建/公证 app zip 预览，不发布安装包；同样需要上述
macOS profiles 和 Libbox 缓存。

## 安装包验证

```sh
shasum -a 256 -c EasyNet-<VERSION>.pkg.sha256
pkgutil --check-signature EasyNet-<VERSION>.pkg
spctl -a -vv --type install EasyNet-<VERSION>.pkg
sudo installer -pkg EasyNet-<VERSION>.pkg -target /
codesign --verify --deep --strict /Applications/EasyNet.app
plutil -p /Applications/EasyNet.app/Contents/Library/SystemExtensions/com.easynet.macos.tunnel.systemextension/Contents/Info.plist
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
app/macos/dev.sh            # 构建 debug UI + debug host + 扫码 helper，复用已安装扩展，签名后启动
app/macos/dev.sh --no-run   # 只构建 dev app
app/macos/dev.sh --release  # 使用 release host binary
```

- dev app 位于 `/Applications/EasyNetDev.app`，与正式 app 使用相同 bundle id
  `com.easynet.macos`、host profile 与 Network Extension，但不公证；
- 复用 `/Applications/EasyNet.app` 中已公证的 System Extension 与 embedded profiles；
- 通过 LaunchServices（`open -n`）启动，保证 TCC 相机权限归属于 EasyNet；
- 共享正式 app 的 `~/Library/Application Support/EasyNet` 状态；
- 仅当准备发布/交付安装包时再运行 `macos-release.yml` 或 `build-pkg.sh`。

## Cloudflare OAuth（macOS）

`app/macos/oauth-login` 是 macOS 的 Cloudflare OAuth 登录组件：使用与 iOS 相同的
PKCE 参数（client id、loopback redirect、`zone.read dns.read dns.write offline_access`），
在临时 `WKWebView`（non-persistent data store）中完成登录，拦截
`http://127.0.0.1:52731/oauth/cloudflare` 回调并把授权码交给 host 的
`dns.oauth_exchange`。该组件由 `package.sh` 与 `dev.sh` 编译到
`Contents/Resources/easynet-cloudflare-oauth`。
