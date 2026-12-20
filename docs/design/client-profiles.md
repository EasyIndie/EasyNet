# 通用客户端 profile 与导入导出契约（Phase 0）

状态：Phase 0 契约定稿，供实现 Phase 1/2 使用。日期：2026-12-19。

## 范围与决策

- 首期平台顺序：iOS → macOS → Android；Windows/Linux 后续单独计划。
- 首期默认引擎：`sing-box`；预留其他统一引擎的切换边界（见 ADR-007）。
- 导入/导出只使用**订阅 URL 与二维码**：
  - 不支持配置文本导入/导出
  - 不支持本地文件导入/导出
  - 不做系统文件分享
- 支持格式（由订阅 URL 返回内容自动识别）：
  - `singbox`：sing-box JSON
  - `clash`：Clash/Mihomo YAML 子集
  - `uri`：URI 列表或 Base64 URI 列表
- 自有服务器导出仅订阅链接 + 二维码（三种格式）。
- 第三方订阅导出来源 URL + 二维码。
- 格式由订阅 URL 返回内容自动识别，不通过文本/文件选择；URL 与二维码只传订阅链接，
  不直接内嵌大段配置。
- 二维码扫描结果必须是 `http://`、`https://` 或 Shadowrocket 导出的 `sub://` 包装 URL；
  扫描到原始配置文本或节点 URI 时返回明确错误（首期不支持）。
- `sub://` 包装会先在本地按 Base64 解码为真实 HTTPS 订阅 URL，再继续拉取；
  不存储/请求包装之外的内容，解码失败返回明确错误。
- 输入 URL 限制：仅 HTTPS（严格禁止明文 HTTP），主机解析结果必须为公网地址；手动校验每次重定向（最多 5 次，目标同样必须为公网 HTTPS），超时 20 秒，响应体上限 5 MB；支持 ETag / Last-Modified 条件请求（304 保留旧配置）；
  gzip 可解压后校验，超限拒绝；TLS 证书校验必须开启。
- 格式嗅探顺序：去 BOM/首尾空白 → JSON（`{` / `[`）→ Clash YAML（`proxies:` /
  `proxy-groups:`）→ Base64 解码（纯 Base64 且解码后是 URI 行）→ URI 列表；
  无法识别返回 `format_unsupported`。
- 刷新：手动刷新 + 打开页面按需刷新，不做后台定时刷新。
- 路由/DNS/入站：只保留安全子集：平台生成唯一 TUN 入站；第三方 `mixed`/`socks`/`http` 入站强制 `listen=127.0.0.1` 并校验端口，其他入站类型剥离；剥离 `experimental`、`services`、远程/本地 `rule_set` 与引用它们的规则、日志输出路径；执行保留的 `route` / `dns` 子集。
  不做高级路由编辑器或额外路由导入 UI。
- 协议策略见下文。

## 协议安全与抗 DPI 策略

判定维度：安全性 + 抗 DPI 探测能力是否双高。

| 协议/特性 | 服务端实现 | 双高 | 首期行为 |
|---|---|---|---|
| VLESS + Reality（非 XHTTP） | 是 | 是 | 支持并推荐 |
| Hysteria2 | 是 | 是 | 支持并推荐（提示 UDP 依赖） |
| Shadowsocks 2022 | 是 | 否（抗 DPI 较弱） | 支持，强风险提示；仅允许 2022 系列 cipher |
| VLESS + Reality + XHTTP | 是 | 是 | 当前引擎不支持连接；保留/预览，后续引擎评估 |
| AmneziaWG | 是 | 是 | 当前引擎不支持连接；保留/预览，后续引擎评估 |
| Trojan / VMess / TUIC | 否 | 否 | 直接不支持；解析识别后跳过并说明 |
| 无 TLS VLESS/VMess、关闭 TLS 证书校验 (`insecure`/`skip-cert-verify`)、明文 SOCKS/HTTP、旧版 SS cipher | — | 否 | 直接拒绝导入/连接 |

- 混合订阅：保留支持节点，返回 `skipped_nodes: [{name, protocol, reason}]`；
  没有支持节点则拒绝保存。
- `Shadowsocks 2022` 的 cipher 白名单：
  `2022-blake3-aes-128-gcm`、`2022-blake3-aes-256-gcm`、
  `2022-blake3-chacha20-poly1305`。其他 SS cipher 归类为不安全/不支持。

## 数据模型

### ImportedProfile

```json
{
  "id": "sub-<stable-hash>",
  "name": "订阅名称",
  "source_kind": "url",
  "source_url": "https://example.com/subscription",
  "source_format": "singbox",
  "engine": "sing-box",
  "created_at": 0,
  "updated_at": 0,
  "last_refresh": {
    "unix": 0,
    "etag": "",
    "last_modified": "",
    "error": ""
  },
  "nodes": [
    {
      "id": "proxy-node-1",
      "name": "节点 1",
      "protocol": "vless",
      "supported": true,
      "risk": "recommended",
      "risk_reason": ""
    }
  ],
  "selected_node_id": "",
  "warnings": [],
  "error": ""
}
```

- `source_url` 是敏感信息，不在普通列表/日志中输出；界面使用掩码，只有显式复制/二维码
  操作返回完整 URL。
- `id` 使用 `sub-` 前缀，保证与服务器 inventory id 不冲突；稳定哈希便于刷新覆盖。
- `risk` 枚举：`recommended` / `caution` / `unsupported` / `unsafe`。

### Profile raw / parsed / rendered 存储

```text
<state>/
  subscriptions/
    index.json
    <id>/
      meta.json
      raw                 # 原始订阅响应（0600）
      parsed.json         # 规范化节点/协议/风险摘要
      rendered/
        singbox.json      # 当前引擎待运行配置
```

- 目录 0700，文件 0600，原子写入，复用 `state::write_private`。
- 服务器 inventory、metadata v1 和 `<state>/profiles/<server_id>/` 不变。
- 删除 profile 时删除整个目录并更新 `index.json`。

## 引擎边界

```rust
pub trait Engine {
    fn id(&self) -> &'static str;
    fn version(&self) -> &'static str;
    fn capabilities(&self) -> EngineCapabilities;
    fn validate(&self, input: &ProfileInput) -> Result<ValidatedProfile, EngineError>;
    fn prepare(&self, profile: &PreparedProfile, opts: TunnelOptions)
        -> Result<PreparedConfig, EngineError>;
    fn check(&self, config_path: &Path) -> Result<(), EngineError>;
    fn run(...);
}
```

`EngineCapabilities` 至少声明：

- 支持的输入格式：`singbox` / `clash` / `uri`
- 支持的协议列表
- 是否支持安全白名单内的 `inbound` / `route` / `dns` 子集（`experimental` 一律剥离）
- 是否支持 TUN/proxy 模式
- 是否支持用户节点选择

`PreparedConfig` 返回 `{engine, format, config}`；UI 和宿主不拼接引擎配置。
Phase 1/2 注册表只有 `sing-box`；后续可增加 `mihomo` / `xray` adapter，未知引擎或
能力不满足时返回明确错误。

### 节点选择契约

- 导入配置默认完整执行原配置语义；节点列表用于展示/选择。
- 如果原配置已有 `selector` 且路由最终指向该 selector，用户选择只更新 selector 的
  默认/选中节点，在保留安全白名单内的 `route` / `dns` 子集的同时剥离危险字段。
- 没有安全的选择入口时（例如路由直接指向固定出站），返回只读节点列表或明确说明
  “该配置使用原始选路”，不静默改写第三方路由语义。
- URI/Base64 列表没有选路信息，由 sing-box adapter 生成包含节点的最小配置并允许选择。

## 平台 TUN 适配契约

目标：执行第三方安全白名单内的 `inbound` / `route` / `dns` 子集，同时满足 iOS Packet
Tunnel / Android VpnService / macOS System Extension 对 TUN 的要求。

### sing-box JSON

1. 过滤/净化导入的 `outbounds` / `inbounds` / `route` / `dns`；移除 `endpoints`/`experimental` 和远程 `rule_set`。
2. 如果配置已有 tun inbound：
   - 保留其字段，平台 listener 使用该 tun inbound 的选项；
   - 若平台无法接受某些字段，校验/preview 阶段报错，不静默删除。
3. 如果配置没有 tun inbound：
   - 追加最小平台 TUN inbound：
     `{"type":"tun","tag":"easynet-tun-in","address":["172.19.0.1/30"],"auto_route":true,"strict_route":false,"stack":"gvisor","mtu":1500}`
   - 保留原 inbound（如 mixed/socks/http）继续可用；
   - 将原配置中指向受支持代理入站 tag 的 `route.rules` inbound 条件扩展为包含
     `easynet-tun-in`，保证系统 TUN 流量也命中导入规则；原 tag 规则仍保留。
4. 保留净化后的导入 `dns`（缺失时使用默认安全 DNS）。
5. 平台最小必需注入：
   - 在路由规则最前插入节点服务器域名/IP 的 `direct` 绕过规则，避免节点连接经 TUN
     回环；preview 中提示此平台适配；
   - 缺少 route 时创建最小 route（`auto_detect_interface: true` 等），不覆盖已有 route；
   - 管理流量直连规则仅对自有服务器连接需要；导入 profile 保留节点绕过即可。
6. 缺少 `dns` 时使用 EasyNet 默认 DNS；存在时原样保留。

### Clash YAML

- 首期用 sing-box adapter 转换 Clash 子集：`proxies`、`proxy-groups`、基础 `rules`、
  `dns`、`mode`；未支持的规则/字段在 preview 中逐项列出，不静默丢弃。
- 如果接入 mihomo 引擎，可将原始 YAML 交给 mihomo 原生执行，避免有损转换。

### URI / Base64 URI

- URI 无 route/dns/inbound 信息，使用 EasyNet 默认 TUN/DNS/路由策略 + 节点绕过。

## Bridge 契约

### 方法列表

| 方法 | 参数 | 返回 |
|---|---|---|
| `profiles.list` | `{}` | `{profiles:[ProfileSummary]}`（URL 掩码） |
| `profiles.import` | `{url, name?}` | `ProfileSummary + skipped_nodes` |
| `profiles.refresh` | `{id}` | `ProfileSummary + skipped_nodes` |
| `profiles.select_node` | `{id, node_id}` | `ProfileSummary` |
| `profiles.delete` | `{id}` | `{message}` |
| `profiles.export` | `{id}` | `{links:[{format:"source", url, qr_payload, qr:{width,lines}}]}` |
| `subscription.server_links` | `{id}` | `{links:[{format:"uri"\|"clash"\|"singbox", url, qr_payload, qr:{width,lines}}]}` |
| `qr.scan` | `{}` | `{text}`（iOS / Android / macOS 宿主相机扫描订阅 URL 二维码；macOS 使用打包的 `easynet-qr-scan` 辅助程序，Android 使用 ZXing core） |
| `vpn.prepare` | `{id, kind?}` | `{id, engine, config}` |
| `vpn.connect` | `{id, kind?}` | VPN status payload |

兼容性：

- 现有 `server.*` / `deploy.*` / `vpn.*` 请求保持不变。
- `vpn.connect {id}` 先按服务器 inventory 解析，再按 imported profile 解析；
  `sub-` 前缀保留给导入 profile。可选 `kind: "server" | "imported"` 用于显式消歧。
- `vpn.status` 增加 `connection_kind`、`connection_id`、`engine`；保留旧 `server` 字段。
- `qr_payload` 是订阅 URL；`qr` 是共享核心生成的黑白矩阵压缩行（UTF-8 半块字符），
  由共享 UI 渲染，不把配置内容塞进二维码。

### 错误分类

- `invalid_url`：非 HTTPS、私网/本地地址、空 URL 或包含凭据的 URL
- `fetch_failed`：网络/超时/TLS/HTTP 状态异常
- `format_unsupported`：无法识别为 singbox/clash/uri
- `unsafe_protocol`：仅包含不安全协议
- `no_supported_nodes`：全部节点不支持/不安全
- `engine_unsupported`：引擎不支持的原生字段/协议
- `check_failed`：真实引擎校验失败

错误信息不包含订阅 URL 中的 token/query secret；日志只记录脱敏 URL。

## 自有服务器订阅链接契约

- 服务端在现有 `generate_subscription.sh` / `show_subscription.sh` 逻辑上增加只读
  机器可读输出（例如 JSON 模式），输出三种格式的 URL，不改变现有 CLI 文本/二维码
  行为。
- 核心通过现有 SSH 通道读取该 JSON，返回给桥接；不写入日志、不持久化到 profile 目录。
- UI 只展示/复制链接和二维码，明确提示链接含访问凭据。

## 测试与验收要求

- 解析/协议筛选/状态权限/刷新/导出/错误映射 Rust 单元测试；fixtures 使用保留域名和
  假凭据，不提交真实订阅 URL。
- 生成配置使用 pin 的 `sing-box check`；渲染规则变化必须跑真实客户端校验。
- 平台 TUN 适配必须有 iOS/Android/macOS 真机或模拟器 spike 记录；不兼容字段报错。
- 测试 VPS 验收使用用户临时创建的实例；验收结束销毁实例并清理本地订阅状态。
