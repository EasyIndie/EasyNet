# EasyNet 跨平台自适应布局系统

状态：已实现（共享 NSH UI）  
代码入口：[`app/ui/layout.ts`](../../../app/ui/layout.ts)  
覆盖目标：当前 iOS / Android / macOS；设计规则同时覆盖 Linux / Windows / iPadOS，并为 tvOS / watchOS 及其他窗口尺寸预留 idiom 与尺寸分级。

## 目标

一套与设备型号、平台名称无关的布局规则，保证未来增加任何宿主时：

- 不出现固定 760dp 居中窄条、等宽卡片硬凑两列或固定像素缩放；
- 同一套信息架构（连接 / 服务器 / 设置）在最窄 320pt 手机到 4K/TV 上保持一致的层级和操作路径；
- 宽屏用桌面级导航（侧边栏/主从），窄屏用触控导航（底栏/顶部紧凑栏）；
- 安全区、软键盘、Dynamic Type、系统外观只由一个统一入口处理；
- 新页面只需使用布局令牌与组件，不再写 `platform.desktop ? ...` 或新的宽度魔法数。

## 1. 窗口分级

所有判断来自 `windowSize()`、`platform.idiom`、`platform.desktop`，不按 OS 名称分支。

| 维度 | 分级 | 阈值 |
|---|---|---|
| 宽度 | compact | `< 600` |
| 宽度 | medium | `600–819` |
| 宽度 | expanded | `820–1199` |
| 宽度 | large | `≥ 1200` |
| 高度 | short | `< 480`（手机横屏/极小窗口） |
| 高度 | regular | `480–839` |
| 高度 | tall | `≥ 840` |

## 2. 五种 Shell

Shell 由 `computeAdaptiveLayout()` 唯一决定：

| Shell | 适用条件 | 导航形态 |
|---|---|---|
| `watch` | idiom 为 watch（未来 watchOS） | 顶部紧凑图标标签栏 + 单列，`pagePadding 8` |
| `tv-tabs` | idiom 为 tv（未来 tvOS / Android TV） | 顶部 10-foot 标签栏，`textScale 1.25`、控件 60、页边距 48、最大内容 1440 |
| `sidebar` | 宽 `≥ 820` 且高 `≥ 560` | 左侧导航栏 196–232dp（品牌、VPN 状态、三标签、本地优先说明），右侧内容区 |
| `top-tabs` | 桌面宿主、宽度 `≥ 600`，或短屏横屏 | 顶部玻璃胶囊栏（品牌 + 状态 + Tabs），内容在流内避让 |
| `floating-tabs` | 其余窄屏竖屏（手机） | 滚动内容 + 悬浮底部玻璃胶囊 Tabs |

当前对应：

- iPhone / Android 手机竖屏：`floating-tabs`
- 手机横屏：`top-tabs`
- iPad 竖屏 / 小折叠屏：`top-tabs`
- iPad 横屏 / PICO 2D 面板（1281×721）/ macOS/Linux/Windows 窗口 ≥ 820×560：`sidebar`
- macOS/Linux/Windows 窗口小于 820 宽：`top-tabs`（而不是把侧边栏硬塞进窄窗口）

## 3. 内容宽度与分栏

- 页面容器统一由根布局提供：`maxWidth = contentMaxWidth`，左右 `pagePadding`，上下 `pagePaddingTop/Bottom`，子项间距 `gap`。
- 内容预算 `contentWidth = min(contentMaxWidth, 窗口宽 - sidebarWidth) - 2 × pagePadding`。
- 只有 `contentWidth ≥ 860` 且非短屏时启用分栏（`split=true`）。
- 侧栏宽度 `clamp(contentWidth × 0.34, 300, 380)`；服务器主列表宽度 `clamp(contentWidth × 0.32, 280, 360)`；主列 `flex: 1`。
- 内容最大宽度：桌面侧栏布局 1120、宽屏触控（PICO/iPad）1180、平板顶部布局 840、TV 1440、watch 全宽。超宽窗口靠最大阅读宽度保持舒适行长，不做无限拉伸。
- 各页面按信息角色分栏，而非等宽网格：
  - 连接：主连接状态/向导 + 右侧 导入配置/订阅；
  - 服务器：顶部全宽添加服务器，下方 列表 + 详情主从；
  - 设置：左「服务账户」+ 右「本机与安全」。

## 4. 令牌（`adaptiveLayout()` / `SPACING`）

| 令牌 | 手机/平板触控 | 桌面指针 | TV | Watch |
|---|---|---|---|---|
| `controlHeight` | 44 | 38 | 60 | 40 |
| `rowMinHeight` | 52 | 48 | 64 | 44 |
| `cardPadding` | 16 | 14 | 24 | 12 |
| `cardGap` | 12 | 12 | 16 | 8 |
| `switchRowHeight` / `switchCardWidth` | 82 / 158 | 82 / 158 | 112 / 200 | 68 / 全宽 |
| `inputFont` | 15 | 14 | 15×1.25 | 15 |
| `radiusCard` / `radiusControl` | 16 / 12 | 16 / 12 | 16 / 12 | 16 / 12 |

- 文本：所有显式字号/行高通过 `textSize(base)` 计算；TV 统一 1.25×，其余 1×。系统 Dynamic Type（`fontScale()`）继续由 NSH 文本层缩放；控件使用 `minHeight + padding`，TextInput 不再固定 `height`，大字号下可自然增高。
- 圆角统一卡片 16 / 控件 12；Android 仅保留 `elevation` 作为平台皮肤。
- 断点 `< 600` 的可用内容宽度算作 compact form：字段、输入+按钮、账单指标卡纵向堆叠；更宽时横向排列并允许换行。

## 5. 安全区、键盘与极端窗口

- 根节点（App.tsx）是唯一安全区/软键盘消费者：`safeAreaPadding()` 读取 `safeArea()` 与 `keyboardFrame()`，设置 `paddingTop/Right/Bottom/Left = max(safe, keyboard)`。子页面、顶栏、底栏不再各自叠加 `env(safe-area-inset-*)`，避免新旧宿主重复 inset。
- 所有滚动区域、导航栏、底部胶囊都在该安全区域内布局；iPhone 刘海/灵动岛、横屏侧边安全区、Android 手势条、桌面标题栏统一生效。
- 横屏/窄窗首屏滚动高度随顶栏变化；悬浮底栏在键盘弹出时随根 padding 上移，输入框仍可滚动到可见区域。
- 所有文本/卡片行允许换行或中间省略；禁止给含文本的容器设置固定 height；横向服务器切换条是唯一有意的横向滚动区域。
- 可折叠模块保持全宽/自适应列，展开后不影响其他列的计算。

## 6. 新页面/新平台的约束

1. 只使用 `adaptiveLayout()` / `textSize()` / `SPACING`，禁止新增 `platform.os === ...` 或按设备型号分支。
2. 页面用 `SplitLayout` 或 `app/ui/layout.ts` 的 `split/sideWidth/listWidth` 语义；禁止自行写 `maxWidth: 760`、`width: 360` 等固定布局尺寸。
3. 表单行使用 `formRowStyle()`；卡片/按钮/输入使用 `Section`、`DisclosureSection`、`PrimaryButton`、`Field`，由组件统一消费令牌。
4. 新平台宿主只需提供正确的 `platform.idiom`（phone/pad/desktop/tv/watch…）和窗口尺寸/安全区；若未来需要平台特有的导航（例如 watchOS 真正的 NavigationStack、tvOS 焦点引擎），在 `navigation.tsx` 增加对应 shell 渲染，不改各页面。
5. 修改布局后必须运行 `nsh test` 的多视口断言：320 safe-area + fontScale、390、600、768、820、1280、1600。

## 7. 自动化验证

`app/ui/App.test.tsx` 覆盖：

- 390×844：floating tabs，无横向溢出；
- 600×800 / 768×1024：top tabs，无横向溢出；
- 820×700：sidebar 出现且内容不越过侧栏；
- 1280×720：sidebar + 两栏（设置左右分组、服务器列表/详情、连接页主/副栏）；
- 1600×900：内容宽度被限制在阅读宽度内并居中；
- 320×568 + safeArea(44/34/16/16) + fontScale 1.4：滚动区域位于安全区内、底栏不越过底部安全区、输入框/按钮高度随大字号保持 ≥44。

## 8. 跨设备测试矩阵与证据等级

布局实现完成后按可用环境覆盖以下矩阵；不要求每次都在所有真机运行，但报告必须明确区分已执行与未执行项。

| 场景 | 逻辑尺寸（pt） | 布局预期 |
|---|---|---|
| 小屏手机 | 360×640 / 390×844 | 悬浮底栏、单列、compact form |
| 大屏手机 | 430×932 | 悬浮底栏、单列 |
| 平板竖屏 | 768×1024 | 顶部紧凑栏、单列/双列按预算 |
| 平板横屏 | 1024×768 | 侧边栏、单列（内容预算不足 860 时不分栏） |
| 小型桌面窗口 | 820×700 / 800×600 | 侧边栏、单列 |
| 普通桌面/PICO | 1280×720 / 1280×800 | 侧边栏 + 双栏（可用内容 ≥860） |
| 大屏桌面 | 1600×900 / 1920×1080 | 内容宽度封顶并居中 |
| 安全区/大字号 | 320×568 + safeArea + fontScale 1.4 | 根节点 safe area 生效、控件高度 ≥44 |
| 短屏横屏 | 844×390 | 顶部紧凑栏，无底栏 |

验证等级：

1. `nsh check` 与构建（不能替代运行验收）。
2. `nsh test`（headless 功能、布局树、交互断言）。
3. 模拟器/真机截图与窗口缩放交互（如 macOS / iOS 模拟器 / Android 设备）。
4. 真实设备视觉与操作验收（PICO、实体手机、桌面窗口）。

交付时使用 `PASS` / `FAIL` / `NOT TESTED` / `BLOCKED` 标注每项实际验证结果，并注明命令、设备或未验证原因。

历史审计（v0.9.1 之前）见 [`responsive-audit.md`](./responsive-audit.md)。
