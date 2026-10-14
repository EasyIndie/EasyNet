# EasyNet 进度复核与推进顺序调整提案

复核日期：2026-10-09；工程基准 HEAD 19d4018。状态：**用户已确认；ADR-004 与入口依赖已修订，逐卡冻结后实施**。
本轮只读取仓库/台账/证据并进行一次有界独立架构复核；未执行新实验或推进产品代码。

## 当前结果与完成边界

已完成通用 AGENTS 结构、Repository Audit/Gap Analysis、handoff 沉淀清理、Epic #13 与 #5 Runtime 关联、演进分支/路线/卡片/模型执行规则。
G0-01–05 限定范围完成；Go 共同应用服务与 SQLite 普通库存已接受。SSH、scoped vault、strict result、JSON/SQLite 故障 PoC 是实现依据，不是生产版本。
客户端框架、VPNEngine、系统权限、签名/分发和 production vault 未选定/未获得资格；Flutter 只是候选。
工程仍未有正式 controller/app scaffold、可用 BYOS 管理闭环、GUI、BYOC 或恢复产品。G1–G6 尚未实施。
所有演进仍在 codex/feature/self-hosted-byos-byoc；main 未合入。完整 G0–G6 验收后才提出唯一最终合并。

| 阶段 | 卡数 | verified | blocked | locked | 当前实质 |
|---|---:|---:|---:|---:|---|
| G0 基线/选型 | 96 | 78 | 8 | 10 | service/store 已选；client 与正式 scaffold 未完成 |
| G1 BYOS 核心 | 52 | 0 | 0 | 52 | 库存、凭据、SSH、预检、计划、部署/导出闭环待做 |
| G2 macOS MVP/恢复 | 38 | 0 | 0 | 38 | 备份恢复、运维、成本、VPNEngine、GUI、发布待做 |
| G3 BYOC | 30 | 0 | 0 | 30 | Provider 选型、资源生命周期、账单待做 |
| G4 扩展 | 24 | 0 | 0 | 24 | 原四协议管理、接管迁移、环境矩阵、Agent 候选待做 |
| G5 跨平台 | 23 | 0 | 0 | 23 | Windows/Linux/iOS、兼容与同步候选待做 |
| G6 基础设施智能化 | 12 | 0 | 0 | 12 | 比较/测量、预算、自动恢复、辅助运维待做 |
| 合计 | 275 | 78 | 8 | 189 | 卡数完成率不是产品完成率 |

78 张 verified 主要属于基线、合同、选型与 PoC；不能据 78/275 宣称产品约完成 28%。

## 当前阻塞与推进成本

自有 sandbox-exec EOF 探针在本机/runner 中出现 SIGABRT；这不是 Flutter 或 Go 应用启动的失败。
an 未取得崩溃归因；ao 新增有界 driver_step，定位到 report；ap 修复助手仍读 an 绑定造成的必然 pre-scan hash 拒绝。
ap 的 record8+driver7 模拟测试通过，修复后的单次 runner [37929861941](https://github.com/EasyIndie/EasyNet/actions/runs/37929861941) 仍 report/unknown。
尚无法区分读取入口、候选选择、解析拒绝、report 谓词或清理前 hash；不推断缺少何种 sandbox 权限。
8 个 blocked 是历史试验/修复链证据，不是 8 个独立产品功能都要重做。应保留历史状态，新的成功资格显式关联 successor acceptance，不逐张“补绿”。
G0-07.1 目前依赖 G0-06.3；客户端路线未接受使正式 Go 骨架和所有 G1 卡均 locked。ADR-004 还明确规定 G0 验收前不进入 G1。
选取 ac/ae/ah/aj/al/am/an/ao/ap 九个窗口，累计非缓存输入 3,022,395、输出 251,597；窗口包含协调、发布尾部、Q&A 和中断恢复，不是纯实验量、受控配对或账单。
这支持停止零散诊断/管理卡增殖，但不能证明主会话或子代理的通用成本胜负。

## 已接受调整：逐卡冻结后实施

1. **core/client 调度解耦**：G0-07.1 只为 GUI/engine-independent Go service skeleton 移除 G0-06.3 前置，保留 G0-04.3、G0-05.3；G0-07.2/3 继续单测/合同 fixture/非发布 CI。
2. **限定提前范围**：在整体 G0 未通过时，只允许冻结 successor contract 后的 ServerTarget 纯模型、owned SQLite inventory、fake adapter 源码与离线测试。不是直接复制 PoC schema/driver，也不是放行全部 G1。
3. **保持验收**：完整 G0 client gate、G1-13 与 G1 最终闭环、G2 VPN/签名/发布保持；提前离线成功不授权真实 SSH、VPS 部署、VPN 或生产操作。不改变 GUI/engine 选型、不删 G0–G6 范围。
4. **一次收敛诊断**：最多安排一个完整 reader-phase 观测工作包：固定有限分类、入口/候选/解析故障模拟、独立 source/hash 审查、一次 guest 观测、结果/用量一起提交。若仍无可行动证据，停止继续追加诊断；转为评估独立临时 macOS VM 的资格/可用性。VM 不代替 sandbox、签名或平台验收，也不默认安装或采购。
5. **任务粒度**：一次一张 ready 卡；源码/模拟测试/有限 runtime/报告/用量放在同一目标内，不为每个检查另开卡。保留输入路径、合同、错误例和定向命令；以一项可验收行为为粒度，不以行数/文件数切碎。
6. **模型与数据**：短机械活由主会话完成；较完整冻结文档 Luna low、小型纯模型 Luna medium、存储并发/凭据/SSH/危险操作 Sol medium；架构/安全必要独立 Sol high，Astra 仅未解决复杂争议。记录主会话+子代理+R+返工+自动审批；未来至少三组匹配成功样本才宣称某路线更省，避免为计量重复实施产品。
7. **文档事实同步**：backlog 中旧的卡数、未推送、语言/store 待选等已更新；模型档位卡数按现台账校对。后续安排单一机器状态源生成摘要，减少手工副本漂移。

独立 Sol high 架构复核：以上顺序调整有条件可行。用户已明确选择按调整方案推进；ADR-004、roadmap/backlog 与入口卡依赖已同步修订。实现卡仍须冻结 binding 和独立核查，不能批量标 ready。

## 确认后的近期执行顺序

| 顺序 | 任务 | 可审查产物/验收 | 模型/约束 |
|---|---|---|---|
| 1 | 接受执行顺序修订 | ADR-004 与执行 gate 文案/依赖同步、保留完整 client/final gates；计划校验通过 | root +独立 R；不直接将 locked 改 ready |
| 2 | G0-07.1→.2→.3 | Go skeleton、合同 fixture、定向测试、feature CI；Bash release gate 保留 | C Luna medium /CI I Sol medium；先冻结精确路径与命令 |
| 3 | G1-01.1 | ServerTarget successor contract 与校验/序列化；未知字段/损坏值明确拒绝 | C Luna medium；纯离线 |
| 4 | G1-01.2→.3a/.3b/.3c | SQLite production adapter 选型/冻结；事务、权限、CRUD、迁移、两目标隔离测试 | I Sol medium +边界 R；owned fixture，不含真实凭据 |
| 5 | client 诊断收敛/环境决策 | 完整有界 reader 观测；最多一次 guest，无有效证据即停止并评估 VM | root/I +R；不盲猜 grant，不采购资源 |
| 6 | G0-06 候选对比→.3 | engine 生命周期、系统权限、签名分发证据与明确候选 disposition，接受客户端 ADR | I/R；先审查候选 B 对 A 的串行依赖是否必要，不先移除 |
| 7 | G1 凭据/SSH/预检/操作状态 | production vault、trust enrollment、上限/cancel/reconciliation、无副作用 collector、脱敏计划 | 完整 G0/其适用门槛后解锁；SSH/vault 不当廉价机械任务 |
| 8 | G1 部署/导出/实环境闭环 | staging/回退、Hysteria2 native profile、真实 compat 测试 VPS 首次/重复部署/掉线恢复/连接 | 保留 G1-13、G1-14 gate；目标/凭据/资格到场后执行 |

上表 core 与 client 为两条工作线，调度仍串行一次一张卡，并非同时开多个子代理。
步骤 4 如缺生产 SQLite driver/迁移合同，只准备并审查合同，不能用 lab adapter 直接完成。

## 后续阶段保持原范围

G1 真闭环后：G2 加密备份与新目标恢复→状态/日志/流量/升级回退/手工成本→engine/GUI→macOS 签名安装更新/卸载与完整 MVP。
G2 后：G3 第一家 Provider 评估/adapter、auth/报价、创建 reconciliation/防火墙、销毁 ownership、账单来源与真实全周期。
G4：Xray/Shadowsocks/AWG 管理适配、原生 WG 明确 ADR、旧安装 opt-in 接管、迁移与目标矩阵、可选 Agent 和 fallback。
G5：共享 API 稳定后 Windows/Linux/iOS adapter、真机/系统生命周期/包/更新与兼容矩阵，可选同步另作 ADR。
G6：费用/额度比较、测量、预算约束恢复、可审阅辅助运维；先手工可恢复再评估自动化。
最后统一验收：原 Bash/metadata v1/四协议回归、失败恢复、退出/数据面独立、秘密扫描、跨平台与成本证据、文档/最终差异审查；全部约定 G0–G6 完成后才提出合入 main。

## 尚未具备的外部条件

GitHub runner 已验证能执行限定 guest workflow，尚未证明满足 GUI/NE/签名/全客户端验收。
本地 M1/8GiB、约39.7GiB 可用盘与约1.8GiB 已用 swap 为前次资源快照，未本轮刷新；重型 SDK/GUI VM 路线需重新评估。
真实测试 VPS、云 Provider 可测账号与预算、Apple 签名/分发及 iOS 真机/其他平台目标等，需要到对应 gate 核对，不臆造已具备，也不提前收集凭据。

## 本次核对

已检查任务状态/phase/dependencies、accepted ADR 和实际 runner/evidence、用量窗口；任务计划结构校验通过。
未重跑未变化的 Bats、平台或 crash 试验；没有新 native/runtime/云操作。提案不是接受证明或解锁权限。

## 用户确认后的落地更新

34e5fe7 正式修订 ADR-004/入口依赖并通过独立 R 审查。a1a3648 完成 G0-07.1 的纯标准库 Go development CLI 离线构建；f53127e 完成 G0-07.2 的格式化检查、版本 fixture 和单测，含 formatter 失败负例。G0-07.3 正在接入非发布 CI。此前表格是复核基线；当前状态以 cards.json 与逐卡结果为准。

新 controller 仅提供 --version，不提供 BYOS/BYOC 操作闭环；客户端与完整 G0–G6 gates 未完成。G1 本地库存仍须独立生产合同审查，不能直接复制 PoC。

G0-07.3 已通过 controller CI 和修复 jq1.8 binding 优先级兼容后两套 Ubuntu Bash/实客户端矩阵（37947832749，release skipped）。G0-07 三卡验收；当前 81 verified、8 blocked、186 locked。客户端门槛仍未通过，完整 G0 未完成；下一入口 G1-01.1 仍须冻结并审查正式本地模型合同。

## 用户确认 G0 优先后的收敛

aq 独立审查已接受（695ffd5）：B 去除等待A签名的串行边但自身资格仍locked，最终ADR显式汇合A/B六卡。ar 最后有界reader工作包源码/17fakes/独立source-runtime-evidence审查通过；source028b737 run37953433995 为directory-guard/unknown，native qualification blocked，诊断预算0。该标记仅是最后进入的步骤（后续clockcheck也可能保留），不能推断具体目录属性/权限/SIGABRT原因，不再新增归因观测。

当前 fresh hardware：8GiB RAM、8逻辑CPU、swap约2.3GiB已用、35GiB可用盘；无VM安装/启动或个人凭据读取。as 正在审查独立环境资格，Apple账号和实际测试目标可用性待用户说明；G0尚未完成。

as 独立环境资格计划已审并接受；278卡中83 verified、9 blocked、186 locked。没有已资格化UI/NE/签名目标，当前硬件快照不能保证VM余量，签名/独立目标可用性待用户回复。接下来可准备B独立source-only合同；不以文档通过冒充GUI/NE/签名或完整G0。

at source preparation accepted: 279 cards, 84 verified /9 blocked /186 locked. User confirms Apple account availability but only current development Mac and GitHub runner; independent VM/Mac not confirmed. Exact native source paths/API/build shape proposed, real UI/NE/signing unqualified. Next freeze one bounded runner GUI admission contract; no further crash attribution.

2026-10-10: au conditional window contract accepted at7009166; 281cards85verified/9blocked/186locked/1ready(av source package). Own-window queued events/rendered-region evidence required; exact feature-source push avoids defaultbranch changes. Current source stage has no runtime grant; toolchain provenance and Cocoa/toolchild/cleanup review remain prerequisites. Full seven client qualification/ADR cards remain locked.

2026-10-10 av checkpoint:281cards85verified/10blocked/186locked. Source900lines independently reviewed, two I repairs; local fullfake6then7 bothexit1 at normalchildcleanup-unproven. No Swift/compiler/GUI/guest, no push. R identifies existingreport loses separate proof predicates; next boundedfailure-envelope contract must distinguish expectedoverflow/timeout from unsafecleanup and precede any newexecution. PaidAppleDeveloper membership confirmed; no credential/Keychain access or qualifiedNE/signing inferred.

2026-10-10 av continuation: checkpoint ab75129 fixes independent bounded cleanup and live sentinel ownership under same-R accepted consolidated contract; exact local9fixturesPASS, stablehashes/emptyroot. Earlier group-KILLpermission failures preserved; installedkernel cause unproved. Counts remain281/85verified/10blocked/186locked because av native identity/GUI qualification stillopen. Next readonlymetadata sourceprep is samecard, no vendorCLI/compiler/GUI/guest execution; workflowdisabled. Whole continuation through19:57:40Z measured559,130noncachedinput/81,518output/cache96.63%, no matchedmain-only costwinner; repeatedreviewfragmentation recognized and consolidated workpackages adopted.

2026-10-10 av metadata checkpoint: same-R SOURCE/effects accepted1557lines after consolidated reader/deadline/refusal and monitor fixes; exactlocal11fixturesPASS/stablehashes/emptyroot/no nativeguest. Conditional identity observation requires reviewed strict binding and activationhash/sourcecommit, workflowstillfalse. Counts281/85verified/10blocked/186locked unchanged. Metadata continuation19:57:40–20:56:10Z measured321,831noncachedinput/121,931output/cache98.16%; highcache, no paired costwinner, material coordination/repair overhead. Mechanical workmain, complete bounded I packages+necessaryR only.

2026-10-10 identity observation: sourcecheckpoint6408dd2 and ONE reviewedpublication9df7792 pushedfeature, standardTests37991083115SUCCESS. Identity37991083138 finitely refused at image/python identity predicate; exactfailedsubpredicateunknown despite matching reportedimage20260907.0337.1. Attemptconsumed, no metadata/nativeGUI qualification/no rerun. Workflow restoredfalse, activebindingarchived. G0 remains85verified/10blocked/186locked (281total); nativequalification/A-Bsixgates/finalADR/signing stillopen. Independent environment qualification and Xcode development-signing configuration required; no newdiagnosticcards/guest or production action authorized.

2026-10-10 用户环境补充：当前设备为个人自用、无可重置全新 VM；hosted CI 作为环境资格主线，组织凭据可用于签名/公证路线准备。新路线先无密钥基线与实际 A/B 引擎/GUI，再有界 OS/架构兼容矩阵，独立签名/公证/NE验收；本机账户/Xcode登录不再是CI准备前置。旧ar/av失败与预算不重置、不自动复跑；新合同须review/frozen后执行。CLI组织密钥元数据403、仓库列表空不证明组织继承不可用，现待secret名称/用途映射（不索取值）。任务计数与最终 G0–G6/main门槛不变。

Hosted CI 路线与基线静态源码合同已由独立R接受用于准备；五个工作包仍planned，runtime binding/CLI effects/helper资格未冻结。下一步先复用精确已审helper做小固定用途适配，不新建大型bootstrap；缺复用条件先给最小方案与预算，不直接runner试跑。执行者root机械文档+fresh R Solhigh，未运行源码/guest/签名或读取secret值；本轮用量见metrics/hosted-ci-route-preparation.json，非配对对照。

2026-10-10 凭据补充：仓库继承接口与组织设置页均确认 7 个组织 Actions Secrets，
均为 Public repositories 范围。用户确认除 Network Extension provisioning profile 外，
所列签名、公证认证与团队材料均具备；profile 明确缺失，材料有效性与 API 私钥编码处理仍待验证。
详情见 [凭据盘点](poc/client-framework/apple-credential-inventory-2026-10-10.md)。
组织总列表 CLI 403 不再作为材料未知或仓库继承不可用的依据。
用户再次要求推进 G0 完成：先落实无密钥基线的静态准备/复用评估，
按既定合同审查后才执行；不重置旧预算，不将 profile 缺失改为资格通过。

G0 hosted observer 已实施：官方 vendor metadata 观测与不可信候选隔离拆分经独立R接受，
完整候选门槛保持。两次本机初版合成测试5/7，失败原因unknown；local预算0。
自然退出语义修订后，固定source f051f82、activation 2d4806b 的唯一hosted合成验收
[38014394083](https://github.com/EasyIndie/EasyNet/actions/runs/38014394083)全部8tests PASS，
metadata job skipped。synthetic已恢复disabled，guest预算0；这不覆盖engine/GUI/NE/签名，
任务计数与完整G0门槛不变。下一步仅冻结真实metadata观测绑定。

唯一真实metadata观测 [38014757342](https://github.com/EasyIndie/EasyNet/actions/runs/38014757342)
PASS：macOS15.7.9/build24G830 arm64、Xcode16.4/build16F6、SDK15.5；五项均自然child reap/drain/FD闭合。
完整有限记录见 task-results/G0/hosted-metadata-record.json；synthetic skipped，入口恢复disabled，预算0。
这只取得文本版本，不授予toolchain身份/engine/GUI/NE/签名资格。下一工作是冻结候选B的源码/构建与Q-B合同，
不再盲目诊断个人机或旧identity tuple；完整G0依旧未完成。

关闭提交 b64d08c 的 [Tests 38015240881](https://github.com/EasyIndie/EasyNet/actions/runs/38015240881)
全部五个验证 job PASS，release skipped；baseline workflow skipped，两个入口 disabled。
独立 R 准备的 [Q-B compile-only 合同](poc/client-framework/native-build-contract.md)由 root 接受为
静态源码准备：三个实现文件和两个支持文件，真实 SwiftUI 骨架 + 固定直接 swiftc 构建，
无 engine/GUI 执行、无 Apple 凭据。编译工具的 fresh-vendor 信任只限 reviewed inert source；
完整候选隔离/真实 UI/生命周期与 NE 门槛保留。源码已派发 I Sol medium；后续实运行仍须审查精确源码和绑定。

Q-B 源码集中修复后，唯一 local 合成验收 17tests/3failures/0errors（2.477s）：
三个异常组清理用例返回 cleanup，具体失败谓词/原因 unknown；该用例内后续断言未覆盖。
有限记录 native-build-local-observation.json，local 预算0；不运行归因/重试。
独立 R 接受新 fresh hosted 目标方向：同一个 job 必须17tests无失败/错误/跳过且fixture清理通过，
才允许 compile-only；任何拒绝停止，整格仅一次。有限 test 输出与受信 bootstrap 已静态准备，
job仍disabled/checkout placeholder/binding absent，未执行编译器或生成应用。
root 又一次将后续请求以不启动 idle turn 的 send_message 发给完成的 R，造成无效等待；
已改用 followup_task。此为调度错误，必须计入用量，不作为多代理节省证据。

唯一 hosted Q-B qualification [38017582161](https://github.com/EasyIndie/EasyNet/actions/runs/38017582161)
synthetic17/3fail/0errors/0skips、fixture cleanup unknown，gate拒绝，compiler未运行。
与local计数相同不证明失败case或原因相同。标准 [Tests38017582571](https://github.com/EasyIndie/EasyNet/actions/runs/38017582571)
PASS。入口关闭、inline binding清空、runtime binding consumed，guest/local预算0。
R指出可静态确认的独立缺陷：异常组信号失败会跳过直接child wait/reap；root已准备拆分收尾与mock回归，
18-case successor未执行，不是hosted失败归因或资格通过。下一运行必须审materially corrected source/
精确binding与目标，不能沿用消耗的17-case授权。Q-B编译/.2d继续blocked，完整G0未完成。
01:58–02:38:41Z工作包用量330,680非缓存input/65,115output，cache97.68%；含主会话协调、I/R与自动审批，
后续关闭工作未计入。见 metrics/native-build.json；无配对main-only验收样本/账单，不能证明多代理更省。

2026-10-10 用户继续授权后，独立 R 冻结有界 capture successor：TERM后EOF先wait、只在
明确持有身份且超时后KILL；逻辑 swiftc argv0 与canonical散列路径分离；有限失败字段。
Darwin identity/absent只可在已审无fork溢出/独立owner的负例条件下验证“明确拒绝”，
不是positive group/engine/GUI containment通过；真实编译若发生该拒绝仍失败关闭。
跳过reap mock 1/1先通过；集中两文件修复后，唯一新命名local18目标全部18/18 PASS，
0fail/errors/skips，fixture cleanup passed，137bytes输出；记录 native-capture-successor-local-record.json。
该目标额度已消耗，旧17/ar/av额度保持0；下一步仅冻结新source SHA后的hosted18→compile绑定。

唯一 successor hosted [38030751354](https://github.com/EasyIndie/EasyNet/actions/runs/38030751354)
18/18PASS，0fail/errors/skips，fixture cleanup passed；标准 Tests38030751360PASS。
compile preparation 在固定command4（xcrun SDK版本查询）timeout，exit-15，0bytes；
直接child已reap/drain/FDclose，generated cleanup removed，compiler/sdk/artifact null。
5s metadata预算仅留1s工作、4s收尾；为何该查询未在1s完成未知，不认定编译器编译失败。
有限记录 native-capture-successor-hosted-records.json；入口禁用，successor guest/local均0，
旧native-build binding仍consumed0；无应用/engine/GUI/NE执行，G0仍未完成。
03:24:19.581–06:25:14Z本包545,458非缓存input/37,357output，cache94.80%，
含root/I/R及自动审批，关闭工作未计入；metrics/native-capture-successor.json。
未有配对main-only样本/账单，不能断言多代理更省；机械动作留root，限制重复微粒度评审。

固定 metadata 期限修订为14s（10swork+4scleanup），compile120/whole180不变；
源码6c587437，activation5469afd0经精确集中R复核；无重复local测试。
唯一新目标 [38031125723](https://github.com/EasyIndie/EasyNet/actions/runs/38031125723)
synthetic18/18PASS；查询0–8及实际SwiftUI编译command9全部exit0/reap/drain/FDclose。
Swift6.1.2、SDK15.5；随后artifact validator拒绝，具体谓词unknown，artifact=null，cleanupremoved。
有限记录 native-metadata-deadline-hosted-records.json；常规Tests38031125733PASS，
新入口关闭/额度consumed0。应用未启动，GUI/engine/NE未执行，完整构建与G0资格仍未通过。
费用统计扩展到06:31:56Z，覆盖两次hosted及期限修正；更新metrics/native-capture-successor.json。
无相同任务单会话对照，不能用缓存或不同结果工作包宣称多代理费用优势。

2026-10-10 新artifact-predicate工作包：C/Luna medium按冻结小函数方案实现，
R静态拦截了section打包/命令计数/方法名/期望编号错误；同C修正后遗漏的三个pack参数
由root按明确R指示机械补齐。未执行错误版本，扩大testcap至445保留覆盖，不能用此返工宣称省钱。
唯一pureartifact方法1/1PASS（0.227s、198bytes），固定字段保持所有validator条件；
新增sectioned/zerofill及VM/file边界合成覆盖。源码41acd18、activation04a1244经集中R绑定审查。
唯一 [hosted38032893036](https://github.com/EasyIndie/EasyNet/actions/runs/38032893036)
18/18PASS；查询/实际compile全部exit0，artifact明确拒绝于build-fields联合谓词，
具体platform/minos/sdk/tool-count字段仍unknown；cleanupremoved，app/GUI/engine/NE未执行。
有限记录artifact-predicate-hosted-records.json；常规Tests38032893069PASS。
入口false/inline空，artifact新grantconsumed0，所有旧预算0，G0和完整构建资格仍未通过。
06:46:00（起点按分钟取整）–07:02:50Z用量251,677非缓存input/42,147output，cache97.37%，
包含root/C/R/自动审批；截止后格式审查与关闭另计。metrics/artifact-predicate.json。
无配对main-only/I实现样本或账单，不能认定节省；Luna限冻结字段适配，
复杂二进制fixture交I或由R冻结完整字节结构，减少低档模型反复构造。

针对build-fields，R核对Apple Mach-O定义/公开ld写入实现，未证明校验格式有误；
真实失败field仍unknown。root按冻结机械方案新增artifact_build_mismatches四固定bool，
保留所有require；合法n0/n1及platform/minimum/sdk/length单项拒绝合成覆盖通过，
唯一local-artifact-build-map-v1 1/1PASS（~0.215s、198bytes），额度consumed0。
源码/测试/合同591/455/212，精确hash经R审；未再运行hosted/compiler/full18。
费用更新到07:09:51Z，完整用量metrics/artifact-predicate.json；后续关闭不在截止内。
下一真实字段资格需另行冻结reviewedtarget，不能恢复旧预算；G0/GUI/engine/NE/签名仍保留。

四bool字段观测的独立一次性grant经精确R审：源码292af6fa、activation36e484f9；
新目标 [38033726243](https://github.com/EasyIndie/EasyNet/actions/runs/38033726243)
hosted18/18PASS，实际compileexit0；明确sdk:true，其余platform/minimum/length:false。
只证明SDK标记不等于合同15.5.0，真实标记值和产生原因未知，不能猜patch/SDK0或其他版本。
cleanupremoved，入口禁用/inline空，新archiveconsumed0；标准Tests38033726249PASS。
有限记录artifact-build-map-hosted-records.json；未启动app/GUI/engine/NE，构建及G0资格未通过。
费用统计扩展到07:17:21Z；截止后SDK来源审查/关闭另计，metrics/artifact-predicate.json。
下一步只针对SDK版本产生链静态审查，不能强制标记15.5以制造通过或盲目重编译。

2026-10-10 SDK语义证据工作包：root按冻结范围直接实现，独立R审查；
保持原SDK15.5.0校验/四项mismatch/argv，新增有限major/minor/patch诊断。
唯一local-sdk-semantic-v1 1/1PASS，0.233s，所有新旧local额度0；无本机编译。
源阶段观察窗10:13:00–10:23:38Z（起点取整，关闭与hosted准备另计），
metrics/sdk-semantic-source-usage.json：root Sol medium与R Sol high，
未缓存输入261396、输出13674、总输入缓存命中92.89%。包含主会话首次
169191输入/24320缓存的上下文恢复成本；不能仅把主会话编码成本与worker比较。
该任务与此前Luna二进制fixture工作不同，未形成配对实验，不能宣称哪条路更省。
下一步是精确冻结一次hosted18→conditional compile，读取SDK语义实际值；
GUI/engine/NE/签名/最终G0均仍未验收。

SDK语义一次hosted观测已结束：sourceffcb6cf、activationcf22191，
[38044984525](https://github.com/EasyIndie/EasyNet/actions/runs/38044984525)
full18PASS、compileexit0；SDK标记实际15.0.0，仅sdk mismatch。
artifact仍null/cleanupremoved；未启动app/GUI/engine/NE，不能通过Q-B构建资格。
有限结果sdk-semantic-hosted-records.json；新archiveconsumed0，入口禁用且inline空。
标准Tests38044984594PASS。实际数字不能单独证明链接器原因；
下一步审查已验证版本化SDK路径的保留方案，禁止强制标记或降低原15.5.0校验。
全链路用量记录sdk-semantic-total-usage.json截止10:29:51Z，关闭/后继准备另计；
主会话与独立R，无实现worker；仍无同任务配对，不能认定单会话更省。

已验证版本化SDK路径差异：sourcec321567、activationc164fb3，
[38045574643](https://github.com/EasyIndie/EasyNet/actions/runs/38045574643)
full18PASS、compileexit0，明确argvSDK为MacOSX15.5.sdk但artifact仍15.0.0，
仅sdk mismatch；路径拼写差异未解决，不据此确认原因、不降低15.5.0校验。
定向local-sdk-logical-path-v1 1/1PASS（0.229s/201bytes）；local/guest均consumed0，
入口禁用/inline空；有限结果sdk-logical-path-hosted-records.json。
标准Tests38045574663PASS；GUI/engine/NE/签名/最终ADR和完整G0未通过。
下一张仅官方Swift6.1.2 producer源码事实收集，Luna medium，限定查询/文件预算；
不继续盲目编译，可能的print-jobs需另外冻结有界合同后才能执行。

SDK参数计划阶段：source3f0f0bd/activationdb46def，
[38048229650](https://github.com/EasyIndie/EasyNet/actions/runs/38048229650)
full19PASS，命令0–9全部exit0/reap/drain/FDclose；计划命令stdout2692/stderr0，
但解析拒绝plan-format，driver_jobsnull、artifactnull/predicatenotrun，cleanupremoved。
未启动app/GUI/engine/NE，未执行后续编译；SDK原因与构建资格未解决。
新local-sdk-driver-jobs-v1 1/1PASS（0.253s/188bytes）；全新旧预算consumed0，
入口禁用/inline空，有限记录sdk-driver-jobs-hosted-records.json；标准Tests38048229588PASS。
源码修正涵盖授权类型、残缺wrapper、目录完整性失败不可被重取快照覆盖；
mocked正常计划/篡改失败fixture纯自有目录/无工具，原18方法不变+1方法。
官方tag Options证实独立target-sdk-version语法与现有宽target前缀冲突，
尚缺tag frontend生成来源，不能将该静态冲突认定为真实失败参数；没有新runtime grant。
成本记录更新至11:26:11Z：sdk-progression-usage.json，整体缓存97.28%，
包括root/C/I/R/自动审批、草案预算回退、修正与中断；不是配对A/B或账单。

2026-10-10 SDK frontend 静态修复（主会话机械实现、同卡独立R整包审查）：
只让 frontend 精确消费独立 -target-sdk-version 参数，保留所有未知前缀/包装形式拒绝、
现有输出语义与SDK equality。原18测试 AST不变，仍19方法；新正反例在同一方法内。
唯一 local-sdk-frontend-metadata-v1 1/1PASS（0.394s/194bytes），无失败/错误/跳过，
fixture cleanup passed；local/guest额度0。未执行compiler、full19或新的hosted。
审查与有限结果分别为 sdk-frontend-review.md / sdk-frontend-local-record.json。
该静态缺陷与真实 plan-format 失败 token 的因果联系仍未证实。

下一步顺序调整仅针对缺失证据，不改变 G0 范围或放宽验收：

| 顺序 | 可执行交付与解锁条件 | 执行模型 |
|---|---|---|
| 1 | SDK producer 合同依据：定向取回 tagged Darwin linker source，追踪SDK路径/版本来源；区分输入SDK身份与Mach-O声明。先静态事实与合同审查，禁止继续无证据print-jobs guest | C Luna medium有界事实，R Sol high关键取舍 |
| 2 | 依据接受的SDK语义决定准确构建合同及必要测试；只有具体修正/全包source审查后才评估新运行资格。输入hash或SDK版本查询不能单独解释产物标记 | 短冻结修正root；复杂解析I Sol medium |
| 3 | 候选B实际GUI/engine完整工作包：真实窗口→Connect/Cancel/Stop/Restart→loopback nonce及故障/回收矩阵；前置构建、目标身份与效果保护均须通过。A独立前置仍保留 | I Sol medium完整包、R一次边界审查 |
| 4 | 独立签名/公证准备：组织名称映射、API密钥编码、Developer ID资格、临时Keychain清理、可信SHA/产物摘要；材料只在接受的job中使用，缺NE profile单列 | I Sol medium、R凭据/权限审查 |
| 5 | 各候选权限/系统VPN与签名真实验收→G0-06.3最终ADR处置→汇合G0-01–07。NE profile、系统同意及真实路由/DNS验证不可由代理模式或公证替代 | I/R；需要人工系统同意时单独说明 |

目前不能把测试声明数、准备卡通过率或编译exit0换算为G0完成百分比。
后续模型策略继续以全链路数据为依据：主会话处理短冻结修正，C只读事实，
I完成有界实现，R集中审查关键边界；不为纯台账再生成子代理，不反复新建同卡实现者。

Frontend三项SDK元数据完整源码修复已独立审查；唯一local-sdk-metadata-set-v1
1/1PASS（0.401s/189bytes）、零失败/错误/跳过、cleanup passed，额度consumed0。
源码690/589/245行，原18方法不变；未重跑full19/compiler/guest。
进一步定向读取tagged Jobs目录后发现最初链接器文件实际存在：加号编码为%2B的
Contents请求成功，早先404不能证明文件缺失。tagged链接实现传递 --sysroot
而非先前参考main分支的-isysroot；现parser缺这一SDK语义分类，是下一张明确源码修正卡。
该事实不证明真实plan-format失败token或SDK15.0原因；不恢复旧运行额度。

--sysroot共享SDK类别覆盖修复已exact整包R审查，唯一local-sdk-sysroot-v1
1/1PASS（0.392s/184bytes）、零失败/错误/跳过，cleanup passed，binding consumed0。
原18方法不变；源码690/596/245行。当前三个定向puremock结果不代表新源码full19或
hosted已通过。SDKparser源码工作包到此收敛，不继续逐参数guest；后继只按完整SDK
元数据/链接产物合同包推进。所有workflow禁用/inline空，无新compile/app/GUI/engine/NE。
成本统计窗口更新到11:51:06Z，含上述事实定位、三次主会话修复与独立审查；
截止后本段收尾/提交另计。仍未形成配对对照，不宣称主会话或多代理费用胜出。
G0最终剩余仍为：准确构建资格、候选A/B真实UI/engine、各自权限/签名、NE profile
与系统同意/路由DNS实证、客户端ADR与G0汇合；当前完整G0没有通过。

2026-10-10 SDK producer 工作包关闭：source `fc71a550`、activation `37edaab`，
[runner 38052833576](https://github.com/EasyIndie/EasyNet/actions/runs/38052833576) SUCCESS。
full21 PASS 后唯一真实 compile exit0，原 artifact predicate passed；
产物 SDK15.5.0、minimum15.0.0、四 mismatch 均 false，cleanup removed。
SDKSettings 有效指纹冻结为6953B / SHA256
`58a133735f0a55a624a1703067059f6e78925e51725ec6e1f966072e142c9c42`，
Version15.5.0 / CanonicalName macosx15.5 / MaximumDeploymentTarget15.5.99。
有限结果见 task-results/G0/sdk-producer-hosted-records.json；独立R接受仅 unsigned build资格。
未执行app/GUI/engine/NE/signing；grant consumed0，workflow禁用/inline空。
常规Tests38052833579也PASS。不据此声称证明了历史SDK15.0全部安装层因果链。
后继仅独立native GUI/engine合同准备，旧window实验不得自动复活。
完整G0仍未通过；A/B真实UI/engine、权限/签名、NE profile及系统VPN、最终ADR汇合保留。
成本窗口11:51:06–12:42:00Z含前窗收尾及本包实现/审查/运行，截止后关闭另计；
见metrics/sdk-producer-package-usage.json，无配对胜出结论。

后继native GUI/engine准备合同见 `native-gui-engine-contract.md`（135行），
明确复用build helper、三Swift/两测试接口及完整真实UI/nonce/生命周期门槛；状态planned。
`native-engine-source-facts.md` 保存固定tag字段依据，仍缺SOCKS具体类型、DNS默认、
路由实际优先级/未匹配行为与CLI进程语义；不足以冻结配置。
该事实卡检索超限（4→7文件，52232B），root派发背景与最终字段范围不一致造成重选，
C又未维护累计计数；已停止，全部7份byte/SHA/Git blob核对，未运行源码，不记verified。
后继必须先统一补齐精确源清单与工具计数，再集中审查配置/GUI效果/guardian隔离包；
不得复活旧guest额度或用headless替代真实UI。常规关闭提交Tests38053098239 PASS，
native工作流38053098259 SKIPPED。12:42–12:57准备成本窗口与失败数据另存，截止后收尾另计。

2026-10-11 续推：`native-engine-config-contract.md` 已集中审查冻结输入，
tagged TCP 路由使用 route/outbound，不能以 nonterminal direct action 替代。
默认 DNS、真实 registry/匹配行为留给精确 CLI check 和实际正负网络谓词，不声称源码证明。
`22ca06d` 接受 source-only parser/renderer 与有限输出测试：Luna 同卡两次修复，
独立 R 最终接受；未编译/执行，behavior unqualified，所有旧额度保持0。
下一完整工作包复用 build helper，冻结两 Swift 源码的独立编译/纯测试 grant，
通过后再进入 CLI/guardian/Q-B/真实 GUI；签名、公证、NE profile/系统 VPN 和最终 ADR 均保留。
12:57–21:43Z 全链路观察见 metrics/native-engine-input-usage.json，缓存96.34%，
403819非缓存输入/64861输出，无同范围单会话对照，不宣称多代理胜出。
后继合同曾遇账号用量上限，恢复同一包；未启动新 runner，G0任务总体状态未提升。

2026-10-11 native input 验证闭环：source checkpoint `bd8aaf9`、activation `df63b35`，
hosted run38089484457 SUCCESS。本地及 guest full24 合成测试PASS，唯一实际编译通过，
实际纯 Swift harness39断言PASS；artifact162608B/SHA256
`b41fbdb035dcfe9e53975069210b7c044f696d9332a16846676526d49918a9a6`，
原Mach-O/SDK谓词通过，11command清理证据完整，owned-root removed。
记录见 task-results/G0/native-input-hosted-records.json；guest/local均consumed0，
workflow恢复disabled/inline空。只接受parser/renderer纯输入行为；引擎配置语义仍unqualified。
不提升G0总gate状态，不将纯harness当作GUI。后继为精确CLI/archive/进程语义与guardian/Q-B，
然后实际GUI/engine共同矩阵；权限/NE profile/系统VPN、签名公证和A/B最终ADR保留。
常规feature Tests38088804958 PASS；本次activation常规CI状态另行核对。

2026-10-11 archive准入取证闭环：activation常规Tests38089484485 PASS。
四份固定CLI源/API blob身份已核对；原两次沙箱DNS失败保留，root两次gh元数据查询计入累计4。
release元数据283399B超原131072B限制，仍记不合规；仅接受目标asset事实，不冒充原卡预算通过。
唯一惰性取证验证29161521B归档/925c…032d，未提取、未执行。
精确3member及engine83818578B/d652…d0e7已记录到
task-results/G0/native-engine-archive-manifest.json；inspector源以.txt证据保留，摘要不变。
fetch/inspection/guest/local均0；exact extraction whitelist仅为后继必要条件，尚无提取许可。
下一完整工作包是sandbox+guardian source/input：安全拓扑、候选profile、effects/API/工具身份
和全部negative controls集中冻结，再独立审一个metadata+controls guest合同；不拆逐参数诊断。
引擎83.8MB需固定路径大小例外，不能放宽旧native artifact32MiB。GUI/engine/NE/fullG0未完成。

2026-10-11 guardian/sandbox 源码准备：2a7440c冻结完整拓扑、候选profiles与32行控制矩阵，
01724db补齐同包实现前发现的Security信任条件和libproc接口语义。首次I在写入前停止，
同一R修订精确输入后复用同一I继续四文件源码实现；尚无源码审查或运行通过。
额外5份个人SDK27公开头84235B及一次官方libproc.c28996B惰性正文已留存；
原2次查询/4次网络失败/2份SDK头保留计数，追加范围明确，不重置旧预算。
严格anchor apple、直接导入结构及固定9槽位列表拒绝规则已冻结；目标15.5编译、
kernel回收/截断、sandbox语法和实际拒绝效果仍待资格。local/guest/extract均0，workflow禁用。
前序45122b4常规Tests38090761934 SUCCESS、native job38090761962 skipped。
G0计数仍85 verified/10 blocked/7 locked；真实GUI/engine、权限/签名、公证、
缺NE profile的系统VPN以及最终ADR不能由source准备或纯39测试替代。

2026-10-11 guardian首轮SOURCE REJECTED：四文件候选已写出，70用例中43有候选执行分支、
27明确未完成；此前41/29为临时估计，已由最终清点替代。原24 Python测试方法保持，新增测试未运行。
集中R发现共享decoy残留、角色必读文件/启动exec授权遗漏、异常/超时路径跳过回收、
C26原生注册桥未完成及布尔证据过宽；runtime/local/extract继续0。
同一I依次修正held-child回收→独立输入/profile/effects→C26登记/终态通道→全部控制和严格typed gate，
再由同一R审完整补丁；SOURCE driver上限明确修订1800行/98304B，其余四文件预算不变。
源码通过后方可冻结synthetic mock1和单次hosted完整包，不逐参数试跑，不删除32行/70子例。
后继仍为真实engine/GUI→组织签名公证→NE profile/权限/系统VPN→A/B ADR与G0汇合。
新增成本窗口580075非缓存输入/137690输出、缓存97.31%，仅到首次拒绝和修复派发，
不是成功效率样本；无配对单会话或账单成本胜者。费用详见agent-cost-comparison.md。

2026-10-11 CORE 限定 SOURCE 增量已接受：六项所有权/清理/发布类型修复，
证据见 task-results/G0/native-core-ownership-review.md；整个 guardian 包仍被拒绝。
唯一九项 Python 隔离测试实际执行：前四通过，第五错误分类断言失败，后四 failfast 未执行。
60个真实效果 guard 调用为0，所有source pins保持，owned临时根已移除；额度consumed0。
失败原因是测试1秒预算在 capture end-4 前置检查触发 timeout，尚未进入清理注入路径。
同一 I/R 将仅修正该测试的固定时钟/正预算和路径断言，再验证受影响与未执行五项；
不重跑已通过四项，不改变生产安全逻辑，不复活旧额度。
详细后继顺序见 g0-next-execution-plan-2026-10-11.md；G0仍85 verified/10 blocked/7 locked。
06:42:07–08:03:18Z 全链路805811非缓存输入/175726输出，缓存97.27%，
见 metrics/native-core-source-local-first-usage.json；无匹配对照或费用胜者。
真实GUI/engine、签名公证、缺NE profile的系统VPN和最终ADR仍必须验收；main未合并。

2026-10-11 CORE Python 限定证据关闭：仅单测试修复13行/946B，生产代码未变。
唯一 LOCAL2 affected5 全部通过，0.159790秒/570B，60guard调用0，9source pins保持，owned根已删除。
R 接受原前四项与本次五项组成九项限定注入证据；原失败与未运行历史保留，不盲重跑九项。
result SHA1d0c965163971c698f99752d13d8d96269a0b96962fbf73613066eaa340dc1c9；
LOCAL2额度已消费0。这不是Swift/kernel、完整guardian/GUI/engine或G0通过。
下一ready准备只限文件发布与逐例fixture输入，不扩展C26/socket/27项控制；同I/R，无新增代理。

限定源码/证据 checkpoint1075914 已推送feature。常规Tests38124211523 SUCCESS，
含现有Bash回归、配置集成及pinned mihomo/sing-box客户端校验；正式Release跳过。
native实验38124211526 SKIPPED，保持禁用。常规CI通过不代表新guardian或G0 runtime验收。

2026-10-11 fixture/nonce 纯输入源码已写出，未审查接受、未导入或测试。
Binding1bcc0d532ec91eac86342f16db21e2678912d7bf274cbb1a1bf2387cf08827d8；
build.py1600行/94691B SHA46ea7d07fae43fd7db230537360a9704f818965ce9d4cc44986c8374a0fd52d7；
test_build.py1279行/84921B SHA3275f8d30d8f903c1b3eece955746416a1740382a44da3eff266a765c01aa609。
纯计划始终runtimeEligible=false，实际writer/native adapter/compiler/probe仍未实现。
同一R精确diff审查遇用量上限中断；13:41Z用户返回后恢复同一审查，不新增代理或升档。
此状态仅为待审未提交diff，不能提升G0。所有新运行/检索额度0，native workflow保持禁用。

2026-10-11 fixture/nonce 限定闭环：3行父目录关联修复SOURCE已接受；
原LOCAL1预检失败（旧临时AST文件缺失）只运行wrapper，candidate/runner/tests均0，封存不重置。
明确后继以1075914已提交源码的fc3f74… AST基线代替临时历史快照，未伪造原快照。
LOCAL2两个纯方法实际PASS，61guards0，0.679257秒/238B，sourcepins保持、ownedroot移除，R已接受。
结果fba9f814edc57b77fc27e21eefff4a268911530494715612fd05d041e29e027d；所有额度消费0。
只关闭纯语义；实际writer/owner证据/native adapter、compiler/probe发布与完整Step2仍未完成。
下一前置C26进程登记/终态所有权，随后回接实际writer；其余完整控制、真实GUI/engine、签名NE/ADR不变。
本窗922740非缓存输入/97241输出、缓存95.54%，准备与协调开销过大；详见成本记录。
没有配对单会话费用胜者，不把高缓存或2方法PASS当作总体效率/G0完成证据。

2026-10-12 C26限定闭环：五角色登记/ack、G唯一terminal、B本地发布及拒绝测试已实现；
集中SOURCE审查发现四处证据/FD/放行边界缺口，经一次定向修复接受。
LOCAL1五方法实际运行，前四通过、第五因注入状态缺kill_at而报cleanup；62guards0，owned根移除。
生产代码未改变，18B仅补测试时间戳；新LOCAL2只运行第五方法，实际PASS/0.199795秒，
62guards0、无errors/failures/skips/unrun，源pins保持、owned根移除。原失败与耗尽额度保留。
结果36a01286718dfdfd982939c66946661db815ab93f71970a2fd26e968241993d1；
关闭报告native-c26-channels-local-closure-review.md；限定4+1证据不是单次五项通过。
终验报告落盘后R受用量上限中断，恢复同R确认；未新增代理、升档或重复运行。
原生编译、真实FD/ESRCH/回收、完整70、writer/socket、GUI/engine、签名NE/ADR仍未完成；
G0仍85verified/10blocked/7locked，workflow禁用，main未合并。下一卡以本批提交为基线准备实际writer。
全链路窗口539758非缓存输入/136575输出，root+R人工输入67.15%；不是配对省钱证明。

C26 checkpoint eb7b16ad115b0b637599b82e55a6a5253cd8aa9b 已推送feature；
常规Tests38166356232 SUCCESS（Bash/ShellCheck、配置集成、pinned真实客户端校验），
native38166356313 SKIPPED/仍禁用，正式Release跳过；不是C26系统验收。

2026-10-12 writer限定闭环：B-owned两槽写入/身份权限/fsync/close/new-inode/nonce/
未暴露回滚及C26-only恢复已实现，producer-blocked保持。集中审查发现close例外跳过清理、
capture目录/截止未绑定、重复回执容量问题；一次三项修复接受，SOURCE-only余量修订保留。
唯一LOCAL1六方法实际首次全部PASS，1.167865秒/582B，68guards0/unavailable2，
无errors/failures/skips/unrun，owned根移除，sourcepins保持，额度consumed0。
result6359a887e3adbd481495f084b39d9fc0569d3b51571648142780db631ef414b5；
关闭报告native-fixture-writer-local-closure-review.md SHA41bee4ddabab911b3fdb1ca67c250b6d596906ace1570198f136a64da21b8c0f。
仅关闭SOURCE/注入证据；真实FS/nativeowner/normal69恢复/context消费兼容/编译器probe/
CURRENTsocket/effects/full70/Swift/GUI/签名NE/ADR仍未验证，G0状态不变。
全链路283373非缓存输入/90878输出，人工root+R49.35%；非配对样本，无费用胜者。

Writer checkpoint5ebbd6ab52d55bca6c4852c117af3c605dfebaf0已推送，Tests38169708618SUCCESS，
native38169708593SKIPPED/禁用。后继依赖检查：compiler/cache/probe不独立ready，
缺normal-case全writer退出证据；先补native fixture/context生产消费（package-root/caseToken/
generation/nonce一致），再补normal-case owner proof；不以ordinarywait/drain冒充安全发布。

2026-10-12 native consumer限定SOURCE首次接受：实际main两槽只读/close证明、
package-root与caseToken/index/generation/nonce/prefix验证、精确G/H/echo/helper读取规则接入。
E规则保持；旧restartnonce/二次engine路径改为fresh-B-epoch前置拒绝，所有矩阵/gaps保留。
31项独立注入检查已编写但未编译/执行；nativeowner/真实profile/IO/完整G0未验收。
SOURCE报告native-fixture-consumer-source-review.md5290B SHA50fe7f6589a401b2145c5569d8ceb249826c610fad6dcb6e02da0848d9d71178。
三候选pins中断前后保持，沿用R恢复，未重写或重跑。下一前置normalowner回收/freshBepoch，
compiler/cache/probe仍依赖该证明，不把普通wait/drain冒充writer全退出。
全链路425024非缓存输入/53689输出、人工root+R86.97%；含低档主会话恢复输入开销，
比例反弹，无单会话费用胜者；成本记录不隐藏暂停/恢复。

Consumer checkpoint8cf883912038c8cd85aec76a966a8ffdbf621843已推送feature；
Tests38188618802SUCCESS，native38188618833SKIPPED/禁用。31原生检查未运行；
下一ready准备normal-case owner-free restore/freshBepoch，仍不提升G0或合并main。

2026-10-12 normal owner/fresh epoch：限定SOURCE接受；LOCAL1实际六方法开始但报告异常，八项均未接受。保存原失败后仅修复测试lambda调用与无IO异常记录器，新LOCAL2八项mock全部PASS（0.584235s，68 guards全部0，owned根清理）。Swift新增50项仅编写未运行；原生/真实FS/完整70/签名/NE/G0仍未验收。证据：task-results/G0/native-normal-owner-epoch-local-2-result.json；消费记录local0。

normal owner/epoch checkpoint `fde1eb1d1b5c7c37c5e83838af0e7d7b9954d443` 已推送；Tests CI [38195177573](https://github.com/EasyIndie/EasyNet/actions/runs/38195177573) SUCCESS，含ShellCheck/回归/固定实客户端验证；native workflow38195177558 SKIPPED，正式release SKIPPED。此CI不替代原生owner/profile/系统VPN验收。

编译/cache/publication首候选集中SOURCE评审REJECTED（task-results/G0/native-compiler-publication-source-review.md）：F1 chmod/close实际证明及故障触达；F2 cache/tmp regular严格0600；F3已验证compiler manifest接入后继inventory并打通真实字典IO发布/恢复。当前由同I修复，8Python/28Swift仅编写，runtime0；不得将首候选标记verified。candidate-1/2完整快照已保留，无需历史重建。

2026-10-12 publication后继：F1–F3及mock补项SOURCE接受；实际LOCAL1八项执行7PASS/最后集成项cleanup error；仅最后方法修复mock缺失文件/写粒度后LOCAL2仍cleanup error，实际guards全部0/root均清理。两条失败结果与local0消费记录保留，不再自动第三次单项重试。当前卡未verified；按两次失败升级R及主线纠偏，将未关闭项纳入完整链路集成决策，完整G0计数不变。

2026-10-12 主线集成包已冻结：`NATIVE-GUARDIAN-INTEGRATED-SOURCE-1`，base b67ae2333107f016528e0ac509ff4217ae3bc4f9；R合同 SHA e49d42055ecd3154d49d1325fa4da65eba1ba378ffd0046f77ea938c68a4ade7，binding SHA abe1b1019b94c4a3ca608edf7e2c65833f7bc5533a17df5f222e51713e023085。root核对输入/readonly/branch-base接受SOURCE范围，fresh I Solmedium执行，fresh R Solhigh集中审查。一次涵盖共享时钟链路、schedule2/v1、config恢复、剩余controls/CURRENT/effects及driver串联；runtime/import/compiler/guest/network/extract0，producer-blocked保持。历史最后测试两次FAILED由本包显式接管，未改成verified；G0计数不变。

集成包amendment1：edit前发现CURRENT non-socket FD集合未定义，R在同一合同补齐symbolic SOCKET/PIPE/VNODE闭合集合及role/channel/stdio实际证明要求，未知或无证明拒绝；符号导入可用性仍targetqualified。当前合同 SHA ec9d70873b0d78154122b94c7418e9c2f1dc77ff3126c5a9b93c49b47676fb22，binding SHA f2ec4c11d56324e042a7d06db07564ee911d9f5454279ad8c9b9a8c1d67edf69；输入快照不变，I恢复同一集成包。没有新卡/调研/运行额度。

集成readscope机械补充：同一Guardian.swift的Control parser与Pipe/Drainer/FrameReader为C15/C31已冻结recipe所需，允许有界读取，及四允许文件中已冻结seam的直接既有callee；不新增文件/SDK读取/实现边界/运行授权，避免因遗漏行号不断停工。合同语义及caps保持。

集成amendment2补齐C13的实际tool观测时序：复用既有held --prepare取得bootstrap真实tool及hash FD close，将原始输出绑定到同renderer实际wait/EOF/close私有receipt；candidate wrong-tool数据变更由B在arm/S/E之前拒绝。没有新role/driver/运行，v1保持；target资格不宣称通过。当前合同SHA5171aafc5c10746104b0904066305904c6bc16896d664748b2a7eac833882588，binding SHAdb7aa773923153aae8323e00e3bba0725bdc65fd5a5fe3431c1ba46db372763f；I继续同包并一次核对其余接口矛盾。

集成final amendment3集中闭合剩余接口：C15仅schema2固定{G,H}与H→G实际帧hash/normal terminal/held G/H退出证明；CURRENT自有socket同FD地址布局校准，E仅proc端点与held G/echo peer反向关联，不声称跨进程getsockname/FDtransfer。I一次可实现性核对未发现其他已知矛盾，继续完整四文件候选；旧v1与所有真实资格保持。当前合同SHAae6eecddf7fc8faa2754533ad8d67cee89f13ceecc94fccaac8cd45f526b891e，binding SHA5a9e4408a2ecc692fbaa7ec57fef33e46be3bcd2f17c6e69e01c81af24ba0390；runtime0。

2026-10-13 同一集成包恢复：原I因usage limit中断，当前四文件partial未审查、未运行；Python ASTonly通过。原/tmp基线快照不再存在，root从b67ae23四个精确Git blob重建且标注非历史snapshot，另保存当前partial。恢复记录task-results/G0/native-integrated-resume-2026-10-13.json。旧agents不可用，fresh I Solmedium按当前冻结合同继续剩余链路；未重开架构/新卡/运行，G0状态不变。

2026-10-13 同一 integrated SOURCE 包的 R amendment4 已接受：prepare v2 的 currentSymbols 经实际 renderer raw 与 nominal receipt 固定到同一 controller/tool，包含 FD 与 TCP/IPv4 socket 的闭合符号映射，禁止猜 ABI 或由 candidate 自授类型。v1、文件/runtime caps 与真实平台资格门槛不变。合同 SHA 976e591fea58fde39dbdb64f970d7b0be93a5e147eeab664cb86c08e5e3a8583；binding SHA 0dfb6738284ae55d75048c751d9c105543a98cf1e861d8c781f0441e805d0952。Root 静态 JSON/hash/whitespace 核对通过，I 已恢复同一卡四文件实现；本条不代表实现或 G0 验收完成。

Integrated SOURCE 中期用量（包括原准备、接口返工、quota 中断与恢复，2026-10-12T06:34:09Z 至19:04:34Z）已存 metrics/native-integrated-source-interim-usage.json：未缓存输入854238、输出111671、缓存命中97.46%；main/R/I 未缓存分别291908/207998/333036，auto另列21296。尚无完成验收或匹配单会话样本，不能据此认定多代理省费用；保留全部前期成本，终验后追加完整窗口而非重置。

2026-10-13 用户确认额度恢复后，同一 integrated SOURCE 包恢复。R amendment5 接受 schema2 canonical index60 的固定单 helper 进程组首领例外：parent/session=S.pid，group=helper.pid，实际所有权与终止/EOF/drain/wait/reclaim 证明保留；v1/其他用例不变，无 caller topology 选项。合同 SHA 47cecfc1758b3eeb5f3b9219a423d5abb220a44880442af8817f44f193cf4ce2，binding SHA fc45d87e5735b624cba736f321968901576a7365caad03ba4fd521aaac67ba61。Root 静态核对通过，原 I 恢复同一 partial；运行权限仍未开放，G0 状态未增加。

同包 C20 amendment6 的 R/Root 静态审查通过：index44 active generation1 固定注入 same-run generation3 的合法状态作为不同代拒绝用例，不宣称历史流量；实际 fresh readiness 与正常闭合仍强制。合同 SHA 8858e0c1a7542f63b101b8ebead7de7d8f57746c8554e4d99253e399cd724069，binding SHA b4893fadaf2a34e5e0ab736710c7c1c1e91185f930582abd5dd5d8dff1fd4bfd。剩余 C26 的实际 source/dup/close 与 Birth/receipt 关联正在同包 R 冻结，未授权执行或宣称完成。

同包 C26 amendment7 经 R/Root 接受：schema2 现有 Status 追加固定 launch/nullClose/closed 原始实际资源证据，保守483B含LF，512B硬上限保留；effects.fdManifest 关联 held Birth、actual registered raw 与 C26 nominal receipt，禁止 candidate allowlist/合成 close/晚于 sample 关闭替代。合同 SHA f1797bdf864e80e8add616161d81a39717f52633d50447655d54741ae2b5d6f3；binding SHA 7be2c52873d128afae1ebb121befb046f1a6528f0cf033fb99c7573d8e573bcf。I 已收到最终两接口并继续同四文件 SOURCE；runtime 仍0，G0 状态不增加。集中剩余语义检查未发现其他明确接口冲突；后续以完整候选与集中审查收敛。

同包 amendment8 经 R/Root 静态审查接受，集中核对70子例/32行的角色与观察阶段：B-unexposed规则优先（含index47），index45真实3角色无E且取消前采样；46/48在实际starting注册后ACK前采样，再要求真实取消/占端口拒绝及完整清理，禁止虚构ready/HTTP成功。合同 SHA c586653dbd0ee913acfd4385920e6e14c5f0027db11a7d8af78c80187ad77fe9；binding SHA 1a4c466ecdf8ed2836c956a8d49a873567653d1cd3e3499cc5430c07133e6555。原I继续同四文件SOURCE；运行权限仍0，未提交完成或增加G0 verified。

完整四文件候选已冻结：749585B、正增长148445B、changed1985行；AST2/hash/diffcheck/caps静态通过，但集中 R SOURCE REJECTED。五项可行动问题见 task-results/G0/native-guardian-integrated-source-review.md（C26字符串边界、逐recipe谓词/owner关联、C26 nominal角色绑定、精确监听socket约束、B可信profile绑定）。原I执行同卡一次有界返修，旧snapshot/report保留；所有行为测试仍UNRUN，无runtimegrant/runner/资格或G0状态增量。

SOURCE集中审查后的完整中期窗口（2026-10-12T06:34:09Z–2026-10-13T07:19:50Z，未重置原准备/返工/额度中断）存 metrics/native-integrated-source-review-usage.json：未缓存输入2230865、输出290244、缓存命中96.77%；main low 497971/43871，R high586202/84175，I medium1125396/161263，自动审批另列21296/935。当前SOURCE rejected，无真实G0增量及匹配单会话样本，不能证明多代理更省；本包接口未定与集中审查发现的证据缺口带来显著返工，成本优化尚未验证。继续同I有界返修，不能通过重置窗口掩盖成本。

repair1 四文件 SOURCE 经集中定向 R 接受（771176B、正增长170036B、changed2220）；五项原 finding 已在源码/负例层闭合，详见 native-guardian-integrated-source-repair1-review.md。五方法/Swift仍UNRUN，target/g0无增量。Root复用稳定guarded harness准备唯一后继5method mock binding/executor，正进行限定grant审查；新root/新一次消费，不复活旧额度，编译/network/engine/guest/extraction仍0。

唯一 integrated local attempt1 在完整预检/专属reserve1→0后实际执行：首方法 publication_production_order 报 Reject(cleanup)，其余4方法UNRUN；68guard调用0、临时root已移除、无外部limit，原始失败报告 SHA999edba68cf20f223ed0bda2226022cfc622aea7c9f0c754e518308fbbbb6db8。不是5PASS，也不复活预算或自动重试。限定R正在归因，需可行动同包修复及独立后继grant；G0/真实资格仍无增量。

## 2026-10-14: injected model failures resolved

The eight selected methods now have cumulative PASS evidence (four receipt-run successes, two alignment-run successes, two final C26 PID-run successes). Final full-chain pair: each74epochs/70cases;49.303s;68deny guards0;owned root removed. This is model-only and not one eight-method run. G0 stays85 verified/10 blocked/7 locked; native/engine/GUI/signature/NE/VPN gates remain. Consolidated defects and exact evidence: [resolution report](task-results/G0/native-guardian-model-resolution-2026-10-14.md). Intermediate failures and exhausted grants remain preserved. Return next to the route-reset hosted macOS mainline after bounded result review.

## 2026-10-14: feature checkpoint and hosted stage preparation

Reviewed model checkpoint d4f884e2739a905b5b72fa6187debf2fb2665a6a was committed and pushed only to codex/feature/self-hosted-byos-byoc. [Tests run38506395731](https://github.com/EasyIndie/EasyNet/actions/runs/38506395731) completed success; [native run38506395736](https://github.com/EasyIndie/EasyNet/actions/runs/38506395736) completed skipped with workflow disabled. Main and release gates untouched.

Root accepted the bounded SOURCE preparation card in [hosted package proposal](poc/client-framework/native-hosted-package-proposal-2026-10-14.md), amended to bind exact ordered52 control names in independent trusted acceptance. NATIVE-HOSTED-STAGE-SOURCE-1 is frozen with runtime/local/guest0; only pure stage/receipt validator plus two authored tests, two files≤200changedlines. Public producer-blocked/extraction gates remain closed. Actual target/tool identities, controls receipts, extraction, engine, GUI and NE gates remain separate and unverified.

NATIVE-HOSTED-STAGE-SOURCE-1 closed:131changedlines/2files, independent SOURCE review accepted; sole bounded local test PASS2/0.217672s/68guards0/owned root removed. Actual runtime entry unchanged producer-blocked; no G0 increment. [Completion](task-results/G0/native-hosted-stage-completion.md). Next is exact existing-driver controls runtime/receipt preparation, not another mock framework.

## 2026-10-14: controls execution wiring closed at source/model level

NATIVE-HOSTED-CONTROLS-WIRING-SOURCE-1:226changedlines/2files, independent SOURCE accepted, exact2 local methods PASS17.849078s;52 injected nominal control closures projected under64KiB;68guards0/root removed. Default entry has no launch permission, engine/archive hardstop retained. Mapping and C16 byte-cap defects resolved before source edits, with no native retry spent. [Completion](task-results/G0/native-hosted-controls-wiring-completion.md). Actual macOS workflow/permission freeze and one controls guest are next; G0 ledger unchanged85/10/7.
