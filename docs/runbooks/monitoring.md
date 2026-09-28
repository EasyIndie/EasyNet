# 运行监控告警配置 Runbook

> 模块：`scripts/core/monitor.sh`；命令：`easynet monitor [run|check]`
> 检查项：协议服务 / nginx / fail2ban 存活、订阅端点可达、Edge 证书 7 天到期预警。
> 只在失败时推送；渠道 + 凭据齐全时 `deploy.sh` 才安装 cron（`EASYNET_MONITOR_CRON`，默认 `0 9 * * *`）。

## 1. 渠道选择

| 渠道 | 零成本 | 需提供 | 备注 |
|---|:--:|---|---|
| **ntfy** | ✅ | 一个 topic URL | 手机装 ntfy App 订阅同 topic；无需账号 |
| **telegram** | ✅ | Bot Token + Chat ID | 需已能连 Telegram |
| **email** | ✅ | 收件邮箱 + SMTP 凭据 | VPS 需装 `s-nail`；配置最重，见下 |

## 2. email 渠道（s-nail + QQ 邮箱实测）

这是**踩坑最多**的渠道，要点全部记录如下（s-nail v14.9.x）。

### 2.1 安装

```bash
apt install -y s-nail
```

> `s-nail` 提供 `/usr/bin/s-nail`，但**不会**自动注册 `mail`/`mailx` 命令。
> `monitor.sh` 的 `monitor_mail_bin()` 会依次探测 `mail`/`mailx`/`s-nail`，无需手动建软链。

### 2.2 获取 QQ 邮箱 SMTP 授权码

1. 登录 https://mail.example.com
2. **设置 → 账户 → POP3/SMTP 服务** → 开启
3. 按提示验证，得到 **16 位授权码**（不是 QQ 密码）

### 2.3 配置 `/root/.mailrc`（600）

```
set v15-compat
set mta=smtps://<邮箱>%40example.com:<授权码>@smtp.example.com:465
set smtp-auth=login
set from=<邮箱>
set tls-verify=warn
```

```bash
chmod 600 /root/.mailrc
```

### 2.4 关键坑位（血泪教训，勿踩）

| 坑 | 说明 |
|---|---|
| **旧变量名已废弃** | s-nail v14 用 `mta` 取代 `smtp`；`ssl-verify` 取代为 `tls-verify`。旧写法会打印 `variable superseded` 警告且可能不生效 |
| **必须 `set v15-compat`** | 不设则报 `New-style URL used without *v15-compat*`，邮件发不出（`dead.letter`） |
| **邮箱 `@` 必须 `%40` 编码** | 凭据内嵌 URL 时，`user@example.com` 里的 `@` 会破坏 URL 解析，写成 `user%40example.com` |
| **端口用 465 隐式 TLS** | `smtps://` 前缀即隐式 TLS，无需 `tls_starttls` |

### 2.5 验证

```bash
echo "测试 $(date)" | s-nail -s "EasyNet 测试 - $(hostname)" <收件邮箱>
echo "s-nail 退出码: $?"   # 0 = 已投递到 QQ SMTP
```

再走一遍 monitor 的真实代码路径：

```bash
source /opt/easynet/scripts/core/monitor.sh
load_easynet_env_file /opt/easynet/.env
monitor_send "[EasyNet] 告警链路端到端验证 $(date)"
```

## 3. ntfy 渠道

```bash
# .env
EASYNET_MONITOR_NOTIFY=ntfy
EASYNET_MONITOR_NTFY_TOPIC_URL=https://ntfy.sh/<你起的随机 topic>
```

手机装 ntfy App 订阅同名 topic 即可。

## 4. telegram 渠道

```bash
# .env
EASYNET_MONITOR_NOTIFY=telegram
EASYNET_MONITOR_TELEGRAM_BOT_TOKEN=<BotFather 给的 token>
EASYNET_MONITOR_TELEGRAM_CHAT_ID=<chat id>
```

> 取 chat_id：给 bot 发一条消息后访问
> `https://api.telegram.org/bot<token>/getUpdates`。

## 5. 写入 `.env` 并安装 cron

```bash
# 追加到 /opt/easynet/.env（示例 email 渠道）
EASYNET_MONITOR_NOTIFY=email
EASYNET_MONITOR_EMAIL_TO=admin@example.com

# 安装 cron（渠道+凭据齐全才装；也可下次 easynet deploy 时自动装）
bash -c '
  source /opt/easynet/scripts/core/monitor.sh
  load_easynet_env_file /opt/easynet/.env
  monitor_install_cron
'

# 验证
crontab -l | grep MONITOR
easynet monitor check          # 只检查不推送，退出码 0 = 全绿
```

## 6. 日常

- 每日自动跑一次（失败才推送，全绿不打扰）。
- 手工体检：`easynet monitor check`；手工跑并推送：`easynet monitor run`。
- 心跳时间戳：`/var/lib/easynet/monitor/last_ok`。
- 换发件邮箱/作废授权码：改 `/root/.mailrc` 后重测 2.5 即可。
