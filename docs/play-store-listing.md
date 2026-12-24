# Google Play 上架与审核材料（EasyNet Connect）

开发者账号已开通。Google Cloud 发布服务账号已创建并授予本应用权限，GitHub Secret `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` 已配置。Play 应用已创建，应用签名与独立上传密钥已登记，首次内部测试上传及签名核对已完成；候选版本 `0.13.6`（1306）已发布到 Play 内部测试轨道（`completed`），替代 1305。

- 应用名称：`EasyNet Connect`
- 包名：`com.easynet.app`
- 首次上传使用包名迁移后构建、签名并验证的 AAB。0.13.1 及更早 GitHub Release 使用旧包名，不可作为新应用的首包。版本和 versionCode 以 AAB 清单为准。
- 签名：按[双渠道签名流程](mobile-release.md#android-双渠道签名)导入现有应用签名密钥，并单独配置 AAB 上传密钥。
- 默认语言：`en-US`；建议补充 `zh-CN` 本地化
- 分类：Tools（工具）
- 隐私政策：https://easynet.jokerhub.cn/privacy.html
- 支持页面：https://easynet.jokerhub.cn/support.html
- 营销页面：https://easynet.jokerhub.cn/
- 源代码：https://github.com/EasyIndie/EasyNet
- 商店素材目录：`docs/assets/store/android/`（已有 512 图标、1024×500 Feature Graphic，以及英文/中文各 4 张 1080×2400 手机截图，见 `screenshots/README.md`）

## 商店文案（英文，en-US）

- **App name**（≤30）：`EasyNet Connect`
- **Short description**（≤80）：
  `Connect to your own VPN, import subscriptions and manage your VPS.`
- **Full description**（≤4000）：

```text
EasyNet Connect is a VPN client and server manager. Import a compatible HTTPS subscription or connect to your own server. Android uses VpnService to route traffic through the tunnel you start.

Features:
- Add your own server with SSH key authentication and host-key verification
- Check server readiness, deploy the EasyNet server, view status and logs
- Import compatible subscription links or scan their QR codes (HTTPS only), with strict protocol and certificate checks and safety filtering
- Fetch client profiles and connect to your server using sing-box
- Create, restore and manage server backups
- Track cloud costs
- Provision and manage a Vultr instance (BYOC) and automate Cloudflare DNS records (free DNS permissions only)
- Keep credentials, profiles, backups and cost data on your device with no EasyNet account
- Keys and sensitive local data are encrypted with Keychain/Keystore-backed keys

Requirements:
- For subscription import, use a compatible HTTPS link. No SSH access is needed.
- For server management, use a VPS you control with SSH access.
- Optional cloud and DNS features require your own Vultr or Cloudflare API credentials.

EasyNet Connect does not provide hosted servers, network nodes or a managed network service. It does not collect analytics, advertising data or account information.
```

- **中文文案（zh-CN，可选但建议）**：
  - 应用名称：`EasyNet Connect`
  - 简短说明：`连接自有 VPN，导入订阅，管理自己的 VPS。`
  - 完整说明：

```text
EasyNet Connect 是一款 VPN 客户端和服务器管理工具。你可以导入兼容的 HTTPS 订阅，也可以连接自己的服务器。Android 通过 VpnService 将流量转发到你主动开启的 VPN 隧道。

功能：
- 使用 SSH 密钥认证与主机指纹校验添加自己的服务器
- 检查服务器就绪状态、部署 EasyNet 服务端、查看服务状态与日志
- 导入兼容的订阅链接或扫描订阅二维码（仅 HTTPS），进行协议、证书校验与安全过滤
- 拉取客户端配置并通过 sing-box 连接自己的服务器
- 创建、恢复与管理服务器备份
- 记录云服务器成本
- 创建与管理 Vultr 实例（BYOC），并自动化 Cloudflare DNS 记录（仅免费 DNS 权限）
- 所有凭据、配置、备份与成本数据仅保存在本机，不需要 EasyNet 账号
- SSH 密钥与敏感本地数据使用系统密钥库（Keychain/Keystore）保护的密钥加密

使用要求：
- 导入订阅只需兼容的 HTTPS 订阅链接，无需 SSH 权限。
- 管理服务器需要你控制的 VPS 及其 SSH 访问权限。
- 可选云管理和 DNS 功能需要你自己的 Vultr 或 Cloudflare API 凭据。

EasyNet Connect 不提供托管服务器、网络节点或有偿网络服务，不收集分析、广告或账号信息。
```

## 商店素材清单（待上传到 Play Console）

| 素材 | 要求 | 仓库文件 |
|---|---|---|
| 应用图标 | 512×512 PNG，32-bit | `docs/assets/store/android/icon-512.png`（已生成） |
| Feature graphic | 1024×500 PNG/JPG，无 alpha | `docs/assets/store/android/feature-graphic-1024x500.png`（已生成） |
| 手机截图 | 2–8 张（建议 4 张），最短边 ≥320px、最长边 ≤3840px；展示真实应用界面 | 已采集英文 4 张（1080×2400）：`docs/assets/store/android/screenshots/01-connect.png`、`02-profiles.png`、`03-servers.png`、`04-settings.png`；中文 4 张：`docs/assets/store/android/screenshots/zh-CN/` |
| 平板截图（可选） | 7"/10" 横竖屏 | 可暂不提供 |
| Promo video | 可选 YouTube 链接 | 无 |
| 商店文案 | 英文/中文 | 见本文 |

截图内容建议：① 连接首页（新手向导/自有 VPS）② 导入订阅/二维码入口 ③ 服务器管理
（域名解析/订阅链接）④ 设置（云账户/DNS/加密与隐私说明）。截图不得包含真实域名、IP、
Token、订阅地址或个人信息；使用 `example.com` / 示例 UI 或清理后的状态。

## Play Console 应用内容申报

### App access（应用访问权限）

- 不需要 EasyNet 账号，无需登录即可启动应用并查看全部界面。
- 核心管理操作需要用户自己的 VPS 与 SSH 凭据；云厂商/DNS/订阅功能为可选，需要用户自己的账号。
- 在 Play Console 的审核说明填写：

```text
EasyNet Connect is a local-first VPS manager. There is no app account and no hosted service.
The reviewer can launch the app and use every screen without signing in. Full server deployment
requires a VPS with SSH access: generate the built-in SSH key in Settings, add its public key to
a VPS you control, add the server, trust its host key, deploy, and connect. Optional cloud/DNS
and subscription features require the reviewer's own provider credentials or an HTTPS
subscription URL. A temporary review VPS and SSH key can be provided on request.
```

- 如 Google 审核要求可用的测试服务器，再创建一台临时 VPS（`compat`
  profile），部署后提供 SSH 私钥/主机信息，审核结束立即销毁并撤销密钥；不要把生产服务器或真实
  凭据写入仓库/截图。

### Ads（广告）

- 应用包含广告：**否**
- 无第三方广告 SDK、无广告标识符（未申请 `AD_ID`）、无分析/崩溃上报 SDK。

### Content rating（内容分级问卷）

- 类别：Tools / Utility
- 暴力、血腥、恐怖、性内容、裸露、粗俗语言：无
- 赌博（真实/模拟）、抽奖、毒品酒精烟草：无
- 用户生成内容/社交/聊天/约会：无
- 分享位置：无
- 无限制网页访问：否（应用内不提供通用浏览器；仅登录 Cloudflare OAuth 页面）
- 广告/商业推广：无
- 预期 IARC 分级：Everyone / 3+（以 Play Console 问卷自动生成结果为准）

### Target audience（目标受众）

- 年龄：**18 岁及以上**（服务器/VPS 管理工具，面向成年技术人员；不面向儿童）
- 不吸引儿童；不包含儿童指向的广告或内容。

### Data safety（数据安全表单草案）

- 是否收集或共享用户数据：**不收集，不共享**
- 是否使用加密传输：是（应用仅在用户主动操作时，通过 HTTPS/SSH/TLS 连接用户自己的服务器和
  服务商 API；没有 EasyNet 后端或分析服务器）
- 是否提供删除数据方式：卸载应用或在系统设置中清除应用数据即可删除全部本地状态；无服务器端账号数据
- 数据收集/共享明细：全部数据类别 `Not collected` / `Not shared`
- 需要说明的权限：
  - `CAMERA`：仅在用户主动扫描订阅二维码时使用；相机帧与二维码内容仅在本机处理，不上传、不保存照片
  - 0.13.6 起无相册或存储读取权限。无摄像头时通过系统文件选择器读取用户选中的单张二维码图片，仅在本机解码，不上传或另存。
  - `INTERNET` / `ACCESS_NETWORK_STATE`：SSH/HTTPS 管理连接、订阅拉取、用户自己的云/DNS API、
    VPN 隧道到用户自己的服务器
  - `FOREGROUND_SERVICE` / `FOREGROUND_SERVICE_SPECIAL_USE`：用户点击连接后维持 VPN 隧道前台服务
  - `BIND_VPN_SERVICE`：仅用于 Android `VpnService` 建立到用户自有服务器的隧道
- 不申请：位置、通讯录、麦克风、短信、`AD_ID`、后台定位；不申请写入外部存储。
- 1305 仍含 `READ_MEDIA_IMAGES` 和 `READ_EXTERNAL_STORAGE`。送审前核对各活跃轨道及 Play Console 权限提示，避免旧包仍触发[照片权限申报](https://support.google.com/googleplay/android-developer/answer/16935362)。在 PICO 4 上复验选图、取消及粘贴链接。
- 无账号系统、无第三方登录、无数据经纪商/广告用途。

### VPN service（Google Play VPN 政策申报）

- 应用使用 Android `VpnService` 建立本地 VPN 隧道，仅连接用户在应用中配置的自有服务器
  （SSH 管理的自托管 EasyNet/sing-box 服务端），不提供由开发者运营的 VPN 服务、不代售流量、
  不中转或记录用户流量。
- 无广告、无追踪、无分析 SDK；不收集、不出售、不共享用户数据；不将流量转发给第三方。
- 隧道使用标准 TLS/Reality/Hysteria2/Shadowsocks 2022 等协议连接用户自己的服务器；配置仅在本机
  生成/保存；不会绕过系统限制或未经用户同意修改网络设置。
- Play Console 的 **App content → VPN service** 需按上述内容填报并提交；如审核要求，提供
  审核测试服务器/说明（见 App access）。
- 隐私政策已说明 VPN 权限仅用于用户操作的隧道；请确保 gh-pages 隐私政策同步更新 Android
  相机、照片读取和 VPN 说明。
- 还需完成 Play Console 的前台服务类型（`specialUse`）；如审核要求，提供
  VPN 用途说明及临时测试服务器。

### 其他 App content 申报

- Government app：否
- News app：否
- Health/medical：否
- Financial features：否（成本账本仅为用户手工记账，不涉及支付、借贷、投资或金融服务）
- Ads：否
- App access：无账号要求（见上）
- Data safety：见上
- Content rating：见上
- Target audience：18+
- TV/Chromebook/ Wear：仅手机/平板；非 Android TV、非 Wear
- Advertising ID：否
- 照片和视频权限：1306 不申请，使用系统文件选择器
- 前台服务特殊用途：用户主动连接后维持 VPN 隧道
- Play App Signing：已配置为导入现有应用签名密钥，应用签名证书与上传密钥证书均已核对

## 权限与隐私对应表

| 权限 | 用途 | 是否必需 | 用户可见时机 |
|---|---|---|---|
| `android.permission.INTERNET` | SSH/HTTPS、订阅、云/DNS API、VPN | 是 | 安装时 |
| `android.permission.ACCESS_NETWORK_STATE` | 网络变化/隧道状态 | 是 | 安装时 |
| `android.permission.FOREGROUND_SERVICE` | VPN 隧道前台服务 | 是 | 连接时 |
| `android.permission.FOREGROUND_SERVICE_SPECIAL_USE` | Android 14+ VPN 类型前台服务 | 是 | 连接时 |
| `android.permission.CAMERA` | 扫描订阅二维码 | 否（仅扫码时） | 首次点“扫描二维码”时运行时请求 |
| `android.permission.BIND_VPN_SERVICE`（service 权限） | 系统 VPN 授权 | 是 | 首次连接时系统确认 |

## 上传与审核流程

1. 核对 Play Console 中已创建的应用：
   - 应用名 `EasyNet Connect`，默认语言 `en-US`，类型 App，免费（或由负责人确认价格）
   - 包名 `com.easynet.app`（首次上传 AAB 后不可更改）
2. 按 ADR-009 导入现有应用签名密钥，核对应用签名证书并登记独立上传证书。
3. 核对新 AAB 的包名和签名，在 Internal testing track
   创建 release 并上传；添加内部测试员并安装验证（Android 8.0+，arm64-v8a）。
4. 在 Store presence 填写商品详情、上传图标/Feature graphic/截图、填写隐私政策与支持 URL。
5. 完成 App content 全部申报（Ads、App access、Content rating、Target audience、Data safety、
   VPN service、Government/News/Health/Financial、Advertising ID）。
6. 在测试轨道跑 Pre-launch report，确认无崩溃/安全问题；修复后把同一 build 推进到 Closed/Production。
7. 提交审核前准备审核说明与（如需要的）临时测试 VPS；审核通过后按计划分阶段发布。

### 配置 Play 自动上传（可选，验证通过后）

```sh
# 在 Play Console 用户和权限中为发布服务账号授予仅限本应用的查看及测试发布权限
# 将服务账号 JSON 保存到 GitHub Secret：
gh secret set GOOGLE_PLAY_SERVICE_ACCOUNT_JSON --repo EasyIndie/EasyNet < service-account.json

# 之后手动触发（或打 tag 时）workflow 会自动上传 internal track draft：
# 确认 VERSION 对应的 versionCode 尚未上传，避免重复使用。
gh workflow run android-release.yml --ref main -f ref=main -f version="$(cat VERSION)"
```

上传步骤在 `.github/workflows/android-release.yml`：无 secret 时打印跳过并成功完成构建；
配置后使用 `fastlane supply --aab ... --track internal --release_status draft`，不会自动提交审核。

商店详情与图片的 Play API 提交会自动送审（当前应用不允许 `changesNotSentForReview`），
因此在应用内容申报未完成前不要通过 API 提交 store listing；可先在 Play Console 保存草稿，
待所有 App content 项齐全后再由负责人确认送审。

## 2026-12-24 上架核查

- 只读检查 `store-readiness`：本地 18 个 Play 元数据文件校验通过；versionCode `1306` 的 generated APK 可查询；Apple `0.9.1` 草稿仅缺审核联系人字段。
- 隐私政策已发布，线上 HTML 与 gh-pages 提交 `cf634ab` 一致。
- Play API 回读仅 internal 有版本（1306），其余轨道为空。随后在 Console 保存了中英文文案、图标、置顶大图及各 4 张手机截图草稿。已保存隐私政策、工具分类、无广告、非政府、无金融及健康功能声明。未送审。

## 仍需用户/外部完成

- 填写 Play Console 要求的开发者联系邮箱/网站（不要把个人邮箱写入仓库）。
- 优先核实 VPN 组织账号资格。该账号信息中心显示封闭测试至少 12 人连续 14 天，内部测试不能替代。
- 完成 App content 全部申报：App access、Ads、Content rating、Target audience、Data safety、VPN service、前台服务 `specialUse` 说明、其他类别声明。
- 确认[免费基础版与 Pro 永久买断方案](store-pro.md)的定价（当前无内购）与销售地区（中国大陆区是否分发需按合规要求决定）。
- 如需在审核说明中提供测试 VPS，请临时创建一台 `compat` 测试实例并在审核后销毁。
- 真机 Play 商店更新与 VPN 连接/重连验收：需等待远程真机额度恢复，或使用已登录测试账号的设备。
