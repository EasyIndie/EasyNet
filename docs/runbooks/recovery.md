# 备份、迁移与运维

以下命令使用同一台设备上的 `easynet-controller`。示例中的 source、target 是库存名称，目标机需要明确授权覆盖。生产环境先在测试 VPS 完成 compat 验收。

## 在 App 中迁移

1. 在源机的“备份 / 恢复”中创建备份，选中加密归档。分别使用“导出所选加密备份”和“单独导出恢复密钥”。只使用可信存储位置，两份文件分开保管。
2. 新设备尚未添加服务器时，直接在连接页点击“导入备份和密钥”。已有服务器时，在“备份 / 恢复”中点击同名按钮。先选择 JSON，再选择密钥文本。导入仅写入本地，拒绝错误密钥和冲突的同名归档。
3. 导入后，添加或选择目标服务器，确认 SSH 指纹并完成只读预检。在“备份 / 恢复”中切换到原服务器的备份来源。选择归档后，核对确认面板上的来源、归档、目标名称和主机，确认覆盖才会执行远程恢复。备份来源即使已从服务器清单移除，也可通过本机备份目录找到。
4. 需要脱离 App 连接时，先获取当前服务器配置，再选择导出 Hysteria2 YAML。该文件包含明文凭据。

App 导出的 JSON 包含 v2 清单和 Base64 密文，密钥文件是原始 32 字节密钥的 Base64 文本。Base64 不提供保密性。App 文件选择器仅接受该配对格式，与下文 CLI 的原始文件不同。为限制 JSON 跨端传输的内存开销，App 可移植归档的密文上限为 8 MiB。较大的归档应通过 CLI 迁移。

## 备份与离线密钥

```sh
easynet-controller backup create source
easynet-controller backup verify source
easynet-controller backup export-key source /Volumes/Offline/source.key
```

将状态目录下 `backups/source/` 内同名的 `.enb` 和 `.json` 一起保存。另存恢复密钥，文件为 32 字节原始二进制，禁止提交或与归档放进同一共享位置。导出拒绝覆盖。校验成功只证明本地归档可读，请在销毁前另行检查备份时间、主机身份、离线副本和密钥。CLI 未配置平台密钥时，须保护整个状态目录。

## 退役协议迁移

在原机运行 `easynet migration-status`。输出只反映已启用的 metadata 与加载的内核模块。若版本为 unknown，请核实系统包和已加载模块，不能据此判定漏洞已修复。

先创建、校验并单独保存源机备份及恢复密钥。下面的预览仅使用本地归档，既不连接目标也不修改备份。

```sh
easynet-controller backup restore target latest --backup-server source --dry-run --migrate-to compat
```

预览中的 legacy 和 supported 表示归档里有相应的 metadata 文件。即使节点禁用也可能有文件。没有替代节点时，保留原机并先在隔离的测试目标上验证。混合部署也要确认新节点可以独立转发，不能仅凭服务处于 active 状态清理。

仅在确认覆盖目标后，指定预览过的归档文件名并去掉 `--dry-run`。迁移会在内存副本里移除旧选择，写入指定 profile，保留旧配置、metadata、订阅路径和密钥。已有安装会先在本地创建并校验目标机回滚备份。请记录输出的归档名，此时 latest 可能已经改变。

如果中断，保持原机运行，停止切换 DNS 或清理旧节点。核对目标机和归档名后，用变更前的程序版本与原归档恢复原有协议。当前版本不会重新安装已退役协议。恢复不是原子操作，需另行验证实际连接和订阅。通过目标客户端实测之前不要停用旧服务。

## 停用旧服务

先运行 `easynet retire shadowsocks` 或 `easynet retire wireguard` 预览服务名和 UFW 规则。逐项确认属于本项目，端口没有被其他应用或防火墙策略共用，特别注意共享的 wg0。没有受管记录、归属不明或原节点是唯一可用连接时，不执行停用。

确认已独立保存可恢复备份、替代节点的真实连接成功、用户已切换后，在预览命令后添加 `--verified-backup-and-connection` 才执行。该操作停用所选服务并归档 metadata。共享包、系统隧道配置与密钥文件保留，不自动清除。通过标准部署刷新订阅并复查原客户端。若中途失败，检查服务、端口及归档，按上一节恢复。

## 新设备恢复

在新状态目录下按原名还原 `backups/source/`。先导入恢复密钥，再检查目标主机指纹、只读预检结果和覆盖计划。导入时验证最新 v2 归档，拒绝替换已有密钥。v1 的 `.tar.gz` 和 JSON 也可以直接恢复，旧归档未加密，建议恢复后重新备份。

```sh
easynet-controller backup import-key source /Volumes/Offline/source.key
easynet-controller backup verify source
easynet-controller server check target
easynet-controller backup restore target latest --backup-server source --source .
easynet-controller status target
```

在目标机接管域名时更新 DNS，核对没有指向旧主机的 A 或 AAAA 记录。检查证书、订阅、已启用的协议服务及实际代理出口。恢复会覆盖目标机的环境、受管状态、协议配置、证书和密钥，并重新执行部署。不要把带有生产域名的备份直接用于临时测试。

## 独立 Hysteria2 客户端

```sh
easynet-controller profile fetch target
easynet-controller profile hysteria2 target ./client.yaml
hysteria client -c ./client.yaml
```

第二步离线读取已拉取的 sing-box 配置，仅接受一个启用 TLS 校验的 Hysteria2 节点。YAML 使用固定 UDP 端口，SOCKS5 仅监听本机 1080 端口。输出含明文认证信息，文件权限 0600，禁止公开。

## 云用量与防火墙

```sh
easynet-controller cloud usage target
easynet-controller cloud billing
easynet-controller cloud firewall target
```

用量与防火墙查询面向 CLI 创建的受管实例。用量按 Vultr 返回日期显示进出字节。空数据代表厂商尚未提供样本，缺失日期不补零。不要用流量计数器推算实际账单。

`cloud billing` 使用当前 CLI 的 Vultr 账号，输出账户余额、待结算费用以及最近最多 20 条账务记录。待结算明细仅取第一页，最多 100 条。不按 IP 或描述推断单台实例的费用。手工记账及套餐报价独立于云账单，完整账期和最终金额以厂商账单为准。

`cloud firewall target` 只读取当前绑定的组 ID。切换由用户在 Vultr 控制台完成。切换前检查 SSH、VPN、HTTPS 及证书验证所需端口，并保留控制台救援渠道。

在 App 的受管服务器“连接与检查”中，可加载 Vultr 最近 7 条按日流量记录。设置页继续展示账户级账单。旧 CLI 的 `cost add/list/remove` 和本地记录保留，`cloud create --record-cost` 只提示已废弃，不会写入套餐标价。

## 维护与日志

在服务器的“连接与检查”面板确认目标后可重启全部受管服务，或输入准确版本标签及可信发布包 SHA-256 执行升级。升级流程见[升级与回滚](upgrade.md)：升级前校验当前协议配置、版本标签、摘要和快照条件；快照包含安装目录、协议二进制、配置与 metadata；更新脚本后逐个协议安装、重启、校验配置、做真实握手/转发探测并核对服务状态；失败时恢复项目、二进制、配置和服务。日志和状态输出不包含密钥、订阅路径或 .env 内容。

从包含日志修复的构建开始（0.13.1 正式包尚未包含），以下命令读取一次后退出，可用于旧版服务器。

```sh
easynet-controller logs target        # 六个核心服务合计最近 40 条
easynet-controller logs target hy2    # 指定服务最近 120 条
easynet-controller logs target deploy # 最近 120 行部署日志
```

需要实时跟踪时，在服务器上使用 `easynet logs`，按 Ctrl-C 停止。分享日志前请注意，实时跟踪的原始输出没有客户端脱敏保护。

客户端会遮盖常见的凭据、链接和私钥块。日志匹配无法识别所有机密，分享前仍需人工检查系统地址、域名与业务信息。
