# 协议升级兼容性验证（2026-12）

环境：临时 Vultr Debian 13 测试 VPS（测试后销毁），标准部署启用 Xray+Reality 与 Hysteria2。
订阅与客户端均来自当前仓库，测试域名是临时 `sslip.io` 域名，不包含生产信息。

## Hysteria2 2.14.1（#29）

- 候选：`hysteria-linux-amd64`，SHA-256 `365d2ad2c8c3c5318930ed85f9ed2c204154af4159da327d44253f66fc200115`；
  `hysteria-linux-arm64`，SHA-256 `01dc94b66fbe0b59e8ccfcc9884bf86436f705aa85d5ad91b41e4392edc2ac18`。
- 在测试 VPS 仅替换 Hysteria2 二进制并重启，保留原配置、端口、证书、认证与订阅。
- 结果：升级前、升级后及回滚后，旧 sing-box 1.14.2、新 sing-box 1.14.12 和
  Mihomo 1.19.36 均通过 TCP 请求（HTTP 200）；新旧 sing-box 均通过 UDP DNS 转发；
  服务重启后连接恢复。回滚后原件哈希与运行服务恢复。
- 结论：升级到 2.14.1，未同时更换 Xray。

## Xray REALITY 26.12.22（#30）

- 候选：Xray 26.12.22。仅替换 Xray 二进制并重启，保留原配置、UUID、REALITY 密钥和订阅。
- 实测结果：

| 客户端 | 旧服务端 26.3.27 | 新服务端 26.12.22 |
|---|---|---|
| sing-box 1.14.2（当前客户端内核） | 通过 | 握手失败 |
| sing-box 1.14.12（候选） | 通过 | 通过 |
| Mihomo 1.19.36 默认订阅 | 通过 | 握手失败 |
| Mihomo 1.19.36，`support-x25519mlkem768: true` | 通过 | 通过 |

- 回滚到 26.3.27 后，全部客户端重新通过。默认 TCP 配置下，仅 TCP 可用（UDP 受限）网络
  仍可通过 Reality 转发；该场景由测试期间禁用的 Hysteria2 已验证。
- 结论：**保留 REALITY，但暂不升级服务端到 26.12.22**。继续固定 Xray 26.3.27。
  Clash 订阅开始显式输出 `support-x25519mlkem768: true`，为 Mihomo 1.19.36 兼容做准备。
  将来升级 Xray 前，必须先把 sing-box/libbox 1.14.12 发布到三端并完成内测，
  Mihomo 用户需要 1.19.36 或兼容版本；Shadowrocket 等第三方客户端仍待真机验证。
  旧版 sing-box 1.14.2 和未启用兼容选项的 Mihomo 不会进入自动升级，需先给出迁移路径。

## 客户端内核候选（#25）

- 候选版本：sing-box / libbox 1.14.12（上游提交 `68c269c0f816ab3740a29f8531ba544e56694506`），
  Mihomo 1.19.36；预编译 libbox 发布为 `libbox-v1.14.12-r1`，三平台归档 SHA-256 已固定到
  `tools/libbox.py`。
- 配置检查与真实连接分开记录：`sing-box check`、`mihomo -t` 和生成的三种订阅解析通过；
  真实连接在临时 VPS 上验证旧版和新版 sing-box、Mihomo，TCP HTTP 请求均返回 200，
  sing-box 1.14.2 与 1.14.12 的 UDP DNS 转发通过；服务重启/回滚后新客户端重新连接通过。
- 客户端分发仅在 TestFlight 内测与 Google Play internal 范围内验证，未做正式上架；内测上传版本与限制见[移动端发布记录](../mobile-release.md)。
