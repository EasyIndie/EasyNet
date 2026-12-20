# 统一客户端引擎调研（Phase 0）

日期：2026-12-19
范围：EasyNet 通用客户端 / 第三方订阅导入导出（首期）

## 结论摘要

- **首期继续使用 sing-box**：项目已有 iOS/Android libbox、macOS helper、真实
  `sing-box check` 和配置渲染链，能原生执行 sing-box JSON 的 `inbound` / `route` /
  `dns` / `experimental`，迁移风险最低。
- **mihomo（Clash.Meta）作为第二引擎候选**：原生 Clash YAML 语义（proxies /
  proxy-groups / rules / dns）最完整，适合后续需要无损执行第三方 Clash 配置时引入。
- **Xray-core 作为协议扩展候选**：支持 XHTTP 等 EasyNet 服务端已实现的特性，且已有
  TUN 相关代码；但当前项目没有现成的 iOS/Android 统一库嵌入链，需要单独 spike。
- **AmneziaWG 没有合适的统一引擎候选**：sing-box/libbox 不支持 AWG，若后续要连接
  AWG，需要单独评估专用引擎或与 AmneziaWG 兼容的客户端库，不与本次统一引擎切换混在一起。
- Phase 0 不接入第二个引擎；先固定 `Engine` 抽象、能力声明、profile 来源格式和目标
  引擎字段，保证后续可以按平台增加运行时适配。

## 候选对比

| 维度 | sing-box | mihomo / Clash.Meta | Xray-core |
|---|---|---|---|
| 语言 / 生态 | Go，通用代理平台 | Go，Clash.Meta 内核 | Go，Project X |
| 许可证 | GPL-3.0-or-later | GPL-3.0 | MPL-2.0 |
| 本仓库现状 | 已集成：iOS/Android libbox + macOS helper；已有 `sing-box check` 和真实客户端校验 | 仅服务端生成 Clash 订阅时用 pin 的 mihomo 二进制做校验；无移动端嵌入 | 服务端只使用 Xray 作为被部署协议；客户端未集成 |
| 原生配置语义 | sing-box JSON：outbounds / inbound / route / dns / experimental | Clash YAML：proxies / proxy-groups / rules / dns / tun | Xray JSON：inbound / outbound / routing / dns / API；有 TUN inbound |
| 首期所需协议 | VLESS（Reality、非 XHTTP）、Hysteria2、Shadowsocks 2022 已在当前版本验证可用 | 文档列出 VMess/VLESS/Trojan/Shadowsocks/Hysteria2/TUIC/WireGuard 等；Clash 配置生态成熟 | 文档列出 VLESS/VMess/Trojan/Shadowsocks/WireGuard/Hysteria 等，XHTTP/REALITY 为核心特性 |
| XHTTP | 稳定文档的 V2Ray Transport 列出 HTTP/WebSocket/QUIC/gRPC/HTTPUpgrade，当前未列 XHTTP；当前 pin 版本不支持连接 | 官方文档未见 XHTTP 稳定配置；需按 pin 版本核实 | 原生支持 XHTTP |
| AmneziaWG | 不支持 | 文档为 WireGuard，不是 AWG；需核实 | 文档为 WireGuard，不是 AWG；需核实 |
| 移动端嵌入 | 官方 `experimental/libbox` + 官方脚本 `build_libbox`，本仓库已验证 iOS Packet Tunnel / Android VpnService | 无官方 libbox 等价物；ClashMetaForAndroid 通过独立 Go 模块集成，需要自建 gomobile/绑定层 | 无官方 libbox 等价物；v2rayNG 通过独立 Go 模块集成，需要自建移动绑定和平台 TUN 适配 |
| macOS 运行 | helper 二进制 + Unix socket，已验证 | 可运行二进制；Clash API/TUN 需 helper 适配 | 可运行二进制；TUN 需 helper 适配 |
| 配置校验 | `sing-box check`，本仓库 CI 已使用 | `mihomo -t`/相关二进制校验，需新增 pin 校验链 | `xray run -test` 等，需新增校验链 |
| 包体/扩展内存 | 已有最小化 libbox 构建配置，已知可控 | 需实际编译测量 iOS Extension 包体和内存上限 | 需实际编译测量 iOS Extension 包体和内存上限 |
| App Store/分发 | 当前已使用 GPL 组件并附许可证/声明 | GPL-3.0，需补充许可证与源码声明评估 | MPL-2.0，需补充声明评估 |

## 关键观察

1. **执行第三方配置语义与引擎绑定**：`inbound` / `route` / `dns` / `experimental`
   是 sing-box JSON 的原生字段。首期用 sing-box 执行 sing-box JSON 最直接；Clash
   YAML 若非无损转换，应在导入预览明确列出未执行字段，或者等 mihomo 引擎接入后原生执行。
2. **mihomo 的优势是 Clash 语义**：如果后续大量用户导入 Clash YAML 且要求保留
   proxy-groups/rules/dns 原语义，mihomo 是比在 Rust 中做大量 YAML→sing-box 转换更
   可靠的方案。
3. **Xray 的优势是 XHTTP/REALITY 生态**：EasyNet 服务端已经实现 XHTTP，当前 sing-box
   订阅渲染会省略 XHTTP；若未来要让 App 内直接连接 XHTTP，需要评估 Xray 移动端嵌入，
   并且需要重新设计平台 Packet Tunnel/VpnService 适配。
4. **移动端嵌入成本是主要风险**：sing-box 的 libbox 是现成可用的；mihomo/Xray 即使
   协议能力更强，也要额外验证 Go 编译、iOS Extension 内存/包体、Android JNI、TUN
   生命周期和 App Store 审核。不能在 Phase 1/2 把第二引擎作为交付前提。

## 建议

- Phase 1/2 只实现 sing-box adapter，但契约按多引擎设计：
  - `engine_id` 贯穿 profile、`vpn.prepare` 和 `vpn.status`
  - Engine 能力声明包含支持格式、协议、`inbound`/`route`/`dns`/`experimental`/TUN
  - 原始订阅内容保留，后续可交给不同引擎重新渲染或原生执行
- 第二引擎接入前先做独立 spike：
  1. mihomo：用 pin 版本编译 iOS 静态库/Android AAR，验证 Packet Tunnel/VpnService
     + Clash YAML 原生规则/DNS，记录包体和内存。
  2. Xray：验证 `mobile` 绑定方案、TUN 适配、XHTTP/REALITY 配置校验和 iOS/Android
     生命周期。
- 在第二引擎没有真实完成 spike 前，不在 UI 暴露无实际实现的引擎切换开关。

## 参考（官方/仓库）

- sing-box 文档：<https://sing-box.sagernet.org/>（outbound 列表、inbound、route、dns、
  experimental、V2Ray transport 文档）
- sing-box 仓库：<https://github.com/SagerNet/sing-box>（`experimental/libbox`、
  `cmd/internal/build_libbox`，许可证 GPL-3.0-or-later）
- mihomo 文档：<https://wiki.metacubex.one/>（配置协议、inbound/tun、DNS、Route Rules）
- mihomo 仓库：<https://github.com/MetaCubeX/mihomo>（Meta 分支 README、许可证 GPL-3.0）
- ClashMetaForAndroid：<https://github.com/MetaCubeX/ClashMetaForAndroid>（GPL-3.0，
  Android Go 模块集成参考）
- Xray-core 文档：<https://xtls.github.io/en/config/>（协议、TUN inbound、transport、
  REALITY/XHTTP）
- Xray-core 仓库：<https://github.com/XTLS/Xray-core>（许可证 MPL-2.0）
- v2rayNG：<https://github.com/2dust/v2rayNG>（Android Xray 集成参考，GPL-3.0）
