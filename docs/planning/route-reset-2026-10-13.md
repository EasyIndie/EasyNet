# 2026-10-13 路线重规划

用户要求重新规划路线。本文件是当前调度入口，替代旧 G0 清单的推进顺序；历史证据、合同、已消耗授权、任务台账和最终门槛保持有效。计划不是运行授权，不自动解锁卡片。

## 目标与基线

目标仍是 Local-first、Self-hosted、BYOS/BYOC 的个人网络基础设施管理产品：部署、连接、运维、成本、备份、迁移与恢复，数据面脱离管理端仍运行。保留 Bash、现有 CLI/协议消费者与 metadata v1；Go/SQLite 沿用已接受 ADR。

所有演进留在 codex/feature/self-hosted-byos-byoc；完整 G0–G6 验收后才提出最终 main 合并。候选不实施需明确 ADR disposition，不得静默删除范围。

2026-10-14 更新：G0 台账仍85 verified /10 blocked /7 locked，不能换算产品完成率。八项选定模型方法累计通过；最终两项各完成74 epochs/70 cases，独立收敛审查接受。中间失败与消费0保留，见[修复报告](task-results/G0/native-guardian-model-resolution-2026-10-14.md)。真实 engine/GUI/权限/签名/VPN未闭合；模型支持工作已结束，当前准备可恢复feature检查点与完整hosted提案。

有效 Apple 付费会员与组织签名凭据名称已知，NE provisioning profile 缺失。只有个人开发机与 GitHub runner，无可重置独立 macOS VM。凭据编码/映射、profile、真实系统同意和 GUI 资格分别核实；CI通过不替代未观察的系统行为。

## 产品交付顺序

| 顺序 / 状态 | 工作包 | 可验证退出条件 | 阻塞处理 |
|---|---|---|---|
| 0 / ready机械整理 | 固定当前证据 | 候选、失败、消费、用量进入可恢复 feature 检查点；源码接受与测试失败同时记录 | 保留旧快照，不标 G0完成 |
| 1 / closed，model-only | 当前模型包有限收尾 | 定位实际 cleanup 原因；最小修复与定向审查；独立冻结后继一次五方法检查，全部实际到达/通过、守卫0、清理完成 | 无可行动原因则停止；本轮后继仍失败，停止本地修补链，审查实验路线可行性；不新增通用框架或重置预算 |
| 2 / active，proposal准备 | 真实 macOS 客户端资格 | 模型收尾后冻结一次完整 hosted 提案：精确 source/tool/SDK、控制与清理；独立精确归档/提取授权后真实 engine；实际 UI→engine、Connect/Cancel/Stop/Restart/窗口关闭/异常退出 | 环境不合格则保留失败并停止该路线；headless/mock 不当真实 UI |
| 3 / planned，NE外部blocked | 签名、公证、NE、最终客户端 ADR | 各候选 engine/权限/分发证据或明确 disposition；选定路线实际签名/公证；有效 profile、entitlements、系统同意、路由/DNS/VPN；G0-06.3 汇合并完整审查 G0 | 缺材料/目标保持 blocked；不能称G0基本完成；仅推进既有离线例外 |
| 4 / gate-locked | Existing VPS 管理闭环 G1 | 本地库存→可信 SSH/vault→只读预检→操作日志/锁→部署计划→复用 Bash 的 Hysteria2部署→原生导出→首部署/重复部署/断线恢复 | 专门 compat 测试 VPS与限定授权；不在个人开发机执行部署/防火墙/卸载 |
| 5 / locked | macOS 可用 MVP | 同一 Go 应用服务的 CLI/UI；连接、状态、日志、重启/升级、手工成本、加密备份与跨 VPS恢复；可安装产物及实际使用闭环 | 先一个协议/一个平台闭环，不同时重写服务端运行时 |
| 6 / locked | BYOC | 首个经 ADR评估 Provider；账号引用、地区/价格、创建/查询/销毁、云防火墙、失败资源清理与账单追踪 | 先fake adapter再实际验收；未限定账号/资源/预算不操作云资源 |
| 7 / locked | 扩展与全部 G0–G6最终验收 | 保留多协议、接管、退出/恢复、各平台任务；可选Agent/同步/原生WG逐项ADR；兼容/迁移/secret扫描/实客户端/实机/main差异评审 | 未验证标unknown；全范围完成后才开最终main合并请求并另获授权 |

本表是产品交付顺序，不重命名既有G编号。开始每包前映射原task ID、精确文件、行为、目标与授权；不提前重新冻结数百张细节。G0外部阻塞期间，提前范围仍仅 G1-01.* 本地模型/owned inventory/离线测试及 G1-02.1 fake adapter；先查既有实现避免重做，真实vault/SSH/部署不因此解锁。

## G0 收敛边界

G0要证明技术路线可交付，不开发完整客户端或通用安全实验平台。保留完整已承诺矩阵以及隔离、清理、输入、回滚门槛；不新增第二driver、通用mock、无缺陷依据诊断、逐字段SOURCE卡或重复工具研究。

当前工具包通过只解除对应实验前置，不增加真实G0 verified；随后立即转真实engine/GUI/签名/NE。A/B使用同一小案例比较，不各建完整MVP；最终候选处置由ADR据实证接受，不能以费用为由删承诺能力。

## 任务粒度与成本

- 主会话做短机械检查、状态、命令与证据整理；一次一个ready实现卡。
- 子代理只接已冻结接口、局部文件和行为例；沿用既有D/C/I/R模型映射。普通实现不默认附加审查代理；信任/权限/并发/架构/验收gate做必要独立审查。
- 每实现卡一个行为目标，通常1–3实现文件及对应测试；实现与证明该行为放同一卡。接口未定先集中决定，不边写边补合同。当前大集成包仅作为历史例外收尾。
- 输入未变复用已通过结果；修复跑受影响项，阶段集成才跑完整相关验收。执行仍遵守适用合同的精确范围与消费记录。
- 失败保留原始错误与必要上下文，一次集中返修；达到停止条件后保持blocked，不继续代理/文档循环。

每次交付报告关闭哪个产品gate、实际目标/行为、失败/未运行项、提交SHA和外部前置。文档数、源码字节、mock数不是产品进度。

成本计准备至终验全部主会话/实现/审查/返工，自动审批另列。当前中期未缓存输入2230865、输出290244、缓存96.77%，实际模型仍失败；无匹配单会话样本或账单，不能认定多代理省钱。不为测成本复制实现或重跑昂贵安全实验；从必要可比低风险卡观察两路径，范围/验收不匹配只记录，不算虚假节省率。

## 紧接着执行

1. 固定候选与原始失败，核对未提交改动，保留可恢复检查点。
2. 限定定位首方法cleanup实际路径；输出确切原因与最小修复，或具体不可行动阻塞。当前无后继运行授权。
3. 原因明确才冻结修复和受影响验证；只准备一个后继验证提案，不自动重试。
4. 模型成功后准备并审查一次真实hosted全包；环境不足则列必须解决的条件，停止扩框架。
5. 提前列明签名凭据名称/编码映射、NE profile和测试目标要求，独立推进外部条件；不读凭据值或操作个人Keychain。

参考：[原路线](product-evolution-roadmap.md)、[G0汇合门槛](poc/client-framework/g0-closure-decision.md)、[执行政策](agent-execution-policy.md)、[当前失败](task-results/G0/native-guardian-integrated-local-result.json)。

## 2026-10-15 实际 runner 结果

[controls 单次运行](https://github.com/EasyIndie/EasyNet/actions/runs/38654553310)已实际启动，固定配置4d8239c、driverABE；入口修复经审查。运行10秒失败，仅返回launch-or-report/cleanup unknown，未取得52控制完成证据，G0 verified不增加。镜像版本匹配，不能归因为镜像漂移。一次有界源码复核发现读取前后全stat相等存在atime脆弱点，但不能据此断言实际根因。入口已关闭、消费0保留。详见[执行记录](task-results/G0/native-hosted-controls-ci-execution.md)。当前真实controls资格blocked，engine/GUI/NE/签名门槛不变；不继续无证据重跑或扩大实验框架。
