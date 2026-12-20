# EasyNet Connect — 首版中/英双语文案与本地化规范

- 日期：2026-12-19
- 首版语言：简体中文（zh-Hans）、English（en）
- 语言选择：默认跟随系统语言；设置页提供应用内语言选择（简体中文 / English），切换立即生效并保存在本机 `Storage`（`easynet.language`）。
- 字符串管理：所有 UI 文案使用 key + 参数，不拼接句子；后端错误返回稳定错误 key 或由 UI 映射，避免把 Rust 中文错误直接展示给英文用户。
- 格式：货币/时间/字节/日期使用系统 locale 格式；按钮避免全大写；省略号使用 `…`；标点跟随语言（英文半角、中文全角）。

## 关键文案表（首版）

| key | 简体中文 | English |
|---|---|---|
| app.title | EasyNet | EasyNet |
| tab.connect | 连接 | Connect |
| tab.servers | 服务器 | Servers |
| tab.settings | 设置 | Settings |
| common.back | 返回 | Back |
| common.cancel | 取消 | Cancel |
| common.retry | 重试 | Retry |
| common.continue | 继续 | Continue |
| common.done | 完成 | Done |
| common.manage | 管理 | Manage |
| common.refresh | 刷新 | Refresh |
| common.copy | 复制 | Copy |
| common.delete | 删除 | Delete |
| common.viewLogs | 查看技术日志 | View technical logs |
| onboarding.welcome.title | 自己的 VPS，一键连上 | Your own VPS, one tap to connect |
| onboarding.welcome.lead | 不用学习 SSH 或域名解析。密钥、配置和备份只保存在这台设备。 | No SSH or DNS setup needed. Keys, configs and backups stay on this device. |
| onboarding.createVps | 开始创建我的 VPS | Set up my VPS |
| onboarding.haveVps | 我已有 VPS | I already have a VPS |
| onboarding.vultr.title | 连接 Vultr | Connect Vultr |
| onboarding.vultr.lead | 应用只用它创建和管理你的服务器；Key 只保存在本机，不会上传到 EasyNet。 | Used only to create and manage your server. Your key stays on this device and is never sent to EasyNet. |
| onboarding.vultr.field | VULTR API KEY | VULTR API KEY |
| onboarding.vultr.save | 保存 Key 并查询套餐 | Save key and view plans |
| onboarding.vultr.retry | 重试查询 | Try again |
| onboarding.plan.title | 确认创建服务器 | Confirm server setup |
| onboarding.plan.noCharge | 点击确认前不会产生费用。 | You won't be charged until you confirm. |
| onboarding.plan.backupsOff | 自动备份：已关闭 | Automatic backups: Off |
| onboarding.plan.confirm | 确认创建 $3.50/月 | Create for $3.50/month |
| onboarding.plan.back | 返回修改 | Back to edit |
| onboarding.progress.title | 正在创建服务器 | Creating your server |
| onboarding.progress.keepOpen | 请保持应用在前台和网络连接，不要重复点击或退出。 | Keep EasyNet open and connected. Don't tap again or leave the app. |
| onboarding.progress.waiting | 已等待 {seconds} 秒 | Waiting {seconds}s |
| onboarding.progress.typical | 通常 1–3 分钟 | Usually 1–3 minutes |
| onboarding.recovery.title | 服务器已创建，但暂时无法连接 | Server created, but not ready yet |
| onboarding.recovery.retry | 重试连接 | Retry connection |
| onboarding.recovery.rebuild | 销毁并重新创建 | Destroy and recreate |
| onboarding.domain.title | 让手机找到你的服务器 | Let your phone reach your server |
| onboarding.domain.temp | 免费临时域名 | Free temporary domain |
| onboarding.domain.tempCta | 使用临时域名并连接 | Use temporary domain and connect |
| onboarding.domain.own | 我已有域名 | I already have a domain |
| onboarding.domain.oauthPlanning | Cloudflare 登录（规划） | Sign in to Cloudflare (planned) |
| onboarding.domain.apiToken | CLOUDFLARE API TOKEN | CLOUDFLARE API TOKEN |
| onboarding.domain.autoCta | 自动配置域名并部署 | Configure domain and deploy |
| onboarding.domain.manualCta | 改用手动 A 记录 | Use a manual A record instead |
| onboarding.deploy.title | 正在部署并连接 | Deploying and connecting |
| onboarding.permission.title | 接下来可能出现系统弹窗 | System prompts may appear next |
| onboarding.permission.body | 请允许 VPN 配置；中国区首次联网会询问无线数据，请选择“无线局域网与蜂窝网络”。 | Allow VPN configuration. In mainland China, choose “WLAN & Cellular Data” when asked about wireless data. |
| home.disconnected | 未连接 | Not connected |
| home.connected | 已连接 | Connected |
| home.connecting | 正在连接… | Connecting… |
| home.connectCta | 连接 VPN | Connect VPN |
| home.disconnectCta | 断开 VPN | Disconnect VPN |
| home.serverReady | 服务器已就绪 | Server ready |
| home.connectedBody | 网络已就绪，可以正常使用。 | Connected. You're ready to go. |
| home.disconnectedBody | 服务器已部署并获取配置，点击下方按钮连接 VPN。 | Your server is ready. Tap below to connect VPN. |
| home.error.title | 连接失败 | Connection failed |
| home.error.body | 未能建立 VPN 隧道。 | Couldn't establish the VPN tunnel. |
| home.error.hint | 可能原因：未允许 VPN 配置，或当前网络无法访问服务器。 | This may be because VPN permission wasn't granted or the server is unreachable. |
| home.error.steps | 查看处理步骤 | See troubleshooting steps |
| server.list.title | 服务器 | Servers |
| server.list.add | 添加服务器 | Add server |
| server.list.empty | 还没有服务器 | No servers yet |
| server.list.active | 当前使用 | Active |
| server.list.ready | 已就绪 | Ready |
| server.list.needsSetup | 需要配置 | Needs setup |
| server.detail.title | 我的 VPS | My VPS |
| server.detail.domain | 域名与 DNS | Domain & DNS |
| server.detail.deploy | 部署与配置 | Deployment & config |
| server.detail.backup | 备份与恢复 | Backup & restore |
| server.detail.logs | 日志与状态 | Logs & status |
| server.detail.destroy | 销毁服务器 | Destroy server |
| server.destroy.title | 销毁服务器？ | Destroy server? |
| server.destroy.body | 停止这台服务器的计费，并永久删除服务器数据。 | Billing stops and all data on this server is permanently deleted. |
| server.destroy.confirm | 销毁服务器 | Destroy server |
| settings.vultr | Vultr API Key | Vultr API Key |
| settings.cloudflare | Cloudflare DNS | Cloudflare DNS |
| settings.localData | 本地数据与备份 | Local data & backups |
| settings.privacy | 隐私与权限 | Privacy & permissions |
| settings.about | 关于 EasyNet | About EasyNet |
| status.saved | 已保存 | Saved |
| status.notConfigured | 未配置 | Not configured |
| status.planning | 规划 | Planned |
| banner.localFirst.title | 本地优先 | Local-first |
| banner.localFirst.body | 配置与密钥只保存在本机；EasyNet 不收集连接日志。 | Configs and keys stay on this device. EasyNet doesn't collect connection logs. |
| banner.vpnPermission.title | 接下来可能出现系统弹窗 | System prompts may appear next |
| banner.vpnPermission.body | 请允许 VPN 配置；首次连接需要你确认。 | Allow VPN configuration when prompted. |

## 错误与动态文案规则
- 错误必须包含：发生了什么 + 下一步怎么做；技术细节默认收起。
- 英文使用简洁祈使句；中文避免长句堆叠；不把中文错误字符串直接透传到英文界面。
- 价格：金额、周期、备份状态分开；使用 `Locale.current` 格式化。
- 临时域名说明、第三方 `sslip.io` 提示在两种语言中都保留长期建议绑定自有域名的说明。
- `Cloudflare OAuth` 已接入（仅 iOS，loopback + PKCE，免费 DNS 权限）；中国大陆网络加载登录页失败时自动展开 API Token 备用方式，手动解析与免费临时域名始终可用。
