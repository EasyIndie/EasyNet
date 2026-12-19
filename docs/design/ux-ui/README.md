# EasyNet Connect — 用户交互与产品界面设计（v0.9 Beta UX）

- **状态**：设计提案（本目录为设计交付，不包含生产代码改动或发布授权）
- **日期**：2026-12-19
- **目标平台**：iOS 优先（最低 iOS 15.0），共享 NSH UI 后续复用到 Android 8.0+ / macOS 14.0+
- **目标用户**：没有 SSH / DNS / VPS 运维经验的自托管新手；次要用户是已有 VPS 的技术用户
- **设计稿**：
  - `easynet-redesign.html`（14 个主要界面/状态，可离线打开；`?theme=dark`、`?screen=09` 可切换）
  - `easynet-tokens.html`（令牌、按钮/输入/提示状态、320×568 紧凑布局检查）
  - `screens/`（Chrome Headless 静态导出 PNG、浅/深色全览、关键界面单页、令牌板）
- **证据边界**：设计稿是 sRGB 静态参考，不是实机截图，也不是 AppKit/SwiftUI 原生控件渲染证据。图标为设计示意，实施时使用 SF Symbols 与系统语义色；实机 Dynamic Type、VoiceOver、键盘、系统材料、横屏、RTL 和 iPhone SE 1 仍需验证。

## 0. 已阅读的官方依据

核验日期：**2026-12-19**。HIG 页面为 JS 渲染，本次通过 Apple 官方 DocC 数据读取正文；未复制 Apple 专有设计资源。

- Designing for iOS：https://developer.apple.com/design/human-interface-guidelines/designing-for-ios
- Color：https://developer.apple.com/design/human-interface-guidelines/color
- Dark Mode：https://developer.apple.com/design/human-interface-guidelines/dark-mode
- Buttons：https://developer.apple.com/design/human-interface-guidelines/buttons
- Layout：https://developer.apple.com/design/human-interface-guidelines/layout
- Typography：https://developer.apple.com/design/human-interface-guidelines/typography
- Accessibility：https://developer.apple.com/design/human-interface-guidelines/accessibility
- Materials：https://developer.apple.com/design/human-interface-guidelines/materials

采用的原则：
- 按任务重要性从上到下组织内容；主操作在拇指易达区域且视觉上唯一。
- 颜色不是唯一状态信号（状态配图标/文字；错误/成功有可读文案）。
- 遵循系统亮/暗外观，不增加应用内独立外观开关。
- 正文保持可读尺寸（iOS 默认 17pt），触控目标至少 44pt；内容适配安全区与窄屏。
- 错误优先行内显示并可恢复；模态仅用于必须先确认的破坏性操作。
- 使用系统语义色/动态色与标准材料；减少动态/透明度时保留完整语义。

## 1. 产品现状与设计依据

### 已有能力（设计不得假装未实现）
- 本地优先：无 EasyNet 账号、无强制遥测；Vultr/Cloudflare 凭据保存在本机。
- 首次设置向导：Vultr API Key → 推荐套餐与价格确认 → 创建实例（backups disabled）→
  免费临时域名（`sslip.io`）或自有域名/Cloudflare DNS/手动 A 记录 → `deploy.quick` 部署 → VPN 连接。
- 进度显示：创建/部署/DNS 长操作显示阶段文案与已等待秒数。
- 首页简化：单一“高级”入口；服务器就绪卡片提供连接/断开与管理入口。
- 高级视图：服务器、SSH、日志、Vultr 实例、DNS、成本、备份等全部能力。
- 品牌资产：深浅色 logo、圆角预览、iOS/Android/macOS 图标已更新。

### 已知限制与约束
- 单云厂商：目前仅 Vultr；不新增第二 provider。
- 域名：免费临时域名依赖第三方 `sslip.io`；长期建议自有域名。Cloudflare OAuth 尚未落地
  （当前是 API Token + 手动解析；需要先创建/验证 OAuth client）。
- 本地状态：SSH 密钥、凭据、配置、备份存本机 mode 600；尚无 Keychain/Keystore 存储；
  当前首页重启后未持久化展示访问域名。
- 生产 VPS 绝不触碰；测试实例遵守单实例、短时/空闲销毁规则。
- iOS 最低 15.0；需兼容 iPhone SE 1（320×568pt、2GB RAM）。

### 当前体验问题（本提案要解决的）
| 问题 | 影响 | 提案 |
|---|---|---|
| 目前是高密度单页 + “高级”开关，功能都堆在一处 | 新手只看到连接任务时仍容易被高级入口和技术状态干扰 | 目标 IA 采用「连接 / 服务器 / 设置」三标签；设置按任务分组 |
| 按钮/输入高度多为 27–36pt，正文 12–13pt | 触控和可读性不足，小屏/大字体用户吃力 | 主按钮 50pt、次按钮/输入 ≥44pt、正文 17pt、动态字体 |
| 首次创建/失败缺少清晰阶段和恢复动作 | 等待焦虑、重复创建、销毁重建路径不明确 | 进度步骤 + 已等待时间；可恢复错误 + 二次确认销毁重建 |
| 域名步骤同时暴露临时域名/Cloudflare/手动输入 | 新手需要理解 DNS、Token、A 记录 | 临时域名作为主卡；自有域名折叠；OAuth 接入后替换 Token 输入 |
| 首页重启后只显示服务器 IP、原始 id 和状态 | 用户不知道访问地址，也不知道是否已连接 | 保存访问域名并在首页卡片展示；连接状态图标 + 文案双编码 |
| 高级页一长串技术表单 | 常用任务（换域名、备份）难找 | 服务器管理按“域名/配置/备份/日志/危险操作”分组 |
| 错误直接暴露英文技术栈/主机指纹 | 用户不知道下一步怎么做 | 行内中文可行动错误 + 重试/重建/查看步骤 |

## 2. 信息架构与导航

### 首次设置（无 Tab 栏，全屏向导）
`开始使用` → `连接 Vultr（API Key）` → `确认套餐与价格` → `创建进度`（异常时恢复页）→
`配置访问方式（临时域名 / 自有域名）` → `部署与连接进度` → 进入主界面。

- 仅保留一个主 CTA；返回保留已填写输入。
- 价格确认前不创建实例、不产生费用。
- 域名默认展示免费临时域名，自有域名通过折叠区按需展开。
- 出现可恢复错误时留在当前步骤，显示原因与恢复操作，不强制弹窗。

### 主界面（设置完成后的日常入口）
底部 3 个标签（iOS 标准 tab bar 语义；图标实施时用 SF Symbols）：

1. **连接**（默认）：连接状态主卡 + 连接/断开主按钮 + 管理服务器入口；是 90% 日常使用界面。
2. **服务器**：当前服务器摘要；域名与 DNS、部署与配置、备份与恢复、日志与状态；
   底部隔离的危险区提供销毁服务器（底部确认弹层）。
3. **设置**：Vultr/Cloudflare 账户、成本/本地数据/隐私、关于；不放服务器破坏性操作，
   不提供应用内深浅色开关（跟随系统）。

> 桌面端适配：macOS 后续用 sidebar/设置窗口对应三组信息，不直接缩小手机布局；Android 后续用
> 顶部/底部导航映射同一 IA，保留 44dp 触控目标与返回手势。

### 状态与焦点所有权
- 表单：焦点在字段，键盘“完成”提交当前字段/进入下一步；错误时焦点留在字段旁，不清空输入。
- 进度页：不可取消（后端 `cloud.create` 为阻塞任务，无安全取消接口）；保持前台提示；
  返回按钮禁用或仅在确认风险后返回，避免误以为任务已取消。
- 销毁确认弹层：初始焦点/默认操作为“取消”；关闭后焦点回到“销毁服务器”入口；
  确认按钮准确写明对象（服务器名/实例/IP）。
- 连接中：按钮显示加载态并禁用重复点击；失败后留在首页并给出重试/步骤入口。

## 3. 界面与状态矩阵

| 界面 | 入口 | 用户目的 | 默认 / 禁用 / 忙碌 | 成功 | 失败 / 空 | 键盘 / 退出 |
|---|---|---|---|---|---|---|
| 01 开始使用 | 首次启动 | 选择创建新 VPS 或已有 VPS | 主按钮可用；次按钮次要 | 进入步骤 1 | 本地已有服务器时进入主界面 | 无键盘 |
| 02 连接 Vultr | 开始使用/更换 Key | 粘贴并验证 Vultr Key | 空输入时按钮禁用；查询中 loading | 显示套餐确认 | 行内“Key 无效/网络权限”；保留输入；可重试/更换 | Key 字段安全输入；键盘“完成”触发查询；自动大写关闭 |
| 03 确认套餐 | 查询成功 | 确认月费、配置、backups 关闭后创建 | 默认显示金额确认；返回修改 | 进入创建进度 | 方案/地区不可用提示重新查询；未确认不扣费 | 无键盘；可返回修改 |
| 04 创建进度 | 确认创建后 | 感知进度避免焦虑 | 阶段+已等待秒数；禁止重复点击；不可取消 | 自动进入域名步骤 | 超时/SSH 失败进入恢复态；不重复创建 | 可查看技术日志；不退出 |
| 05 创建恢复 | 创建后连接异常 | 重试或安全重建 | 重试主操作；重建为破坏性描边 | 更新阶段/恢复成功 | 明确对象与后果；二次确认后销毁重建 | 返回保留 Key |
| 06 配置访问方式 | 创建成功 | 无需域名也能继续 | 临时域名主卡；自有域名折叠 | 部署并连接 | 无域名也可用；临时域名失败时可展开自有域名 | 无键盘；折叠展开保留输入 |
| 07 绑定自有域名 | 展开自有域名 | 绑定已有域名 | 默认本地校验；Cloudflare 登录规划中，当前 API Token/手动 | DNS 配置成功并部署 | 域名不属于根域/Token 权限错误行内提示；可切换手动 | 域名/Token 字段；键盘“完成”触发，自动大写关闭 |
| 08 部署与连接 | 域名确定后 | 了解部署进度和系统权限 | 进度步骤+已等待时间；自动连接 | 进入首页已连接 | 部署失败保留在可重试态；说明域名解析/网络 | 不退出；权限弹窗说明提前给出 |
| 09 首页未连接 | 日常打开 | 一键连接 | 连接 VPN 主按钮；管理服务器次按钮 | 进入已连接 | 未获取配置/无服务器时显示引导 | 无键盘 |
| 10 首页已连接 | 连接成功 | 确认网络状态/断开 | 断开 VPN 主按钮（破坏性色）；状态图标+文案 | 断开后回未连接 | 断开失败保留状态并给重试 | 无键盘 |
| 11 首页连接失败 | 连接失败 | 理解原因并重试 | 重试主操作；查看步骤次操作 | 重试进入连接中/已连接 | 原因是权限/网络；不暴露原始英文栈 | 无键盘 |
| 12 服务器管理 | Tab 服务器 | 管理域名/配置/备份/日志 | 分组列表；危险区隔离 | 进入对应子页/展开 | 空服务器时回到开始创建；加载失败可刷新 | 列表可滚动；危险操作弹层 |
| 13 销毁确认 | 服务器危险区 | 确认不可逆操作 | 默认取消；红色确认按钮 | 销毁并回到开始设置（保留 API Key） | 忙碌禁用按钮；失败保留对象并提示 | 弹层关闭焦点回入口；取消默认 |
| 14 设置 | Tab 设置 | 查看账户、隐私、版本 | 只读/分组；OAuth 能力标“规划” | 进入对应详情 | 无强制外观开关；未配置显示未配置 | 列表可滚动 |

### 长内容/极端数据规则
- 域名/主机名允许 `overflow-wrap:anywhere` 或中间省略；不能撑出横向滚动。
- 价格始终带币种和周期（`$3.50/月`、`$0.005/小时`），备份状态明确“已关闭”。
- 错误详情默认短说明；技术日志放次级入口，避免新手直接面对主机指纹/英文异常。
- 多台服务器：首页显示当前服务器 + 可切换；超过 1 台时服务器列表按名称/状态排序；
  空列表显示“还没有服务器”与创建入口。

## 4. 关键交互规范

### 首次创建
1. **欢迎**：主按钮“开始创建我的 VPS”；次按钮“我已有 VPS”；底部说明费用与备份默认值。
2. **API Key**：安全输入字段，说明本地保存与 mode 600；键盘“完成”= 主按钮；空值禁用；
   失败显示行内错误并保留 Key；首次无线数据权限需说明“无线局域网与蜂窝网络”。
3. **价格确认**：展示套餐/地区/月费/小时费/备份关闭；主按钮写明金额；
   不预选隐藏收费项；确认前无费用。
4. **创建进度**：4 个阶段（保存 Key / 创建实例 / 等待启动与 SSH / 主机信任）；
   显示当前阶段与已等待秒数；说明通常 1–3 分钟、保持前台、不要重复点击；
   不展示伪百分比，不提供假取消。
5. **创建异常**：明确“服务器可能已创建”，显示名称/IP；主操作“重试连接”；
   次操作“销毁并重新创建”需二次确认（明确会停止旧实例计费并新建计费）。
6. **访问方式**：默认免费临时域名卡片（域名预览、自动解析、HTTPS、无需清理）；
   自有域名折叠区只有当用户主动展开才出现；Cloudflare OAuth 落地后替代 Token 字段，
   OAuth 未接入前继续提供 Token 与手动 A 记录，不显示为已可用功能。
7. **部署与连接**：4 阶段；提前说明 VPN 配置/无线数据权限；成功后自动连接；
   失败按“部署失败/授权失败/网络失败”给中文行动建议，不要求用户读日志才能继续。
8. **重新创建/销毁**：对象明确；危险操作二次确认；默认取消；成功后回到设置起点，
   保留 API Key 并停止旧实例计费。

### 日常连接
- 首页主卡状态使用 **图标 + 文本 + 色彩** 三编码；未连接/连接中/已连接/失败均有明确标题。
- 连接中显示 native 活动指示/阶段文案，禁用重复点击；成功显示“已连接”与服务/域名；
  失败显示可行动原因与重试；断开按钮在已连接状态醒目可达。
- 前台恢复/下拉刷新时刷新服务器/VPN 状态（仅更新展示，不触发连接）。
- 首页不显示 hostName/tun/raw Packet Tunnel 英文状态；这些放服务器/高级详情。

### 服务器与设置
- 服务器管理按任务分组，行内显示当前值摘要；进入子页后保留返回导航。
- “销毁服务器”放在独立 danger zone；底部确认弹层写明名称/IP、停止计费、数据删除、
  本机记录移除；取消为默认动作；销毁后回到设置起点并保留 API Key。
- 设置页说明本地状态存储位置、无账号、无遥测、权限用途；Cloudflare OAuth 未接入时标“规划”，
  不让用户误以为已有 OAuth 登录；不增加应用内深浅色开关。

## 5. 语义令牌

> 稿件值为 sRGB 参考；实现优先使用系统动态语义色/Asset Catalog（Any/Dark/High Contrast）。
> `textSecondary` 使用自定义动态语义（或 `label` 降级），不要直接用未验证的系统 secondaryLabel
> 承担必要信息；品牌蓝只用于主操作/选中/强调，不替代系统成功/警告/错误色。

| 角色 | 浅色参考 | 深色参考 | 系统 API / 实现映射 | 用途 |
|---|---|---|---|---|
| canvas | `#F2F2F7` | `#000000` | `systemGroupedBackground` / `systemBackground` | 页面底色 |
| surface | `#FFFFFF` | `#1C1C1E` | `secondarySystemGroupedBackground` | 卡片、列表、tab bar |
| raised | `#FFFFFF` | `#2C2C2E` | `tertiarySystemGroupedBackground` | 弹层内卡片/突出表面 |
| textPrimary | `#111318` | `#FFFFFF` | `label` | 标题、正文 |
| textSecondary | `#5B6472` | `#B7BEC9` | 自定义动态语义，回退 `secondaryLabel` 仅非关键 | 说明、辅助信息 |
| separator | `#D0D5DD` | `#38383A` | `separator` | 装饰分隔，不单独承担控件边界 |
| controlBorder | `#7D8796` | `#627083` | 自定义动态/高对比资源 | 输入框/可选控件边界 |
| accent | `#0066CC` | `#4DA3FF` | 品牌动态 Asset（或系统 tint；需验证对比） | 主按钮底、链接、选中 |
| onAccent | `#FFFFFF` | `#061426` | 与 accent 配对 | 主按钮文字/图标 |
| accentSoft | `#E6F0FF` | `#123B63` | 动态 Asset | 信息条/选中背景 |
| onAccentSoft | `#004A99` | `#8FC7FF` | 与 accentSoft 配对 | 信息条文字/图标 |
| success / soft | `#1B7F4B` / `#E7F5EC` | `#5BD68A` / `#123B26` | `systemGreen` 适配 + 验证对比 | 成功状态 |
| warning / soft | `#8A5A00` / `#FFF4D6` | `#FFB84D` / `#3A2B0C` | `systemOrange` 适配 + 验证 | 等待/注意 |
| error / soft | `#B42318` / `#FDECEA` | `#FF7B72` / `#3A1717` | `systemRed` 适配 + 验证 | 错误/破坏性操作 |
| brandNavy | `#061426` | `#061426` | Logo/启动页素材专用 | 品牌图形，不用于正文 |

### 对比度验证（设计稿 sRGB 配对，WCAG 目标：普通文字 4.5:1，大字/重要边界 3:1）
| 配对 | 浅色 | 深色 |
|---|---:|---:|
| textPrimary / canvas | 16.65 | 21.00 |
| textPrimary / surface | 18.58 | 17.01 |
| textSecondary / surface | 5.98 | 9.09 |
| textSecondary / canvas | 5.36 | 11.22 |
| onAccent / accent | 5.57 | 7.04 |
| accent / surface | 5.57 | 6.48 |
| success / surface | 5.02 | 9.26 |
| warning / surface | 5.93 | 9.90 |
| error / surface | 6.57 | 6.75 |
| controlBorder / surface | 3.63 | 3.37 |
| onAccentSoft / accentSoft | 7.49 | 6.43 |

### 高对比 / 减少透明度 / 减少动态
- **高对比**：提供 `accessibilityContrast == .high` 变体；文字保持纯 `label`/高对比前景，边框加粗到 2pt，
  主按钮保持实色底与高对比文字；不用低对比装饰线表达状态。
- **减少透明度**：关闭玻璃/发光/半透明叠加，使用不透明 `surface`/`raised`，弹层遮罩可保持静态深色；
  不依赖透明差异传递层级。
- **减少动态**：移除脉冲/位移/旋转动画；阶段切换瞬时或短淡入，保留文字阶段与已等待秒数；
  加载使用系统活动指示或静态“进行中”文字。
- **深色模式**：跟随系统外观；不提供应用内强制外观开关；验证系统背景/键盘/弹层与品牌 logo 适配。

## 6. 布局、字体与动效令牌

- 屏宽基准：320pt（SE1）～393pt（现代 iPhone）；左右屏边距 20pt（320pt 紧凑卡 16pt）；
  卡片内边距 16pt（紧凑 13–14pt）；卡片间距 12–16pt。
- 圆角：卡片 16pt；控件/按钮 14pt；输入框 12pt；底部弹层顶部 24pt。
- 触控：主按钮高度 50pt（最小 44pt）；次按钮/输入 ≥44pt；行列表行高 ≥56–64pt。
- 字体：系统字体（SF Pro + PingFang SC），支持 Dynamic Type；建议层级：
  Large Title 28/34 bold；Title 22/28 bold；Body 17/24；Button 17 semibold；
  Secondary 15/20；Caption 12–13/18；字段标签 12 semibold、字距 +0.03em。
- 动效：屏幕/卡片过渡 200–250ms ease-out；状态切换不依赖动画表达结果；
  `Reduce Motion` 时取消位移/缩放/脉冲。
- 图标：实施时使用 SF Symbols（如 `house`, `server.rack`, `gearshape`, `checkmark.circle.fill`,
  `exclamationmark.triangle.fill`, `key.fill`, `globe`, `lock.fill`, `link`, `externaldrive`,
  `doc.text`, `trash`, `chevron.right`, `arrow.clockwise`），并验证 iOS 15 可用性/fallback；
  设计稿中的线条 SVG 仅为结构示意，不冒充 SF Symbols 渲染。

## 7. 设计稿覆盖与验证

### 视觉稿覆盖
- 01 开始使用；02 连接 Vultr 默认；02b API Key 错误；03 确认套餐；04 创建进度；
  05 创建后连接失败恢复；06 配置访问方式（临时域名）；07 自有域名（OAuth 目标 + Token 兜底）；
  08 部署与连接进度；09 首页未连接；10 首页已连接；11 首页连接失败；12 服务器管理；
  13 销毁确认底部弹层；14 设置。
- 浅色全览：`screens/00-overview-light.png`；深色全览：`screens/00-overview-dark.png`；
  单页：`screens/01-screen.png` … `screens/14-screen.png`；关键深色：`04/06/09/10/12/13-dark.png`。
- 令牌/组件/320×568 紧凑检查：`easynet-tokens.html`、`screens/15-tokens-light.png`、`15-tokens-dark.png`。

### 已验证（设计稿层面）
- 用 Chrome Headless 实际打开 HTML 并导出 PNG，人工检查了全览/关键单页/深色/令牌板；
  无文字溢出或横向滚动（07 自有域名初稿曾有裁切，已收紧内容并复验）。
- 对比度按上表 sRGB 配对计算（脚本计算，非实机取色）。
- 320×568 紧凑视觉检查在令牌板中以静态稿呈现：域名可换行、三标签均分、主按钮可达。

### 尚未验证（不得当作已通过）
- 真机/模拟器 Swift/NSH 控件尺度、系统键盘、Dynamic Type 最大档、VoiceOver 朗读顺序、
  焦点返回、减少动态/透明度/高对比系统开关、横屏与 RTL、iPhone SE 1 真机性能/内存。
- 设计稿中的 HTML/CSS 不是生产 NSH 组件；`nsh` 当前组件能力（如原生 tab bar、SF Symbols、
  sheet 动效）需在实现阶段验证并按平台 API 适配。

## 8. 实施建议与依赖（不等于已获实施授权）

### Phase 0 — 令牌与低成本体验修正（无需新后端）
- 建立共享语义令牌/组件：按钮高度、输入高度、正文/说明字号、错误/成功/状态样式；
- 把首页就绪卡片的访问域名持久化并在重启后展示（需本地 UI metadata 或由服务器列表返回）；
- 补齐连接中/断开失败/刷新状态；保留现有单页结构即可先落地。

### Phase 1 — 向导与错误恢复打磨
- 按视觉稿重排开始/Key/套餐/创建进度/域名/部署进度/恢复页；
- 明确价格确认、权限提示、临时域名优先、自有域名折叠、OAuth 规划标识；
- 增加“销毁并重新创建”二次确认与销毁后返回起点（保留 API Key）。

### Phase 2 — 原生导航与服务器设置分组
- iOS 引入标准 tab bar（连接/服务器/设置）与导航栈；服务器详情拆分域名/DNS/备份/日志/
  危险区；Android/macOS 用平台对应导航模式复用 IA；
- 页面刷新/前台恢复同步 VPN 状态；支持多服务器切换（若保留多服务器能力）。

### Phase 3 — Cloudflare OAuth 与跨平台验收
- 先创建/验证 Cloudflare OAuth client（private 联调→public 需域名 TXT 验证，public 不可逆），
  将自有域名区从 API Token 升级为“通过 Cloudflare 登录”，Token/手动保留兜底；
- 在 iPhone SE 1（iOS 15.8.8）、iPhone SE 3、Android 模拟器/真机、macOS 上做真机验收与
  VoiceOver/Dynamic Type/深色/高对比/减少动态测试。

### 已确认的产品决策（2026-12-19）
1. **导航**：采用三标签导航（连接 / 服务器 / 设置）替代当前单页“高级”切换。
2. **Cloudflare OAuth**：立即创建 OAuth client；接受 public client 不可逆升级；只使用免费
   DNS 权限（`zone.read`、`dns.read`、`dns.write`），不启用任何收费功能。建议先创建
   private client 完成联调，再通过域名 TXT 验证升级 public。
3. **多服务器**：支持多服务器列表。目标交互：
   - **连接**标签：显示当前活动服务器；顶部/卡片提供服务器切换入口（底部弹层列表），
     切换只改变当前目标，不自动连接；连接/断开只作用于当前活动服务器；同一时间只连接一台。
   - **服务器**标签：服务器列表，每行显示名称/别名、host 或域名、状态（运行中/未获取配置/
     需要处理）、当前活动标记；顶部“＋ 添加服务器”；空状态提供“创建 Vultr 服务器 / 我已有 VPS”。
     点击进入服务器详情（域名与 DNS、部署与配置、备份、日志、危险区）。
   - 连接状态保存在每个服务器条目上；删除/销毁当前活动服务器后自动选择下一台或回到空状态。
   - 列表需处理长名称、多台服务器、加载/刷新失败与离线缓存展示；危险操作只针对当前服务器。
4. **双语**：首版 UI 提供简体中文 + English；跟随系统语言/系统应用语言设置，不增加应用内
   语言切换开关；后续可增加更多语言。字符串使用本地化 key（不拼接句子），时间/数字/货币
   使用系统 locale 格式；Rust bridge 错误逐步改为稳定错误码/可本地化 key，UI 负责本地化文案。
   详见 `localization.md`。

### 未决问题
1. 临时域名是否长期作为默认兜底，还是正式引导用户绑定自有域名？
2. 后续支持的其他语言优先级与翻译流程（首版先中/英）。

## 9. 交付文件索引

```text
docs/design/ux-ui/
├── README.md                     # 本规范（IA、状态矩阵、令牌、验收、阶段）
├── easynet-redesign.html         # 14 个界面/状态的可打开静态视觉稿（支持 theme/screen 参数）
├── easynet-tokens.html           # 令牌、组件状态、320×568 紧凑检查
└── screens/
    ├── 00-overview-light.png / 00-overview-dark.png / 00-contact-sheet.png
    ├── 01-screen.png … 14-screen.png
    ├── 04/06/09/10/12/13-dark.png
    └── 15-tokens-light.png / 15-tokens-dark.png
```

> 本设计交付仅包含 `docs/design/ux-ui/`，未改动生产 UI/原生代码；如需进入实现，请确认阶段范围。

## 10. Apple 原生化打磨与实施记录（2026-12-19）

### 官方依据（本次重新核验，DocC JSON 均 HTTP 200）
- [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons)、[Text fields](https://developer.apple.com/design/human-interface-guidelines/text-fields)、[Layout](https://developer.apple.com/design/human-interface-guidelines/layout)、[Typography](https://developer.apple.com/design/human-interface-guidelines/typography)
- [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)、[Color](https://developer.apple.com/design/human-interface-guidelines/color)、[Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode)、[Materials](https://developer.apple.com/design/human-interface-guidelines/materials)

### 逐页面打磨（已实现）
- **连接**：顶部只保留一处全局 VPN 状态徽标，就绪卡片移除重复的 VPN 行与重复状态；访问域名、服务器、权限提示、连接/断开主操作形成清晰层级；连接中显示禁用态与“正在连接…”，错误态提供“重试连接”；按钮/徽标颜色通过响应式函数即时更新，不再依赖切换 Tab。
- **首次引导**：开始页增加欢迎说明卡；API Key 标签简化为 `Vultr API Key`；套餐确认与免费临时域名各自放入分组卡片；保留价格、备份关闭、权限和敏感域名命名提示；正文 13pt、脚注 12pt。
- **服务器**：列表卡片两行显示名称/状态徽标与域名（无域名则显示地址）；手动添加、连接与诊断、部署与配置、移除服务器、日志与输出统一为 iOS 风格可展开行（52pt 触控高度、展开状态可读、默认折叠）；危险操作独立分区且两步确认；旧服务器访问域名可从本机配置恢复并持久化。
- **设置**：SSH 凭据保持直达；Cloud/BYOC、Cloudflare DNS、成本记录默认折叠，头部显示当前状态摘要（已配置/未配置、域名、条数/合计）；关于与隐私说明保持顶部；所有字段标签支持中英双语。
- **全局视觉**：卡片 16pt 圆角、按钮/输入 12pt 圆角、主操作按钮 44pt 最小高度、分组间距 12pt；正文 13–14pt、分节标题 16pt、字段标签 12pt；跟随系统亮/暗外观，不新增应用内外观开关；强调色/边框/背景继续使用 NSH 语义主题 class（不硬编码历史 Apple 蓝）。

### 证据边界
- 设计稿（`easynet-redesign.html`、`screens/`）是 sRGB 静态参考，不是原生控件渲染证据。
- 已由 iOS 真机暗色模式截图验证连接页、服务器页、设置页结构与状态切换；**浅色模式、高对比度、减少透明度、Dynamic Type 大字号、VoiceOver 全流程、iPhone SE 1 紧凑布局仍需逐项实机验证**。
- 当前底部标签为共享 NSH 自定义标签栏，未使用系统 `UITabBar`/Liquid Glass；`nsh/mobile` 的 `TabBar` 可在后续 iOS 专用增强中评估（需保留测试与 Android/macOS 回退）。
- 交互逻辑由 `app/ui/App.test.tsx` 12 个测试覆盖（含状态颜色即时更新、权限提示、长文本、域名恢复、多服务器切换）。
