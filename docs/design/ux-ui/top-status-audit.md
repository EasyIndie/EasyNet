# 顶部状态字段清理结果（2026-12-19）

## 已完成

- 移除全局 `message` / `error` 信号及 `StatusBlock` 中的 message/error 渲染。
- 移除固定顶部进度浮层 `top-status-banner`（含 `top-status-text` / `dns-status-dismiss`）。
- `run()` 错误改为通过可选 `onError` 或 `actionErrorNotice(label, text)` 路由到对应版块的内联 notice。
- 切换 Tab 时 `clearContextStatus()` 清除各版块临时 notice，避免跨页面残留。

## 各版块内联 notice

| 版块 | 信号 | 显示位置 |
| --- | --- | --- |
| 连接页 / 创建向导 / VPN 连接 | `connectNotice` / `connectNoticeError` | 开始使用、配置域名、已部署、服务器已就绪、连接已就绪、我的服务器卡片（`connect-feedback`） |
| 服务器列表（添加/移除） | `serverNotice` / `serverNoticeError` | 服务器页顶部卡片（`server-feedback`） |
| 重新部署服务器 | `deployNotice` / `deployNoticeError` | 部署服务器卡片（`deploy-feedback`） |
| 连接与检查 | `diagnosticsNotice` / `diagnosticsNoticeError` | 连接与检查卡片（`diagnostics-feedback`） |
| 日志 | `logsNotice` / `logsNoticeError` | 日志卡片（`logs-feedback`） |
| 备份 / 恢复 | `backupNotice` / `backupNoticeError` | 备份 / 恢复卡片（`backup-feedback`） |
| SSH 密钥 | `sshNotice` / `sshNoticeError` | SSH 密钥卡片（`ssh-feedback`） |
| Vultr 云账户（保存 Key/退出/创建/销毁） | `cloudAccountNotice` / `cloudAccountNoticeError` | Vultr 云账户卡片顶部（`cloud-account-feedback`） |
| Vultr 套餐加载/刷新 | `cloudNotice` / `cloudNoticeError` | 选择套餐创建实例卡片（`cloud-feedback`） |
| Vultr 受管实例刷新 | `cloudManagedNotice` | 云账户操作区（`cloud-managed-feedback`） |
| Cloudflare DNS / 自动切域 / 临时域名回退 | `dnsNotice` / `dnsNoticeError` | DNS 目标服务器卡片（`dns-feedback`） |
| 费用与账单 | `billingError` | 费用与账单卡片（`billing-error`） |

## 仍保留的全局状态

- `busy()` / `waitPhase()` / `progressStart()`：仅用于按钮 loading 状态、卡片内长操作进度卡
  （`busy() && waitPhase()` Section）以及 `StatusBlock` 中的当前动作/阶段提示；不是操作结果字段。
- `vpn()`：`StatusBlock` 中的 VPN 隧道错误提示，以及连接页主卡片状态。
- `log()` / `probe()` / `findings()`：各版块自身的查询结果。
