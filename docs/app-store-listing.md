# App Store Connect 上架资料（v0.9.1 / EasyNet Connect）

> 仓库已公开（运行标识与凭据已从历史和当前树清理）；公开页面由仓库 `gh-pages` 分支发布到
> 自定义域名（GitHub Pages，免费）：
> - 主页 / OAuth Client URL：https://easynet.jokerhub.cn/
> - Logo：https://easynet.jokerhub.cn/assets/logo.png
> - 隐私政策：https://easynet.jokerhub.cn/privacy.html
> - 支持页面：https://easynet.jokerhub.cn/support.html
> - 使用条款：https://easynet.jokerhub.cn/terms.html
>
> 旧 Gist 仍保留作备份；后续 App Store 元数据可统一切换到以上 GitHub Pages 地址。

## 应用图标

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/easynet-logo-dark-rounded.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/branding/easynet-logo-light-rounded.png">
    <img src="assets/branding/easynet-logo-light-rounded.png" alt="EasyNet Connect icon" width="140">
  </picture>
</p>

- 源文件：`docs/assets/branding/easynet-logo-dark.png`
- App Store / iOS 图标：`app/ios/EasyNetHost/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png`
  （1024×1024，不透明 RGB，无 alpha；系统负责圆角）
- macOS：`app/macos/AppIcon.icns`（圆角+透明边距）
- Android：`app/android/res/mipmap-*/ic_launcher.png`
- 文档/README 预览：`docs/assets/branding/easynet-logo-*-rounded.png`
- App Store Connect 后台图标来自构建产物中的 AppIcon；发布新构建并处理完成后会自动刷新。
  圆角版本仅用于文档和商店预览，不要直接作为 iOS App Store 图标上传。

## 应用标识与名称
- App Store 名称：`EasyNet Connect`
- App Store Connect App ID：`6850172100`
- Bundle ID：`com.easynet.app`（iOS/macOS 统一）
- VPN Extension / System Extension：`com.easynet.app.tunnel`
- 桌面显示名：`EasyNet`（保持 `CFBundleDisplayName` 不变）
- 主分类：Utilities
- 副分类：Productivity（可选）
- 版权：`2026 EasyIndie`

## 商店文案（英文，主语言）
- **Subtitle**：`Manage your own VPS`
- **Promotional Text**：
  `Local-first manager for your own VPS: deploy, connect, manage backups, cloud instances and DNS without a central account.`
- **Keywords**：
  `VPS,SSH,server,self-hosted,deploy,backup,DNS,cloud,manager,ops`
- **Description**：
  ```text
  EasyNet Connect is a local-first manager for your own VPS and self-hosted server.

  Features:
  - Add your own server with SSH key authentication and host-key verification
  - Check server readiness, deploy the EasyNet server, view status and logs
  - Fetch client profiles and connect to your server using sing-box
  - Create, restore and manage server backups
  - Track cloud costs
  - Provision and manage a Vultr instance (BYOC) and automate Cloudflare DNS records
  - Keep credentials, profiles, backups and cost data on your device with no EasyNet account

  Requirements:
  - A VPS or server that you control and run the EasyNet server on
  - SSH access to that server
  - Optional cloud/DNS features require your own Vultr/Cloudflare API credentials

  EasyNet Connect does not provide hosted servers, network nodes or a managed proxy service. It does not collect analytics, advertising data or account information.
  ```
- 避免使用：`VPN`、`proxy`、`free VPN`、`unblock`、`bypass`、`翻墙`、`科学上网`、`节点`、`机场` 等敏感或无依据的承诺性词汇。

## App Store Connect 设置
1. **App Information**：名称改为 `EasyNet Connect`，副标题 `Manage your own VPS`，主分类 Utilities。
2. **Availability（价格与销售范围）**：取消勾选中国大陆；其他地区按目标市场和法律要求选择。中国大陆区需要相应资质，单靠改名不能规避。
3. **Price**：当前设置为免费（无内购代码）。
4. **App Privacy**：Data Not Collected；不跟踪；无第三方广告/分析 SDK；隐私政策 URL 使用
   https://easynet.jokerhub.cn/privacy.html（页面内容与仓库 `PRIVACY.md` 同步）。
5. **Age Rating**：按问卷如实填写（无赌博/成人/医疗/暴力内容，通常 4+；不是浏览器，Unrestricted Web Access 按实际问卷回答）。
6. **DSA Trader**：因可能收费，选 Trader，并填写可公开验证的联系信息（与 Google Play 保持一致）。
7. **App Review Information**：
   - 应用无账号系统、本地优先；用户需要自己的 VPS 和 SSH Key
   - 使用 `NEPacketTunnelProvider` 仅连接用户自己的服务器
   - 提交审核前准备临时测试 VPS 和专用 SSH Key（不要使用生产 VPS），审核完成后撤销
   - 测试步骤：导入 SSH Key → 添加服务器 → Probe/Trust host key → Fetch profile → Connect → Disconnect
8. **TestFlight**：0.9.1 (14) 已上传到新的统一 App 记录 `EasyNet Connect`（`com.easynet.app`），处理状态 `VALID` 并已关联 iOS `0.9.1` 版本；macOS App Store 构建 `0.9.1 (15)` 已上传并关联 macOS `0.9.1` 版本。

## 当前状态
- 统一 App Store Connect 记录：`EasyNet Connect`，App ID `6850172100`，Bundle ID `com.easynet.app`（iOS + macOS），SKU `com.easynet.app`；旧单平台记录已删除。
- App Store 版本：iOS `0.9.1`（ID `1397f0b1-ab98-4b74-9290-2a5dd0b45c1b`）与 macOS `0.9.1`（ID `c9b96d4a-e026-4ca4-aab4-73402ada2758`）均为
  `PREPARE_FOR_SUBMISSION`，已关联对应有效构建：
  - iOS build `14`（ID `cf1cd1c5-4ef1-4a0e-8255-39b120a51449`，`VALID`）
  - macOS build `15`（ID `b8b9a38f-9833-4ba6-8191-ef95ff9b73b5`，`VALID`）
- 新记录已通过官方 API 配置：年龄分级 4+（全 NONE）、主分类 Utilities / 副分类 Productivity、免费定价、174 个销售地区（排除中国大陆 CHN）、内容版权声明 `DOES_NOT_USE_THIRD_PARTY_CONTENT`、英文 App 信息与版本元数据、App Review 备注字段（暂无联系人电话/邮箱）。
- 截图：
  - iOS：`docs/assets/store/ios/01-connect.png`（1206×2622，`IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE`）
  - macOS：`docs/assets/store/macos/01-connect.png`（2560×1600，`MAC_PROFILE`）
- GitHub Release：`0.9.1` 已发布，包含：
  - 服务端/source：`easynet.tar.gz`、`.sha256`、cosign `.sigstore.json`、`easynet-install.sh` 及签名；
  - iOS：`EasyNet-0.9.1.ipa` + `.sha256`（手动 profiles 签名导出）；
  - Android：`EasyNetAndroid-0.9.1.apk` / `.aab` + `.sha256`（versionCode `901`）；
  - macOS Developer ID：`EasyNet-0.9.1.pkg` + `.sha256`（Developer ID Application/Installer 签名、分别公证并 staple）。
- Mac App Store 构建：`EasyNet-0.9.1-appstore.pkg` 已通过 `altool --validate-app` 并上传成功
  （Delivery UUID `b8b9a38f-9833-4ba6-8191-ef95ff9b73b5`，App Sandbox + `packet-tunnel-provider` entitlement，
  无 postinstall 脚本，app/extension 均含 profiles 与 PrivacyInfo.xcprivacy）。
- 截图已上传并放置：iOS `IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE`（1 张）、macOS `MAC_PROFILE`（1 张）；
  `asc versions check-readiness` 对 iOS/macOS 0.9.1 均返回 `isReadyToSubmit: true`（构建已关联且 VALID，
  年龄分级、定价、元数据与截图检查通过；仅审查联系信息仍为空）。
- 仍待人工/外部完成：
  - App Review 联系人电话/邮箱（ASC App Review Information）；
  - App Privacy 问卷（Data Not Collected；需在 App Store Connect 网页填写，公开 API 不提供）；
  - 提交 App Store 审核（需人工确认后执行；建议先准备临时审核测试 VPS 和专用 SSH Key）。

## 当前状态（2026-12-24 只读核查）

- TestFlight 最新有效构建：iOS `0.13.6` build `27`、macOS `0.13.6` build `28`，状态均为 `VALID`，到期时间 `2027-03-24`。尚未核实测试组邀请、到期提醒与真机安装。
- App Store 待提交草稿仍为 iOS/macOS `0.9.1`：本地化与构建已关联，只缺 App Review 联系人字段（`contactEmail`、`contactPhone`、`contactFirstName`、`contactLastName`）。
- Android Play 内部测试 `0.13.6`（versionCode `1306`）的 generated APK 可查询；本地 Play 元数据 18 个文件校验通过。
- 当前分发范围仅为个人开发者账号真实内测，暂停正式上架、外部 Beta 送审和收费。App Privacy 问卷与审核联系人仍需在 App Store Connect 网页人工填写；Google Play 凭据与内部测试上传已配置，正式上架前仍需完成全部 App content 申报与商店资料核对。
