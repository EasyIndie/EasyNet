# 推进路线与当前工作队列

2026-10-18 更新；这是唯一的当前调度入口，历史过程以 Git 和 task-results 保留。
用户已接受[管理内测MVP](mvp-delivery-review-2026-10-18.md)，并明确**首发必须含GUI、应用内系统VPN**。
独立High评审接受管理组件按自身生产安全资格推进，不再串等完整客户端G0；首发仍须GUI/VPN实际资格。
M1目标库存已真实通过并提交875ac34；下一包M3-ssh-transport已冻结为单次显式授权的SSH只读组件，
不替代持久trust/凭据生命周期或首发GUI/VPN；不触碰个人凭据或真实VPS。
GUI/VPN合格目标与权限材料进入关键路径；不自动准备或重跑R3，不产生真实凭据/SSH/部署/候选运行授权。
用户原要求下周二2026-10-20（Asia/Shanghai）首发；当前No-Go，用户已明确选择保留完整范围并重排日期。
10月20日改作阶段检查点；新日期待生产增量和实际GUI/VPN贯通后校准。
不缩减GUI/应用内系统VPN或管理链，不改交演示冒充完成；原薄CLI6–8周预算仍不适用。
完整G0–G6、候选ADR处置和最终一次main合并要求保持；不删除范围，不把失败改成通过。

## 目标和真实状态

总目标：Local-first、Self-hosted BYOS/BYOC 的个人网络基础设施管理产品，覆盖部署、连接、
运维、成本、加密备份、迁移和恢复；数据面脱离管理端仍运行。保留 Bash、CLI/协议消费者、
metadata v1；Go/SQLite 沿用已接受 ADR。全部 G0–G6 完成并通过最终验收后才提出一次 main
合并；所有演进仍在 codex/feature/self-hosted-byos-byoc。

G0 的目标是用实际证据决定技术路线是否可交付，产出语言、存储、客户端、权限和分发决策。
G0 不是开发完整客户端，也不是建设通用安全实验平台。

| G0 结果 | 当前证据 | 状态 |
|---|---|---|
| 控制层语言与本地存储 | Go/SQLite ADR及限定PoC；Go工程与非发布CI | 方向已接受，生产实现另验收 |
| 真实 engine 生命周期 | 模型通过；实际52控制没有完成记录，engine18例未资格化 | 未通过 |
| 实际 GUI→engine | Host.swift 仅26行，按钮禁用；无完整交互结果 | 未通过 |
| 权限、签名、公证与分发 | 有效付费会员，组织材料名称已盘点；NE profile缺失 | 未通过/有外部阻塞 |
| 客户端最终 ADR / 完整G0 | A/B证据和处置尚未汇合 | 未通过 |

85 verified /10 blocked /7 locked 是历史卡片统计，包含大量准备工作，不作产品完成率。
G1–G6未因工具包通过而整体解锁；10月18日允许管理组件按自身生产门槛逐包先行，
不是直接复制PoC、自动解锁卡片或免除真实操作授权；完整阶段和最终门槛保持。

## 困境诊断与已执行的纠偏

- 支撑工作替代了交付。10月12日已审计此问题，此后仍扩展guardian/receipt/source流程。
  10月18日实物为 build.py 3920行、Guardian.swift 2646行、实验测试3236行，实际Host.swift仅26行。
  这些代码不全是无效工作，但不能证明真实engine、GUI或权限门槛通过。
- 完成单位过碎。合同、SOURCE、绑定、模拟、运行与收尾反复往返；重复的协调和上下文输入
  增加总成本。高缓存率不能抵消大量总调用，也不能证明多代理比单会话更便宜。
- 失败不可归因。[运行38654553310](https://github.com/EasyIndie/EasyNet/actions/runs/38654553310)
  在10秒后仅输出launch-or-report/cleanup unknown；镜像版本匹配。全stat比较可能受atime
  变化影响，但不是已证实根因。缺少阶段信息却开启完整验收，消耗运行后仍不能行动。
- 文档状态滞后。入口仍写“guest pending”，旧收敛说明保留过时账号状态；后续调度必须以
  本表和实际结果为准，历史合同只约束其原有精确范围，不作为当前状态副本。

立即停止新增guardian通用能力、第二driver、额外receipt层、逐字段SOURCE卡、无依据平台轮换，
暂停旧实验的自动重跑。保留既有安全控制和失败证据；入口维持禁用。

## 执行方式

1. 一个工作包交付一个可验收行为，包含最小实现、相关测试和一份短结果；一次只实现一个
   ready包。独立只读审查可并行；不再为每一层准备文件单独分配Agent。
2. 区分三层结果：入口/夹具检查、候选安全与生命周期资格、真实产品验收。入口修改先用
   不导入候选的惰性测试；不以完整52控制/模型链作为每一次入口修复的前置。
   这不是免除engine前的控制资格，也不允许不合格候选在个人机运行。
3. 失败必须报告有限阶段、错误类别、实际到达点和cleanup状态；不输出秘密、原始异常信息
   或环境内容。正式runner前先覆盖预期成功及关键拒绝路径。发现归因不足就停止重跑。
4. 一次必要边界审查，局部返修沿用同一审查上下文；稳定输入复用既有结果。普通机械工作
   留主会话；实现I Sol medium、安全/架构R Sol high；不为短命令启动代理。
5. 每包给出实现/运行成本边界、预计关闭的gate、成功与停止条件。首次执行加一次基于明确
   原因的修复是未来包的上限建议，不是自动重试授权；每次依然须符合已冻结运行范围。
   历史一次预算和消费0不复用，不因改名、新文件或新Agent重置。
6. 支撑包完成只算解除前置。从R1起累计，R2结束即作一次路线决断：若已有可归因入口结果、
   明确可用目标，且R3无需新增支撑包即可冻结，则直接准备R3；否则停止新增支撑实现，列出
   具体环境或依赖取舍请用户决定。不得将改名或增加合同当第三个支撑包；R3仍须独立限定授权。
7. 每次交接只维护本队列、必要源代码和结果。报告“哪个真实门槛通过/失败/未运行”，不把
   文档数、提交数、通过的mock数或卡片比例当产品进度。不为比较成本复制实现或重跑实验。

## 当前有序工作队列

当前首发合同已确认，优先于下表历史恢复顺序：

| 当前包 | 状态与退出条件 | 建议强度 |
|---|---|---|
| 首发范围及依赖同步 | 本轮文档接受；GUI/系统VPN为首发必需，完整阶段不冒充通过 | High |
| [M1 target/生产SQLite库存](task-cards/M1-inventory.md) | verified within Inventory-v1；实际CLI CRUD/重启读取/两目标隔离/版本CAS/三次纯读及拒绝路径通过，High接受；[结果](task-results/G1/M1-inventory.md)，不是完整ADR-005或MVP | 实现Medium，架构/安全High |
| [M3 SSH只读组件](task-cards/M3-ssh-transport.md) | verified限定本地矩阵；真实CLI→库存→Unix agent/loopback SSH、普通及race测试、构建和19文件hash通过；[结果及库回收限制](task-results/G1/M3-ssh-transport.md)，不是M3管理闭环或完整生产认证 | 实现Medium，安全High |
| [下一单次VPS只读准备](task-results/G1/M3-live-probe-scope.md) | 范围已High审查，等待私有清单和最终连接授权；用户确认VPS/独立测试agent/key/独立hostpin准备好，实际尚未读取绑定。仅新CLI一次固定UID probe，不消除库长期驻留回收gate、不新增监管平台 | High；冻结实现后Medium |
| GUI/VPN条件 | blocked；用户本轮确认只有个人机/runner，NE profile未就绪，无合格可恢复图形验收目标。齐备后限定验真，不自动操作个人GUI/VPN | High |

### 原生恢复历史队列（结果保留，不自动续跑）

| 顺序 | 工作包 / 原门槛 | 输出与退出条件 | 当前状态 / 模型 |
|---|---|---|---|
| R1 | 修复现有launcher可测试性与有限归因；支撑G0-06.2d | 修正atime脆弱比较；惰性测试覆盖读取/替换/拒绝/脱敏错误及worker拼接；job仍禁用，候选0执行 | verified，仅本地支撑；9项回归通过，I Sol medium / R Sol high接受 |
| R2 | 现有入口的route-only验证；不算G0通过 | 在原workflow明确止于校验、绝不导入候选/编译/启动worker的路径；本地正负例、精确SHA与独立限定运行审查；一次真实结果须可归因 | verified；20项惰性测试通过，真实route-only运行38668142051成功且独立审查接受，controls跳过；远端禁用已在f7c05de核对，一次新额度已消费、remaining=0 |
| R3 | 真实控制资格；G0-06.2d前置 | 保留52控制、实际目标/工具/符号、资源回收与cleanup证据；成功才进入engine。入口成功不能替代此项 | blocked：历史38671443940报cleanup retained；新授权successor38855207805在4e19f50的controls job失败，两个checkout成功、route跳过；首次日志请求失败；获新授权的单次归档取证成功，唯一record为bootstrap compiler/command7、cleanup retained；候选目录/编译/52控制未到达，具体失败操作未知；运行及取证额度均0，双job禁用已在远端5ef662f核对 |
| R4 | 候选真实engine与窗口；G0-06.2a/.2d | 经限定归档/提取授权；实际engine18例及UI→engine、nonce、Connect/Cancel/Stop/Restart/窗口关闭/异常退出；A/B各自产出证据或明确ADR处置 | locked；保护与环境资格先通过 |
| R5 | 权限和分发；G0-06.2b/.2c/.2e/.2f | 受控签名/公证/安装验证；实际NE entitlement/profile、系统同意、路由/DNS与断连恢复，未知保持未知 | 外部profile缺失；准备不扩大为凭据使用 |
| R6 | 客户端ADR与完整G0；G0-06.3 | 汇合全部真实证据、失败、候选处置与剩余限制，完整G0审查 | locked；不能以Go工程/route成功代替 |

R2范围、历史失败及成功结果见[route-only局部记录](task-results/G0/route-only-scope.md)。本地20项惰性测试及独立审查已通过；真实运行38668142051报告route-validated、reached=target-baseline。独立审查接受：R3可直接准备新的限定执行范围，无需第三个支撑包；compiler/SDK/tool/symbols及52控制和cleanup门槛保留。R3新授权已在261c8c4执行一次，运行38671443940失败（cleanup retained），结果见[实际控制记录](task-results/G0/controls-r3-execution.md)；不重试、不追加支撑实现，R4继续locked。历史失败保留。

R1结果见[局部回归与审查](task-results/G0/launcher-recovery-local.md)，不增加G0产品通过项。
R1是本次用户授权纠偏内的可逆本地修复，只允许惰性fixture；不授予任何候选、guest、编译、
下载、凭据或系统操作。R2以后必须先冻结具体文件/命令/目标；本表不是运行许可。
2026-10-15 R3后续High审查：保留已匹配的hosted目标，SwiftUI/native候选仍未资格化，
失败不足以支持换OS/VM或否定候选。已有driver将可信工具查询与候选不可变库存绑定，且capture
有独立进程身份风险；两者仅是兼容失败路径，不能当作实际根因。具体取舍与边界见
[限定依赖修订提案](task-results/G0/controls-r3-execution.md#post-failure-dependency-decision-review--2026-10-15)：
用户已允许准备具体范围，现有driver的bootstrap→精确副作用/清理→不可变候选库存范围已冻结并独立审查接受；
实现与八项新测试已完成；原局部断言失败已修正，2026-10-16精确单项补测通过，后半段独立清理夹具已验证，详见同一结果记录。
原局部筛选误选一项既有纯字典测试，实际12项而非冻结11项；补测使用精确ID且仅选中1项。两次局部额度均已消费，不重跑。
SOURCE快照2fd187b保持候选源码不变，仅复用5778B历史禁用workflow以满足既有8KiB上限；独立入口的新binding/permission/recipe已准备。
High审查接受精确authority4e19f50；用户新授权后已推送、核对远端SHA并dispatch一次，运行38855207805的controls job失败、route-only跳过。
首次日志请求失败后，用户授权派代理额外读取同run一次归档：I Sol medium取得唯一record，R Sol high独立接受失败证据、拒绝R3资格。
最后登记到零基command7（固定swiftc --version调用前）；0–6闭合/严格库存及BASE匹配已通过，command7是否spawn/exit及具体失败操作未知。bootstrap未返回，候选目录、native编译和52控制均未到达。
归档30667B/9项/实际展开120275B，记录重复两次但canonical唯一；不是再次运行。所有读取/运行额度已消费，远端停用核对仍为5ef662f，无新远端操作。
用户已授权High重评bootstrap边界：独立审查认为当前合同应保留，现有证据不支持行为修复、放宽库存、删查询或换平台。
用户“继续”已批准B支撑例外：只投影已有capture记录和检查点，无新I/O/准入/清理变化。Medium实现、High exact-diff/惰性导入审查接受；source净39/test净82/合计143行，限定3项mock全部通过。
B只改善归因；未修复或实际重验R3，原SOURCE/binding/permission仍是历史pins，不能运行新字节。
原先“下一步准备新R3范围”的建议已由10月18日MVP复盘替代；今后若确需R3，仍先冻结来源关系和
精确范围，真实运行须新精确SHA授权，禁止单命令probe或重置额度。
真实R3不合格，R4 locked；历史及本次额度均已消费。固定执行建议Medium，证据/边界审查High。
不增加guardian能力，不删除52控制，不复用已消费额度。

R3若继续无法形成可行动结果，必须评估原路线和可用环境；需要替换安全覆盖或改变已接受
依赖时，拿出具体替代方案独立审查并请用户决定，不能默默删除52控制或最终产品范围。

## G0后的主线与外部条件

完整阶段最终顺序仍为完整G0 → G1 Existing VPS Hysteria2管理闭环 → G2完整macOS MVP（运维、成本、加密备份、恢复）
→ G3 BYOC → G4协议/接管/迁移/可选Agent → G5平台扩展 → G6基础设施智能 → 全范围最终验收。
首发内测为G1/G2子集：管理组件按自身门槛先行，最小完整GUI与应用内系统VPN实际通过后汇合；
不需要先完成G2成本/完整备份等非首发内容，也不把该slice称为完整G0/G1/G2。
不同时重写服务端运行时、扩展多个云Provider和多个客户端。

当前外部条件：只有个人开发机与GitHub runner，无可重置独立macOS VM；有效Apple付费会员，
组织签名材料名称已知，但NE provisioning profile缺失。真实GUI/系统同意目标资格仍需证据。
签名/NE外部条件与无密钥入口准备分开跟踪，不能用个人环境作破坏性试验，也不能假装已通过。
具体签名材料使用与测试目标操作在各自工作包核对，当前不读秘密值、不申请或销毁云资源。

参考：[实际失败记录](task-results/G0/native-hosted-controls-ci-execution.md)、
[原G0门槛](poc/client-framework/g0-closure-decision.md)、
[执行政策](agent-execution-policy.md)、[总路线](product-evolution-roadmap.md)。
