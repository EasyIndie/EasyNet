# App Store Connect 上架资料（v0.9 / EasyNet Connect）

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
- Bundle ID：`com.easynet.ios`
- VPN Extension：`com.easynet.ios.tunnel`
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
3. **Price**：按最终商业模式设置（付费下载或免费；当前 0.9.0 无内购代码）。
4. **App Privacy**：Data Not Collected；不跟踪；无第三方广告/分析 SDK；隐私政策 URL 使用
   https://easynet.jokerhub.cn/privacy.html（页面内容与仓库 `PRIVACY.md` 同步）。
5. **Age Rating**：按问卷如实填写（无赌博/成人/医疗/暴力内容，通常 4+；不是浏览器，Unrestricted Web Access 按实际问卷回答）。
6. **DSA Trader**：因可能收费，选 Trader，并填写可公开验证的联系信息（与 Google Play 保持一致）。
7. **App Review Information**：
   - 应用无账号系统、本地优先；用户需要自己的 VPS 和 SSH Key
   - 使用 `NEPacketTunnelProvider` 仅连接用户自己的服务器
   - 提交审核前准备临时测试 VPS 和专用 SSH Key（不要使用生产 VPS），审核完成后撤销
   - 测试步骤：导入 SSH Key → 添加服务器 → Probe/Trust host key → Fetch profile → Connect → Disconnect
8. **TestFlight**：0.9.0 (12) 已于 2026-12-20 上传（含订阅二维码导入、macOS/Android QR、SQLite 状态迁移与全部安全加固）；内部测试员已加入“内测”组，并写入中英文 What to Test 说明。

## 当前状态
- GitHub Release：`0.9.0`（tag `74f1879`）已发布，包含
  `easynet.tar.gz` + `.sha256` + `.sigstore.json`（3 个资产均由 cosign keyless OIDC 签名）、
  `EasyNet-0.9.0.ipa`、`EasyNetAndroid-0.9.0.apk` / `.aab` 及 SHA-256 校验文件。
- TestFlight 构建：0.9.0 (13) 已上传且为 VALID（Build ID `19fca92b-b364-480c-a0d2-1c6737619e21`），
  包含 Cloudflare OAuth（offline_access/refresh_token、支持 Cloudflare SSO/Apple ID/Google 登录跳转）修复；
  内部“内测”组自动可见全部有效构建。已通过 asc 将 App Store 版本关联到 Build 13。
- 已通过 `asc`（App Store Connect API）写入/关联：
  - App Store 版本从 `1.0` 更新为 `0.9.0`，版权 `2026 EasyIndie`，已关联 Build 13；
  - App 信息本地化：名称 `EasyNet Connect`、副标题 `Manage your own VPS`、
    隐私政策 `https://easynet.jokerhub.cn/privacy.html`；
  - en-US 版本本地化：新版描述（订阅/二维码、密钥加密等）、Keywords、Promotional Text、
    Support URL `https://easynet.jokerhub.cn/support.html`、Marketing URL `https://easynet.jokerhub.cn/`；
  - 内容版权声明 `DOES_NOT_USE_THIRD_PARTY_CONTENT`；
  - App Review 联系备注（无账号、需自有 VPS；demo account not required）；
  - 上传并放置 1 张 App Store 截图（1206×2622，`IPHONE_DYNAMIC_ISLAND_MEDIUM_PROFILE`：
    `docs/assets/store/ios/01-connect.png`，中文界面、无真实服务器信息）；asc readiness 已显示截图集通过；
  - 2026-12-20 真机验证：设置 → 域名解析服务 → Cloudflare OAuth（Cloudflare SSO + Apple ID）
    登录成功，`dns/cloudflare.json` 已写入且为 `EASYNET-SECRET-V1` 加密文件；
    `asc versions check-readiness` 返回 `isReadyToSubmit: true`（build 13 valid/linked、定价通过、年龄分级通过、截图通过）。
  - 年龄分级 `4+` 全 NONE、销售范围 174 地区、CHN 关闭、定价检查通过均保持不变。
- 仍待人工/外部完成：App Review 联系人电话/邮箱、App Privacy 问卷（asc 公共 API 不提供，
  需在 App Store Connect 网页或 iris 会话填写）、补充商店截图（建议英语版 3–5 张并加入
  更多页面）、App Store 审核用临时测试服务器与提交 App Review；Google Play 开发者验证仍待
  Google 审核，仓库未配置 Play 服务账号 JSON，审核材料见 `docs/play-store-listing.md`。
