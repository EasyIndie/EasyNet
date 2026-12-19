# 顶部状态字段使用审计（2026-12-19）

## 当前渲染位置

- `StatusBlock`（桌面顶栏 / 横屏平板顶栏 / 手机竖屏滚动内容顶部标题下）显示：
  - VPN 状态错误提示（`vpn().status === "error"`）
  - 正在执行的动作 `busy()` + 阶段 + 已等待秒数
  - 全局 `message()`
  - 全局 `error()`（`error-banner`）
- `top-status-banner`（移动端固定顶部浮层）显示：
  - 长耗时动作 `busy()`（`progressStart() > 0`）的动作名、阶段、已等待秒数
  - DNS/域名重新部署、临时域名回退的 `dnsNotice()` 成功/失败结果（带关闭按钮）
- 切换 Tab 时 `clearContextStatus()` 会清空 `message`、`error`、`dnsNotice`、`cloudNotice`、`cloudManagedNotice`。

## 已收敛到版块内部（不再写顶部）

- 连接与检查（`连接与检查` DisclosureSection）：探测主机密钥 / 信任密钥 / 预检查 / 获取配置 /
  服务状态结果与错误写入 `diagnosticsNotice`（`diagnostics-feedback`）；状态日志结果在日志区显示。
- 日志加载（`logsServer`）不再写全局 message，输出直接显示在日志区。
- Vultr 套餐加载/刷新 → `cloudNotice`（`cloud-feedback`）；受管实例刷新 → `cloudManagedNotice`。
- DNS 自动重新部署/纯 DNS 更新 → `dnsNotice`（`dns-feedback` + 顶部固定状态条，供跨滚动查看）。

## 仍在写顶部状态字段的位置（待清理）

| 区域 | 写入点 | 内容 |
| --- | --- | --- |
| 连接 / VPN | `connect`、`disconnect`、`applyConnectSnapshot`、`wizard connect` | 启动隧道、连接进度、已连接/已断开、连接失败 message |
| 创建向导 | `createWizard`、`deployWizardAction`、`useTempDomainAndDeploy`、`autoDnsAndDeploy`、`loginCloudflare`、`rebuildWizardServer` | 创建中、部署中、使用临时域名、DNS 更新、登录结果、重建确认/结果 |
| 服务器页 | `addServer`、`removeServer`、`deployServer` | 服务器添加/移除、重新部署结果 |
| 备份/恢复 | `loadBackups`、`createBackup`、`restoreBackup` | 已加载备份、备份完成、恢复二次确认与完成 |
| 设置 → SSH | `generateSshKey`、`removeSshKey` | 生成/移除 SSH 密钥结果 |
| 设置 → Vultr | `saveCloudKey`、`logoutCloud`、`createCloud`、`destroyCloud`、`selectWizardPlan` | 保存 Key、退出确认、实例创建/销毁、推荐套餐说明 |
| 设置 → Cloudflare | `saveDnsConfig`、`logoutDns` | 连接/断开 Cloudflare 结果 |
| DNS 自动切域/回退 | `prepareDns`、`applyDns`、`fallbackToTempDomain` | 同时写 `dnsNotice` 与 `message`（清理顶部时可去掉重复 `message`） |
| 全局错误 | `run()` catch（未提供 `onError` 时）、`refresh()` | 任意动作异常写入 `error()` |
| 长操作进度 | `busy()` + `progressStart()` | `StatusBlock` 与固定 `top-status-banner` 同时显示进度 |
| VPN 错误 | `StatusBlock` 直接读取 `vpn().status` | 隧道错误提示 |

## 清理建议

1. 为 备份/恢复、SSH、Vultr 剩余动作、Cloudflare 连接/登出、服务器添加/移除/部署 增加各自版块内
   notice/feedback，替换 `message.set`。
2. 向导各步骤的提示迁入对应向导卡片；连接页 VPN 状态使用主卡片内状态和按钮文案。
3. 去掉 `StatusBlock` 中 `message()` / `error()` 渲染，保留版块内错误反馈；`run()` 的错误写入改为
   由调用方提供 `onError`（连接与检查已使用该模式）。
4. 长耗时部署/创建进度决定保留顶部固定进度条或迁入对应操作卡片后再删除 `top-status-banner`。
5. 最后删除 `message` / `error` 信号、`clearContextStatus()` 中相关清理以及 `localizeMessage` 的顶部映射。
