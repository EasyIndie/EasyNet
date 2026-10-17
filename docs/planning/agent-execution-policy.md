# 演进分支与低成本模型执行规范

用户约束：所有演进在 `codex/feature/self-hosted-byos-byoc` 上进行；**全部演进完成后才合入 main**。
分支起点 `1d288dc747862486c930d5d21042b3fc4339e16f`。当前 feature 分支已于2026-10-09按用户 runner 验证授权推送；main 未合并。

2026-10-07 用户授权持续推进：无需用户决定的工作可以连续执行到完成，不按批次
重复征求开始许可。协调者持续准备、派发和审查下一张 ready 卡；缺少真实目标、凭据、
平台授权或必须由用户作出的取舍时，说明具体阻塞并询问，同时推进不依赖该回答的工作。
这不替代最终 main 合并授权，也不扩大为未限定云资源或生产操作授权。

## 分支、交付与最终合并

- 演进文档、PoC、测试和实现都提交到演进分支，不直接修改/提交 main。
- 每个小任务独立可审查 commit；不把长期演进做成单次大 commit。阶段 PR 若需要，只以
  演进分支为 base。可选短期工作分支也从演进分支派生并回到演进分支。
- G0/G1 等阶段验收不是 main 合并或正式生产发布授权。维护 main 修复可在演进分支吸收；
  记录冲突及定向回归，避免在共享长期分支强推改写历史。
- 测试产物标明 feature SHA 和非正式版本；不要打会触发现有正式 release job 的 semver tag。
  `tests.yml` 已由 G0-07.3 增加 feature PR/push 测试覆盖，原 Bash jobs 与 tag gate 保留，
  并保持正式 release gate。测试 VPS 的 compat 与生产 balanced 约定继续适用。
- 在用户“全部演进完成”约束下，G0–G6 全部纳入最终合并检查，不再以只交付核心 G4 为合并门槛。
  可选 Agent、同步、原生 WG 等候选可以经明确 ADR 接受“不实施/不适用”，但不能用
  `verified` 冒充实现完成。取消/缩小已承诺范围需用户明确接受，不能自行把未完成项移出 gate。
- 最终才开向 main 的合并 PR：全任务状态与证据、平台支持范围、兼容迁移和回退文档、完整 CI/
  实客户端/实机验收、secret 扫描、最终 main 差异评审。获得最终合并授权后再合并。
  本规范不是提前授权 merge/deploy/云资源销毁。

## 2026-10-18 已接受的管理内测MVP与首发汇合

用户接受[管理内测MVP范围](mvp-delivery-review-2026-10-18.md)，并明确首发必须含GUI、应用内VPN；
R Sol high独立架构评审接受本次依赖修订。以下条款替代10月9日对首批管理组件的完整客户端G0串行前置：

- Go/SQLite方向沿用；target/库存、凭据来源/trust、SSH、只读预检、plan/操作所有权与Bash部署
  可在各自生产合同、依赖/平台、权限和故障门槛通过后推进，不等待完整G0-06.3。
- successor production contract、生产SQLite/vault/SSH选择、durable操作记录/远端owner及unknown不重放
  等原安全要求保留；每次先冻结精确范围并审查，不能直接复制PoC或凭范围批准自动解锁卡片。
- 首发必须汇合真实GUI管理链与应用内系统VPN链；实际UI→engine、所选权限/系统同意、路由/DNS恢复、
  所选内测渠道必需的签名/安装资格仍是首发阻断项，CLI/独立客户端/mock不能替代。
- 完整G0、候选ADR处置、G1-13及完整G1/G2和G0–G6/final门槛保留；内测slice不是父gate完成。
  成本/备份等未纳入首发的任务不因本次修订自动解锁。历史blocked/locked不改verified。
- 一次一个ready实现包。真实凭据/SSH/部署、候选/GUI/系统VPN/签名操作仍需具体范围授权；
  已消费R3运行/取证额度仍0，不因本次产品范围确认恢复。不新增guardian/诊断平台。
- 仍只交付feature内测候选，不提前正式release或合main。旧薄CLI6–8周预算不作为新首发日期。

## 2026-10-09 用户确认的 core/client 调度修订（历史，以上述10月18日例外为准）

Go/SQLite 已接受后可先完成 GUI-independent G0-07 skeleton/fixtures/非发布 CI。
整体 G0 尚未验收时，提前范围只限 G1-01.* 的本地模型/owned inventory/离线测试与 G1-02.1 fake adapter；
先冻结 successor production contract，不能直接用 PoC 代替产品实现。真实 vault/SSH/部署/VPN/签名以及完整 client/G1/final gates 保留。
客户端诊断只剩一个完整 reader-phase 工作包、一次 guest 观测；无可行动证据停止追加，VM 资格另评估。
一次一张 ready 卡；源码、定向测试、证据与用量同卡收敛，root负责机械状态和执行命令。

## 模型分工与升级条件

派发模型与推理档位按 [模型路由](model-routing.md) 的精确映射：D `gpt-6-luna` low、C `gpt-6-luna` medium、I `gpt-6.1-sol` medium、R `gpt-6.1-sol` high；仅 Sol 无法解决复杂争议时用 `gpt-6-astra` high。默认不用 xhigh/max、不自动升档；卡片分配见 [281 张任务卡](task-cards/README.md)。
用户已明确授权按任务卡分配使用子 Agent。主 Agent 只派发 ready 卡，指定可用的模型与
推理档位；普通文档、状态台账、root 命令和普通事实核对可直接完成。较完整文档/报告用 D；
已冻结小函数用 C；SSH/vault/state concurrency 用 I；纯官方事实收集用 C，资料取舍用 R。无需逐卡重复请求模型授权；不自动生成数百个新聊天。
本授权不包括 main 合并、正式发布或未限定目标的云资源操作。

用户要求用真实数据比较主会话与子代理，执行时遵从 [成本比较规范](agent-cost-comparison.md)：
每张执行卡记录准备到终验的全链路用量，包含主会话协调/子代理/评审/返工，自动审批另列。
短机械工作留在主会话；可选冻结的低风险 ready 卡由主会话完成作为匹配观察样本，并记录
实际模型档位。其他派发仍遵从卡片分配；一次一张卡、安全评审及最终合并门槛不变。
fresh 子代理只是上下文隔离策略，不是已证明节省费用的结论。

| 类型 | 低成本执行者可做 | 评审职责 |
|---|---|---|
| 文档/fixture/机械适配 | 给定文件与格式后的定向修改；只运行列出的检查 | 检查范围、状态和证据一致性 |
| 冻结合同后的代码 | 单一函数/adapter/数据验证规则、对应行为测试 | 抽查边界，阶段集成复核 |
| ADR/平台/Provider 选型 | 按固定表收集官方证据，单候选 PoC | 比较并接受决策；防止任务内隐式选型 |
| SSH trust/加密/权限/销毁/恢复 | 按已接受规范实现和生成故障测试 | 必须逐项审查，不能仅看测试绿 |
| Gate / 最终集成 | 执行已授权且明确的验收步骤，整理脱敏结果 | 确认真实环境及目标覆盖，判断阶段完成 |

以下任一情况停止扩大改动，输出 ≤10 行阻塞说明交给评审：接口/ADR 未定、需要读超过任务卡
列出的依赖、同一失败定向修复两次仍不通过、涉及信任/密钥/权限设计变更、跨越两个工作包、
改动超过文件或 diff 目标。先保存可审查 diff 和复现，不无限重试或反复发送整个仓库。
安全故障第一次发现即升级，不等两次。后续任务必须等前置状态 verified 或明确 accepted-not-applicable。

## 省 token 的工作方式

1. 读取短 AGENTS、任务卡和列出的局部代码；通用开发参考按变更领域读相关节。
   不为每个任务重新读取全部 roadmap、168 条目录、GitHub 历史或完整 CLAUDE 副本。
   后续卡默认派发新子 Agent（fork_turns=none）并给出有界输入；不要长期复用实现/
   评审 Agent 的逐卡聊天历史。只在同一卡局部修复时沿用其上下文。
2. 由准备者把下一批任务具体化：固定实现路径、接口版本、fixture、命令及预期结果。
   定位用 `rg`，先行号命中再小范围读取；未知工程目录先等语言 ADR，不猜路径。
3. 一卡一目标；新卡用 `fork_turns: none`，读依赖的已接受合同即可，不复制上一轮聊天；不要用旧历史代替新卡输入。一次定向恢复不可用时不自动升贵，修复沿用同一 agent且不重复完整研究。
4. 默认只运行受影响测试。代码、输入与环境未变时复用既有通过结果；修复后重跑受影响检查，阶段整合才跑完整相关套件。测试失败保存日志，
   返回失败摘要和必要片段，不回传几千行成功输出。
5. 最终输出 task ID、改动文件、测试结果、commit 或未提交 diff、残余限制；≤12 行为默认。
   每任务交接 ≤300 字；问题确需证据时不以字数为由隐藏信息。
6. 用状态台账去重；没有新增代码/故障/不确定性时不重复全量审计、浏览或实机验收。
   外部时变事实在需要选型/升级时核实，记录来源和日期，不每次刷新定价。

### 公开来源与网络 transport

派发前明确已可用的 transport，不能只给 URL。已授权的官方惰性文本查询优先使用
web/用途明确的连接器；需要 shell 时，当前环境网络受限，应通过 `exec_command`
的 `require_escalated` 与自动审批访问精确公开来源。例如固定 GitHub API 用 `gh api`，
不要先用默认沙箱 curl/urllib 连续尝试全部来源。此路线不授权读取凭据值、扩大目标或执行上游代码。
遇 DNS/连接权限失败，先停用同一失效 transport；不得继续耗尽其余来源预算。
已有授权范围内可采用可用的审批路线，不因普通沙箱失败另问用户；自动审批拒绝则遵从
实际拒绝原因并报告，不绕过。失败请求仍累计；切换 transport 的额外请求也占预算，
剩余不足时先明确新的有界范围，不能重置计数或把不合规取证记为预算通过。
大 release 元数据应在派发时明确响应上限/过滤与原始留存方式，避免事后调高上限掩盖超界。

上述是上下文控制和减少返工的办法，不保证固定节省比例。可记录实际模型/token/任务耗时/
返工次数，再比较低成本执行 + 少量审查的总成本；不能只比较单次模型价格。

## Ready 任务卡模板

```text
ID / 上层工作包：
状态：planned | ready | active | review | verified | blocked | accepted-not-applicable
执行角色：低成本实现 / 评审
前置任务 + 已接受合同版本：
单一目标（1 句）：
输入文件（精确路径 + 相关节/函数）：
允许修改文件（≤3 实现 + ≤2 测试/文档）：
禁止修改：
行为示例：输入 → 输出；失败 → 明确错误
验证命令与预期结果：
完成证据（diff/commit/测试报告）：
升级条件：
```

没有精确路径、验收命令、行为样例、冻结依赖的条目只可 planned；168 个原条目已拆成 281 张卡；各卡的 ready/locked 状态以 task-cards 台账为准。G0 的架构/PoC 工作分别用证据表与单候选验收代替实现函数接口。

## 第一张任务卡（执行记录）

- ID：G0-01.1；角色：低成本文档实现；状态 verified；
  实际由 gpt-6-luna low 子 Agent 完成，证据见 [结果报告](task-results/G0/G0-01.1.md)。
- 目标：核对 planning 本地链接及 Agent 指引入口一致。
- 输入：`AGENTS.md`、`CLAUDE.md`、`docs/planning/README.md`、本规范的分支段。
- 允许修改：前三个输入文件；禁止改 scripts/tests、main、外部 Issues 或自动提交/推送。
- 验收：检查 Markdown 相对链接存在，CLAUDE 引用 AGENTS；`git diff --check` exit 0；
  `git branch --show-current` 输出约定 feature 分支。无改动需要时报告通过，不制造空提交。
- 输出：文件/链接检查结果与必要 diff；随后准备 G0-01.2，而不是直接进入工程实现。

G0-01.3 的 commit 只在已明确授权提交时进行；台账须保留未提交状态，不能假报已收敛。

## 卡片解锁与完成状态

准备者从 [binding 模板](task-binding-template.json) 创建本卡 binding，冻结 implementation/test
文件、合同或证据版本、精确验证命令/预期、目标环境及实际授权；评审后 status=frozen。
同步卡 JSON 和 Markdown 的 allowed_writes、implementation_writes、锁条件和状态。
原实现输入尚不存在时，先由前置卡产出；不要用未来目录名称代替真实上下文。

验证：`python3 docs/planning/validate_task_cards.py --card <ID>`。
该命令只验证任务计划，不执行任何行为测试，也不把 locked 卡自动升级为 ready。
完成时增加 completion.evidence_path 和 completion.reviewed_by；不适用另需 ADR 路径。
实机/云/签名验收必须记录实际目标和报告；纯文档核对不能当作已通过系统验收。

## 已接受的首批设计与后续实现门槛

G0-01/02/03 的限定范围已完成，见 [本批记录](progress-2026-10-06.md)。
ADR-001/002/003 接受的是演进设计，不是已实现或实机验收。
[六份合同](contracts/README.md) 是离线样例，不能直接复制成生产 schema/能力注册表。
后续准备者必须按 [ADR-002](adr/ADR-002-protocol-runtime.md) 冻结并审查 successor
生产合同，分开方法实现、格式语义、目标资格和 live acceptance。SSH/授权/回执/锁的
未实现边界按 [ADR-003](adr/ADR-003-ssh-first.md) 的 task gate 落实。
G0-04.1a/b/c 三候选证据表已完成，见 [第二批记录](progress-2026-10-07.md)。
Go 为候选 A、Rust 为候选 B，仅用于 PoC 比较；新拆 G0-04.2g/j/h/k/l/m/i 分别处理
fixture、拒绝验证、auth/trust、transport/auth deadline、bounded output、Run/unknown、cancel，原 G0-04.2a 验收完整候选 A。
[SSH lab v1](poc/controller-language/ssh-lab-contract.md) 已审查；只解锁具备工具链、
精确路径与可执行命令的下一张小卡。证据收集不等于生产语言选型。

## 用户确认的 G0 优先收敛

用户2026-10-09要求按建议推进直到G0完成。优先执行 G0-06 收敛/候选资格/ADR与阶段汇总；完整G0不能由Go工程通过代替。aq审查已接受，B准备不等待A签名，最终ADR显式汇合A/B六张资格卡；A的历史失败前置只在独立实证successor覆盖后替换。诊断余量仍仅一个完整工作包、一次guest，未知后停止归因并评估独立环境。缺签名/设备/授权时说明具体阻塞，继续独立准备；既有G1离线例外不扩大。

## 2026-10-10 hosted CI 与组织凭据补充

用户确认开发机是个人自用、无可反复重置的全新 VM，提出按 hosted macOS 版本测试并使用组织凭据完成公证/发布。[hosted CI 路线](poc/client-framework/hosted-ci-qualification-route.md)已经独立 R 审查接受，作为环境准备主线；个人实验账户/本机 Xcode 登录不再是无密钥 CI 前置。先限定 macos-15 arm64 基线，再按成功合同扩展 macos-26 arm64、macos-15-intel；每格预算与 tool/source/action 身份单独冻结。标签不是精确镜像 pin，GUI/NE/系统同意与完整 gate 不免除。ar/av 已消耗预算与禁用状态保持，新合同接受前不重跑/新开 guest。组织 secret 的名称、用途、仓库范围需先核对，不读值或触碰个人 Keychain；签名/公证单独可信 SHA job，正式 release/main 仍遵从最终门槛。

## 2026-10-13 路线重规划

当前调度入口为 [路线重规划](route-reset-2026-10-13.md)。它收敛工具包收尾、明确真实产品gate和外部阻塞，停止扩展实验框架；不改变模型映射、G0–G6范围、G1离线例外、必要独立安全审查、合同运行授权与main最终合并约束。既有消费不重置，planned卡不自动解锁。

## 2026-10-15 用户要求的推进纠偏

当前执行以[唯一工作队列](route-reset-2026-10-13.md)为准。单个行为包包含实现、局部测试与短结果，
不再逐层拆出SOURCE/绑定/收尾代理。入口用不导入候选的惰性测试先验收，候选执行继续保留
原安全资格，真实产品门槛另计。普通修复不重复全量模型；失败记录必须有限可归因。R2结束即
决定是否可直接准备R3；不能就停止新增支撑实现并提交具体环境/依赖取舍。历史失败/消费保留，表内planned不是执行
许可；不授权重跑、删除控制、提前G1、main合并或发布。R1仅限既有禁用launcher及惰性回归。
