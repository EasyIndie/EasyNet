# 变更日志

项目所有重要变更都将记录在此文件中。

格式基于 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，
本项目遵循 [语义化版本](https://semver.org/spec/v2.0.0.html)。

## [Unreleased]

- 客户端内核 pin 升级到 sing-box/libbox 1.14.12 和 Mihomo 1.19.36，发布预编译 `libbox-v1.14.12-r1`（Android arm64、iOS 设备/模拟器、macOS universal）并同步构建校验值。
- 内测已上传 libbox 1.14.12 候选：iOS/macOS 0.13.6 (31) 与 Android 0.13.8 (1308)；未做真机安装，旧内测构建保留回退。
- 服务端保留协议收敛到统一的 `server/core/protocol.sh` 生命周期接口，manifest 声明 pin、二进制和能力；新增 `easynet protocols`、`easynet protocol <协议> ...`、`easynet versions`。两个协议都有真实握手与转发健康检查和统一契约测试。
- 服务端与客户端远程升级改用统一的升级脚本：预检配置/摘要/快照，逐协议更新与健康验证，快照包含协议二进制、配置和 unit，失败恢复并支持 `easynet upgrade --rollback <快照>` 重试，日志不输出密钥。
- Hysteria2 服务端升级到 2.14.1，并在临时测试 VPS 完成新旧客户端、TCP/UDP、重启和回滚验证。
- Xray 26.12.22 测试 VPS 验收通过：修正健康检查客户端为 Xray 26 的扁平 VLESS outbound 配置，并让 sing-box Reality 出站允许 TCP/UDP；旧 sing-box 订阅此前只允许 TCP。
- Xray 服务端升级到 26.12.22；REALITY 新握手要求 sing-box/libbox ≥1.14.12 或启用 `support-x25519mlkem768: true` 的 Mihomo（Clash 订阅已输出该选项）。旧 sing-box 1.14.2 与默认 Mihomo 不兼容，但客户端尚未对外发布，因此同步完成升级。
- 客户端校验工具补齐 macOS arm64 的 mihomo/sing-box pin，便于在 Apple Silicon 上执行真二进制校验。

- 标准新装只需域名，App 不再强制覆盖部署策略。控制器保留未指定的远端配置，旧版 strict 仍仅部署 Xray。

- 移除两个退役模块的安装、下载和订阅输出。新增 `easynet retire` 预览停用范围，旧卸载编号 3、4 不再对应任何服务。

- 控制器支持 `backup restore --dry-run` 离线预览旧备份和 `--migrate-to` 显式转换部署选择。迁移已有安装前先备份并校验目标状态。

- 新部署停止提供 AmneziaWG 和 Shadowsocks。全选和 compat 仅安装 REALITY 和 Hysteria2，旧编号 3、4 拒绝执行。可用 `easynet migration-status` 只读检查存量节点，现有服务不会自动卸载。

- 发布工作流接入 EasyRelease：Android 产物由通用 action 复核并生成 manifest；Apple IPA/PKG 上传统一走 EasyRelease `apple-upload`；macOS Developer ID 公证/PKG 构建与校验改用 EasyRelease `apple` / `apple-pkg`；Play versionCode 与 ASC 草稿只读检查改用 EasyRelease `play-version` / `apple-store`。
- Android、iOS 和 macOS 默认下载并校验预编译 libbox，常规构建无需安装 Go。
- 服务端 `easynet upgrade` 和客户端远程升级在安装中断、SSH 断连或输出通道关闭时停止安装子进程、自动回滚并清理升级快照。

## [0.13.6] - 候选版（Play 内部测试）

### 变更

- Android 无可用摄像头时改用系统文件选择器导入二维码。只在本机读取和解码选中的图片，无需授予相册或存储读取权限。

## [0.13.5] - 候选版（Play 内部测试）

### 变更

- Android 发布构建保留 APK 原签名，AAB 使用独立的 Play 上传密钥。构建时核对两种产物的证书指纹。发布流程检测到 Play 已有相同版本码时会跳过重复上传。
- Android 包名从 `com.easynet.android` 改为 `com.easynet.app`，同步更新 JNI、VPN、快捷方式和 Google Play 上传目标。旧版不能原地升级，请先保留旧应用并按[迁移说明](docs/mobile-release.md#包名迁移与互操作)重新配置。

### 修复

- Android 目标 API 级别提升至 36，修复 Google Play 上传 AAB 时因目标 API 低于 36 被拒绝的问题。
- 修复 `easynet-controller logs` 等待远端持续跟踪结束而没有输出的问题。默认返回最近 40 条核心服务日志，指定服务或 `deploy` 时返回最近 120 条，脱敏后退出。服务器上的 `easynet logs` 仍可实时跟踪。

## [0.13.1] - 2026-12-23

### 修复

- 修复客户端远程升级在部分 Shell 下启动失败、升级成功后因版本变量未定义而误报失败的问题。
- 修复部分 Shell 在打印中文失败原因时提前退出、导致自动回滚未执行的问题。
- 客户端和服务端升级时若原有 `.env` 丢失，自动恢复升级前的快照。

## [0.13.0] - 2026-12-23

### 新增
- **验证升级与自动回滚**（#8-A）：
  - 服务端 `easynet upgrade` 升级前对安装目录创建快照并记录 `.env` SHA-256；
  - 升级后校验 `VERSION`、`.env` 未被修改、重启全部核心服务并确认所有已加载服务 `active`；
  - 任意一步失败自动恢复升级前快照与 `.env` 并重启旧版本服务，返回失败；
  - 客户端/UI 升级确认文案说明校验、重启、服务检查与自动回滚，展示脱敏后的升级/回滚输出；
  - CLI 新增 `easynet-controller upgrade NAME --tag TAG --sha256 SHA`。
- **流量/使用量观测与脱敏日志导出**（#8-B）：
  - CLI/bridge/UI 新增 `server.traffic`：托管实例优先读取云厂商按日流量，普通服务器经 SSH 读取 `easynet traffic` 的默认网卡累计 rx/tx 与运行时长；
  - 服务端 `easynet traffic` 输出可解析的 `interface/rx_bytes/tx_bytes/uptime_seconds`；
  - 日志面板新增“导出脱敏日志”，复用服务端日志脱敏后通过系统保存面板导出。
- **macOS 修复**：按需连接状态读取与按需自动重连后的 App 状态刷新已修复并复验。

### 验证
- **临时 VPS 升级/回滚验收 PASS**（临时 compat VPS 先安装 0.12.0，再升级到 0.13.0，完成后实例/SSH 密钥/临时状态已清理，生产实例未触碰）：
  - 成功升级：`upgrade accept-ops --tag 0.13.0 --sha256 <pin>` 完成快照、SHA256 校验、安装、版本校验、`.env` 哈希不变校验、核心服务重启并确认全部 `active`（`VERSION=0.13.0`）。
  - 失败回滚：使用错误 SHA 触发校验失败，自动恢复升级前快照；服务器版本保持 `0.13.0`、`.env` 哈希不变、回滚快照清理、核心服务全部 `active`。
  - `traffic accept-ops` 输出 `interface/rx_bytes/tx_bytes/uptime_seconds`；`status` 输出凭据/地址行被 `[redacted]` 遮盖。
- Core fmt/clippy/tests（97 项）、`app/cargo check`、NSH 47 项、Fast Bats 509 项通过（含升级/回滚与流量/脱敏静态测试、Bats 升级假安装回滚测试）。

## [0.12.0] - 2026-12-23

### 新增
- **流量统计**：连接页在 VPN 连接时每秒刷新实时速率与累计上下行流量，断开后清空；Android 通过 libbox `CommandClient` 订阅状态，macOS/iOS 扩展通过 `handleAppMessage` 返回 `LibboxStatusMessage` 流量数据，共享 UI 使用统一 `traffic.status` 宿主接口。
- **设备级设置与自动化入口**：
  - 共享 UI 新增设备级设置卡片：Android 支持按 App 分流（仅代理所选应用 / 排除所选应用，应用列表可搜索，重新连接生效）；iOS/macOS 说明系统限制。
  - iOS/macOS 支持按需连接（Network Extension `NEOnDemandRuleConnect`），重新连接保留按需设置；iOS 提供“连接 EasyNet / 断开 EasyNet”快捷指令 App Intents。
  - Android 新增快捷设置磁贴（QS Tile）与长按应用图标快捷方式（连接 / 断开最近服务器），保存最近服务器配置。
  - 桌面 CLI `easynet-controller connect` 新增 `--system-proxy`（macOS 自动选择当前网络服务，设置 HTTP/HTTPS/SOCKS 系统代理并在退出时还原原设置；默认路由为 VPN 隧道时回退到物理网络接口）；`--port` 本地代理模式继续可用，移动端系统不支持系统代理。

### 修复
- iOS/macOS 隧道网络路径监控忽略 `utun` 虚拟接口变化并加入 5 秒冷却，避免 `clearDNSCache()` 重设网络设置后反复触发路径变化导致 VPN 状态在 connecting/connected 之间抖动。

### 验证
- PICO 4 真机（临时 compat VPS，测试后实例/SSH 密钥/临时状态已清理，生产实例未触碰）：流量统计返回 `available=true` 且累计上下行非零；按 App 分流设为仅代理 PICO 浏览器后，EasyNet 自身探测源地址回到物理 Wi-Fi 且流量统计仅剩隧道控制流量，关闭时恢复 VPS 出口；快捷方式 CONNECT/DISCONNECT 可启动/停止 libbox，Quick Settings Tile 与静态快捷方式已注册。
- iPhone SE 3 真机（0.12.0 开发签名 Debug 构建 + 已发布规则集的临时 compat VPS，测试后实例/SSH 密钥/临时状态与测试 App 已清理，生产实例未触碰）：`vpn.prepare` 返回 3 个规则集并由扩展落盘；Fake-IP + 自定义 DoH 连接成功；自定义规则 `domain_suffix=myip.ipip.net → proxy` 覆盖内置 CN 直连，探测出口为临时 VPS；流量统计 `available=1` 且累计上下行非零；按需连接开关可开启并关闭；断开后状态与隧道清理正常。
- macOS 真机 CLI：`easynet-controller connect --system-proxy` 在 Wi-Fi 服务上实际将 HTTP/HTTPS/SOCKS 代理切换为 `127.0.0.1:17891`，收到 Ctrl-C 后恢复原代理字段并关闭；默认路由处于 VPN 隧道时正确回退选择物理 Wi-Fi 服务。
- 共享 UI 47 项、Android debug APK、iOS Swift（含 App Intents）、`app/cargo check`、Core fmt/clippy/tests（含 CLI 系统代理解析 4 项）与 Fast Bats 全量通过。
- 尚未验证：macOS 宿主 0.12.0 的 Network Extension 整包真机/签名安装验收（本机当前有已连接的 Shadowrocket VPN，未切换网络）；iOS App Intents 已编译并确认二进制包含对应符号，但未在快捷指令 App 中实际执行。

## [0.11.0] - 2026-12-23

### 新增
- **客户端增强第一批（#6）**：
  - 导入订阅支持节点延迟测速与一键自动选择最快节点；仅执行并发 TCP 连接探测，不发送节点凭据；自建服务器继续使用服务端 `Auto` 测速/故障转移。
  - Android 注册物理网络回调，网络切换导致 DNS 变化时热重载 libbox 配置；iOS 检测网络路径变化后重置隧道 DNS 设置，避免沿用旧网络解析器。
  - 自建 `/singbox` 规则集在连接前按服务端 `manifest.json` SHA-256 预取到本机缓存，未变化的规则集不重复下载，离线或下载失败回退最近缓存，缓存也不可用时降级为无分流配置；macOS/iOS 扩展与 Android 服务将预取规则集写入各自私有容器并替换本地路径。
  - 自建服务器支持自定义分流规则（域名后缀 / 精确域名 / IP 或 CIDR，动作支持直连 / 代理 / 拒绝），仅保存在本机、优先于内置规则执行，不修改服务端规则集。
  - 自建服务器支持 DNS 模式设置：自动（跟随分流模式）、远程 DoH（自定义 HTTPS DoH 地址，经代理）、本地 DNS、Fake-IP；设置按服务器保存在本机，重新连接后生效。

### 验证
- PICO 4 真机验收：智能分流基线、规则集本地预取/增量缓存/离线回退、自定义规则覆盖内置规则、Fake-IP + 自定义 DoH、节点测速自动选择均通过。
- Core fmt/clippy/tests（96 项）、`app/cargo check`、NSH 47 项、Fast Bats 505 项通过；自定义规则与 Fake-IP 配置通过真实 `sing-box check`。

## [0.10.3] - 2026-12-23

### 修复
- **导入 `/singbox` 订阅在服务端发布分流规则集后无法启动 VPN**：导入配置安全清洗会移除远端 `rule_set` 与顶层 `http_clients`，却遗漏 `route.default_http_client`，导致 libbox 启动失败（`http_client not found: ruleset`）；清洗时同步移除该字段，并补充引擎测试。

### 验证
- iPhone SE 3 真机复验导入 `/singbox` 订阅、连接出口匹配与断开成功。

## [0.10.2] - 2026-12-23

### 修复
- **构建分流规则集后 `/singbox` 订阅未立即引用规则集**：`server/generate_singbox_rules.sh` 发布规则集后自动刷新订阅文件，确保 App「构建分流规则集」和服务器上 `easynet rules` 完成后客户端重新拉取的配置立即包含 CN 域名/IP 直连与广告拦截规则。
- **Android 智能分流启动失败 / 规则集无法下载**：libbox 在 Android 上没有可用的本地 DNS（Go resolver 尝试 `[::1]:53`），导致远程规则集初始化失败、`local` DNS 不可用；`EasyNetVpnService` 现在把配置里的 `local` DNS 替换为当前物理网络的 DNS 地址（保留原有 tag 与分流规则），并让 UDP socket 绕过 VPN。PICO 4 真机已验证 smart/global/direct 与 DNS 分流正常。

### 验证
- macOS 0.10.1 正式包已完成干净安装、System Extension 首次激活与真实连接；新旧分流（规则集缺失回退、smart/global/direct、CN DNS 分流、广告拒绝）已在 macOS 与 PICO 4 真机通过；临时 compat VPS 已销毁、生产实例未触碰。

## [0.10.1] - 2026-12-22

- 新设备可在连接页直接导入加密备份和恢复密钥，无需先添加服务器。导入只写入本机，恢复到目标服务器仍需单独确认。
- 取消选择归档或密钥时显示取消提示，导入后刷新列表失败时保留错误提示。

## [0.10.0] - 2026-12-22

### 新增

- App 支持加密归档与恢复密钥分开保存、配对导入、选择来源与归档跨机恢复，以及保存当前服务器的 Hysteria2 YAML。
- 受管服务器可查询 Vultr 最近 7 条每日流量记录。移除 App 手工账本接口，停止用套餐标价自动记账，保留 CLI 手工记账与原有数据。
- 默认创建加密备份，支持独立恢复密钥导入导出、离线验证及旧版恢复。销毁前显示本机备份检查结果。
- 可离线导出 Hysteria2 原生 YAML。客户端新增重启服务与指定版本、摘要的升级入口，日志遮盖常见凭据。
- CLI 分别读取 Vultr 实例每日流量和账户账单，提供只读的防火墙组查询。详见[备份与运维](docs/runbooks/recovery.md)。
- **App 内智能分流与规则集一键构建**：新增每台自建服务器独立的 `smart / global / direct` 分流模式（默认智能分流），模式保存在本机并注入 TUN 配置；智能模式保留服务端 CN 域名/IP 直连、私有地址直连与广告拦截，全局模式移除规则集强制全量代理，直连模式不使用代理。新增 bridge 方法 `routing.set` / `routing.status` / `routing.enable`，连接页和服务器详情可查看规则集发布状态，并在未发布时一键远程构建 `easynet rules` 后刷新客户端配置（保持规则构建为显式操作，不自动塞进部署流程）。
- **TUN DNS 分流**：智能模式下 `cn-domains` 规则集域名的 DNS 查询交给本地 DNS 解析，其余仍走远端 DNS；全局模式全部走远端，直连模式全部走本地，避免国内直连域名仍经过 VPS DNS。

### 修复
- **PICO 4 内嵌 Cloudflare 登录页按桌面宽度渲染、显示过小且裁切**：`CloudflareOAuthActivity` 启用 `useWideViewPort` / `loadWithOverviewMode` 与页面缩放，让 WebView 按实际窗口尺寸自适应渲染，不再固定缩放尺寸。
- **统一跨平台自适应布局系统**：新增 `app/ui/layout.ts` 作为所有平台的唯一布局决策层——按窗口宽度分级（<600 / 600–819 / 820–1199 / ≥1200）、高度分级（<480 短屏 / ≥840 高屏）、方向、设备 idiom 与触控/指针类型计算导航形态、内容宽度、分栏比例、控件高度与字号，不再按平台名硬编码判断。导航统一为五种 shell：手机窄屏悬浮底栏、手机横屏/平板/窄桌面顶部紧凑栏、宽屏（PICO 2D 面板、iPad 横屏、macOS/Linux/Windows 窗口）侧边栏、tvOS 顶部大字号栏、watchOS 紧凑单列栏；内容区按角色使用主从/左右分栏（可用宽度 ≥860 才分栏，侧栏宽度 300–380、列表宽度 280–360 自适应裁剪，桌面最大内容宽度 1120、宽屏触控 1180、TV 1440）。安全区与软键盘统一由根节点消费（避免重复 inset），控件最小高度按 40/44/38/60 分级，所有文案通过 `textSize()` 统一缩放（TV 1.25×，保留系统 Dynamic Type），输入框使用 `minHeight` 随大字号增长。
- **更换域名后伪装站仍显示旧域名**：修复 `server/exposure/edge/render_site.sh` 把域名变更后的旧默认伪装站误判为手工自定义页而拒绝重绘的问题；现在仅当 `index.html` 不是上次生成的默认页时才保留，域名变更会自动按新域名重建 canonical/品牌/文案，并兼容迁移旧版本已误写成 `external:manual` 的默认页。
- **Android 内置服务器脚本缓存不刷新**：`MainActivity.extractScripts()` 改为对整个 `assets/server/` 计算 SHA-256 指纹后再决定是否重建缓存，修复只改 `render_site.sh` 等脚本时旧 APK 缓存继续被上传的问题。
- **Cloudflare DNS Token 错误提示修复**：`dns.auth` 失败现在会带上 Cloudflare 上下文，不再被通用 401/403 处理误映射成“Vultr API Key 无效”；遇到 Cloudflare 错误 9109 / 401 / 403 时会明确提示 Cloudflare API Token 无效或缺少 `Zone:Read` + `DNS:Edit` 权限，避免把域名解析服务（Cloudflare）与云服务商（Vultr）混淆。
- **Cloudflare OAuth 不支持设备提示**：宿主现在会上报 `cloudflare_oauth` 能力与原因（Android 系统 WebView < Chrome 111 标记 `android_webview_legacy`，iOS < 16.4 标记 `ios_webkit_legacy`）；不支持时连接向导和设置的 DNS 区域直接隐藏 OAuth 按钮并显示原因说明，推荐改用 Cloudflare API Token，自动展示 Token 输入表单。支持设备上若实际失败于 Turnstile/人机验证（如 `login.error.captcha.empty`），也会切换到 API Token 表单并给出可操作提示。
- **Cloudflare OAuth 登录页在旧版 WebView 中不加载 CSS**：Cloudflare 控制台使用 Tailwind CSS v4（`@layer`、`oklch()`、`color-mix()`），PICO 4 的 Chromium 90 WebView 和 iOS 15–16.3 WKWebView 会丢弃整个分层样式表，页面变成无样式 HTML。新增共享兼容脚本 `app/shared/cloudflare_oauth_css_compat.js`，在 Android / iOS / macOS 内嵌 OAuth 浏览器中注入：现代引擎检测到原生支持后直接跳过；旧引擎抓取同源 Cloudflare CSS，展开 `@layer` 并把 `oklch()` / `color-mix()` 转换为 `rgb()/rgba()` 后注入页面，同时监听后续动态加载的样式表。已在 PICO 4（Chromium 90）验证 Cloudflare 登录页恢复完整样式与配色，现代浏览器零额外开销。
  - 连接页：主连接状态/向导列 + 右侧 360dp 导入订阅副栏；
  - 服务器页：顶部全宽添加服务器，下面是 340dp 服务器列表 + 右侧服务器详情的主从布局；
  - 设置页：左列「服务账户」（云服务商、DNS、账单），右列「本机与安全」（SSH、语言、关于）；
  - 手机和小窗口仍保持单列、悬浮底栏/紧凑横屏顶栏；桌面内容最大宽度限制在 1120dp。
- **PICO 4 按钮 loading 动画不生效**：PICO 开发者设置将 `animator_duration_scale` / `transition_animation_scale` / `window_animation_scale` 设为 0，且按钮 spinner 依赖 CSS `animate-spin` 类；现改为显式 `animationName: "spin"` 原生动画并恢复 PICO 动画缩放为 1.0。订阅链接与日志加载 spinner 同步改为显式动画样式。
- **Android Cloudflare 登录页缺少应用内返回/刷新**：`CloudflareOAuthActivity` 增加顶部工具栏（取消/←返回、刷新、标题），有浏览历史时可返回上一页，在首屏时取消登录并回到 EasyNet；不再依赖物理回退键。
- **所有输入框支持快速清空，并避免键盘自动更正干扰 Key**：`Field` 默认在内容非空时显示右侧 × 清空按钮（此前仅订阅链接输入框有）；输入框统一关闭自动大写、自动更正和自动填充（`autoComplete="off"`）。Vultr API Key 校验错误提示补充区分大小写与核对 Key 的说明。
- **Vultr API Key 无效时仍能查询套餐、创建时才报 401**：Vultr 的 `/plans`、`/regions`、`/os` 是公开目录接口，即使 API Key 无效也会返回 200，导致保存 Key 和查询套餐看似成功，直到 `cloud.create` 访问需要鉴权的 `/instances` 才返回 `401 Invalid authentication`。现在新增凭据校验：保存 Key 和查询套餐时调用需要鉴权的 `/instances?per_page=1`，无效 Key 立即拒绝并清掉已保存的无效 Key、重新显示输入框；错误提示补充需选择 All APIs 读写权限。
- **首次连接权限弹窗后按钮状态不同步且实际无法上网**：Android 首次连接在等待系统 VPN 授权时 `authorizing` 状态未被 UI 当作连接中，按钮会提前恢复为可点击的“连接 VPN”；同时 core 在生成系统 TUN 配置时缺少 `hijack-dns` 路由规则，导入订阅后 VPN 接口虽显示已连接，但 DNS 查询被发往代理出站导致全部域名解析失败。现已将 `authorizing` 映射为连接中并保持按钮禁用/忙碌，修正授权结果状态，并在 `prepare_tun` / `prepare_imported` 中为 TUN inbound 注入 `port 53 → hijack-dns` 规则及回归测试。
- **取消 Cloudflare OAuth 后无法立即重试**：新增共享 bridge 方法 `dns.oauth_cancel`，Android / iOS / macOS 在用户取消或无法打开登录页时清理进行中的 PKCE 流程；此前取消后 pending state 会保留 10 分钟，再次点击会被“Cloudflare 登录已在进行中”拦截。UI 同时区分“已取消”“进行中”“已超时/失效”提示。
- **PICO 4 等设备无法调用相机扫码**：PICO OS 通过 `persist.vendor.camera.picoapp.packagelist` 限制第三方应用连接 CameraService（`CameraManagerGlobal: Do not allow connecting to camera service ...`，Camera1/Camera2 均返回 0 个相机）。Android host 现在检测不到摄像头时自动改用应用内图片选择页（顶部固定“取消/刷新”，列出 MediaStore 与 Download/Pictures/DCIM/Documents 中的图片，避免 PICO 系统文件选择页在 VR 里无法返回的问题）并用 ZXing 解码；共享 UI 显示“选择二维码图片”及说明，无法用相机时仍可通过订阅链接导入。二维码扫描活动也补充无相机/打开失败时的明确错误，不再出现空指针或黑屏。

## [0.9.1] - 2026-12-21

### 新增
- **Apple 双平台 Bundle ID 与 App Store Connect 记录统一**：iOS 与 macOS 统一使用
  `com.easynet.app` / `com.easynet.app.tunnel`，方案 A 下使用同一个双平台 ASC App 记录；
  profiles 生成脚本新增 `--distribution ios`（`IOS_APP_STORE`）并统一以 `UNIVERSAL` 平台注册 Bundle ID；
  macOS Keychain 主密钥服务迁移到 `com.easynet.app` 并保留旧服务读取迁移兼容。
- **Apple 共享代码继续收敛**：`VPNTunnelContract.swift` 移到 `app/shared/apple/` 由 iOS 等 Apple host 共用；
  Cloudflare OAuth 导航策略下沉为共享 C 实现 `cloudflare_oauth_policy.m`（iOS Swift 包装、macOS ObjC 直接调用），
  与共享 `PacketTunnelProvider.swift`、共享 Rust 核心/移动桥、共享 UI 一起形成 Apple 一套共享代码 + 薄平台壳结构。
- **macOS 双渠道发布（GitHub Release + Mac App Store）**：
  - 新增 App Store 分发链路：`package.sh --distribution appstore`、App Sandbox entitlements、`MAC_APP_STORE` profiles（`tools/apple_macos_profiles.py --distribution appstore`）、`build-appstore-pkg.sh`（`productbuild --component`，无 postinstall）以及 `.github/workflows/macos-appstore.yml`（支持校验/上传 App Store Connect）；
  - 将 macOS 二维码扫描与 Cloudflare OAuth 迁移到 host 进程内实现（`host/qr_ui.m`、`host/oauth_ui.m`），移除 `qr-scan`/`oauth-login` 外部 helper 可执行文件，满足 App Sandbox/App Review 要求；
  - app 与 System Extension 均打包 `PrivacyInfo.xcprivacy`；Info.plist 增加 `ITSAppUsesNonExemptEncryption=false`；
  - 现有 Developer ID + 公证 PKG 流程保持不变，继续通过 `macos-release.yml` 发布到 GitHub Release。
- **macOS 菜单栏状态与快捷控制**：状态栏改为自绘模板盾牌图标（已连接填充对勾、正在连接三个渐进圆点、正在断开填充盾牌加镂空短横、失败感叹号、未连接短横，随系统明暗自动适配）与状态文字；菜单随应用状态实时同步，状态头部用两行以内展示当前目标与具体节点；移除独立“断开连接”项，改为直接对服务器/节点条目做 toggle（勾选表示当前连接，点击已连接条目断开，点击其他条目在连接/断开状态都能直接切换并连接）；订阅节点直接平铺在主菜单并用缩进分组，避免多层嵌套和冗长文案；“打开 EasyNet”移到状态头部下方、“退出 EasyNet”独立放在菜单底部并用分隔线隔离，避免两项相邻误触；删除订阅或切换服务器后菜单自动清理/更新，不再残留失效条目。部署日志在 host 和 UI 两层按 60ms 合并并截断上限，避免高频日志造成 UI 抖动；剪贴板写入改为进程内 `NSPasteboard`（不再启动 `pbcopy`）。
- **Cloudflare OAuth 逻辑下沉与多端对齐**：PKCE 生成、授权 URL、state/回调校验与交换统一放入 `easynet-mobile-bridge`（`dns.oauth_begin` / `dns.oauth_complete`，配置常量集中在 `core/src/dns.rs`）；iOS/macOS 共用 `app/shared/apple/CloudflareOAuthPolicy.swift`；Android 新增 `CloudflareOAuthActivity` 与 OAuth 入口，三端统一使用系统浏览器/内嵌 WebView 返回回调地址，不再在平台重复实现 PKCE 与 token 解析。
- **部署日志流式事件三端对齐**：`core/ios-ffi` / `core/android-jni` 暴露带事件回调的桥接入口（`easynet_call_with_events` / `nativeCallWithEvents`），iOS/Android 与 macOS 一样在 `deploy.start` / `deploy.quick` 期间实时发送 `deploy.log`，并按目标批次合并；UI 自动识别已流式输出的日志，避免最终结果重复追加。
- **Android VPN 状态与功能对齐**：新增周期状态同步（仅变化时发送 `vpn.status`）、`connecting`/`error` 状态与错误详情透传；`app.info` 补齐 `locale`/`cloudflare_oauth`；登出 Cloudflare 时清理 WebView Cookie/存储；Android host 补齐 Cloudflare OAuth。
- **macOS 支持 Cloudflare OAuth 登录**：新增 `app/macos/oauth-login`（PKCE + 临时 WebKit 会话，拦截 loopback 回调并处理 Cloudflare 登录后跳转首页的恢复），host 新增 `dns.oauth_login` 并设置 `cloudflare_oauth=1`；设置页与向导现在显示“通过 Cloudflare 登录（免费 DNS）”，不再只有需要手动输入 Token 的“连接 Cloudflare”按钮。
- **修复 macOS 扫码相机权限与识别**：为 hardened runtime 应用和扫码组件补充 `com.apple.security.device.camera` entitlement，首次扫描时系统可正常弹出相机授权提示，不再直接落入“需要相机权限”的失败分支；扫码改用 `AVCaptureVideoDataOutput` + `CIDetector` 逐帧识别二维码，避免部分 macOS 摄像头 `AVCaptureMetadataOutput` 不声明 `.qr` 能力导致“当前摄像头不支持二维码扫描”。
- **修复 macOS 关闭窗口后无法重新打开**：应用窗口改为受控的 `Window` 场景并监听 macOS 的 `reopen` 事件；关闭窗口后应用保留在 Dock，点击 Dock/重新打开应用会恢复窗口（已通过 ad-hoc 构建手动验证关闭 → 重开），同时补充 `application`/`windows` 能力声明。
- **修复导入订阅异步连接后的状态提示**：macOS Network Extension 在后台完成连接时，订阅卡片的内联提示现在会同步从“正在启动 VPN 隧道…”更新为“已连接到 …（tun）”（失败/断开时同样更新），不再停留在启动中状态。
- **修复 macOS PKG 安装后的应用权限**：构建流程的严格 umask 曾使安装到 `/Applications` 的 `EasyNet.app` 目录/文件为 root-only（普通用户无法启动）；打包前统一规范化为可读/可执行权限，并在 `postinstall` 中一并清理旧版 `/Applications/EasyNet-old.app`。
- **VPN 失败提示内联显示具体原因**：连接失败时直接展示系统/扩展返回的错误详情（例如需要在“系统设置”中允许 Network Extension），而不是只有通用失败提示。
- **应用内语言切换**：设置页新增“语言 / Language”选择（简体中文 / English），默认跟随系统语言，
  切换后界面立即更新并保存到本机存储（`easynet.language`）；导航、设置、表单、提示与节点/服务器
  文案均响应语言变化。
- **macOS 迁移到 Network Extension（与 iOS 统一）**：Apple 平台共用
  `app/shared/apple/PacketTunnelProvider.swift` + libbox；macOS 新增
  `com.easynet.app.tunnel` System Extension，host 通过 ObjC bridge 调用
  `NETunnelProviderManager` / `OSSystemExtensionManager`，TUN、路由和 DNS 全部由系统管理。
  移除 root helper、root LaunchDaemon、独立 sing-box 命令行与手动系统 DNS 逻辑；升级 PKG
  的 postinstall 会清理旧版 helper。macOS 正式 PKG 继续使用 Developer ID Application +
  Installer 双证书签名、分别公证并 staple，tag 时附加 `EasyNet-<VERSION>.pkg` 与 SHA256 到
  GitHub Release；文档见 `docs/macos-release.md`。
- **服务器与订阅节点国家/国旗标识**：
  - 使用内置离线 IPv4 国家/地区数据库（源自公开的 `sapics/ip-location-db` `user-country` 快照，无需联网查询），
    自建服务器按 IP/域名解析结果显示国旗及国家/地区名称。
  - 订阅节点优先从节点名称中的国旗 emoji 识别国家（离线识别），其余按节点服务器地址离线查询；
    节点选择器显示国旗，已有订阅在加载时自动补齐国家信息（旧数据兼容）。
  - 服务器地址不会发送给任何第三方地理查询服务；私有/本地地址不查询。

### 修复
- **其它应用在前台时状态栏图标无法弹出菜单**：启动时状态栏菜单先被创建为空菜单，后台状态模型尚未返回时点击不会显示任何内容；另外菜单打开期间异步刷新会调用 `removeAllItems` 重建菜单，可能立即关闭菜单。现在启动即在主线程填充可用的初始菜单（状态、打开、退出），并通过 `NSMenuDelegate` 在菜单打开期间暂存刷新、关闭后再应用，避免菜单被重建打断；已验证 Finder 前台下点击图标可稳定弹出菜单。
- **开发版部署不再触发 macOS 文件访问权限弹窗**：`dev.sh` 之前没有把 `server/` 部署脚本复制进 `EasyNetDev.app/Contents/Resources`，host 因而回退到编译期仓库路径（位于 `~/Documents`）；部署时读取该目录并调用外部 `git` 获取 revision，触发 macOS 对 Documents/所有文件的 TCC 授权提示。现在 dev app 与正式包一样内置 `Resources/server`，同时 `deploy::revision` 改为直接读 `.git/HEAD`/`VERSION`，不再启动 `git` 子进程；正式打包应用和 App Sandbox 环境也不再依赖外部命令。
- **本地 TUN 代理环境无法导入订阅**：当系统 DNS 被其他本地代理/VPN（如 Shadowrocket/Clash fake-IP 模式）接管时，订阅域名会解析到保留的 fake-IP 网段 `198.18.0.0/15`，此前被 SSRF 校验误判为私有/本地网络而拒绝导入。现在允许**域名解析结果**落入 fake-IP 网段并继续走系统路由，同时对 URL 中直接写死的私有/保留 IP 仍保持拒绝；补充了对应安全测试。
- **销毁实例执行动画按实例隔离**：多个受管实例时，只有正在销毁的那一个按钮显示执行状态，其他实例的“销毁实例”按钮不再同时播放动画（仍保持禁用避免并发销毁）。
- **审计并修复其它列表项忙碌状态串扰**：导入订阅列表中的连接、刷新、导出/复制、删除确认等按钮改为按订阅 ID 隔离忙碌动画；同步检查订阅链接复制、备份恢复、DNS、云账户与 SSH 等操作，确认均为单目标或已有独立目标状态。
- **订阅列表顺序稳定**：导入的订阅改为按 `created_at`（相同则按 id）排序，不再使用会在切换节点或刷新时变化的 `updated_at`，切换节点后列表顺序保持不变。
- **已销毁服务器不再能误连**：连接前（`vpn.prepare`）通过 SSH 主机密钥探测验证服务器存活性与主机身份，
  服务器不可达或主机密钥变化时拒绝启动隧道；连接页/服务器列表会在刷新和操作后标注“无法连接”，
  内联提示实例可能已销毁，并提供“重新检查服务器”入口；若当前已连接服务器失联也会提示隧道可能已中断。
- **修复“开始配置”点击无反应**：未获取配置的服务器点击“开始配置”后，会展开“连接与检查”并自动滚动到该区域（适配手机首屏下方被裁剪的情况）。
- **刷新受管实例会校验云端状态**：点击“刷新受管实例”时按云账户向云 API 核对本地元数据，云端已不存在的实例会自动从列表移除，并同步清理对应服务器条目、已知主机绑定和域名解析记录；云 API 暂时不可用时保留列表并内联提示失败原因。
- **多服务器部署与互斥连接**：
  - 部署进度卡移入对应的临时域名 / 自定义域名操作按钮旁，部署时在触发按钮处直接可见，不再落在屏幕外。
  - 切换服务器会重置向导的临时状态；未部署服务器在“连接”页始终显示自己的域名部署与临时域名入口，“服务器”页“开始配置”会直接打开该服务器的部署流程；切换标签页时自动回到页面顶部。
  - 连接状态按服务器区分：已连接其他服务器时，卡片显示当前实际连接的服务器，并提供“切换并连接”；iOS、Android、macOS 在切换服务器时先停止旧隧道、再以新配置启动，保证同一时间只有一个 VPN 连接（导入的订阅配置同样适用）。
  - 服务器切换卡片在已连接时用“已连接”替代重复的“已就绪”徽章，最多保留两个状态标签，避免换行挤压导致服务器 ID 被裁剪；卡片滚动区高度同步加大。
- **销毁云实例时同步清理 DNS 记录**：`cloud.destroy` 先按服务器持久化的访问域名与 DNS 账号绑定删除对应
  A/AAAA 记录，再移除服务器元数据与本地绑定（即使实例已被外部销毁或服务器条目缺失也会执行清理），
  避免残余解析记录堆积；清理失败不影响实例销毁并在结果中提示原因。

## [0.9.0] - 2026-12-20

### 架构与跨平台一致性
- **共享 UI 模块化**：`app/ui/App.tsx` 从 5920 行拆分出 `types.ts`、`env.ts`、`state.ts`、
  `actions.ts`、`components.tsx`、`navigation.tsx`、`terminal.tsx`、`profiles.tsx`，视图只负责渲染；
  29 个 NSH 测试与类型检查保持通过。
- **统一本地元数据存储**：新增 `core/src/store.rs`（SQLite `state.db`，0600，`BEGIN IMMEDIATE`
  事务与原子读改写），托管 costs、access domains、server DNS bindings、cloud/account metadata；
  旧 JSON 文件首次读取自动迁移并删除，敏感文件继续使用加密文件存储。
- **消除 host 重复编排**：macOS host 移除自有的 server/profile/deploy 逻辑，统一调用共享
  `easynet-mobile-bridge`（含 iOS/Android/macOS 三端）；新增 `call_json_with_events` 为 macOS
  部署提供实时日志流，app 体积/行为与其他平台一致。
- **Cloudflare OAuth 刷新验证**：抽取 `refresh_oauth_if_needed` 并新增过期刷新/持久化/缺 refresh
  token 失败关闭测试。
- **Android 构建一致性**：本地构建脚本与 release workflow 共用 `major*10000+minor*100+patch`
  versionCode 规则（0.9.0 → 900），并在文档/测试中固定。

### 安全与质量加固
- **平台密钥库加密**：SSH 私钥、云厂商/DNS API Key 与 Token、导入订阅/自有配置等敏感文件
  使用 XChaCha20-Poly1305 加密保存；iOS/macOS 主密钥存 Keychain，Android 使用 AndroidKeyStore
  AES-GCM 包装主密钥；启动时自动迁移旧明文文件；CLI 可通过 `EASYNET_STATE_KEY` 提供主密钥。
- **DNS rebinding 防护**：订阅抓取改用自定义解析器，在 ureq 建立连接时解析并验证每个地址，
  校验与连接共享同一 DNS 结果；拒绝私有/回环地址并返回明确错误。
- **本地状态健壮性**：新增 `core/tests/secret_store.rs` 验证加密/解密/旧明文迁移与缺钥失败；
  公共 SSH 公钥保持明文、敏感私钥/凭据/订阅与配置保持加密，README/架构/隐私说明同步。
- **发布供应链签名**：release workflow 使用 GitHub OIDC keyless cosign 为 tarball、checksum 与
  installer 生成 `.sig`/`.pem` 并附带到 GitHub Release；新增验证文档与独立 pinned SHA256 用法。
- **CI 移动端编译**：PR/push 检查新增 Android debug APK 与 iOS Simulator Debug 编译 job。
- **发布安全**：Android release 构建移除设备自动化入口并校验 APK 不含 autotest 后门字符串；
  iOS release 用 `#if DEBUG` 隔离 dev server/autotest，归档后自动校验可执行文件不含调试钩子。
- **订阅导入边界**：强制 HTTPS 并校验公网解析、手动校验重定向目标（防 SSRF/私网访问）；
  拒绝 `insecure`/`skip-cert-verify`/`allowInsecure` 节点；净化 sing-box 导入配置
  （仅保留回环 mixed/socks/http，剥离 TUN/experimental/services/远程 rule_set/日志输出路径，
  校验 outbound 白名单）；刷新支持 ETag/Last-Modified 条件请求。
- **本地状态边界**：backup 恢复强制要求匹配 manifest 与 SHA256 校验、限制归档名；
  dns/cloud account 与 backup server 参数统一校验，阻止路径遍历；costs/access-domains/
  等读改写使用文件锁；备份流式哈希避免整文件入内存。
- **macOS root helper**：增加 peer uid + 代码签名 requirement 校验、根专用 0700 运行时目录、
  `create_new` 0600 临时配置、日志 0600 与配置 schema/inbound 校验；安装脚本写入 root-only
  designated requirement；host helper 日志移入私有状态目录。
- **隐私与平台**：更新 `PRIVACY.md` 相机说明；iOS 状态目录排除 iCloud/Finder 备份并设置文件保护；
  iOS VPN 扩展关闭 release libbox debug、日志轮转限长并限制权限；修复 Cloudflare OAuth
  重复 query 崩溃、登录 WebView 仅允许 HTTPS 导航、改用非持久化 WebView 并在退出时清理网站数据；
  Cloud API 强制同源 HTTPS、禁止自动重定向；FFI/JNI panic 转为结构化错误。
- **服务端基线**：UFW 显式默认 deny incoming/allow outgoing/deny routed；SSH 加固默认随部署应用
  （部署成功后自动确认，失败保留回滚定时器，可 `EASYNET_HARDEN_SSH=false` 关闭）；Edge 订阅
  路径前缀严格白名单；订阅凭据文件 0640 且部署日志静默隐藏订阅链接/二维码；首次引导后跳过
  重复 `apt upgrade`/依赖安装；installer 解压加 `--no-same-owner` 并支持固定
  `EASYNET_TARBALL_SHA256`。
- **质量与性能**：版本号统一由 `VERSION` 驱动并加一致性检查；新增 bridge capability/三端 host
  契约测试；CI 增加 UI `nsh check/test`（固定 NSH 0.10.0 校验和）、Clippy `-D warnings`、
  Rust locked 测试、依赖审计与 gitleaks 历史扫描，GitHub Actions 固定 commit SHA；日志改为
  有界缓冲与批量刷新、减少重复解析；启动不再自动拉取账单和备份；Android bridge 改用有界线程池；
  QR 渲染缓存几何数据；原生日志轮转限长。

### 服务端与发布验收修复
- Protocol 模块部署脚本在 `EASYNET_SUBSCRIPTION_QUIET=true` 时隐藏客户端配置、密钥与二维码，
  部署日志不再泄漏订阅链接或节点凭据；部署工具会写入远端 `VERSION` 供 `easynet version` 显示。
- 依赖审计：`ssh-key` 升级到 0.7.1（`ed25519-dalek` 3 / `curve25519-dalek` 5.1），清除
  RustSec `rsa` / `crypto-bigint` / `curve25519-dalek` 告警；iOS 脚本适配 macOS Bash 3.2
  空数组在 `set -u` 下的展开。
- 修复 `app/ios/release-ios.sh --export` 在 build-release 目录不存在时失败的问题；新增 Debug 构建
  订阅导入/连接/删除自动化冒烟入口与文档（Release 字符串断言扩展覆盖新钩子）。
- 测试 VPS（`compat`）完成新版部署、SSH 自动加固、UFW 默认策略、订阅 0640 权限、静默日志、
  备份恢复与 `audit_runtime.sh`（39 通过 / 0 失败）验收；iOS/Android 真机完成 Keychain/Keystore
  初始化与旧明文迁移、服务器连接、订阅导入/刷新/导出/连接/删除验证。

### 变更
- **通用客户端（Phase 2：第三方订阅导入与连接，iOS 优先）**：
  - 支持订阅 URL 与 iOS 二维码扫描导入 sing-box JSON、Clash YAML 子集、URI/Base64 URI；
    仅支持订阅链接/二维码导入导出，不做文本/文件导入导出。
  - 协议安全筛选：VLESS+Reality（非 XHTTP）、Hysteria2 推荐；Shadowsocks 2022 支持但强风险提示；
    XHTTP/AWG 标注当前引擎不支持；VMess/Trojan/TUIC 等不支持；旧 SS cipher/无 TLS 拒绝。
  - 导入的 sing-box 配置执行安全白名单内的 inbound / route / dns 子集（剥离 experimental、
    远程 rule_set 等危险字段）；仅做平台 TUN 最小适配与节点直连绕过，本地代理入站限制回环地址。
  - 新增 profiles.* bridge（list/import/refresh/select_node/delete/export）与 vpn.prepare
    imported profile 支持；连接页新增「导入的配置 / 订阅」区域：节点选择、风险提示、跳过原因、
    手动刷新、连接/断开、订阅链接/二维码导出与本地删除。
  - iOS/Android/macOS 全部支持二维码扫描订阅链接：iOS 使用 AVFoundation，Android 使用
    平台 Camera API + ZXing core 3.5.3（校验和固定，无 Google Play Services 依赖），
    macOS 使用打包的 `easynet-qr-scan`（Swift AVFoundation/CoreImage，支持图片解码测试）；
    Android/macOS 均补上相机权限说明与取消/错误路径。
  - UI 走查修复：创建 VPS 尚未部署时不再提前显示红色“服务器连接异常？销毁并重新创建”；临时域名
    改为纵向展示避免换行；域名入口文案缩短；服务器详情标题单行自适应；订阅链接副标题与导入说明收紧。
  - 自定义域名简化：选中或填写根域名后，自定义字段只接受子域名前缀（如 `edge`），完整域名为
    `子域名.根域名` 自动拼接；粘贴完整域名自动剥离根域名后缀；非法子域名显示错误并阻止部署。
  - 支持 Shadowrocket 导出的 `sub://` 订阅链接：本地 Base64 解码为真实 `http/https` 订阅 URL 后再拉取，
    URL 输入与二维码扫描均支持；解码失败给出明确错误。
  - 订阅输入框优化：导入成功（含二维码扫描）与删除本地订阅后自动清空订阅链接输入框；输入框增加
    一键清空按钮，非空时显示。
  - 订阅链接隐私：自有服务器与已导入订阅的链接均不再在界面展示具体 URL 文本，仅保留复制到剪贴板
    按钮与二维码展示，复制内容仍为完整订阅链接。
  - 二维码显示优化：由等宽字符半块渲染改为真实像素网格（白底深色模块、自适应单元格尺寸、
    圆角卡片与阴影），边缘更清晰，减少扫描识别不稳。
  - 复制链接按钮反馈内联：复制自有服务器或导入订阅的链接后，按钮原地变为「已复制」并高亮约 1.8 秒，
    不再把成功提示放在版块底部状态条；失败仍保留原地错误提示。
  - 服务器页版块重组：按使用频率与优先级排列为 服务器列表 → 当前服务器概览（仅连接/前往连接页）→
    域名与解析 → 订阅链接与二维码 → 部署与更新 → 连接与检查 → 日志 → 备份/恢复 → 移除服务器；
    部署与移除改为独立折叠区，危险操作固定最底部，切换服务器时自动收起。
  - 设置页版块重排：按使用优先级调整为 云服务商账户 → 域名解析服务 → 费用与账单 → SSH 密钥 →
    关于 EasyNet，SSH 密钥从页首移至低频维护区。
  - 危险操作二次确认强化：移除服务器、删除订阅、退出云账户、销毁实例、断开 DNS、恢复备份、
    重建服务器等改为醒目红色警告面板，包含风险说明、确认按钮与取消按钮；取消即可解除待确认状态。
  - 二次确认全量补齐：SSH 密钥移除与回退临时域名（会清理旧域名 DNS 记录并重新部署）新增同样的
    红色确认面板；创建付费实例保留现有“先确认价格再点确认创建”的流程，不叠加第三层确认。
  - 修复服务器页「订阅链接与二维码」报错：订阅链接改为直接调用服务端现有 `subscription.sh`
    辅助函数输出 JSON，兼容旧部署；iOS/Android 更新时会同步刷新内置 server 脚本，后续部署生效。
    未部署服务器时给出明确提示。
  - Cloudflare OAuth 请求 `zone.read dns.read dns.write offline_access`（需在 Cloudflare OAuth Client
    启用 `refresh_token` grant type，Cloudflare 会自动允许 `offline_access`；若未启用会报 `invalid_scope`）；
    token 响应包含 refresh_token 时自动保存并在到期前刷新。
  - 修复「自动配置域名并部署」失败反馈不可见：错误/进度从卡片顶部移到域名操作按钮附近，并补充
    Cloudflare OAuth 过期提示；同步修复云服务商创建/销毁/退出、DNS 登录/断开、备份恢复、
    订阅链接复制、已导入配置操作等按钮的错误与确认反馈位置，避免在长卡片中滚到顶部才看到结果。
- **通用客户端（Phase 1：自有服务器订阅链接/二维码）**：
  - 服务端 `show_subscription.sh --json` 新增只读机器可读订阅链接输出（URI / Clash / sing-box），
    不改变现有文本与二维码输出。
  - 核心新增 `profiles` 存储骨架（`<state>/subscriptions/`、0700/0600 原子写入、索引/URL 脱敏）
    和纯 Rust 二维码矩阵生成；新增 `subscription.server_links` bridge 方法（移动桥/ macOS host）。
  - iOS/macOS/Android 宿主新增 `clipboard.write`、`subscription.server_links` 注册；共享 UI 服务器
    详情新增「订阅链接与二维码」折叠区，自动加载三种链接，支持复制、显示/隐藏二维码与安全提示。
- **Cloudflare OAuth 登录流程修复（iOS）**：
  - 首次通过 OAuth Client 登录时，如果 Cloudflare 登录成功后落到 Dashboard 而不是继续授权页面，
    应用内登录页（`WKWebView`）会自动重新加载原授权地址并在同一次弹层中完成授权（最多重试 2 次），
    不再需要退出页面后再次点击「通过Cloudflare登录」；授权回调直接在 WebView 内拦截，成功后自动关闭，
    取消或网络失败仍按原逻辑回退 API Token。
- **新手快速搭建向导（v0.9 Beta，iOS 优先）**：
  - 核心新增本机 Ed25519 SSH 密钥生成（`ssh.generate_key`）和无需 `.env` 文件路径的快速部署
    （`deploy.quick`，默认 `balanced`，域名校验）；Vultr BYOC 创建自动使用应用本机生成的公钥。
  - 共享 UI 默认界面改为简洁的新手流程：Vultr 一键创建（查询推荐套餐并确认价格）→ 展示
    服务器 IP 与域名 A 记录引导 → 部署并自动连接；SSH 私钥、域名/主机、高级部署参数等
    收纳到“高级”视图，原有服务器/云厂商/DNS/成本/备份/日志能力完整保留。
  - 顶部耗时操作显示用户可读的执行状态；首次引导会提示 iOS 无线数据/VPN 权限确认。
  - 体验补充：首次查询套餐前先保存 Vultr API Key（修复新用户首次查询失败）；创建失败重试复用
    同一服务器 ID，避免重复创建付费实例；应用重启后自动恢复未完成的“配置域名并连接”步骤；
    部署失败给出中文可操作提示并可重试，部署成功但连接失败时可单独重试连接；部署前自动确认
    主机指纹；严格校验 FQDN 域名；顶部连接/断开/刷新/状态文案中文化。
  - 真实验收（iOS 模拟器 + Vultr 单台临时测试实例）：应用内生成 SSH 密钥 → `cloud.create`
    自动使用应用公钥（backups disabled，最低配套餐）→ Cloudflare MCP（免费 DNS 功能）确认
    DNS-only A 记录 → `deploy.quick`（balanced）成功并拉取 profile → `vpn.prepare` 生成配置；
    测试窗口约 3 分钟后通过应用 `cloud.destroy` 销毁实例并移除 inventory，确认生产实例未受影响，
    删除测试 DNS 记录并清理本地测试 Key/测试 App。
  - 首次联网若被 iOS 无线数据权限拦截，向导会给出中文网络权限提示并可重试；macOS host 同步
    注册 `ssh.generate_key`/`deploy.quick` 并清理生成公钥。
  - 新手首页明确“保存 Key 并查询套餐”按钮与已填写提示，API Key 默认隐藏输入；键盘“完成”
    可直接触发查询，步骤状态随 Key/价格状态更新，避免小屏键盘遮挡时误以为无响应。
  - 长耗时操作（创建/部署/自动 DNS）显示当前阶段与已等待秒数，避免盲目等待；主按钮背景
    样式修复（之前主按钮白底白字不可见）。
  - 创建服务器后提供 Cloudflare 免费 DNS 自动解析：填写根域名与 Zone:Read + DNS:Edit Token
    即自动添加/更新 A 记录（DNS-only、清理 AAAA）、等待解析后自动部署并连接；仍保留手动
    解析入口。仅使用 Cloudflare 免费 DNS 功能，不开启任何付费功能。
  - 支持无域名用户：在域名步骤可直接使用基于服务器 IP 生成的免费临时域名
    （`<ip-点号转横线>.sslip.io`），自动解析、自动签发 HTTPS 证书并部署连接；临时域名入口
    默认展示，自己的域名（Cloudflare 自动解析/手动解析）收纳在可展开区域；完成后提示长期
    使用建议绑定自己的域名。
  - 修复 Vultr SSH 公钥复用缺陷：同名但内容不同的旧公钥不再被错误复用，改为按内容匹配并在
    同名冲突时创建带指纹后缀的新密钥；应用销毁受管实例时同步移除本地服务器记录；向导在
    SSH 认证失败时给出明确提示，并提供两段确认的“销毁并重新创建”恢复入口。
  - 修复 Vultr 复用旧 IP 时 SSH 主机密钥冲突：创建新受管实例时替换该地址的旧主机密钥；
    销毁受管实例时清理本地 known_hosts 与服务器记录；向导部署仅对受管云实例允许替换已变化
    的主机密钥（非受管服务器仍严格拒绝），避免销毁重建后因旧指纹卡住。
  - 修复高级设置页面横向滚动：根视图/滚动内容/卡片宽度约束为 100%，Row 标签与长值可收缩
    换行，输入框与按钮限制最大宽度，日志内容宽度约束，长按钮文案缩短。
  - 应用体积优化：Release 开启部署后处理/剥离符号（主程序 92M→64M，VPN 扩展在裁剪 Libbox
    前 77M→64M），移除未使用的 `nsh/bundle.js.map`；Libbox 改用 EasyNet 实际所需的最小
    sing-box tags，去掉 Tailscale/OpenVPN/OpenConnect/USBIP/NaiveProxy/Clash API 等未用功能，
    iOS 扩展与整体包体进一步缩小，CI 使用新的 Libbox 缓存键重建。
  - 开发热重载：iOS 宿主通过 `NshAppView.connectDevServer` 支持 `--easynet-dev-server`，
    新增 `app/ios/dev-hot.sh`（`nsh dev --server-only` + 手机连接局域网 dev server），
    仅修改 `app/ui/*.tsx` 时无需重新构建/安装 Rust 与 Swift 即可热更新。
  - 品牌资产落地：合并 main 的 EasyNet 新 logo；更新 iOS AppIcon（1024 不透明 RGB）、
    Android 各密度 launcher 图标、macOS 圆角 icns；新增文档用圆角浅色/深色 logo 与圆角
    应用图标预览；README、品牌资产说明和 App Store 上架资料同步引用。
  - Cloudflare OAuth（iOS 优先，免费 DNS 权限）：核心新增 OAuth Authorization Code + PKCE
    换取 token、refresh token 保存与自动刷新、读取全部 Zone 并保存到本机；iOS 新增
    `CloudflareOAuth.swift`，使用 `ASWebAuthenticationSession` + 本机 `127.0.0.1:52731`
    loopback 回调（不依赖 GitHub Pages 或外部回调页），校验 state、过期超时与取消；
    向导自有域名与高级 DNS 区域新增“通过 Cloudflare 登录（免费 DNS）”，保留 API Token 兜底；
    Android/macOS 暂隐藏该入口。仅使用 `zone.read` / `dns.read` / `dns.write` 免费权限。
  - Cloudflare OAuth 交互修正：系统登录页打开期间不再自动超时（由用户关闭页面取消），
    避免先连接 VPN 后正常登录/2FA 过程中被踢出；登录失败或取消后自动展开 API Token 输入，
    提示当前网络可能无法访问 dash.cloudflare.com，可改用 API Token 或手动解析。
  - 首页 UI 精简：移除 iOS 宿主顶部调试标题/NSH bridge 状态栏；简单首页只保留“高级”入口，
    连接/断开与刷新收纳到高级视图；首页就绪卡片显示服务器地址、连接状态和主操作按钮，
    隐藏原始 Packet Tunnel 英文调试信息，已连接/未连接状态文案更直接。
  - 三标签导航落地：用底部「连接 / 服务器 / 设置」标签替代单页“高级”切换；连接页保留
    新手向导、进度、就绪/已连接状态与连接主操作；服务器页集中服务器列表、Vultr 创建入口、
    主机信任/配置/部署/日志/备份；设置页集中 SSH 凭据、Vultr/Cloudflare 账户、成本与关于。
  - 多服务器列表：连接页在存在多台服务器时提供当前服务器切换；服务器页列出全部服务器并
    可选择当前服务器；连接/断开只作用于当前选择；新增「使用 Vultr 创建新服务器」入口。
  - 中英双语首版：界面文案跟随系统语言（zh-Hans / English）自动切换，不支持应用内切换；
    iOS/Android/macOS 宿主向共享 UI 传入系统 locale，iOS Info.plist 声明 zh-Hans/en 本地化；
    主要向导、三标签页、设置与错误提示完成英文文案，核心常用返回消息增加英文映射。
  - iOS UI 细节打磨：顶部与服务器卡片增加状态徽标（已连接/连接失败/已就绪/待配置/当前使用），
    长 ID/地址/域名中间省略并限制换行，服务器空列表/日志空/备份空状态更明确；按钮与输入框
    触控高度提升到 44pt，底部标签增加选中底色；创建域名与部署后步骤增加 VPN/无线数据权限引导，
    连接失败显示可行动原因提示。
  - 持久化访问域名：部署成功后在本机私有文件 `access-domains.json`（mode 600）记录每台服务器
    的访问域名；重启 App 后连接首页、服务器列表与服务器详情仍显示访问域名；移除/销毁服务器时
    同步清理；不修改 metadata v1 与现有清单格式。
  - 域名默认值与防扫描：Cloudflare 自有域名向导默认子域名从 `vpn.<zone>` 改为中性的
    `edge.<zone>`，域名输入框增加“避免 vpn/proxy 等敏感关键词”的提示；相关占位符、错误示例与
    测试样例同步更新。Cloudflare OAuth 域名验证 TXT 记录内容改为带引号格式，DNS 实际 TXT 值不变。
  - 修复连接成功后顶部仍显示原始 `Packet Tunnel disconnected` 的问题：连接流程不再把系统
    即时状态 detail 当作提示文案，改为“正在启动 VPN 隧道…”；收到连接成功事件后自动更新为
    “已连接到 …”并清除旧状态，同时修复部署后自动连接在异步事件完成时未切换到已连接状态。
  - 连续 UI 打磨：服务器页与设置页剩余技术标签补齐中文/English 本地化；服务器详情按“概览/
    探测与检查/部署与配置/危险操作”分组，移除服务器改为仅本机两步确认并明确不影响远端实例；
    连接中显示“正在连接…”并禁用重复点击，错误状态显示“重试连接”；首次引导增加欢迎说明卡。
  - 服务器页精简：服务器列表卡片压缩为两行（域名/地址）；“手动添加已有 VPS”默认折叠；
    服务器详情拆为概览、可折叠的“连接与诊断/部署与配置/移除服务器/日志与输出”，默认只展示
    摘要与说明，技术操作按需展开；备份/恢复保持直达。
  - 修复服务器页未显示访问域名：对已部署但未写入 `access-domains.json` 的旧服务器，从本机
    `singbox` 客户端配置中恢复真实服务器域名并持久化；拉取 profile 时同时从远端 `.env` 记录
    `EASYNET_DOMAIN`；移除 `refreshDns` 在启动时误填全局默认域名导致连接页显示错误域名的副作用。
  - 修复按钮/徽标状态颜色不及时更新：NSH 组件只运行一次，`PrimaryButton`/`Badge` 之前把
    `tone` 计算成普通局部变量，连接/断开/错误状态变化后颜色要切换 Tab 重建才刷新；改为在
    绑定表达式中读取 prop 的样式函数，连接成功、断开、重试、profile 选择等状态颜色即时更新，
    并新增按钮背景色变化的回归测试。
  - Apple 原生化逐页打磨：采用 16pt 卡片圆角、12pt 按钮/输入圆角、13–14pt 正文与 16pt 分组标题；
    连接页去重状态行；首次引导增加分组价格卡/临时域名卡；服务器与设置页统一使用可展开行
    （状态摘要、默认折叠、52pt 触控高度、disclosure 语义）；设置页 Cloud/DNS/成本折叠展示；
    详见 `docs/design/ux-ui/README.md` 第 10 节（含 HIG 核验日期与证据边界）。
  - 逐 Tab 审查与收口：折叠行增加分隔线，折叠/切换服务器时清除危险确认与临时 pending，
    账户/成本摘要与引导说明压缩为短句，关于移至设置底部；新增折叠/展开/切换服务器回归测试，
    审查矩阵见 `docs/design/ux-ui/README.md` 第 11 节。
  - 终端日志渲染：日志与状态输出在 UI 端解析终端控制序列，按 monospace 终端样式渲染：
    剥离 CSI/OSC/其他控制字符，将 ANSI SGR 颜色/加粗映射为语义色，处理 CR 进度覆盖与退格，
    制表符转 4 空格，支持文本选择复制；服务状态查询自动展开日志区。
  - 终端日志整体适配：所有日志使用统一字号并支持整体缩放；触摸设备（iOS/Android）用日志区
    双指捏合快速缩放（0.5x–4x），仅桌面等不支持手势的设备显示 A− / A+ 字号按钮（5–22pt）；
    逐行保持原始换行与空白、不自动折行，可横纵滚动查看长行与二维码；日志含二维码时整份日志
    自动缩放到二维码可完整显示的统一字号；二维码独立黑底白字面板、行高压缩到字号本身并保留
    原始块字符明暗关系（与 qrencode UTF8 输出极性一致），避免半块行间空隙与反色影响扫码。
  - 成本记录改为服务商真实账单：设置页移除手工成本新增/删除表单，改为从 Vultr Billing API
    实时同步账户余额、待结算费用、当前待结算明细与最近账单记录（provider billing.fetch），
    展开成本区/保存 API Key/顶部刷新/手动“同步账单”时更新；旧 `cost.*` 仅保留兼容 CLI。
  - 自动化配置收口：备份自动使用当前服务器与最新归档，移除备份来源/归档输入；服务器切换或
    刷新时自动加载备份列表；DNS 自动解析 Cloudflare Zone ID，并按当前服务器自动填入域名、IPv4
    与主机名；云厂商页默认引导“在连接页一键创建”，手动 BYOC 参数折叠到“高级”；SSH 凭据支持
    一键生成密钥并显示可复制公钥。
  - 降低理解门槛与卡点：设置页改为“SSH 密钥 / Vultr 云账户 / 域名解析 / 费用与账单”；
    手动粘贴私钥折叠为“已有私钥？手动粘贴”，未配置时只需点“自动生成 SSH 密钥”；服务器摘要
    增加“连接 VPN / 开始配置 / 前往连接页”直达操作；手动添加默认只填名称与地址，端口/用户
    折叠到自定义；Vultr Key 提示补充权限选择 All APIs。
  - 视觉精修：nsh.json 增加亮/暗语义主题色（蓝色主操作、绿色成功、橙色警告、红色错误），
    主操作按钮改为蓝色高对比填充；连接主按钮 50pt、就绪卡片标题 19pt 加粗；状态徽标增加
    状态圆点；底部选中标签使用强调色浅底；进度卡右侧显示已等待时间徽标；日志警告使用橙色。
  - 多平台原生风格适配：iOS 保持 16pt 分组卡片与底部标签并加入选择触感反馈；Android 使用
    Material 3 风格更大圆角（卡片 20pt/控件 14pt）、卡片 elevation、按钮/可展开行/标签 ripple、
    56pt 底部导航与胶囊选中态；桌面（macOS/Windows/Linux/Web）改为顶部三段式标签导航、居中
    760pt 内容宽度、更紧凑的 36pt 控件与 8/12pt 圆角；继续使用系统字体与语义主题令牌。
  - 顶栏副标题统一：服务器/设置页不再显示 `ios-swift · tun` 之类宿主调试信息，所有标签页
    统一显示“本机 / This device”。
  - 顶栏精简：移除「刷新」按钮与冗余副标题，仅保留 EasyNet 标题 + 连接状态徽标；状态同步继续
    在启动/切换服务器/展开成本/保存 Key 时自动进行。
  - 账户/连接退出对称：Vultr 云账户提供「退出 Vultr 账户」（两步确认，仅移除本机 API Key，
    不删除云端实例）；Cloudflare 提供「断开 Cloudflare 连接」（两步确认，仅移除本机 DNS 配置，
    不删除 DNS 记录）；SSH 密钥按钮明确为「移除 SSH 密钥」；VPN 断开继续通过主操作直达。
  - SSH 密钥降噪：设置页改为默认折叠的「SSH 密钥（高级）」，副标题说明应用创建的服务器会
    自动生成；手动添加已有 VPS 时自动生成密钥并内联显示公钥，无需进入设置或手动粘贴；仅保留
    「已有私钥？手动粘贴」作为高级备用。
  - Vultr 受管实例卡片重排：独立卡片展示实例标签、服务器名、月费徽标、地区/套餐/IPv4 分区与
    管理/销毁操作；增加空状态提示；长文本省略，按钮间距与层级更清晰。
  - 套餐选择自动化：Vultr 高级入口改为「选择套餐创建实例」，打开自动加载并展示套餐卡片
    （vCPU/内存、硬盘/流量、月费/小时费、可用地区、推荐标记），点击套餐即选中并自动选择
    推荐地区；移除套餐 ID、地区、系统、名称、标签、SSH 公钥等手动输入，确认卡片只展示
    已选套餐/地区/系统/备份状态并提供带金额的创建按钮。
  - 域名解析选择化：Cloudflare 连接只展示 OAuth 登录 / 备用 API Token，不再要求输入根域名或
    Zone ID（API Token 自动拉取可用 zones）；已连接后通过卡片选择 zone、目标服务器和推荐主机名，
    IP 自动取服务器地址，手动主机名/IPv4 收纳到高级折叠；API Token 保存与断开连接对称。
  - 销毁实例自动清理 DNS：保存每台服务器访问域名（含向导 DNS 设置与实际部署域名）；销毁
    Vultr 实例时自动删除该域名下由应用创建的 A/AAAA 记录并清理本地域名映射，返回清理结果；
    对于实例已不存在或重置的路径同样清理；不触碰非对应域名及 GitHub Pages 元数据记录。
  - 费用与账单可读性：改为「本期待结算 / 账户余额」两张指标卡 + 上次付款卡；说明金额单位
    与来源；本期用量明细使用中文单位（小时/GB）与「用量 × 单价」格式；历史账单与付款分区展示
    并本地化类型（账单/付款/退款扣费），负数付款以绿色区分；空状态补充新实例延迟说明。
  - 长列表折叠：服务器列表、Vultr 套餐、受管实例、备份、账单明细/历史、DNS 区域/目标服务器
    默认只显示前 3–4 项，提供「显示全部（N）/ 收起」切换；连接页多服务器切换改为横向滑动卡片，
    避免整页被大量列表撑高。
  - 加载反馈（Apple HIG）：PrimaryButton 支持 busy 状态，执行耗时操作时按钮内显示旋转加载
    指示器并保持可读对比，不再仅置灰；按钮带 busy 无障碍语义与禁用防重复；所有异步按钮接入
    对应操作 key（向导创建/部署/域名、服务器添加/探测/信任/检查/配置/部署/状态/日志、备份、
    SSH、Vultr 套餐/创建/销毁/退出、Cloudflare 连接/DNS/退出、账单同步等）；顶栏继续显示
    正在执行的动作，长操作保留阶段与 elapsed 进度卡；补齐 busyText 动作名称。
  - 小屏表单布局：窗口宽度小于 480pt 时，所有输入框、输入框+按钮、端口/用户等表单行自动
    改为单列全宽（Field 宽度 100%、不再横向挤压）；覆盖手动添加 VPS、端口/用户、部署路径、
    日志服务、Vultr API Key、DNS 手动主机名/IPv4；宽屏保持多列。
  - 沉浸式全屏布局（Apple HIG / iOS 26 Liquid Glass）：
    - 移动端根视图不再预留安全区和常驻上下栏高度，Scroll 占满整个视口，内容可滚动到状态栏、
      底部指示条下方；
    - 竖屏移除常驻顶部栏：标题/状态徽标移入滚动内容，随页面滚走；底部改为悬浮玻璃胶囊 Tab Bar
      （Liquid Glass `glassEffect` + 模糊回退，`pointerEvents: box-none`，仅胶囊拦截点击），
      内容底部自动留出安全间距；
    - 横屏（高度 < 540pt）改为紧凑玻璃顶栏，合并标题、状态与分段 Tab，移除底部栏，内容顶部
      仅预留 62pt 胶囊高度；大幅增加横屏与小屏可用高度；
    - 桌面端保留固定顶栏与分段 Tab；新增沉浸式视口/横屏布局测试。
  - 多尺寸/方向响应式审计（2026-12-19，见 `docs/design/ux-ui/responsive-audit.md`）：
    - 全平台内容最大宽度 760pt 居中，修正平板卡片被拉宽到 730–954pt 的问题；
    - 宽度 ≥ 700pt 的平板改用顶部玻璃胶囊栏（标题/状态/Tabs），不再使用手机底部悬浮栏；
    - 费用汇总两张指标卡在小屏（< 480pt）改为单列全宽；
    - DNS 区域/目标/主机名可选芯片与横屏顶栏 Tab 统一为 ≥ 44pt 触控高度；
    - 横屏顶栏胶囊高度与内容顶部留白同步收紧，8 个视口 × 中英文页面无非预期横向溢出。
  - 横屏顶栏右侧 Tabs 修复：容器改用 flexGrow + flexBasis 0 + maxWidth 440 + marginLeft auto，
    避免在自动宽度行内每个 Tab 被压缩到 16pt 并换行；重新分配后每个 Tab 约 145pt，文字单行完整显示。
  - Tab 条拖动切换（原生控件交互）：Tabs 容器使用 `PanResponder`，按下 Tab 后横向拖动跨过相邻
    Tab 即实时切换选中项并触发选择震动，高亮跟随手指，首尾边界夹紧；轻点 Tab 仍正常切换，
    拖动结束不会误触发原项点击；页面内容区域不再拦截横向手势，纵向滚动与横向子滚动不受影响。
  - 液态玻璃 Tab 栏：顶部/底部胶囊使用 iOS 26+ `glassEffect: "regular interactive"`（旧系统
    blurred material 回退），移除高不透明度底色并增加玻璃高光渐变、内高光描边与阴影，内容滚过时
    可见透底模糊与高光；面板仍保持可读对比。
  - 验证：`nsh check`/`nsh test`（5 个测试）、Rust core workspace 与 macOS host `cargo check`、
    iOS 真机目标与模拟器构建、Bats 移动发布/identifier guard 通过。

  - 各页面版块标题图标：新增 Lucide 开源 SVG 图标资源（rocket / globe / shield-check /
    circle-check / activity / trash-2 / terminal / archive / key-round / cloud / layers /
    receipt / info / clock / plus / sliders-horizontal），`Section` 与 `DisclosureSection`
    支持可选 `icon` 并在标题左侧以语义色（primary / danger / muted）矢量显示；覆盖连接页状态与向导、
    服务器列表/详情/诊断/部署/移除/日志/备份、设置页 SSH/Vultr/套餐/DNS/手动 IP/账单/关于及
    DNS 目标服务器卡片标题。
  - 日志默认字号调整为 10pt（最小 5pt）；桌面 A−/A+ 仍可在 5–22 范围内调整，移动端保留双指缩放；
    含二维码日志仍按二维码宽度自动适配（不超过默认字号）。
  - 添加服务器版块置顶：服务器页将「添加服务器」移到服务器列表卡片上方，空状态文案同步引导；
    新增布局断言确认添加入口位于服务器列表之上。
  - 合并服务器添加入口：服务器页移除列表卡片中的单独创建按钮与独立手动添加块，统一为「添加服务器」
    折叠区（默认展开，`add-server-toggle`），内含「通过云服务商创建（使用 Vultr 创建新服务器）」与
    嵌套「我已有 VPS（手动添加）」表单，添加方式集中在一处。
  - 备份与恢复可折叠：服务器页「备份 / 恢复」由常驻卡片改为 `DisclosureSection`（默认收起，
    `backups-toggle`），副标题显示当前服务器；切换服务器时自动收起，避免多服务器页面过长。
  - 耗时操作进度内联到所在卡片：移除页面顶部全局进度卡片，新增可复用 `ProgressCard`，在 DNS 更新/回退
    的 `dns-target-card`（`dns-progress`）、服务器重新部署（`deploy-progress`）、向导创建/部署
    （`wizard-create-progress`/`wizard-progress`）、Vultr 创建实例（`cloud-create-progress`）内联显示
    阶段、等待秒数和提醒；DNS 测试断言进度指示器位于目标卡片内部且完成后消失。
  - 信任密钥按钮按需显示：仅当探测结果为未信任主机指纹时，探测按钮与「信任密钥」并排等宽显示；
    已信任、指纹变化或尚未探测时仅显示全宽「探测主机密钥」，不再展示不可用按钮；新增布局断言。
  - 连接与检查按钮布局优化：5 个纵向按钮改为两列等宽网格布局（探测/信任一行、预检查/获取配置一行、
    服务状态占满整行），避免长堆叠，保持按钮等宽对称与 44pt 触控高度；新增按钮行对齐/宽度断言。
  - 操作按钮布局对称化：`PrimaryButton` 默认占满可用宽度（100%），不再按内容宽度左对齐留白；
    多按钮操作行（服务器连接、DNS 准备/确认、连接与检查、备份创建/加载/恢复、云受管实例操作、
    云刷新/退出、实例管理/销毁等）改为纵向全宽堆叠；仅日志字号 A−/A+、套餐刷新、账单刷新等
    行内辅助操作保留 `compact` 紧凑样式；新增按钮宽度与纵向对齐断言。
  - 修复底部 Select Sheet 选项文字略偏上：行样式改为 `flex min-h-12 items-center`，移除上下
    padding，文本使用 15pt / 20pt 行高，在 48pt 行内垂直居中。
  - 账户选择项去重命名：新增 `accountOptionTitle`，默认账户显示为「Vultr · 默认 / Cloudflare · 默认」，
    已包含厂商名的账户标签（如 Vultr 2）不再重复拼接厂商；自定义标签才追加 `· 厂商`；
    云/DNS 账户选择器与触发器统一使用该显示名。
  - 多云账户 / 多 DNS 账户支持（相同或不同厂商）：
    - 云账户：新增 `cloud.accounts`；账户元数据与本机密钥按 `accounts/cloud/<id>/` 隔离（mode 700/600），
      兼容旧 `providers/vultr.key` 作为 legacy `vultr` 账户；`cloud.auth/logout/status/plans/managed/
      create/destroy/billing` 支持 `account`；`CloudMeta` 记录可选 `account_id`（保持 metadata v1 兼容）；
      设置页/向导支持云账户选择与「添加云账户」，切换账户清空旧套餐/实例上下文。
    - DNS 账户：DNS 配置按 `accounts/dns/<id>/` 隔离，兼容旧 `dns/cloudflare.json` 作为 legacy
      `cloudflare` 账户；`dns.status` 返回 `accounts` 列表与选中账户；`dns.auth/logout/set/records/
      oauth_exchange` 支持 `account` / `label`；新增/切换/断开账户，服务器绑定 DNS 账户记录到
      `accounts/server-dns.json`，`servers.list` 返回 `dns_account`，部署切域清理旧记录时使用绑定账户；
      iOS OAuth 登录透传 `account`/`label` 以支持添加多个 Cloudflare 账户。
    - 设置页云账户/DNS 账户选择器、添加账户表单、动态退出确认；服务器详情「域名与解析」显示
      解析账户选择；向导支持云账户/DNS 账户选择；中文/English 文案与测试覆盖多账户切换与作用域。
    - 宿主能力注册 `cloud.accounts`（iOS/Android/macOS/nsh.json），新增 Rust 多账户存储/切换/退出
      测试与前端多账户 UI 测试。
  - 多供应商/多解析服务/多服务器信息架构第一阶段：
    - 设置页重组为「服务账户」分组：云服务商账户（显示服务商 Vultr、API Key 状态）、
      域名解析服务（显示服务商 Cloudflare、已授权区域，仅保留账户/断开操作），服务器绑定域名操作移入
      服务器详情；
    - 服务器详情组新增「域名与解析」版块（区域/主机名选择、准备与确认更新、回退临时域名、手动 IPv4），
      未连接 DNS 时提供前往设置入口；
    - 服务器 `/servers.list` 返回 `provider`（由本机云实例元数据推导，手动服务器为 manual），
      服务器列表/详情与连接就绪卡片显示服务商徽标/字段，便于多实例归属识别。
  - 服务器页多实例上下文归组：新增 `server-detail-group` 容器包裹当前服务器详情卡片（prominent 头部）、
    连接与检查、部署与更新、移除、日志、备份 / 恢复；日志/备份不再在无当前服务器时渲染；日志副标题
    显示「服务器 <id>」；切换服务器时清空日志、诊断/部署/日志/备份 notice 与展开/确认状态，避免多台
    服务器之间上下文串台。
  - 部署与更新操作归属当前服务器卡片：移除独立「部署服务器」版块与 `deploy-toggle`/`deployOpen`；
    在「服务器 <名称>」详情卡片内增加「部署与更新」区域（rocket 图标、内联反馈、生效域名提示、
    「重新部署 <id>」按钮），与移除操作同为当前服务器专属操作。
  - 移除服务器操作归属当前服务器卡片：移除独立「移除服务器」版块与 `remove-toggle`；危险操作移入
    「服务器 <名称>」详情卡片底部，按钮文案明确带服务器名「移除 <id>（仅本机）」/「确认移除 <id>（仅本机）」，
    并说明不影响远端服务器、VPS 实例与 DNS 记录，避免用户不清楚操作对象。
  - 日志自动加载：打开日志版块或切换日志类型时自动调用 `logsServer`，移除「加载日志」手动按钮；
    加载中显示版块内 spinner 与「正在加载日志…」，清空旧日志避免串内容；切换类型立即自动刷新。
  - Select 底部 Sheet / 弹层手感优化：所有选择器统一 15pt 字号、48pt 行高、圆角高亮行、4pt 间距、
    半透明遮罩、圆角卡片弹层与阴影；触发器 46pt 高、圆角并带按下态；区域 Select 搜索框样式统一。
  - 使用原生下拉选择器 `Select` 替代堆叠按钮/卡片：日志类型、向导 Cloudflare 根域名、DNS Cloudflare 区域、
    目标服务器与主机名改为 `nsh/base` 的 `Select`（移动端底部原生 sheet、桌面/平板 popover，区域支持搜索，
    触发器 44pt + chevron 图标）；DNS 主机名触发器保留当前生效/已选择/推荐徽标；移除
    `dnsZonesExpanded` / `dnsTargetsExpanded` 与对应折叠按钮；新增 chevron-down SVG 图标。
  - 选择优先于输入：日志版块的服务名文本框改为「选择日志类型」芯片（部署日志 / Xray / Hysteria2 /
    Shadowsocks / AmneziaWG / Nginx / fail2ban，44pt 触控高度，当前项 2px 主色边框）；向导中已配置
    Cloudflare 时根域名改为区域芯片选择（不再显示文本框）；服务器域名默认自动生成 `edge.<根域名>`，
    仅在用户点击「自定义子域名」后显示编辑框；凭证类（Vultr Key / Cloudflare Token）、服务器地址/名称
    与手动 DNS 主机名/IPv4 保留必要输入。新增日志类型选择回归测试。
  - 移除 `StatusBlock` 最后一处顶部小字：连接 VPN 过程中不再在页头闪现「正在执行：连接 VPN…」，
    连接进度只在连接卡片内联反馈；VPN 错误由连接卡片与状态徽标呈现；长操作进度仍保留卡片内进度区域。
  - 全局顶部状态字段清理完成：
    - 移除全局 `message` / `error` 信号及 `StatusBlock` 中 message/error 渲染；
    - 移除移动端固定顶部进度浮层 `top-status-banner` 与关闭按钮；
    - `run()` 错误按动作路由到版块内联 notice；新增连接/向导 `connect-feedback`、服务器
      `server-feedback`、部署 `deploy-feedback`、日志 `logs-feedback`、备份 `backup-feedback`、
      SSH `ssh-feedback`、Vultr 账户 `cloud-account-feedback` 等内联反馈；
    - 更新 `docs/design/ux-ui/top-status-audit.md` 记录各版块 notice 与剩余 `busy`/`vpn` 全局状态。
  - 连接与检查版块内联反馈：探测主机密钥 / 信任密钥 / 预检查 / 获取配置 / 服务状态的结果与错误
    改为写入版块内 `diagnostics-feedback`，不再写顶部 message/error；`run()` 新增可选 `onError`
    回调支持局部错误；日志加载不再写顶部 "logs loaded"；新增 `docs/design/ux-ui/top-status-audit.md`
    审计顶部状态字段剩余使用位置与后续清理建议。
  - 部署服务器面板精简：移除普通用户无需感知的客户端策略（compat/balanced/strict）、`.env` 文件路径、
    源码目录输入；面板仅显示当前生效域名与「重新部署服务器」按钮，一键使用当前域名 + balanced 策略调用
    `deploy.quick`；缺少生效域名时禁用按钮并提示先配置域名；CLI 仍保留 `deploy.start` 自定义部署能力。
  - Tab 图标：连接 / 服务器 / 设置分别加入 Lucide 开源 SVG 图标（power / server / settings，ISC 许可，
    见 `app/ui/icons/LICENSE.md`），通过 NSH `<Image>` 导入 SVG 资源并使用语义色 `tintColor` 随选中状态
    着色（primary / muted-foreground），全平台统一矢量渲染；桌面端横排图标+文字，移动端竖排图标+文字，
    保持 44pt 触控高度与胶囊布局。
  - SSH 密钥简化：移除手动粘贴私钥 / 编辑公钥入口（`ssh-manual-toggle`、`ssh-key`、`ssh-import`），
    仅保留自动生成 Ed25519 密钥、公钥展示与移除重置；设置项标题简化为「SSH 密钥」。
  - 费用与账单用量明细可读性：不再中部省略描述；用量项完整换行显示描述，明细以
    `数量 单位 × 单价/单位 · 日期范围 · 产品` 呈现，清晰对应用量与金额；历史账单描述同样完整换行。
  - 上下文状态清理与 Vultr 反馈内联：切换 Tab（点击或 Tab 条拖动）时清空上一页的临时消息、错误、
    DNS 状态条与云账户反馈，避免沉浸式布局下切换页面后顶部残留无上下文状态文字；Vultr 套餐加载/
    刷新结果改在「选择套餐创建实例」区域内就地显示（`cloud-feedback`），加载失败也在原处提示；
    受管实例刷新反馈显示在云账户操作区（`cloud-managed-feedback`）。新增切换 Tab 清除套餐反馈测试。
  - DNS 设置分组重组：`目标服务器与域名` 卡片集中放置目标服务器选择、服务器信息、当前生效域名、
    主机名选择、检查/确认更新、回退临时域名、手动主机名/IP 设置；Cloudflare 区域选择和断开
    Cloudflare 连接留在卡片外部，明确区分「Cloudflare 账户/区域」与「具体服务器操作」。
  - 生效域名标签强化：当前生效域名与「当前生效 / Active」绿色徽标放入「目标服务器」卡片内，
    不再在 DNS 区域顶部单独展示；主机名候选中当前生效项使用 2px success 边框与「当前生效」dot
    徽标，选中项使用「已选择」标签，不再只依赖弱高亮边框。
  - 临时域名幂等保护：当前生效域名已是 `<ip>.sslip.io` 时隐藏「回退到临时域名并部署」按钮，
    并在动作内部再次校验（若被调用则直接提示「当前已在使用临时域名，无需重复部署」），避免无意义重复部署。
  - 域名切换/回退自动清理旧 DNS 记录：`deploy.quick`/部署成功切换访问域名后，若旧访问域名与新域名不同
    且不是 `*.sslip.io` 临时域名，自动调用 Cloudflare 精确删除旧主机的 A/AAAA 记录；清理结果通过
    `dns_cleanup` 返回并显示在顶部状态条与 DNS 反馈中（失败仅提示不影响部署）；避免回退临时域名或切换
    自定义域名后 Cloudflare 记录累积。
  - 修复回退/重新部署时 SSH 握手失败（`Failed getting banner`）：
    - TUN 配置新增服务器地址/域名直连旁路规则（`inbound: tun-in → direct`），VPN 已连接时应用自身
      的 SSH/管理流量不再进入代理隧道造成握手循环；
    - 移动桥 SSH 建连对临时网络/握手错误自动重试 3 次（700ms/1400ms 退避）；前端将此类错误映射为
      可读中文提示；
    - 域名更新/回退部署新增顶部固定状态条（`top-status-banner`）：长时间部署显示旋转指示、当前
      阶段与已等待秒数，完成后显示成功/失败结果与关闭按钮，不再依赖滚动到页面顶部查看；
      DNS 区域内同时保留就地进度/结果反馈。
  - DNS 更新自动切域与临时域名回退：
    - 「确认更新 DNS」成功后等待短暂解析传播并自动调用 `deploy.quick` 用新域名重新部署，成功后
      更新当前生效域名与客户端配置；DNS-only 的 `dns.set` 不再提前覆盖访问域名；
    - 新域名部署失败（证书/解析/部署脚本失败）时在 DNS 区域就地显示原因，并提供「回退到临时域名并部署」；
      后续自定义域名不可用时也可随时手动回退；
    - 回退部署使用 `<ip>.sslip.io` 覆盖服务器 `.env` 中的单一 `EASYNET_DOMAIN`，VPS 只服务当前
      生效域名，不会让自定义域名与临时域名同时生效；Cloudflare A 记录保留以便切回；
    - DNS 区域新增「当前生效域名」显示；新增自动重新部署与失败回退测试。
  - 修复 DNS 主机名选项重复：`dnsHostOptions()` 统一大小写不敏感去重，区域默认 `edge.<zone>` 与已保存访问域名相同时只显示一个主机名卡片；新增去重回归断言。
  - Cloudflare A 记录创建/更新改为 `ttl: 1`（自动 TTL）并写入注释 `Managed by EasyNet`；已有记录若 IP
    相同但 TTL/注释非预期仍会 PATCH 修正，写入后同时校验 A 记录内容、DNS-only、自动 TTL 与注释。
    重新执行「确认更新 DNS」即可把旧记录从固定 TTL 升级为自动 TTL 并补上注释。
  - 修复设置页 DNS 操作按钮点击无反应：原因之一是悬浮玻璃 Tab 栏覆盖在内容上方，拦截了位于其下方的按钮点击；
    顶栏/底栏改为布局流内保留胶囊区域，Scroll 视口不再延伸到可点击胶囊下，同时保留玻璃外观与悬浮间距；
    DNS 区域新增就地反馈条（`dns-feedback`），「检查并准备更新」立即显示确认 host→IP 文案，
    「确认更新 DNS」成功/失败（含 OAuth 刷新失败、Cloudflare API 错误、缺失 IPv4）均在按钮上方可见；
    选择主机名/区域/目标或编辑手动字段时自动清除旧确认状态；缺少 IPv4 时显示明确提示。

### 文档
- 确认并说明 HTTP/3 / QUIC 代理能力：EasyNet 四个协议（Xray+Reality、Hysteria2、
  Shadowsocks 2022、AmneziaWG）均支持 UDP 转发，Clash/sing-box 订阅均启用 UDP 且无 QUIC
  拦截规则；新增 FAQ/故障排查说明「开代理后访问 cloudflare-quic.com 走 HTTP/2」的客户端侧原因，
  并澄清 Xray XHTTP 传输伪装（默认 `stream-one` 为 TCP HTTP/2）不等于转发目标 HTTP/3 流量。
- 新增回归测试校验服务端 Shadowsocks `tcp_and_udp`、Xray `freedom` 出站、Clash/sing-box
  渲染的 UDP 能力且不拦截 QUIC。

## [0.8.0] - 2026-12-18

### 新增
- **统一应用标识**：各端使用 `com.easynet.<platform>` 命名：macOS `com.easynet.app`、iOS `com.easynet.app`（VPN Extension `com.easynet.app.tunnel`）、Android `com.easynet.android`；共享 NSH UI id 统一为 `com.easynet.app`。iOS 原 bundle id 已停止使用（尚未在 App Store 发布），App Store Connect 需使用新 bundle id `com.easynet.app` 创建记录。
- **移动端正式发布准备（v0.8）**：
  - 修复 iOS/Android 宿主未注册 `cloud.*`/`cost.*`/`backup.*`/`dns.*` bridge 方法的问题，
    共享 UI 的运维入口现在可在手机端真实调用核心。
  - iOS 增加 App Store 图标（无 alpha 1024 图标）、`PrivacyInfo.xcprivacy`、版本变量与
    出口合规声明；新增 `app/ios/release-ios.sh`（archive/export/TestFlight upload）与
    `iOS release` workflow，支持 Apple Distribution 自动签名、IPA 导出和可选 TestFlight 上传。
  - Android 增加 launcher 图标；`build-android.sh --release --aab` 支持生成并校验签名的
    Android App Bundle（bundletool 1.18.3）供 Google Play 使用；`Android release` workflow
    同时产出 APK/AAB 并支持可选 Play internal track 上传。
  - 新增 `PRIVACY.md` 与 `docs/mobile-release.md`，记录商店前置条件、secrets 与发布检查清单。
  - 验收：iOS release CI（Xcode 27、Apple Distribution 证书、App Store profiles、解析出的 IPA/
    SHA-256 artifact）与 Android release CI（签名 APK+AAB artifact）均通过；iPhone SE3 真机完成
    完整运维流程（Vultr cloud.auth/plans/instances、Cloudflare dns.auth/records/set、成本增删、
    SSH 信任/profile 拉取、备份创建、真实 VPN 连接出口切换为测试 BYOC 并断开），Android 模拟器
    基于签名 AAB 生成的 universal APK 完成 cloud/cost/profile/backup 流程；测试后清理真机与应用
    本地数据。iOS App Store Connect 与 Google Play 实际账号/商店上架仍待用户创建账号后执行。
- 修复 `Core` CI 在 Ubuntu 上的 inventory 平台支持与 macOS ACL 测试条件化。
- 修复移动端云端/DNS 操作失败：`core` 的 HTTP 传输从外部 `curl` 子进程改为原生
  Rust HTTP（ureq + native-tls，Apple 用 Security framework，Android/Linux 用 vendored
  OpenSSL），无需系统 curl；Android 模拟器（由签名 AAB 生成的 universal APK）与 iOS
  模拟器均已通过 cloud.auth/plans/instances、cost.add/list/remove、SSH profile 拉取与
  backup.create/list 端到端流程，Cloudflare DNS mock 回归通过。

## [0.7.0] - 2026-12-18

### 变更
- **仓库结构整理与旧 Go 实现清理**：删除已完成迁移的 `controller/` Go v0.1 代码与
  `controller.yml` workflow；目录收敛为 `server/`（服务端 Bash 数据面，保留
  `scripts -> server` 兼容符号链接）、`core/`（Rust 管理核心 + CLI + 移动 bridge/FFI）、
  `app/`（共享 NSH UI + macOS/iOS/Android 宿主）、`tools/spikes/`（历史 spike/vendor
  辅助）；新增 Rust `Core` CI workflow；删除过期审计/方案文档并更新 README/AGENTS。
- **v0.7 共享 UI / Cloudflare DNS 起步**：
  - `core/mobile-bridge` 新增 `cloud.*`、`cost.*`、`backup.*`、`dns.*` JSON bridge；
    macOS host 通过共享 bridge 暴露这些方法，iOS/Android 自动复用。
  - `core::dns` 增加 Cloudflare DNS 自动化：token/zone 保存在本机 mode 600 配置，
    `dns auth/status/records/set` CLI 与 bridge；仅更新精确主机名 A 记录、保持
    DNS-only、清除同主机 AAAA，拒绝覆盖 CNAME/其他主机；`cloud create --dns-host`
    可在开机后自动指向新 IP。
  - 共享 `app/ui` 增加云厂商 API Key/套餐/受管实例创建/销毁、成本记录、备份创建/恢复与
    Cloudflare DNS 配置/更新入口（创建/销毁/DNS 更新均二次确认），更新 bridge 能力清单。
  - 验收：macOS 打包 `EasyNet.app` 启动渲染与资源/capabilities 校验通过；iPhone SE3
    真机运行新 bridge 方法（cloud/cost/dns/backup）冒烟通过；Android 模拟器新 UI 面板
    渲染与 `bridge.ready` 通过；Cloudflare DNS 真实 API 实测通过（精确主机 A 记录核查/
    无变化确认、无 AAAA、其他记录未改动，公共 DNS 与 HTTPS 200）。

## [0.6.0] - 2026-12-18

### 新增
- **BYOC 云厂商开机（Vultr 首个 provider，开发中）**：新增 `cloud` 模块与可扩展
  `Provider` trait / provider 注册表；实现 Vultr API v2 的只读查询（`cloud plans` /
  `regions` / `os` / `instances`）及带价格确认的开机命令 `cloud create`（默认关闭
  provider backups、要求显式确认、保存本地 0600 元数据）、安全销毁 `cloud destroy`
  （只允许删除由 EasyNet 创建并带本地元数据的实例，拒绝触碰已有/生产实例），并预留
  与 `cost add` / `backup restore --backup-server` 的联动。API Key 仅存本地
  `<state>/providers/vultr.key`（mode 600）或 `$EASYNET_VULTR_API_KEY`，不写入仓库。
- **BYOC Vultr 验收通过**：删除已备份的 旧测试 VPS 后，以 `vc2-1c-0.5gb` + `ewr`
  （$3.50/月，$0.005/小时，backups 关闭）创建 `byoc`（Debian 13，Vultr 512MB
  方案不支持 Ubuntu 24/26 的 1000MB 最低要求）；通过 `backup restore --backup-server test`
  把旧备份恢复到新 VPS，xray/hysteria2/shadowsocks/AmneziaWG/nginx/fail2ban 全部 active，
  订阅 HTTPS 200，真实代理出口为新 VPS 地址；production VPS 未触碰。修复 Debian 13 无
  `software-properties-common` 的 AmneziaWG PPA 安装（签名 keyring + focal PPA）及恢复后
  Shadowsocks 配置组权限（部署时重新应用 `root:nogroup 640`）。Cloudflare
  `test-world.example.com` A 记录已指向新 IP（无 AAAA，DNS-only，未改动其他记录）。

## [0.5.0] - 2026-12-17

### 新增
- **iOS 宿主应用（`app/ios/`，真机验收通过）**：Swift `NshAppView` 宿主 +
  `CoreBridge.swift`（调用 `easynet_call`/`easynet_free_string`）+ 共享 `app/ui` bundle +
  `VPNController`（真机走 `NETunnelProviderManager`，模拟器 mock）+ `VPNExtension`
  （Packet Tunnel + libbox，沿用已验证的 spike 实现）；应用沙箱复制 bundled `scripts`，
  状态目录 0700。`app/ios/build-ios.sh` 可构建 NSH bundle、Rust iOS 静态库 XCFramework、
  `EasyNet.app` 与 `VPNExtension`；Release 构建已通过自动签名、安装到 iPhone SE3
  （`com.easynet.app`），模拟器产物也构建成功。真机验收：iPhone SE3 上生产 app 加载 NSH UI（`bridge.ready from ios-swift`），导入
SSH 私钥、信任主机密钥、拉取 profile，通过 `NETunnelProviderManager` + Packet Tunnel +
libbox 建立连接，HTTPS 出口切换为测试 VPS 地址，断开后恢复 `disconnected`；本地
`--easynet-autotest` 驱动完整流程。
- **iOS 核心桥接（可行性已验证）**：抽取 Android JNI 中的 JSON bridge 到共享 crate
  `core/mobile-bridge`，新增 `core/ios-ffi`（`staticlib` + C ABI：
  `easynet_call` / `easynet_free_string` + `include/easynet_core_ios.h`）。Rust 核心
  （含 vendored OpenSSL/`ssh2` 与 bundled SQLite）已在 `aarch64-apple-ios` 与
  `aarch64-apple-ios-sim` 编译通过，导出静态库并完成 C ABI 单元测试；privatepath 为
  iOS 应用沙箱补充与 Android 相同的祖先目录豁免。Android release APK 在重构后重新构建、
  签名并在 Pico A8110 启动验证通过。下一步接入 Swift 宿主与 Network Extension。

## [0.4.0] - 2026-12-17

### 变更
- **客户端技术栈方向调整为 NSH + Rust 核心（开发中）**：Flutter + Go 方向由 NSH（TSX UI）+
  Rust 管理核心取代（ADR-006 修订、ADR-004 修订）；已完成 NSH 三端、Swift/Kotlin 宿主嵌入与
  macOS Rust 宿主 + sing-box helper（Unix socket IPC + root launchd helper，真实 TUN 出口流量已验证为测试 VPS）的 spike；Android（模拟器 + Pico A8110 真机）已通过
  `VpnService` + sing-box libbox 真实翻墙流量验证，iOS 已在 iPhone SE3 真机通过
  Network Extension + libbox 连接/断开验证。
  现有 Go `controller/` v0.1 CLI 保留至 Rust 核心迁移完成。

### 新增
- **Android 发布签名与 CI 发布流程**：`app/android/build-android.sh --release` 生成非 debuggable
  release APK，使用仓库级 Android keystore secrets 签名并校验 v2/v3 签名与 manifest；新增
  `android-release` workflow（`workflow_dispatch` / tag 触发，上传签名 APK、SHA-256 与构建日志，
  发布 tag 时附加到 GitHub Release）。release APK 已在 Pico A8110 真机安装启动验证通过。
- **v0.4 运维核心能力**：`easynet-controller backup create/list/restore`（本机 0600 备份归档 +
  SHA-256 manifest，覆盖 `.env`/状态/Edge 证书/acme.sh；恢复校验条目并远端解包、部署、拉取配置）
  和 `cost add/list/remove`（本地 `costs.json` 手工成本记录、按币种汇总，金额十进制字符串）；
  在重装后的干净测试 VPS 上完成恢复演练：修复了备份遗漏协议运行配置/密钥、以及新系统无
  crontab 时安装失败的问题；最终恢复后配置字节一致、服务全部 active、HTTPS 与真实代理出口可用。
- **v0.3 Android 起步（`app/android/`）**：共享 `app/ui` 接到 Kotlin `NshView` 宿主，
  Rust 核心通过 `core/android-jni`（`libeasynet_core.so`）复用，支持服务器管理、
  SSH 信任/部署、配置拉取与 libbox `VpnService` TUN；在 Android 15 arm64 模拟器完成
  `tun0` 连接、经测试服出口访问与断开清理；共享 UI 新增 SSH 凭据管理（导入/删除未加密私钥，
  仅存本机 state/ssh mode 600）。Pico A8110（Android 10）真机验收通过：部署/拉取配置与
  libbox `tun0` 连接经测试服出口访问、断开清理；Android 发布签名待补。
- **macOS 应用 v0.2（`app/`，开发中）**：NSH TSX UI + Rust 宿主 + root sing-box helper，
  接入 Rust 核心完成服务器管理、主机指纹确认、只读预检、部署（流式日志）、配置拉取、
  状态/日志与一键连接/断开；已通过 `nsh check`/`nsh test` 及测试 VPS 上的 host proxy
  selftest（部署、代理连接、出口校验、断开清理）；断开本机 VPN 后通过 host TUN selftest
  （utun 创建、测试服出口校验、断开后路由/utun 清理）。新增 `package.sh` 可生成
  `EasyNet.app`；Rust 核心新增 Intel macOS (x86_64) 支持并在 macOS 13.7.8 通过全部测试。
  干净 arm64 Mac（macOS 27.2.1）已验证 ad-hoc `EasyNet.app` 安装、GUI 启动、仅系统库依赖
  （vendored OpenSSL）、打包资源解析、profile 拉取、部署、代理连接/断开；由管理员安装
  root helper 后完成应用 TUN 端到端验收（utun 创建、测试服出口校验、断开后路由恢复/无残留）。
  TUN 配置改用 gVisor 栈以兼容存在其他 utun/Network Extension 的 macOS 环境。
  已补齐应用图标与第三方许可证/声明，`package.sh` 支持 Developer ID + hardened runtime
  签名；仓库级 Apple secrets + `notarize-preview` workflow 已完成 Apple 公证与 staple
  （Accepted，`spctl` 报告 Notarized Developer ID）。
- **Rust 核心迁移完成（`core/`，包 `easynet-core`）**：已迁移 `inventory`、
  `privatepath`、`state`、`remote`、`deploy`、`engine` 及 `easynet-controller` CLI；
  保持 inventory 存储格式兼容（Go/Rust 双向可读），并在测试 VPS 完成信任、只读预检、
  部署（重复部署配置字节一致）、配置拉取、真实代理连接、状态与重启验收。
  现有 Go `controller/` v0.1 保留作行为参考，下一步接入 NSH macOS 宿主（v0.2）。
- **本地管理核心 `easynet-controller` v0.1（开发预览，macOS arm64）**：在自己电脑上管理已有 VPS——
  `server add/list/remove/trust/check`（显式确认主机指纹、只读预检）、`deploy`（展示计划并确认后，
  经 SSH 上传 `scripts/` 与 `.env`、以 root 运行 `deploy.sh`、拉回 sing-box/Clash/URI 配置）、
  `status/logs/restart`（调用服务端 `easynet`），以及 `connect`（本机 sing-box，代理仅监听 127.0.0.1）。
  客户端内核位于可替换的引擎接口之后（ADR-006）。见 `controller/README.md`。
- **Hysteria2 端口跳跃间隔随机化（sing-box）**：订阅生成器现在为 sing-box 客户端输出
  `hop_interval_max`（v1.14+ 的随机跳跃区间），客户端在 `[hop_interval, hop_interval_max]`
  间随机取跳变间隔，跳跃节奏不再固定。由 `EASYNET_HYSTERIA2_PORT_HOP_INTERVAL_MAX` 控制
  （默认 `60s`；设为与 `EASYNET_HYSTERIA2_PORT_HOP_INTERVAL` 相同即退回固定间隔）。
  mihomo / Shadowrocket 维持固定整数——mihomo 的范围方言（`"30-60"`）仅 1.19.x+ 支持，
  写范围会打挂更早的客户端（实测真二进制已纳入 CI 校验）。
- **监控新增「上游维度」告警：版本漂移 + CVE**（`scripts/core/monitor.sh`）：每日检查运行中的
  二进制版本是否与 release pin 一致（发现手工替换 / 升级半途失败），并用 OSV.dev 查询
  Xray / Hysteria2 / Shadowsocks 运行版本的已知漏洞。开关 `EASYNET_MONITOR_UPSTREAM` /
  `EASYNET_MONITOR_CVE`。与 CI 的 `pins.yml`（repo pin vs 上游稳定版）分工，不重复。
  **防刷屏**：CVE 只报有 `fixed` 版本（可修复）的；上游发现去重，只在首次出现时推送。

### 修复
- **XHTTP 模式的 Reality 节点不再以「降级 TCP」形式进入 sing-box 订阅**：Xray 入站只监听
  一种传输（`xhttp` 或 `tcp`），而 sing-box 不支持 XHTTP；此前渲染器把 XHTTP 节点改写成
  `network: "tcp"`（连不上 xhttp 服务端），开启 XMUX 时还会写出 sing-box 不认识的 `xmux` 字段。
  现在 `EASYNET_REALITY_TRANSPORT=xhttp` 的节点会从 `/singbox`（含 `Proxy`/`Auto` 组）中省略，
  生成订阅时打 WARN；URI 与 Clash/Mihomo 订阅不受影响，TCP 节点输出不变。
  需要在 sing-box 客户端使用 Reality 时请用默认的 `tcp` 传输。
- **新系统部署兼容性（Ubuntu 26.04 / acme.sh v3.1.6）**：Edge 证书申请改用 `-k ec-384`
  （新版 acme.sh 拒绝 `ec-256`，需 `--force` 才允许）；`scripts/core/pins.sh` 单独被 source 时
  自动加载 `detect_arch`，修复 Edge 部署日志中的 `detect_arch: command not found`。
- **控制器 SSH 认证兼容空 ssh-agent**：`SSH_AUTH_SOCK` 指向无身份的空 agent 时不再注册空
  publickey 回调，避免回退到 `~/.ssh/id_*` 的认证被跳过。
- **测试不再依赖网络**：`generate_subscription.sh` 会发布客户端二进制镜像（从 GitHub 下载
  pinned sing-box），测试 setup 触发后会在离线/受限环境挂满 `--max-time 300`。现在
  `tests/test_helper.bash` 默认 `EASYNET_PUBLISH_CLIENT_BINARIES=false`，显式测试发布的
  `test_client_binaries.bats` 自行开启。

## [0.0.16] - 2026-09-28

### 新增
- **运行监控告警**（`scripts/core/monitor.sh` + `easynet monitor [run|check]`）：每日检查
  协议服务 / nginx / fail2ban 存活、订阅端点可达、Edge 证书 7 天到期预警；失败时经
  `email` / `ntfy` / `telegram` 推送告警，成功时写心跳 `last_ok`。渠道由
  `EASYNET_MONITOR_*` 配置，仅当渠道 + 凭据齐全时 `deploy.sh` 才安装 cron（
  `EASYNET_MONITOR_CRON`，默认 `0 9 * * *`）。

### 修复
- **`rm -rf` 安全护栏**：`install.sh` 与 `deploy.sh` 回滚路径现在拒绝把
  `EASYNET_INSTALL_DIR` / `EASYNET_STATE_DIR` 指向 `/`、`/etc`、`/var` 等文件系统
  关键目录（与 `core/uninstall.sh` 的 `uninstall_safe_path` 对齐，补齐此前安装/回滚
  两条路径缺失的护栏）。
- **Hysteria2 配置 YAML 值引号化**：auth/obfs 密码与 masquerade url/dir 改为 YAML
  单引号标量（`yaml_squote`），操作者用 `EASYNET_HYSTERIA2_*` 覆盖时，值含 `:`/`#`/`&`
  等特殊字符不再生成非法或被静默截断的配置。
- **下载加超时**：`core/download.sh` 的 curl/wget 增加 connect/max 超时，避免网络抖动时
  部署无限挂起。

## [0.0.15] - 2026-09-28

### 新增
- **客户端二进制镜像（Edge 托管）**，修掉"设备自举死角"：设备（树莓派等）一旦代理失效，
  就无法从 GitHub 下载 sing-box 自救——实测国内直连 GitHub release **卡死**（90 秒 0 字节后
  `curl: (18)`），而订阅站通常是通的。现在部署时会把 pinned 的 sing-box 发布到
  `$WEB_ROOT/bin/`（含 `.sha256` 与 `manifest.json`），通过随机前缀暴露给设备：
  `/s/<前缀>/bin/sing-box-<版本>-<平台>.tar.gz`。best-effort：失败只告警、不中断部署；
  `easynet clients` 可查看/刷新，`easynet clients status` 查看各平台状态。
- **安装器与每日更新支持"订阅站优先、GitHub 兜底"的双源下载**：两个来源都必须通过
  `pins.sh` 的同一个 SHA256，因此镜像不可信也不影响完整性（`--sing-box-url` 仍可强制指定来源）。
- **每日更新服务现在会对齐 sing-box 版本**：以订阅站的 `bin/manifest.json` 为准（安装时写入 env
  的 pin 作回落），版本不一致时从订阅站取包、校验后替换并重启——服务端日后 bump pin，设备会在一天内
  自动跟上（此前更新只刷新配置/规则集，sing-box 本体永远停在安装当天的版本）。
- `docs/clients.md` 新增《设备恢复手册》：正常恢复 / 手工兜底（`file://` + pin 哈希）两条路径。

### 变更
- 新增开关：`EASYNET_PUBLISH_CLIENT_BINARIES=false`（服务端不发布镜像）、
  `EASYNET_SINGBOX_MIRROR=false`（设备端只用 GitHub）。

### 测试
- 新增 `tests/test_client_binaries.bats`（平台/资产/端点映射、Edge 前缀路由、状态、真实发布与幂等）。
- `test_singbox_client_installer.bats` 新增 5 项（双源顺序、显式 URL、镜像开关、env 写入 pin、更新脚本对齐）。

## [0.0.14] - 2026-09-28

### 新增
- **发布前的真客户端校验**（`scripts/client_check.sh`）：按 pin 下载并校验 mihomo / sing-box 二进制，
  用它校验我们生成的 Clash / sing-box 订阅。客户端字段名/类型/单位只能由真客户端判定——
  0.0.13 的 `invalid range: 30s` 事故正是因为当时只有字符串断言（还把错误格式写成了预期值）。
  - CI 新增 job `client-config-validation`，并作为 **release 的前置依赖**：真客户端拒收就发不出 release；
    该 job 设 `EASYNET_REQUIRE_CLIENT_CHECK=1`，拉不到二进制即失败（不允许静默通过）。
  - 二进制按 `scripts/core/pins.sh` 的 `EASYNET_PIN_MIHOMO_*` / `EASYNET_PIN_SINGBOX_*` 固定
    （Linux/amd64、Linux/arm64、Darwin/amd64），缓存里的资产每次使用前重新校验 SHA256。
  - 测试自带哨兵：把 `hop-interval` 写成 `"30s"` 必须被 mihomo 拒绝，否则说明校验器失效。
- **`easynet upgrade [<tag>]`**：release 安装的机器也能一条命令升级（复用官方安装器的
  下载 + SHA256 + staging 替换流程，自动保留 `.env`）。此前只能重跑安装器。
- **`easynet status` 显示分流规则集状态**，未发布时直接给出补救命令（`easynet rules`）。

### 安全
- **客户端安装器（`install_singbox_client.sh`）改为按 pin 安装 sing-box**：此前查 GitHub
  `latest` 且校验和可选——服务端四个组件都有 pin + SHA256，而在用户设备上以 root 运行的安装器
  反而裸拉 latest。现在默认使用仓库内置版本与 SHA256；覆盖版本必须显式提供校验和
  （或 `EASYNET_SINGBOX_SKIP_SHA256=true` 自担风险）。内联常量与 `core/pins.sh` 的一致性有防漂移断言。
- **伪装站的 `robots.txt` 按域名种子随机化**（含"不生成"变体）：此前所有部署的 `robots.txt`
  **逐字节相同**（实测两台机器 md5 一致），一个恒定文件本身就是"同源模板"指纹。

### 变更
- **发版缺少 CHANGELOG 条目时硬失败**（此前只 warn 并以占位文本发布——0.0.13 的 release notes
  就只有 "Release 0.0.13"）。
- **`deploy.sh` 不再安装 `git`**：release 安装（生产唯一推荐路径）用不到它；文档中的
  `git clone` 路径明确标注为"仅开发 / 审计"，生产升级走 `easynet upgrade`。

### 测试
- 新增 `tests/test_client_config_validation.bats`（真客户端校验 + 两类哨兵 + 缓存防替换）。
- `tests/test_singbox_client_installer.bats` 新增 pin 断言与"覆盖版本必须给校验和"等 6 项。

## [0.0.13] - 2026-09-28

### 修复
- **Clash / mihomo 客户端无法导入订阅（`proxy 1: invalid range: 30s`）**：hysteria2 端口跳跃的
  间隔字段在三个客户端是三种方言，元数据里存的是 sing-box 方言 `"30s"`，而 mihomo 的
  `hop-interval` 是**整数秒**字段——它会把 `30s` 拿去当端口范围解析，报出误导性的
  `invalid range: 30s` 并**拒绝整份配置**（不是单节点失败）。
  现在 `render_clash.sh` 按客户端方言换算：`30s→30`、`1m→60`、纯数字沿用；无法识别的值
  **省略该字段**（交给客户端默认值），绝不写非法值。sing-box 侧仍输出 `"30s"`。
- **静态文件服务下 web root 里的订阅文件被直接吐出（凭据泄露）**（0.0.12 引入的回归，随本版修复）：
  0.0.12 把 Edge 根路径从「反代」改成「静态文件服务」后，`/var/www/html/{sub,clash,singbox}` 等
  订阅文件可被 `try_files` 当成静态文件直接返回，`https://<域名>/sub` 即可拿到全部节点凭据
  （旧版走反代所以看不见这些路径）。现在未开启 `EASYNET_SUBSCRIPTION_DIRECT_PATHS` 时，会从
  **同一份端点定义**自动生成 `location = /<file> { return 404; }` 拒绝规则，新增端点自动生效。

### 文档
- `docs/clients.md` 新增《端口跳跃的客户端方言》对照表（sing-box / mihomo / Shadowrocket URI
  三种写法与字段类型），并明确：**修改任何客户端渲染字段必须用真二进制校验**
  （`mihomo -t` / `sing-box check`），不要只做字符串断言。
- 验收流程新增"真客户端配置可解析性"检查（`mihomo -t` 导入 Clash 订阅 +
  `sing-box check` 解析 sing-box 订阅 + 逐节点真实出网）。

## [0.0.12] - 2026-09-28

### 安全
- **伪装站不再反代第三方大站**（旧默认 `https://www.bing.com`）：透明反代会把「这是反代」直接
  写进响应，任何探针一眼可辨 —— `canonical` 指向 `www.bing.com`、响应里塞十几条
  `Set-Cookie: ...; domain=.bing.com`、`UserAgentReductionOptOut` 的 base64 解出来含
  `"origin":"https://www.bing.com:443"`、还镜像了对方的 `/robots.txt` 与 `/sitemap.xml`，
  并且**任意 Host 都返回同一个 bing 首页**。从一台 VPS 的 IP、用自家域名的 LE 证书返回与
  大站首页逐字节相同的内容，是经典镜像特征（内容哈希即可识别）。
  现改为**自托管自洽静态站**：按 `cksum(域名)` 确定性生成文案与配色（同域名重部署稳定、
  不同部署内容不同，避免所有实例长得一样），完全自包含（内联 CSS / 内联 SVG favicon / 零外部请求）、
  不出现任何工具名；附带 `404.html` 与 `robots.txt`。生产可用 `EASYNET_EDGE_SITE_DIR` 放自有内容。
- **Hysteria2 masquerade 同步改为 `file →` 同一份静态站**（旧默认 `proxy → bing`）。
  实测：开启 `obfs: salamander` 后，未经混淆的 QUIC 探针收不到任何响应，UDP 侧本就不易被扫到，
  但配置仍保持文字一致。
- **Reality `borrow` 模式不再提供第三方大站默认值**（原 `www.bing.com:443` /
  `www.bing.com,www.cloudflare.com`）：默认借用大站会让所有实例共用同一伪装目标（集体指纹），
  且从非 CDN 的 VPS IP 声称自己是某大站是不合理的 SNI→IP 映射。现在必须显式填写，否则拒绝部署。
- **禁用发行版自带的 nginx 默认站点**：否则未知 Host 会看到 "Welcome to nginx!" 欢迎页
  （全新安装指纹）。卸载时恢复该软链。

### 修复
- **规则集未发布时客户端启动失败**：`/singbox` 订阅过去无条件写入远程 `rule_set`，
  而服务器上 `.srs` 尚未生成（手动步骤）时客户端拉取 404 会导致 sing-box **直接启动失败**。
  现在未发布即自动省去 `rule_set` 与依赖它的策略规则（部署日志给出 WARN），客户端仍可正常代理。
  （文档一直这么写，代码此前没做到 —— 现在两者一致。）

### 新增
- `easynet rules`：一键构建/更新 sing-box 分流规则集（等价 `./scripts/generate_singbox_rules.sh`）。
- nginx 自愈：为 `nginx.service` 写 `Restart=on-failure` + `RestartSec=5` drop-in
  （发行版默认 `Restart=no`，而 nginx 同时承担伪装站、订阅分发与 Reality 回落目标）。
- Edge 启用 **HTTP/2**（nginx ≥1.25.1 用 `http2 on;`，旧版退回 `listen ... ssl http2`）。

### 测试
- 新增 `tests/test_camouflage_site.bats`（14 项）：无第三方引用 / 无工具名 / 同域名幂等 /
  跨域名不同 / 手工内容不被覆盖 / 自带站点优先 / 默认值不得含大站伪装目标 等。
- `tests/test_edge_config.bats` 改为**直接 source 真实 `deploy.sh`** 断言真实配置
  （此前内联复刻模板，正是这样漏掉了「默认反代 bing」）。

## [0.0.11] - 2026-09-27

### 修复
- **Hysteria2 端口跳跃（Port Hopping）此前从未真正生效**：服务端配置里写的是客户端专有的
  `portHopping:` 块（服务端会静默忽略），而订阅却向客户端宣告 `porthopping=20000-30000` ——
  会跳变的客户端会被送到无人监听的端口。现改为服务端 `listen: :<基础端口>,<范围>`，
  由 hysteria 内建范围支持接管：监听基础端口并**自动创建/回收 nftables 重定向**（范围 → 基础端口）。
  同时把沙箱补上 `AF_NETLINK`（否则服务启动即致命错误：`Unable to initialize Netlink socket`），
  并按各客户端方言输出跳变字段：sing-box `server_ports` + `hop_interval`、mihomo `ports` +
  `hop-interval`、URI 保留 `porthopping` 兼容参数。实测：服务端对 443/20000/23456/25000/29999
  全部返回 204；`hop_interval=5s` 的跳变客户端 35 秒内 7/7 请求成功。
- **`set -o pipefail` + `producer | head -1` 会中止部署**：生产者收到 SIGPIPE 返回 141，`set -e`
  随即退出（实测 `xray version | head -1` 直接让部署中断）。全仓库 12 处改为 `awk 'NR==1'` /
  `find -print -quit` / 单遍 awk，并新增 lint 规则防回归。
- **`install_hysteria2` 在二进制已最新时提前返回**，跳过服务账号/运行时目录/systemd unit 的创建
  （实测：删除 `hysteria` 用户后重部署，服务卡在 `activating`）。现运行时准备无条件执行。
- **卸载后仍对外开放 UDP 端口范围**：元数据把范围存成 `20000-30000`（连字符），UFW 需要
  `20000:30000`（冒号），`ufw delete` 报 `Bad port` 又被 `|| true` 吞掉。现抽出
  `firewall_normalize_rule()` 作为唯一归一化入口，apply 与 uninstall 共用。
- **`scripts/uninstall.sh` 调用了 `core/uninstall.sh` 的函数却没 source 它** → `command not found`
  （exit 127）→ `set -e` 中断整个收尾流程（cron 未刷新、`~/.easynet` 索引未更新）。
- 卸载遗留：systemd 加固 drop-in、上游旧模板单元（`xray@.service`、`hysteria-server@.service`、
  `10-donot_touch_single_conf.conf`）、sing-box 规则集、证书指纹状态、状态目录空骨架。
- `~/.easynet` 索引不再保留指向已删除路径的断链（剪枝只处理 hub 自建链接，不穿透目录软链）。
- lint 的「`$VAR` 紧跟多字节字符」检查此前用 `grep -P`，而 BSD grep 无 `-P` → 本地 macOS 静默通过
  （CI 才发现）。改用可移植写法 `LC_ALL=C grep -nE '\$[A-Za-z_][A-Za-z0-9_]*[^ -~]'`。

### 变更
- **所有二进制依赖改为「仓库内 pin 版本 + SHA256 且默认强制校验」**：新增 `scripts/core/pins.sh`
  （Xray `26.3.27`、hysteria2 `2.12.3`、shadowsocks-rust `1.25.0`、acme.sh `3.1.6`，每架构独立哈希，
  来源为厂商自身发布元数据）。哈希不匹配即中止部署。
- **不再执行第三方安装脚本**：Xray 改为直接下载官方 release zip（原来从 `main` 分支取
  `install-release.sh`，脚本本身无法 pin），Hysteria2 改为直接下载官方 release 二进制
  （原来取 `get.hy2.sh`，永远装 latest）。两者改用自写 systemd unit，并自动创建 `hysteria` 系统账号。
- 覆盖版本但未提供 SHA256 → **默认拒绝部署**（`EASYNET_ALLOW_UNPINNED=1` 可强制跳过，不建议）。
- shadowsocks-rust `1.24.0 → 1.25.0`；替换二进制后强制重启服务（否则运行的仍是旧镜像）。
- 新增 `scripts/check_upstream_pins.sh` + `.github/workflows/pins.yml`（每周检查 pin 是否落后上游
  **稳定版**；Xray 的 pre-release 不会被误报）。
- 纠正文档中的一个前提错误：Xray 并非「落后上游 6 个月」——自 `26.4.15` 起其所有 release 均为
  pre-release，`26.3.27` 就是最新稳定版。
- 端口跳跃现已生效，因此**云厂商安全组必须放行整个 UDP 范围**（本机 UFW 由 EasyNet 自动处理）；
  部署输出与会话结束提示都会明确提醒。
- 测试 362 → 386。

## [Unreleased]

## [0.10.1] - 2026-12-22

- 新设备可在连接页直接导入加密备份和恢复密钥，无需先添加服务器。导入只写入本机，恢复到目标服务器仍需单独确认。
- 取消选择归档或密钥时显示取消提示，导入后刷新列表失败时保留错误提示。

### 新增
- **Xray+Reality「自偷」伪装模式**（`EASYNET_REALITY_MODE=auto|self|borrow`）：复用解析到本机的
  自有域名作为 Reality SNI，回退到本机 Edge 站点，以对抗 2026 年出现的「SNI→DNS 一致性检查」
  （审查者记录 (SNI, 目的IP) 后解析 SNI，若不一致即判定可疑；开源 DPI 库 nDPI 已实现）。
  `auto`（默认）检测到本机 Edge 证书时自动启用，否则回退「借用外部站点」。
- **节点国家旗帜 `flag`**：订阅 URI 自动带上 `flag=XX`（ISO 3166-1 alpha-2），供Shadowrocket
  等客户端显示节点国家旗帜；可用 `EASYNET_FLAG` 覆盖，默认通过 ipinfo.io 推断（与公网 IP 探测同源），
  失败则省略。

### 变更
- **sing-box 订阅不再输出 AmneziaWG 节点**：mainline sing-box 不支持 AmneziaWG（其 WireGuard
  endpoint 拒绝 `jc/jmin/...`：`json: unknown field "jc"`），该节点永远连不上，此前还会污染
  `Proxy` 选择器与 `Auto` 测速。现从 sing-box 订阅中整体剔除（含 selector/urltest 引用）；
  URI / Clash 订阅不受影响。若后续 sing-box 支持 AmneziaWG，恢复 `render_singbox.jq` 即可。
- **远端规则集下载迁移到 `http_clients`**：sing-box 1.14 起 `download_detour` 已弃用、1.16 移除。
  订阅改为顶层 `http_clients` + `route.default_http_client`，并在 `DIRECT` 出站显式加
  `udp_fragment: true`（与默认值相同，仅为让出站「非空」——否则 sing-box 报
  `detour to an empty direct outbound makes no sense`）。sing-box 订阅要求 **1.14+**。
- **WireGuard → 真 AmneziaWG**：模块改用 AmneziaWG（`awg`/`awg-quick`，配置目录 `/etc/amnezia/amneziawg`，
  systemd 服务 `awg-quick@wg0`），部署时随机生成并持久化 Jc/Jmin/Jmax/S1/S2/H1-H4 并写入客户端订阅。
  修复此前「服务端为标准 WireGuard、客户端 URI 却携带 jc/jmin/jmax」的不一致。安全等级 60 → 50。
  客户端要求：Clash Verge Rev (mihomo ≥1.19) / Shadowrocket；sing-box 不支持。
- **Reality 回退限速**（`EASYNET_REALITY_LIMIT_FALLBACK_UPLOAD` / `_DOWNLOAD`）：可选限制未通过校验的
  回退连接速率（`afterBytes:bytesPerSec:burstBytesPerSec`），防止节点被当作免费加速/滥用。

### 改进
- Reality 配置改为**幂等渲染**：先在临时文件生成目标配置，与现有配置一致时跳过写入与重启；
  支持在不改动 UUID/私钥/Short ID 的前提下切换传输方式与伪装模式。

### 修复
- **Xray 配置权限**：Xray 以 `nobody` 运行时无法读取 `600 root` 的 `config.json`，导致服务启动失败
  （`open ... permission denied`）。现按 systemd 服务的实际用户设置权限
  （`root` → `600`；其他用户 → `640 root:<group>`）。

### 文档
- 新增 `docs/unified-backend-analysis.md`：评估是否将多协议收敛为统一服务端实现（含
  **sing-box 与 Xray-core 两条路线**），含能力对照、收益/代价、趋势判断与建议路线；
  结论为「维持现状，优先评估 Xray-core」（Xray 保留了 XHTTP/Finalmask，与抗 DPI 定位更契合）。
- 文档与示例域名改用语义中性的 `world.example.com`，补充避开 GFW 关键词与 Reality 自偷的指引。
- sing-box 相关文档同步：订阅要求 1.14+、AmneziaWG 不在 sing-box 订阅中、未发布
  `/rules/*.srs` 会让 `/singbox` 启动失败（需先跑 `generate_singbox_rules.sh`）。

### 测试
- `tests/test_config_generation.bats` 新增 Reality 自偷 / 回退限速 / AmneziaWG 参数用例；
  `tests/test_protocol_metadata.bats` 新增 Shadowrocket obfs / 国家旗帜 / mihomo amnezia-wg-option
  断言并补充 AmneziaWG 夹具；测试总数 314 → 331。

### 安全性（本轮审计）
- **Shadowsocks PSK 不再泄露**：此前 PSK 同时出现在 `ExecStart` 命令行（`/proc/<pid>/cmdline`
  任何本地用户可读）与 world-readable（644）的 `config.json` 中。现改为 `ssserver --config`，
  配置写入 `mode: tcp_and_udp` 并设为 `640 root:nogroup`。
- **`CapabilityBoundingSet=~` 语义修正**：systemd 中 `~` 表示「对空集取反」= 授予全部能力
  （运行时实测 `CapBnd=0x1ffffffffff`）。已改为空集，ssserver 现以零能力运行。
- **新增 systemd 沙箱**：xray / hysteria-server 通过 drop-in（`easynet-hardening.conf`）
  启用 `ProtectSystem=strict`、`ProtectHome`、`PrivateTmp`、`ProtectKernel*`、
  `RestrictNamespaces`、`RestrictAddressFamilies` 等，不覆盖上游 unit（升级友好）。
- **新增 fail2ban**：安装并启用 `sshd` jail（`maxretry=5`、`bantime=1h`），写入
  `/etc/fail2ban/jail.d/easynet.local`，不覆盖用户自己的 `jail.local`。
- **`docs/security-audit.md` 重写**：以 2025–2026 最新公开研究（SNI→DNS 一致性检查、
  Geedge TSG 源码分析、QUIC SNI 过滤）为判据，逐协议给出抗 DPI 判定，并列出未修复项
  （SSH root 密码登录 / 订阅直连路径默认开启）及风险等级。

### 修复
- **sing-box 客户端每日自动更新失效**：`easynet-singbox-update.service` 使用
  `DynamicUser=yes` + `ProtectSystem=full`，既读不到 600 的 `/etc/easynet/singbox-client.env`
  （`Permission denied`），也无法写入 `/etc`，导致客户端**永远无法随服务端变化自动更新**。
  改为以 root 运行 + `ProtectSystem=strict` + `ReadWritePaths`，实测更新成功并自动重启。
- **fail2ban 误封风险**：`mode = aggressive` 的 ddos/extra 规则会匹配「连接被关闭」等正常事件；
  改为默认 `normal`，并把部署时 SSH 会话来源 IP 自动写入 `ignoreip`。

### 文档
- 新增 `docs/audit-2026-09-27.md`：重置后全新部署的验收结论 + 安全性/稳定性/访问速度/
  客户端体验四维审计（含实测数据与 3 项遗留改进）。

### 变更（第四轮：供应链 pin 一等公民化）
- **所有二进制依赖改为「仓库内 pin 版本 + SHA256，且默认强制校验」**：新增
  `scripts/core/pins.sh`（Xray `26.3.27`、hysteria2 `2.12.3`、shadowsocks-rust `1.25.0`、
  acme.sh `3.1.6`，每架构独立哈希）。哈希来源均为厂商自身发布元数据
  （Xray `.dgst` / hysteria `hashes.txt` / SS `.sha256`）。
- **不再执行第三方安装脚本**：Xray 改为直接下载官方 release zip（原来从 `main` 分支取
  `install-release.sh`），Hysteria2 改为直接下载官方 release 二进制（原来取 `get.hy2.sh`）。
  两者随之改为自写 systemd unit，并自动创建 `hysteria` 系统用户。
- **覆盖版本但未提供 SHA256 → 默认拒绝部署**（`EASYNET_ALLOW_UNPINNED=1` 可强制跳过）。
- shadowsocks-rust 升级 `1.24.0 → 1.25.0`；替换二进制后**强制重启服务**（否则运行中的仍是旧镜像）。
- 新增 `scripts/check_upstream_pins.sh` + `.github/workflows/pins.yml`（每周检查 pin 是否落后
  上游**稳定版**；Xray 的 pre-release 不会被误报）。
- **修复一类潜在崩溃**：`set -o pipefail` 下 `producer | head -1` 会让生产者收到 SIGPIPE
  返回 141，`set -e` 随即中止脚本（实测 `xray version | head -1` 直接导致部署中断）。
  全仓库 12 处改为 `awk 'NR==1'` / `find -print -quit` / 单遍 awk，并加 lint 防回归。
- 修正第三轮审计的一个前提错误：Xray「落后 6 个月」不成立——`26.3.27` 是最新稳定版。
- `install_hysteria2` 在二进制已是最新时提前返回，**跳过了服务账号/状态目录/systemd unit 的
  创建**（实测：删除 `hysteria` 用户后重部署，服务卡在 `activating`）。现改为无论是否需要下载
  都执行运行时准备，并由「模拟全新机器」的破坏性测试验证通过。

### 修复（第三轮全面审计）
- **状态目录不再 world-readable**：`/var/lib/easynet` 及其下**订阅路径前缀**（保护全部凭据的唯一
  秘密）原为 `755/644`，任意本地用户可读。新增 `easynet_secure_state_dir()`，状态树收敛为 `700`、
  前缀与生成的路由文件 `600`（`setpriv` 实测 Permission denied）。
- **伪装页不再输出重复且冲突的安全头**：上游（bing）透传 + 自身 `add_header` 导致两个 `HSTS max-age`
  与两个 `X-Frame-Options`，违反 RFC 6797 且本身是指纹。三个 `location /` 增加 `proxy_hide_header`。
- **hysteria-server 崩溃自恢复**：上游 unit 无 `Restart=`（默认 `no`），崩溃后只能等每日 cron。
  沙箱 drop-in 统一补 `Restart=on-failure` + `RestartSec=5`（`kill -9` 实测 5 秒拉起）。
- **客户端 mixed 监听地址可配置**：新增 `--listen-address` / `EASYNET_SINGBOX_LISTEN`（默认保持
  `0.0.0.0` 以支持局域网共享），非 loopback 时显式告警「开放代理」风险；提示文案随实际绑定地址变化。
- **Edge 隐匿 nginx 版本**：`server_tokens off`（原 `Server: nginx/1.28.3 (Ubuntu)`）。
- **lint 盲区修复**：`test_lint_unbound_vars.bats` 原先只查裸 `$VAR`，**不查 `${VAR}`**——后者在
  `set -u` 下同样会崩溃。扩展规则后扫出 3 处并修正（`install_singbox_client.sh`、
  `edge/deploy.sh`、`shadowsocks/deploy.sh`）。
- 文档纠错：上轮报告「仅 TLS 1.3」实为 **TLS 1.2 + 1.3**（1.0/1.1 拒绝，1.2 为刻意保留）；
  「服务端内存 ≈62MB」实为 **≈104MB**（漏计 fail2ban）。
- 新增 `docs/audit-round3.md`（第三轮全面审计：31 项历史问题闭环核验 + 运行态取证）。

### 新增
- **运维工作目录 `~/.easynet` + 统一命令 `easynet`**：EasyNet 涉及的路径天然分散在上游硬编码
  的位置（`/usr/local/etc/xray`、`/etc/hysteria`、`/etc/shadowsocks-rust`、`/etc/amnezia/amneziawg`、
  `/etc/nginx`、`/etc/ssl/easynet-edge`、`/root/.acme.sh`、`/var/lib/easynet`、`/var/www/html`）。
  物理搬迁会破坏上游升级与重装幂等，因此改为生成一个**符号链接索引目录** `~/.easynet`（含
  自动生成的 `README.md` 路径总表），并配套统一 CLI `easynet`
  （`status`/`where`/`path`/`config`/`edit`/`logs`/`restart`/`sub`/`deploy`/`ssh`/`doctor`…）。
  自动软链到 `/usr/local/bin/easynet`；`easynet deploy` 把部署日志收敛到 `~/.easynet/logs/`。
  hub 为纯 `mkdir`/`ln` 操作，删除无副作用，不参与服务运行。
- protocol manifest 新增 `MODULE_CONFIG_DIR`：新增协议时声明配置目录，hub 自动索引。

### 变更
- **订阅直连路径默认关闭**（`EASYNET_SUBSCRIPTION_DIRECT_PATHS` 默认 `true` → `false`）：固定的
  `/sub`、`/clash`、`/singbox` 可被猜中（域名可从证书透明度日志获知），默认仅提供不可猜的随机
  路径。新增 `EASYNET_SUBSCRIPTION_PATH_PREFIX` 校验（拒绝空白/`?`/`#`/`&`，过短告警），可用于
  **固定订阅路径**，使重装服务器后客户端订阅 URL 不变。
- **重部署零中断**：hysteria2 / shadowsocks / amneziawg 增加「渲染 → 比对 → 未变化则跳过重启」；
  xray 仅在沙箱变化或服务未运行时重启；nginx 全链路改用 `reload`。
- **证书续期钩子不再引发重启风暴**：acme.sh 每次部署都会执行 `--install-cert`，此前会触发 hook
  重启全部服务；现按证书指纹比对，仅在证书真正变化时重启（nginx 用 `reload`）。
- 修复 AmneziaWG 的「旧版迁移」逻辑：不再在每次部署时删除正在使用的 `wg0` 接口。

### 新增
- **`scripts/security/harden_ssh.sh`（SSH 加固，可选、独立）**：`check` / `apply` / `confirm` /
  `revert` / `status`。`apply` 前置校验（公钥存在性 + 当前会话为 publickey）、写入前备份、
  `sshd -t` 校验、并武装 **10 分钟自动回滚**（未 `confirm` 则自动恢复，不会锁死）。drop-in 命名为
  `10-easynet-hardening.conf` 以排在 `50-cloud-init.conf` 之前（sshd「首个值生效」）。
  **不参与 `deploy.sh`**，日常迭代流程不受影响。
- 部署时若 sing-box 规则集未发布（`rules/manifest.json` 缺失）会显式告警并给出修复命令。

### 测试
- `tests/test_hardening.bats` 新增 systemd 沙箱单元名归一化、SS 密钥不入命令行、
  fail2ban jail 等用例；另新增 SSH 加固 dry-run/拒绝无公钥/回滚保险、零中断重启、
  订阅默认随机路径、规则集缺失告警等用例。测试总数 331 → 342。
- `tests/test_hub.bats` 新增 13 个用例（hub 索引/幂等/不覆盖真实文件、CLI 命令与自解析、
  manifest 配置目录声明、hub 无破坏性操作）。
- `tests/test_lint_unbound_vars.bats` 新增「`$VAR` 紧跟多字节字符必须写成 `${VAR}`」检查：
  bash 会把后随的 UTF-8 字节并入变量名（macOS bash 3.2 必崩），全仓库 23 处已修正。
  测试总数 342 → 356。

## [0.0.10] - 2026-09-26

### 改进
- **Hysteria2 密码在重部署/升级时保留**：密钥解析改为 `显式环境变量 > 上次部署写入的
  /etc/hysteria/easynet.env > 新随机值`，与 Xray-Reality / Shadowsocks / WireGuard 的保留行为一致。
  此前每次重跑 `deploy.sh` 都会轮换 Hysteria2 密码，导致客户端必须更新订阅；从 0.0.10 起
  后续升级不再轮换。
- `scripts/protocols/hysteria2/deploy.sh` 增加入口守卫，便于单测。

### 测试
- 新增 `tests/test_hysteria2_secret_preservation.bats`（8 用例）；总数 306 → 314（27 套件）。

### 文档
- 部署说明新增《升级到新版本》：说明原地升级方式与各项保留行为。

## [0.0.9] - 2026-09-26

### 新增
- **公网可达性 / IP 封锁诊断**：`scripts/diagnose_reachability.sh`——检查本机服务与监听端口、
  通过 check-host.net 多地探测公网可达性；设置 `EASYNET_DIAG_CLIENT_IP` 后可抓包自动判定
  「可达 / 回程被拦（GFW/运营商）/ 服务器未响应 / 客户端未发起」。
- 新增 `tests/test_diagnose_reachability.bats`（9 用例：静态 + 抓包分类逻辑）。

### 文档
- 故障排查指南新增《服务器 IP 被 GFW/运营商拦截》与《客户端订阅更新超时》：说明 VPS 分配的
  公网 IP 可能已被墙、自动化诊断用法、判定表与处理建议（更换 IP/机房，勿重装）。
- 全面清理过时描述：同步测试计数（306 用例 / 26 套件）；`security-audit.md` 更新已实现项
  （Nginx TLS 加固、sing-box `DynamicUser`、公网 IP 检测改 HTTPS、域名校验、备份用 `mktemp`）；
  `architecture-review.md` 补充 0.0.8 后的修复与诊断脚本；README/CLAUDE 结构树与文档链接补全。

## [0.0.8] - 2026-09-26

### 新增
- **一键安装（免 git clone）**：新增 `scripts/install.sh` 自举安装器：下载 release 包 → 校验 SHA256 →
  解压到 `/opt/easynet`（可配 `EASYNET_INSTALL_DIR`）→ 执行 `scripts/deploy.sh`。失败即中止，
  遵循「无 `curl | bash`、先落地后校验」规范；重复运行 = 原地升级脚本（保留已有 `.env`）。

  ```bash
  curl -fsSL https://github.com/EasyIndie/EasyNet/releases/latest/download/easynet-install.sh -o install.sh
  sudo bash install.sh
  ```

- **CI 发布安装产物**：release 新增 `easynet.tar.gz`、`easynet.tar.gz.sha256`、`easynet-install.sh`
  固定资产，`releases/latest/download/` 稳定可拉。
- 新增配置项：`EASYNET_VERSION`、`EASYNET_INSTALL_DIR`、`EASYNET_SKIP_SHA256`、`EASYNET_INSTALL_ONLY`、
  `EASYNET_REPO`、`EASYNET_RELEASE_BASE_URL`。
- **VPS 验收脚本**：新增 `scripts/acceptance_test.sh`，覆盖校验失败中止、一键安装、`.env` 保留与升级、
  `balanced` 真实部署、订阅生成、全卸载，支持本地 tarball 初步验收模式（一键可复现）。

### 架构
- **部署前 manifest 校验**：`deploy.sh` 新增 `validate_module_manifest()`，部署时调用
  `discovery_validate_manifest()`（fail-fast）；后者补齐 `MODULE_DEFAULT_PORT` 必填及端口范围校验。
- **严格性统一**：`render_clash.sh` ×4 改为 `set -euo pipefail`；`deploy.sh`/`uninstall.sh`/
  `generate_subscription.sh` 补齐 `set -u`；修复 `validate.sh` 的裸变量引用。
- lint 测试移除「deploy.sh 无 set -u」的过时例外，并将 `validate.sh` 纳入检查。

### 测试
- 新增 `tests/test_installer.bats`（12 用例）与 6 个 manifest 校验用例；测试总数 267 → 294（25 套件）。

### 文档
- README/部署文档改为「一键安装」优先，`git clone` 降级为开发/审计选项。
- 架构评估报告新增「0.0.8 收尾更新」章节，记录部署方式改造、架构收尾，以及
  `routes.sh` 硬编码与 `clients/` 无 manifest 两项「保留现状」的决策。

### 本次未做（后续迭代）
- 协议演进（Xray Finalmask、Hysteria2 ECH/Realms、shadowsocks-rust 升级）。
- 安全加固（Nginx TLS 密码套件/HSTS/OCSP、公网 IP 检测改 HTTPS）。

## [0.0.7] - 2026-09-26

### 增强
- **sing-box 客户端分流规则（新）**：
  - 新增 `scripts/generate_singbox_rules.sh`：把官方 GeoIP/Geosite 数据库转成二进制规则集（`.srs`），
    发布到 edge 的 `rules/` 目录，并生成带 sha256 的 `manifest.json`。数据库与构建用 sing-box
    都从官方 release 下载并校验（GitHub API 的 digest 字段）。
  - 新增 `scripts/core/singbox-rules.conf`：规则类别清单（`tag|source|category|action`），加类别只改一行。
  - `/singbox` 订阅现在自带 `route.rule_set`（指向 edge 发布的 `.srs`）与分流规则：
    **私有/回环 → 直连；CN 域名/IP → 直连；广告 → 拒绝；其余仍走代理**（`final` 保持 `Proxy` 不变）。
  - 客户端安装器会把规则集下载到本地并把 `remote` 改写为 `local`：
    **sing-box 启动不再依赖网络拉规则**（实测：远程规则集拉不到会让 sing-box 直接起不来）；
    某类规则集获取失败时自动摘除该类，保证配置始终可启动。
- **客户端每日更新后会重启 sing-box**：此前定时更新只覆盖配置文件、不重启进程，
  新配置（含规则）不会生效。现在仅当配置内容真的变化且服务在运行时才重启。
- 客户端更新新增两道保护：配置**形状守卫**（缺少 `outbounds` 即放弃安装）、
  已应用规则清单留档（`<配置目录>/rules/.manifest.json`，供 `doctor` 查看新鲜度）。

### 文档
- `docs/deployment.md`：新增"sing-box 分流规则集"一节。
- `docs/clients.md`：补充"规则不生效"的排查步骤。

## [0.0.6] - 2026-06-27

### 增强
- **Xray Reality 抗 DPI 增强**：
  - 新增 `EASYNET_REALITY_FINGERPRINT` 可配置 TLS 指纹
    (`chrome`/`firefox`/`ios`/`edge`/`random`)，默认 `chrome`
  - 新增 `EASYNET_REALITY_MAX_TIME_DIFF` 时间偏移检查（默认 30 分钟），设为 0 可禁用
  - 默认伪装域名从 `www.microsoft.com` 更换为 `www.bing.com`
  - URI/Clash 元数据中 `fp` 参数动态读取，不再硬编码 `chrome`
  - Xray-core 默认版本升级至 v26.3.27（修复 Aparecium NewSessionTicket gap，
    CVE-2026-26995 缺省填充检测，CVE-2026-27017 ECH/GREASE 指纹匹配）
  - Xray 安装脚本 SHA256 为空时显示安全警告，提示设置完整性验证
  - sing-box 渲染器添加 XHTTP 降级警告注释
- **密码学增强**：`random_secret()` 熵值从 128 位升级到 256 位（Hysteria2 密码与
  obfs 密码共享调用路径）

### 架构
- **卸载模块按安全等级排序**：`discovery_list_uninstallable_modules()` 改为调用
  `discovery_list_modules_by_security()`，使 `EASYNET_SERVICE_CHOICE`（部署菜单）
  与 `EASYNET_UNINSTALL_CHOICE`（卸载菜单）编号完全一致，避免用户混淆

### 文档
- **安全审计文档合并**：将 `SECURITY_AUDIT.md` + `SECURITY_AUDIT_2026.md`
  合并为 `docs/security-audit.md`，保留 `SECURITY.md`（漏洞报告策略）
- **`.env.example` 维护**：去重条目、补全缺失变量、合并章节、更新编号说明

### CI
- **`actions/cache` 升级至 v6**：依赖升级以消除 Node.js deprecation 警告

## [0.0.5] - 2026-06-23

### 移除
- **Xray Reality Fragment 包分片**：`EASYNET_REALITY_FRAGMENT` 及相关环境变量全部移除。Fragment 与
  `flow: xtls-rprx-vision` 存在已知冲突（两者同时修改 TLS Client Hello 导致间歇性连接失败），且
  Vision 的 uTLS 指纹伪装 + padding 已完整覆盖抗 DPI 功能，Fragment 不再需要。

### 修复
- **Xray Reality XHTTP 配置修复**：XHTTP 传输现在正确添加 `flow: xtls-rprx-vision` 和
  `encryption: none`（VLESS Encryption），消除 Xray-core v26.1.18+ 的 "VLESS without flow is
  deprecated" 警告。
- **XHTTP 默认 mode 改为 `stream-one`**：纯 TCP HTTP/2，避免 `mode=auto` 默认走 UDP/QUIC 被云商 QoS 限速。
- **XHTTP 移除 xtls-rprx-vision flow**：XTLS Vision flow 与 HTTP/2 多路复用存在底层不兼容，
  现仅保留 `encryption: none`，不再设置 `flow` 字段。
- **sing-box 不支持 XHTTP transport**：sing-box 客户端降级为 TCP Reality 配置，消除 XHTTP
  模式下客户端无法连接的兼容性错误。
- **XMUX connIdleTime 可配置**：新增 `EASYNET_REALITY_XMUX_CONN_IDLE` 环境变量（默认 60 秒），替代硬编码值。
- **CI 脚本权限检查跳过 library 文件**：`.sh` 可执行权限检查现在排除 `clients/library/` 目录，
  避免跨平台开发中的误报。
- **测试用例同步**：更新测试用例以匹配 XHTTP 无 flow 的新行为，修复测试断言。
- **xray-reality 脚本可执行权限**：修复 deploy.sh/export.sh 在部分环境中缺少可执行位的问题。

### 架构
- **跨平台开发一致性**：添加 `.gitattributes` + `.editorconfig`，统一换行符为 LF，提交时自动规范化。

### 文档
- 清理所有 Fragment 环境变量、配置示例、兼容性表格、诊断命令等文档。
- 全量文档审查更新：README/CONTRIBUTING/CLAUDE.md 同步 267 条测试计数、协议表按安全排序、
  架构评审文档标注已修复条目、安全审计更新修复状态。
- 新增域名要求对比表及无域名部署方案：说明哪些协议/功能需要域名、无域名时的行为表现、三种
  部署策略（strict 免域名 / 跳过 Hysteria2 / 后续补域名）。

## [0.0.4] - 2026-06-19

### 优化
- **CI 加速**：shellcheck 二进制缓存（`actions/cache@v4`），去掉 integration-test 不需要的 nginx 依赖，apt 安装使用 `--no-install-recommends`，平均每个 job 节省 20-30s
- **VERSION 文件移除**：发布流程全自动化，不再需要手动更新 VERSION 文件。打 tag → push → CI 测试通过后自动 Release

### 修复
- **sing-box Reality xhttp 修复**：客户端 `network` 字段应设为 `tcp` 而非 `xhttp`，修复 xhttp 模式下客户端无法连接的问题

### CI 与测试
- **actions/cache v4→v5**：升级缓存 action 消除 Node.js 20 deprecation 警告

### 文档
- **.env.example 默认 TCP Reality**：Reality 传输方式默认配置从 `xhttp` 调整为 `tcp`，与 CI 测试配置保持一致
- CONTRIBUTING.md 发布检查清单移除 VERSION 相关步骤
- README.md 目录树移除 VERSION 条目

## [0.0.3] - 2026-06-19

### 架构重构
- **插件化协议系统**：基于 manifest/discovery 的自动发现机制，新增协议只需创建 `protocols/<name>/` 目录，无需修改注册代码
- **协议渲染器模块化**：Clash YAML 和 sing-box JSON 输出拆分为每个协议独立的 `render_clash.sh`/`render_singbox.jq`，解耦核心订阅管道
- **Edge Gateway manifest 化**：`exposure/edge/manifest.sh` 声明自身模块，uninstall.sh 通过通用发现机制统一处理，消除硬编码
- **Metadata schema v1 语义验证**：schema.json 下沉至 `core/` 共享，新增端口范围、URI 格式、防火墙规则校验
- **统一日志函数**：消除 4 个入口文件的重复 log_* 定义，统一 source `scripts/core/logging.sh`
- **消除 eval**：`discovery_get_manifest_value` 以白名单 case 分支替代 eval，消除代码注入风险
- **set -e 改进**：全局 `set -e` → `set -eE` + ERR trap，意外失败输出文件名+行号+退出码
- **协议排序集中化**：所有协议排序统一调用 `discovery_list_modules_by_security()`，消除重复排序逻辑
- **协议精简**：移除 Trojan-Go（上游停更）和 V2Ray（VMess 高检测风险），从 6 协议精简为 4 协议

### 协议升级
- **Shadowsocks 2022 Edition**：从 `shadowsocks-libev` + `chacha20-ietf-poly1305` 升级为 `shadowsocks-rust` + `2022-blake3-aes-256-gcm`，修复 AEAD 安全漏洞并增加完整重放保护（v1.24.0）
- **Xray Reality XHTTP 传输**：新增 `EASYNET_REALITY_TRANSPORT`（默认 `tcp`，可选 `xhttp`），支持 HTTP/3 伪装传输与 XMUX 多路复用
- **Xray Finalmask Fragment**：新增 `EASYNET_REALITY_FRAGMENT` 环境变量，TCP 包分片混淆随机化包长分布对抗 ML 指纹识别
- **Hysteria2 Port Hopping**：新增端口跳变支持，ISP 封锁单个端口后自动切换
- **WireGuard AmneziaWG 混淆**：新增 `EASYNET_WIREGUARD_OBFS`，客户端输出含 Jc/Jmin/Jmax 垃圾包参数消除 UDP 指纹
- **Xray 多目标 serverNames**：逗号分隔多域名分散流量特征
- **Edge 根路径反代伪装**：默认反向代理到 Bing，消除 EasyNet 服务器指纹（`EASYNET_EDGE_MASQUERADE_URL`）
- **抗 DPI 默认调优**：`.env.example` 默认启用 XHTTP + Fragment + Port Hopping 配置

### CI 与测试
- **BATS 测试框架迁移**：从自定义 test_helper.bash（73 行）迁移至 bats-core，测试用例从 13 增至 262（23 测试文件）
- **ShellCheck 强制 `--severity=style`**：全量清理 SC2188/SC2155/SC2005/SC2162/SC2034/SC2317 等 40+ 项警告
- **新增端到端测试**：订阅输出（22 用例）、URL 探活（12 用例）、配置生成 dry-run、unbound variable lint
- **CI 矩阵更新**：从 ubuntu-22.04/24.04 升级至 24.04/26.04 LTS
- **Release 流水线**：合并至测试工作流，强制测试通过后方可 Release

### 修复
- **UFW SSH 锁死防护**：自动探测 sshd 非标准端口并注入防火墙白名单；UFW 端口范围规则格式修复
- **Xray 配置竞条件**：合并多次 jq 写入为单次原子调用，消除中间状态不一致窗口
- **xhttp 不兼容处理**：XTLS Vision flow（与 HTTP/2 多路复用冲突）和 Fragment 分片在 xhttp 模式下自动跳过
- **Shadowsocks 兼容性**：适配 v1.24.0 新增 CLI 参数（`--encrypt-method`/`--server-addr`/`-k`），修复端口冲突
- **sing-box 适配**：v1.11+ WireGuard endpoint 格式变更，重装时旧服务停止，订阅解析修复
- **set -u 安全**：全面修复 `EASYNET_*`/`HYSTERIA2_*`/`SINGBOX_*`/`NGINX_*`/`JOURNALD_*` 等裸引用
- **安全审计**：文件权限（chmod 600）+ TLS 加固 + 供应链 SHA256 验证 + systemd 安全加固
- **证书续期**：`cert_renew_hook.sh` 以 `id -gn` 替代硬编码组名，修复 Ubuntu 无 `nobody` 组问题
- **Edgio 同步**：merge 后配置收敛，ShellCheck v0.10.0 新规则抑制（SC2015/SC2317）

### 文档
- 全量重写为简体中文，协议对比表、项目结构、部署文档同步更新
- 新增 VPS 提供商列表、协议支持表自动生成工具
- 新增 CLAUDE.md 项目开发指令
- `.env.example` 全面对齐最新代码配置

## [0.0.2] - 2026-05-05

### 新增
- Hysteria2 协议支持，含 strict/balanced/compat 部署策略
- VPS 提供商文档

### 变更
- 多文件文档改进

## [0.0.1] - 2026-05-04

### 新增
- 初始发布
- 支持 4 种代理协议：Xray+Reality、Hysteria2、Shadowsocks、WireGuard
- 通过 deploy.sh 自动化部署
- 按协议模块卸载
- 基于 Nginx 的 Edge Gateway 暴露层
- 订阅系统：URI / Clash / sing-box 三种格式及二维码生成
- 基于环境变量的配置（.env 文件支持）
- 部署后快速检查脚本
- BBR 拥塞控制和系统加固
- SSL 证书自动续期 hook
- logrotate 和 journald 日志限额
- 单元测试框架（13 个测试套件）

[0.0.11]: https://github.com/EasyIndie/EasyNet/compare/0.0.10...0.0.11
[0.0.10]: https://github.com/EasyIndie/EasyNet/compare/0.0.9...0.0.10
[0.0.9]: https://github.com/EasyIndie/EasyNet/compare/0.0.8...0.0.9
[0.0.8]: https://github.com/EasyIndie/EasyNet/compare/0.0.7...0.0.8
[0.0.7]: https://github.com/EasyIndie/EasyNet/compare/0.0.6...0.0.7
[0.0.6]: https://github.com/EasyIndie/EasyNet/compare/0.0.5...0.0.6
[0.0.5]: https://github.com/EasyIndie/EasyNet/compare/0.0.4...0.0.5
[0.0.4]: https://github.com/EasyIndie/EasyNet/compare/0.0.3...0.0.4
[0.0.3]: https://github.com/EasyIndie/EasyNet/compare/0.0.2...0.0.3
[0.0.2]: https://github.com/EasyIndie/EasyNet/compare/0.0.1...0.0.2
[0.0.1]: https://github.com/EasyIndie/EasyNet/releases/tag/0.0.1
