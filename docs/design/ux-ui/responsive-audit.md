> 注：本文记录 v0.9.1 之前的响应式审计（旧 760pt 居中方案）。当前统一自适应布局系统（侧边栏 + 分级分栏 + 根节点 safe area/keyboard + TV/watch idiom）见 [`adaptive-layout.md`](./adaptive-layout.md)。

# 响应式 UI 审计（2026-12-19）

## 范围与方法

在 NSH headless 引擎中遍历布局树（`layoutTree`），检查横向溢出、横向截断、固定浮层与内容的关系、
触控目标尺寸和阅读宽度，并对照当前 Apple Human Interface Guidelines：

- [Layout](https://developer.apple.com/design/human-interface-guidelines/layout)
- [Tab bars](https://developer.apple.com/design/human-interface-guidelines/tab-bars)
- [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons)
- [Inputs](https://developer.apple.com/design/human-interface-guidelines/inputs)
- [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)

访问日期：2026-12-19。

覆盖状态：

- 连接页：已就绪服务器、多服务器切换条、连接卡片
- 首次使用向导：Vultr API Key 步骤、展开自己的域名设置
- 服务器页：折叠/展开、手动添加（含端口/用户）、连接与检查、部署、日志、移除、备份列表
- 设置页：SSH、Vultr 云账户（受管实例、套餐、确认创建）、Cloudflare DNS（区域/服务器/主机名/手动）、费用与账单
- 上述页面滚动到底部后的固定栏避让

覆盖尺寸与方向（pt）：

| 视口 | 设备场景 | 结果 |
| --- | --- | --- |
| 320×568 | iPhone SE 1 竖屏 | 无横向溢出；表单与账单指标单列 |
| 375×667 | iPhone SE 2/3 竖屏 | 无横向溢出 |
| 390×844 | iPhone 14/15 竖屏 | 无横向溢出 |
| 430×932 | iPhone Pro Max 竖屏 | 无横向溢出 |
| 568×320 | 小屏手机横屏 | 无横向溢出；紧凑顶栏 |
| 844×390 | 现代手机横屏 | 无横向溢出；紧凑顶栏 |
| 768×1024 | iPad 竖屏 | 无横向溢出；内容限宽 760；顶栏 Tab |
| 1024×768 | iPad 横屏 | 无横向溢出；内容限宽 760；顶栏 Tab |

检查同时覆盖中文与英文文案。横向服务器切换条是刻意保留的横向滚动区域，其中被裁剪的后续卡片
属于预期行为；其余页面均未发现横向溢出或非预期横向裁剪。

## 发现的问题与处理

| # | 问题 | 影响 | 处理 |
| --- | --- | --- | --- |
| R1 | iPad 上卡片随视口拉宽到 730–954pt | 长文本行过长、阅读和扫视困难 | 全平台内容容器 `maxWidth: 760` 居中；iPad 与桌面保持一致阅读宽度 |
| R2 | iPad 使用手机底部悬浮胶囊 Tab | 与 iPadOS 原生顶部 Tab 模式不一致，且底部占用视线 | 宽度 ≥ 700pt 使用顶部玻璃胶囊栏（标题、状态、Tabs），移除底部栏；内容仍从玻璃下方滚动 |
| R3 | 费用与账单的两张汇总卡在 320–430pt 仍并排 | 单卡内部文字宽度仅约 97–125pt，说明文字频繁换行 | 宽度 < 480pt 时两张指标卡纵向全宽堆叠；横屏与平板保持并排 |
| R4 | DNS 可选芯片（区域、主机名、目标服务器）高度低于 44pt | 触控目标偏小，不符合 HIG 最小点击区域 | 全部设 `minHeight: 44` 并垂直居中 |
| R5 | 横屏紧凑顶栏 Tab 高度 34pt | 触控目标偏小 | 统一到 44pt；胶囊内边距收紧，内容顶部预留 64pt |
| R6 | 悬浮底栏/顶栏覆盖内容时，位于其下方的按钮被玻璃胶囊拦截（设置页 DNS 操作按钮点击无反应） | 用户误以为按钮可点，实际触发了 Tab 点击 | 改为在布局流内保留悬浮胶囊区域：Scroll 视口结束于底栏上方、顶部栏下方，内容不再从可点击胶囊下方经过；保留玻璃高光与悬浮间距，彻底消除遮挡误触 |
| R7 | 横屏顶栏右侧 Tabs 在自动宽度行中被压缩到 16pt，文字换行/贴边 | 顶部右侧按钮不可读、难以点击 | 改为 `flexGrow: 1 / flexBasis: 0 / maxWidth: 440 / marginLeft: auto`，每个 Tab 约 145pt，文字单行显示；新增宽度回归断言 |

## 统一调整

- 三种导航形态：
  - 桌面：固定顶栏 + 分段 Tabs
  - 手机横屏 / 平板：顶部悬浮玻璃胶囊栏（含 Tabs），无底部栏
  - 手机竖屏：标题随内容滚动，底部悬浮玻璃胶囊 Tabs
- 全平台内容最大宽度 760pt 居中；手机竖屏仍为全宽（受左右安全区与内边距约束）
- 小屏（< 480pt）表单字段、输入框+按钮、账单汇总卡统一单列
- 可点击卡片/芯片最小高度 44pt
- 滚动内容可延伸到玻璃栏下方，但底部保留足够滚动余量

## 验证

- `nsh check` 通过
- `nsh test`：21 个测试通过，新增断言覆盖：
  - 账单汇总卡在窄屏纵向堆叠且等宽
  - DNS 区域/目标/主机名芯片高度 ≥ 44pt
  - 横屏顶部 Tab 高度 ≥ 44pt、内容占满视口
  - 平板使用顶部栏、无底部栏、内容宽度 ≤ 760pt
- Bats 发布与私有标识检查通过
- 多视口布局树审计（中/英）无非预期横向溢出或裁剪
