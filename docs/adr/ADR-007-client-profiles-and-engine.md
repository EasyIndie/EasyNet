# ADR-007：通用客户端 profile、订阅存储与统一引擎边界

- 日期：2026-12-19
- 状态：accepted（Phase 0 契约）
- 关联：[ADR-006](ADR-006-client-stack.md)

## 背景

EasyNet 客户端目前只连接自己 SSH 管理的服务器，profile 是服务器生成的客户端配置
文件。下一阶段需要支持第三方订阅 URL / 二维码导入、节点选择、刷新、自有服务器订阅
链接/二维码导出，并执行第三方配置中经过安全净化的 inbound / route / dns 子集。

同时需要保留将来切换统一客户端引擎（sing-box 默认，后续可评估 mihomo / Xray）
的能力，避免把 sing-box 专有格式写死在 UI、桥接和本地状态中。

## 决策

1. **服务器 inventory 与导入 profile 分离**：新增 `<state>/subscriptions/<id>/`
   本地存储，权限 0700/0600；不修改服务器 inventory 和 metadata v1。
2. **导入/导出仅使用订阅 URL 与二维码**：不支持配置文本/本地文件导入导出，不做系统
   文件分享；自有服务器也只导出三种订阅链接与二维码。
3. **执行第三方配置语义**：sing-box JSON 保留并执行 `inbound` / `route` / `dns` /
   `experimental` 与远程 `rule_set`；只做平台 TUN 必需的最小适配和节点直连绕过，并在导入时明确提示被剥离字段。
4. **引擎边界**：`Engine` 抽象包含引擎 ID、能力声明、验证/渲染/运行；`vpn.prepare`
   返回 `{engine, config}`，宿主按引擎分派；Phase 1/2 只实现 sing-box，后续按平台
   spike 后再接入第二引擎。
5. **协议策略**：只连接安全与抗 DPI 双高协议；服务端已实现但未双高的 SS2022 支持并
   强提示风险；服务端已实现但当前引擎不支持的 XHTTP/AWG 标注不支持连接；未双高且
   服务端未实现的协议直接不支持。
6. **Clash YAML**：首期由 sing-box adapter 支持子集转换，未支持字段在 preview 中明确
   提示；若后续接入 mihomo 可原生执行 Clash 配置。
7. **刷新与节点选择**：手动刷新 + 打开时按需刷新，不做后台定时；节点选择只修改安全
   的入口出站，不重写净化后的第三方 route/dns。

## 影响

- 需要新增 `core/src/profiles/` 和 `profiles.*` bridge 方法；iOS/Android/macOS 宿主
  增加二维码展示/扫描和链接复制能力。
- sing-box 配置准备逻辑要从“替换 TUN/DNS/路由”演进为“保留导入语义 + 最小平台适配”，
  需真实引擎校验和真机 spike。
- 后续第二引擎工作独立评估，不阻塞首期 sing-box 交付。
