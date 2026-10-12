# 主会话与子代理的用量比较

2026-10-10 [native compile 工作包](metrics/native-build.json)：非缓存输入330,680、输出65,115，
缓存97.68%；本机与hosted均17tests/3fail，compiler gate未进入，无资格成功。
主会话132,170/21,736，I56,045/21,546，R87,675/20,807，自动审批54,790/1,026。
再次发生发送到idle worker却未启动turn的root调度错误；该开销已计入。
独立安全审查仍有必要，但本包没有证明多代理节省；后续先要求具体源码修复/有限验收，
不追加无证据归因、泛化helper或重复静态研究。计数不是账单，关闭工作在截止时间后另计。

2026-10-10 [hosted baseline 全链路](metrics/hosted-baseline.json)：非缓存输入400,039、输出86,528、
缓存98.33%，194用量事件；包含main/I/R/自动审批、两次本机失败及两次不同范围hosted成功验收。
主会话124,557/34,573；I112,580/18,509；R103,227/31,284；自动审批59,675/2,162（非缓存输入/输出）。
一次向已完成worker发送修复但未触发turn的调度错误增加等待/main协调开销，已明确记录，不能当节省证据。
合成8/8与版本metadata通过；没有等范围main-only样本或账单，仍无费用胜负结论。
只保留必要整包I/R；短冻结修复main完成，禁止把高缓存或单个worker用量称为省钱证明。

日期：2026-10-08（Asia/Shanghai）。这是执行成本校准，不改变产品 G0–G6 范围。

## 当前结论与实际基线

**没有证据证明“每卡新开子代理”比主会话执行更省，也没有证据证明全部留在主会话更省。**
当前采取有选择的分工：短小、连续、已有上下文的机械工作在主会话完成；需要独立实现、
不同模型档位或独立安全审查时使用有界子代理。不能把派发本身当作节省费用的证明。

此前报告称逐模型 token 不可得，只检查了 task-result 和账户工具；本次发现本地 rollout
中的 `token_count`，现已修正。旧报告保留当时结论，不回填猜测。仍没有订阅账单明细，
历史任务的精确协调/评审归属也未预先记录，因此不能从这些计数推出费用或反事实省钱比例。

从本项目主线程树读取，合并同一线程的延续文件，累计计数取增量，去除重复快照。
截止 **2026-10-08 09:19:07 +08:00**，共 63 个文件、62 个线程，去除 149 个重复快照；
没有发现计数重置或缺失调用。包含这次用量调查截止时已记录的开销。
可复算数据见 [JSON 基线](metrics/agent-usage-baseline-2026-10-08.json)。

| 执行来源 | 用量增量记录数 | 输入 token | 其中缓存读取 | 非缓存输入 | 输出 token | 缓存输入占比 |
|---|---:|---:|---:|---:|---:|---:|
| 主会话 Sol | 1,122 | 132,870,362 | 130,270,080 | 2,600,282 | 504,224 | 98.04% |
| 子代理 Luna | 286 | 23,131,806 | 22,181,888 | 949,918 | 136,124 | 95.89% |
| 子代理 Sol | 834 | 63,826,076 | 61,058,560 | 2,767,516 | 347,838 | 95.66% |
| 自动审批审查 | 227 | 15,744,171 | 14,295,296 | 1,448,875 | 21,121 | 90.80% |

输入总数包含反复发送并命中缓存的历史，不是 2.36 亿个独有内容 token，也不是账单金额。
`reasoning_output_tokens` 已包含在输出内，不重复相加。表中“记录数”是去重后的用量
增量记录数，不宣称覆盖没有产生用量事件的失败请求，也不等于用户轮次数。
自动审批不是自主派发的实现/评审 worker，单独列出；其是否计入订阅收费未获确认。

主会话平均每记录输入 118,423 token，子代理合计平均约 77,641 token。
46 个带显式 agent_path 的 worker 线程首条观测输入为 30,607–34,994 token，
中位数 31,116.5；这些输入还含运行时指引和工具定义。所谓 4k/6k 的核心上下文目标
不代表真实请求只有这么多 token，也不是硬预算。首条观测不保证就是线程实际首条请求。

数据证明此批子代理的缓存占比并不低，但任务难度、角色、模型和推理档位不同，
不能拿主会话总量和所有子代理总量直接比较单任务效率，也不能把它们理解成两次相同实现。
Luna 的 local_state_model 线程实际有 5,279,902 输入 / 144,030 非缓存输入 /
32,944 输出；Sol 的后续定向修复为 447,641 / 28,313 / 3,199。
两者是不同工作范围，前者还必须加上主会话和评审开销，不能据此称 Sol 省了某个比例。

## 缓存为何不能只看百分比

官方 API 文档说明缓存复用要求前缀完全匹配，并且模型、service tier 和工具等设置兼容；
同一个聊天名称本身不是缓存保证。API 的诊断或费率也不能直接套用为本订阅产品的账单：
[缓存诊断](https://developers.openai.com/api/docs/guides/prompt-caching/diagnostics)。
日志报告的 cache_write_input_tokens 全部为 0；未验证 Codex 对 API 缓存写入的完整映射，
所以这表示本地报告为 0，不证明实际服务端没有缓存写入或费用。

同样质量下需比较输入量、缓存读取/写入、输出和重试的整组指标。缓存高但上下文非常长，
仍可能比一个短上下文代理昂贵；缓存低但反复读取/返工，也可能更昂贵。只在有可核验且
适用于实际调用的费率时，按模型分别计算普通输入、缓存读取、缓存写入及输出费用，
再求和；推理输出不另加一次。没有费率时保留 token 向量，费用字段填 null。
[官方缓存用量与费用计算](https://developers.openai.com/api/docs/guides/prompt-caching)。

## 之后如何获得可比较的数据

从下一张实际执行卡开始，task-result 关联 [记录模板](metrics/task-usage-template.json)：

1. 在准备/派发前记录 UTC 起点，记录 task ID、输入 commit、验收标准、策略 main 或
   delegated、实际模型/推理档位、子代理数量及是否继承历史。
2. 执行到最终验收/提交之后记录终点，按时间窗口提取整个线程树；包括主会话准备、
   派发、读取结果、实现、独立评审、修复及自动审批。测量操作也记为开销，不只报 worker。
3. 若有用户插入的无关问题或其他工作，单列窗口；不能偷偷把这些费用计入某一策略。
   用量按事件完成时间归属，跨界调用或日志缺失时标记 attribution=approximate/incomplete，
   不拿来作精确比较。进程/测试耗时单独记录，不用线程首尾时间冒充任务总耗时。
4. 记录首次通过、失败/修复轮次、审查缺陷及最终验收；不为节省用量而省略必要审查。
   暂未终验的任务不算便宜的成功样本。计数未能取到的字段用 null，不能填 0。

首轮利用 **至少 3 对实际同类小卡**，交替 main/delegated 顺序，预先登记共同验收尺度和
估计范围。比较机械适配/fixture 等低风险工作；JSON 与 SQLite 的实验工作量不同，
不能作为同难度的一对。每次只执行一张 ready 卡，输入与路径仍须冻结。
主会话执行样本记录当前真实设置，不声称它已切换成卡片指定的子代理模型。

这属于匹配任务的观察比较，不能消除任务差异；若两臂模型不同，它比较实际路由政策，
不能把差异全归因于子代理架构。需要更强因果结论时才选一个代表性离线任务在同一
输入快照、同一模型/推理设置、同一验收下运行两臂；隔离输出、不让后运行者读先前答案，
并交替顺序。完整主历史与短子代理输入本身是策略的一部分，不人为抹掉。
当前未追加这种双份实现，以免为测量扩大费用；未来确有必要时限定一次代表性实验。

判断规则：质量达到同一门槛，报告每对的所有用量、返工和耗时，优先看达到验收的总成本。
至少 3 对是启动校准的最低样本数，不是统计显著性的证明。若结果方向不一致或模型、
工作量不同导致解释不清，则继续标为 inconclusive；不从单个最便宜案例选路由。
没有适用费率时，只有各主要 token 指标稳定占优且无质量退化，才能下 token 效率结论；
指标有取舍则报告条件化结果，不能断言省钱。更复杂安全任务保留独立评审。

## 采集命令与限制

```bash
python3 tools/agent_usage_audit.py \
  --sessions-dir "$CODEX_HOME/sessions" \
  --project "$PWD" --root-thread '<本主会话 ID>' \
  --since '2026-10-08T01:00:00Z' --until '2026-10-08T02:00:00Z' \
  > /tmp/easynet-task-usage.json
```

CODEX_HOME 未设置时传实际 Codex 数据目录，工具不猜会话 ID。时间为带时区的 ISO 格式，
窗口左闭右开。同一主会话延续日志会合并；按父线程递归筛选本项目，不导出消息、工具
正文、账户信息或原始线程 ID。输出仅含模型、计数、散列线程标签和时间。
未找到主会话、缺少字段、计数重置/缺口或中间 JSON 损坏会失败，不偷偷补零。
仅忽略仍在写入的末尾不完整行。模型是日志配置字段，不声称得到服务端真实结算型号。
不修改 Codex 配置、安装遥测服务或读取凭据；没有持久在线采集进程，每卡结束调用一次。
本地日志 schema 不是稳定公开接口，升级后必须重新验证映射。

本次采集器 9 项合成测试通过，涵盖延续日志去重、历史 carry-in、模型切换、时间窗口、
缺失/非法字段、重置/缺口、自动审批分类与私有正文不导出。执行本项目日志采集成功。

## Actual related fact-card observations (2026-10-08)

| Observation | Configured execution | Uncached input | Output (reasoning included) | Input cache read | Usage events |
|---|---|---:|---:|---:|---:|
| [G0-06.1a](metrics/G0-06.1a-usage.json) Flutter facts | Luna medium + main Sol medium fact review | 156938 | 23442 | 96.64% | 46 |
| [G0-06.1b](metrics/G0-06.1b-usage.json) native facts | Main Sol medium, no subagent | 31332 | 8773 | 97.88% | 10 |

Totals include automatic approval separately in the underlying reports. Manual
parts: delegated arm133589 uncached/22947 output; main arm19593/8452. The
delegated worker alone was93575/12748 and its main coordination40014/10199.
Cache was high in both, not a generally low-hit subagent context. These are local
usage events and counters, not HTTP request counts, invoice or subscription units.

This is **related unpaired evidence**, not a controlled matched pair: Flutter
needed more new sources/platform facts and a fact-report repair; native facts
reused same-day NE/libbox/protocol sources and used a different actual model.
Windows/minimum-OS/bridge scopes also differ. Both windows contain prior metric
publication tails and exclude publication after their own collection cutoffs.
Do not turn the difference into a causal savings percentage or dollar conclusion.
The planned three matched pairs have not been satisfied by this observation.

Operational recommendation remains selective: keep short mechanical checks and
small frozen fact edits in main; use bounded Luna for an independently substantial
document/fact package, Sol medium for implementation and Sol high for required
architecture/security review. Avoid broad fan-out or a new agent for each tiny
lookup; include root/review/repair overhead when assessing future matched samples.
Complex SQLite evidence required review despite overhead; quality gates stay.

## G0-06.2aa 工具链事实卡观察

全链路非缓存输入232,614、输出25,751、缓存95.93%；主会话90,445/15,382，
Luna92,989/9,545，自动审批49,180/824（前两数为非缓存输入/输出）。
见 [窗口与限制](metrics/G0-06.2aa.json) 和 [用量](metrics/G0-06.2aa-usage.json)。
包含前卡发布尾部、准备和官方 manifest 补核，归属近似；没有对照臂或费用结论。
这个小事实卡的主会话协调输入已接近 worker 输入，进一步支持限制细碎派发，
将同一候选的来源核对放入有界工作包；安全执行设计仍保持独立 R 审查。

## G0-06.2ac 失败 fixture 卡用量

本卡源码审查通过但两次 runtime 未通过，状态blocked，不能算低成本成功样本。
全链路非缓存输入273,030、输出47,555、缓存97.06%；自动审批113,908/1,199，
主会话68,077/21,698，实现Sol medium52,614/18,527，审查Sol high38,431/6,131。
见 [窗口与失败限制](metrics/G0-06.2ac.json) 和 [原始脱敏计数](metrics/G0-06.2ac-usage.json)。
包含前卡发布尾部/准备/独立审查/两轮修复/两次运行/证据提交；无配对臂、账单费率或省钱结论。
自动审批输入开销也较大，不能只统计实现worker；两次失败后转新的有界诊断卡，不无限返工。

## Corrective isolation implementation observation — G0-06.2ae

Whole chain99 events:257442 uncached input/37072 output/cache96.81%;
[raw aggregate](metrics/G0-06.2ae-usage.json), [scope manifest](metrics/G0-06.2ae.json).
Main91463/20008, I Sol medium44568/12305, R Sol high37509/3828,
automatic approval83902/931. Output includes reasoning; no billing fee is inferred.
The same I/R agents were reused only for this card's two focused repairs; no Astra.
Independent review caught3 source blockers.6 fake tests passed; actual ordinary
qualification failed twice, now at zero-output SIGABRT after bounded reaping.
This is a blocked sample, not an efficient successful delivery. Main coordination
exceeded I+R combined in uncached input and output, so isolated worker totals
would materially understate total task consumption. Root compaction/re-reading,
source/hash binding, native safety approval and evidence publication are included.
Prior metric publication tail is included; this publication lies after cutoff.
No matched main-only same task exists; no causal savings percentage or cost winner.
Keep short mechanical work in main, bound source-review packets and avoid fresh
workers for individual log reads; required independent safety review remains.

2026-10-09 update: [aj full-chain](metrics/G0-06.2aj.json) records 779107 uncached input /40120 output, cache90.39%; main410447/22454, I73713/12520, R224029/4365, auto70918/781. This includes interruption/resumption and is blocked native startup, not successful delivery. Its lower cache ratio and high main coordination show that delegated execution does not guarantee token savings; these observations cannot isolate the effect of delegation from task difficulty, repair and interruption. Same-card root fake/native execution avoided an additional administrative execution card.
[ak source decision](metrics/G0-06.2ak.json): 115692 uncached input /9411 output, cache94.26%, one R and no repair; no runtime acceptance. No matched main-only comparator or billable prices exist, so there is still no cost winner. Operational choice remains main for short mechanical actions, bounded cheap workers for substantial frozen low-risk cards, and independent Sol review for architecture/security. Stop permission-guess loops; next native work needs a concrete dedicated environment.

[al runner/resource observation](metrics/G0-06.2al.json): 409923 uncached input /16642 output, cache92.93%; main341393/13392, R19378/1581, auto49152/1669. No I worker for this short mechanical transport. One native runner attempt failed at B; source review passed without repair. This window includes Q&A research, local hardware assessment, transport retry and broad initial reads/log output, so it is not a matched implementation efficiency sample. Main context dominates; minimize repeated start-doc/catalog/full-log reads and group mechanical checks. Independent R consumed less than5% of uncached input here, but neither that share nor comparison to aj proves delegation savings.

## 2026-10-09 attribution full-chain audit and routing decision

[an counters](metrics/G0-06.2an-usage.json), [window and limits](metrics/G0-06.2an.json): uncached input 710,970, output 43,931, cache 93.89%. Main uncached input 285,787 (40.2% of total), output 17,026. Two fresh I/R workers reused for same-card repairs; no Astra or fan-out.

- gpt-6.1-sol high: uncached input 207,452; output 5,086; cache 81.50%.
- gpt-6.1-sol medium: uncached input 158,806; output 20,454; cache 91.50%.

The single remote observation failed with all unknown; this is not a successful delivery sample. Required R caught genuine faults, but that quality benefit does not establish cheaper execution. Cache reuse is measured, and worker cache reuse can be lower than main; fresh context is not automatically cheap. API cache guidance supports measuring actual cached counts, not applying an assumed discount to these Codex subscription counters: [official diagnostics](https://developers.openai.com/api/docs/guides/prompt-caching/diagnostics).

**Decision now:** this workflow has not demonstrated lower total consumption than main-only. Default short frozen edits, log classification, state updates and aggregation to main. Delegate substantial bounded implementation or document packages only; retain independent review for architecture/security. Stop adding separate administrative cards for source/fake/run/metrics of the same objective; keep those as acceptance steps on one card. Freeze one concise input package, inspect only changed sections on repair, publish evidence and usage together, and avoid repeating full catalogs or unchanged test suites. No speculative third repair or repeated native diagnostic.

At least three matched accepted samples are still required before declaring either route cheaper. Compare uncached input, cached input, output, review/repair, root coordination and acceptance together; do not use total input or worker-only counters as a bill. No paid duplicate implementation experiment was launched solely to fabricate a winner. Current practical choice is selective delegation, with ordinary execution in main; this is a workflow decision under uncertainty, not a causal savings claim.

[ao main mechanical + required review](metrics/G0-06.2ao.json): uncached input 137,818, output 18,432, cache 94.89%. No implementation worker; one R reused within the same card for contract, diff, runtime binding and evidence. Source/fakes passed first time, one native attempt failed at report. Scope is substantially smaller than an and includes the previous publication tail, so the difference is not a savings estimate. This applies selective delegation now rather than continuing tiny I/R dispatches; a matched main-only winner remains unestablished.

[ap binding-repair audit](metrics/G0-06.2ap.json): uncached input 136,891, output 15,228, cache 96.23%; main mechanical fix with one required R, no I/Astra. The previous ao review and path-insensitive fakes missed a driver/reader version conflict; ap corrected it with a path-aware regression. Independent review improves confidence but does not guarantee correctness. Native unknown remains, so neither passed fakes nor lower worker count establishes efficient successful delivery or savings versus main-only. Keep one scoped execution card encompassing source, regression, binding review and once-only evidence; avoid a worker for mechanical binding replacements.

[G0-07.1 mixed checkpoint/scaffold window](metrics/G0-07.1.json): 358,240 uncached input / 32,440 output, cache 94.62%. Includes root progress/resequencing/toolchain recovery, one necessary R and one bounded Luna C; offline scaffold accepted. Cutoff excludes next card. This is not pure scaffold labor or matched main-only delivery; no cost winner. Keep mechanical acceptance in root and meaningful frozen C packages in Luna, avoid tiny delegations.

[G0-07.2 offline check delivery](metrics/G0-07.2.json): 64,660 uncached input / 8,267 output, cache 95.75%. One Luna medium worker, one same-card source repair, root actual acceptance; previous metric publication included. Useful accepted sample, still no matched main-only counterpart or causal cheaper route.

[G0-07.3 CI delivery](metrics/G0-07.3.json): 256,151 uncached input / 21,386 output, cache 96.69%; one I worker + necessary R reused for two same-card repairs, root mechanical source/runtime. New controller CI passed; inherited contract jq1.8 precedence faults found by real Bash matrix, fixed then accepted dual-jq local+runner regression. Costs include complete repair/coordination and automatic approval; no matched main-only sample, no causal savings conclusion.

[G0-06.2ar final reader workpackage](metrics/G0-06.2ar.json): 152,611 uncached input / 24,465 output, cache 97.76%; bounded I plus mandatory R reused for source/runtime/evidence, root 17fakes+single guest. Source firstpass, native unknown at directory-guard; diagnostic budget0. Includes next-step resource/primary-source research, no matched main-only successful qualification and no billing/cost winner. Stop attribution loop; subsequent target qualification cannot reuse native output as GUI evidence.

[at source preparation](metrics/G0-06.2at.json): 138,046 uncached input / 15,612 output, cache96.77%; one Luna medium worker with one bounded missing-path/API repair plus root primary verification and target clarification. No runtime qualification or matched main-only counterpart. This window does not establish savings; retain selective delegation and keep mechanical bookkeeping in root.

[av failed source/fake workpackage](metrics/G0-06.2av.json): 290402 uncached input / 88756 output; I plus mandatory same-card R, two repairs, two failed localfake runs, zero nativeguests. Review found real geometry/cleanup/environment/deadline defects, but second retest still failed; no successful or matched cost sample. Stop unchangedretries, freeze one finitefailure-evidence contract; no permission guesses or scope inflation. No evidence of delegation savings.

### G0-06.2av evidence continuation and local cleanup pass

Usage window 2026-10-09T16:55:40Z–19:57:40Z: **559,130 noncached input /81,518 output**, cache96.63%; reviewer output40,523 (49.71%), main34,864, implementation5,636, automaticapproval495. Includes checkpoint approval, repeated small source/report reviews, four failing8-fixture observations and final9-fixturePASS. Only exact local synthetic cleanup qualified; native identity preparation aftercutoff is excluded. This is not a matched main-only comparison or bill. Review fragmentation is significant measured overhead; it does not prove subagents cheaper or more expensive than one session for equal accepted scope. Consolidate one error-path contract, one implementation patch, one independent full review and one bounded verification; retain required security gates. [Counters and limits](metrics/G0-06.2av-evidence.json).

## G0-06.2av metadata SOURCE continuation (2026-10-10)

Window19:57:40–20:56:10Z, disjoint from prior evidence continuation. Wholechain observed321,831 noncachedinput/121,931 output/cache98.16%/174calls; main149,427/47,301, I Solmedium67,501/43,056, R Solhigh77,086/31,351; automaticreview27,817/223 separately included. See [usage counters](metrics/G0-06.2av-metadata-usage.json) and [scope](metrics/G0-06.2av-metadata.json). Exact correctedlocal11fixturesPASS; metadata/OSPerl/runner/native untested. Closing bookkeeping/commit and future binding/activation aftercutoff excluded.

High cache did not eliminate preparation, coordination and repeated source corrections. This is an unpaired observational window, not evidence that subagents save money: no equal accepted-scope main-only sample or invoice exists. Keep mechanical edits in main, dispatch complete bounded implementation only where useful, retain required security review; avoid tiny agents/fanout and speculative repeated design turns. Do not treat routing execution or this pass as a costwinner. Reasoning is included in output and must not be added again.

## G0-06.2av publication and whole-card checkpoint

Disjoint publicationwindow20:56:10–21:09:20Z measured109,151noncachedinput/31,072output/cache98.24%; main51,465/14,897, R25,076/15,451, automaticreview32,610/724. One identityguest refused; no I work/nativeGUI in this segment. See [publication](metrics/G0-06.2av-publication.json). Four contiguous windows16:14:10–21:09:20Z total **1,280,514 noncachedinput/323,277 output/cache97.64%**, including main/I/R/automaticreview. [Whole-card aggregation](metrics/G0-06.2av-whole.json) names source counter files and excludes closing persistence/commit/disabledpush aftercutoff.

This is substantial cost for source/local qualification while nativegate remains blocked. Do not present multi-agent execution as the default cost-saving answer: cache is high, but coordination, repeated reviews and repairs are real. No paired main-only sample or bill exists to quantify the alternative. Stop further environment attribution on this exhausted attempt; first require actual target identity/effects evidence. Keep low-risk mechanical work main, complete bounded I tasks plus necessary R, no fanout or automatic expensive escalation.

## 2026-10-10 SDK推进混合路由观察

[完整计数](metrics/sdk-progression-usage.json)，10:13:00–11:51:06Z；起点取整，
包含frontend与tagged linker源码定位、三次主会话纯mock修复及完整审查；截止后收尾另计。包括root小改动、独立R、Luna事实收集、
Sol参数解析/阶段实现及同代理修正、3次不同源码/目标的hosted观测及关闭。
包含预算估算不足引起的草案回退、源码纠错和用量窗口中断；不是配对A/B。

| 路由 | 非缓存输入 | 缓存输入 | 输出 |
|---|---:|---:|---:|
| root Sol medium | 429567 | 22628352 | 75560 |
| R Sol high | 338793 | 13895040 | 74173 |
| C Luna medium | 157140 | 2376960 | 10781 |
| I Sol medium | 92481 | 2402176 | 16335 |
| 自动审批另列 | 213264 | 1281280 | 4209 |

整体输入缓存97.19%；root首个请求169191输入/24320缓存的恢复成本已计入。
按已核实[标准Codex credit权重](https://learn.chatgpt.com/docs/pricing)，
若无速度倍率，前四行估值约96.94/70.22/1.12/14.71 credits；不是账单，
自动审批不猜计价，包含订阅用量也不按该权重直接计算。总token数不能替代模型权重。
当前可行动结论：成本重点在协调/独立R链路，限定查询的Luna事实收集成本较小；
保留安全审查，减少重复交接、过紧预算造成的回退、无证据runner和超界研究。
短冻结改动root，较完整有界事实收集C，复杂解析/资源生命周期交I，关键边界R。
修正必须计入：C两处事实措辞修正、I目录完整性/授权/参数边界修正均已包含。
尚无等难度/同输入/同验收对照，不能宣称混合路由或单会话已胜出。

源码路径查找也计入：C精确请求404后，root按目录定位tagged源，编码加号后取回链接实现；404不能当作文件不存在。三次不同源码的puremock通过，无追加guest。微小兼容修复的协调与多次R审查仍有成本；后续集中为完整producer合同包，结束逐参数诊断循环。

## SDK producer 整包观察

[计数](metrics/sdk-producer-package-usage.json)：11:51:06–12:42:00Z，含前窗收尾、本包源码依据、实现及集中修正、审查、本地2项与唯一hosted full21→compile。截止后最终关闭及提交另计。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|128038|7529216|23646|
|R Sol high|139424|3599616|25536|
|I Sol medium|92949|1190528|11307|
|自动审批另列|80799|276480|1871|

整体输入缓存96.62%；本包没有新C交接或Astra，I/R同包复用。高缓存仍伴随协调和审查成本。该窗口没有同输入/同验收的主会话对照或账单，不能宣称多代理更省。继续短机械任务root、完整实现I、关键边界集中R，避免细碎扇出。推理token已含于输出，不重复相加。

## 后继 GUI 准备与事实卡失败数据

[计数](metrics/native-gui-preparation-usage.json)：12:42:00–12:57:00Z，包含前包最终关闭、后继合同准备、C事实收集和同卡修正；截止后持久化另计，无新runtime。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|45562|4722304|13032|
|R Sol high|59082|1456000|11225|
|C Luna medium|88881|1624064|8687|
|自动审批另列|42358|281344|1071|

缓存97.16%，仍无匹配对照。C没有遵守4文件计数，实际取7份官方惰性文本，共52232B；全部留存并校核身份，未执行。root初始派发含CLI背景，与最终字段合同不完全一致，澄清引起重选；协调和执行计数失误均纳入。字段仍不足以冻结配置，此卡不记verified。
改进：派发前逐项核对最终合同；检索工具维护不可重置的计数；先锁定完整源清单再取正文，所需字段超过预算时统一调整工作包，而非重选后隐含重置。不得把成本低等同任务已完成，也不能据单次失败认定更贵模型整体更省。

## Native engine 输入整包源码观察

[计数](metrics/native-engine-input-usage.json)：2026-10-10 12:57:00–21:43:00Z，含前窗提交尾部、配置合同有界源码补齐、Luna 实现及两次局部修复、同卡 R 审查、源码 checkpoint 和后继验证合同准备中断。尚未编译或执行，不是成功行为验收样本；后继恢复另计。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|132497|5839104|24942|
|R Sol high|162289|2603392|21312|
|C Luna medium|68288|2097664|18025|
|自动审批另列|40745|97280|582|

共403819非缓存输入、64861输出，输入缓存96.34%。两次修复暴露构造入口、独立 JSON 断言、遗漏拒绝案例和 Swift6 隔离问题，均计入完整链路。高缓存不能抵消全部协调消耗，也不能证明模型路由节省。没有同输入、同验收的单会话对照和账单，仍不宣布胜者。
这类小函数可交 Luna；合同与集成验证收敛成一个完整工作包，机械状态更新留 root。若审查两次修复后仍失败，应停止同类重复派发。本次最终源码获接受；账号用量上限中断后继合同，未启动 runner，不登记 G0 完成。

## Native input 实际验证包观察

[计数](metrics/native-input-validation-usage.json)：21:43:00–21:57:19Z，后继恢复、合同、I实现、同包R审查、local24及唯一guest24→compile→pure39通过；截止后最终审查和关闭提交另计。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|53496|6529664|13889|
|R Sol high|105640|2620928|18083|
|I Sol medium|80881|798976|9022|
|自动审批另列|50508|299008|1022|

共290525非缓存输入/42016输出，缓存97.24%；无新C/Astra，同包I/R复用，源码与local/guest首轮通过，只有job timeout机械修正。通过范围是实际编译和纯输入测试，不是完整GUI/engine/G0。
仍没有同输入、同验收的单会话样本，不能证明此路由更省。root有75次计数调用，等待、状态轮询和小型binding格式调整形成额外协调开销；后续应合并机械修改/检查、减少空轮询，用较长但不超过60秒的等待，并把安全审查集中在完整包。高缓存不代表协调免费；推理已包含在输出中。

## CLI/archive 取证完整链路观察

[计数](metrics/native-engine-admission-usage.json)：21:57:19–22:14:21Z，含前包关闭、CLI facts失败与同卡transport修正、归档合同与一次实际惰性取证；截止后提交及下一包另计。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|57351|4203264|23435|
|R Sol high|65559|2440704|17639|
|C Luna medium|81323|1222400|14027|
|自动审批另列|59184|398848|864|

263417非缓存输入/55965输出，缓存96.91%。两次DNS失败未隐去；root额外两次metadata及超限release响应均计入。四源码身份和一次archive取证通过，engine未执行。无匹配单会话对照，不宣称成本胜出。
root输出是本窗最大项，包含209行惰性inspector及源码修正、合同协调和后继设计思考；高缓存没有消除这些输出成本。后续将完整安全拓扑交给一个R集中处理，root只核对输入、执行固定命令和更新台账，避免在主会话重复推演R负责的架构。检索前固定可用transport，并对大release响应采用预先明确的有界输出/保留策略，减少环境失败和临时预算修正。

## Guardian 源码首轮审查观察（未验收样本）

[计数](metrics/native-guardian-source-first-review-usage.json)：2026-10-10T22:14:21Z–2026-10-11T06:42:07Z。
包含前包关闭尾部、SOURCE/INPUT准备、原transport失败、精确接口补查、一次候选实现、
C26拓扑修订、完整源码拒绝及后继同卡修复派发；后继修复交付和验证不在此窗口。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|165636|8584576|24809|
|R Sol high|237063|8214656|56478|
|I Sol medium|115231|3943808|55384|
|自动审批另列|62145|223232|1019|

合计580075非缓存输入/137690输出，缓存97.31%；未运行新mock/guest。
首轮43候选分支/27明确拒绝，不是70项PASS；安全审查发现实际回收和效果验收缺陷。
没有同输入同验收的单会话样本或账单，不能宣布代理节省；高缓存也没有消除输出和协调成本。
该样本说明完整安全包仍可过宽：输入缺口和拓扑修改造成多次中途暂停，root有101次计数调用。
后继同一I按回收→输入隔离/权限→注册通道→完整控制/严格验收顺序修复，复用同一R，
不增加worker或逐参数实验；主会话只做台账和固定检查。准备缺口应在派发前闭合，
有条件目标资格与尚未定义的源码语义必须分开。此窗口是返工成本证据，不是成功效率样本。

## CORE 源码修复与首轮本地验证观察

[计数](metrics/native-core-source-local-first-usage.json)：2026-10-11T06:42:07Z–08:03:18Z。
包含接口补查、限定核心合同、两次源码交付及六项修复、同包 R 审查、
九项 Python 隔离测试合同/保护 harness 和唯一实际执行；失败及主会话协调全部保留。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|111004|11512832|39918|
|R Sol high|309630|7744640|58106|
|I Sol medium|348298|9278464|77053|
|自动审批另列|36879|164352|649|

合计805811非缓存输入、175726输出、缓存97.27%，272次计数调用。
限定 CORE 源码被接受；实际九项验证 failfast 于第五项，前四通过，后四未运行。
这是部分源码闭环及失败行为验证样本，不能记为整包成功或 G0 完成。
高缓存不能抵消大输出与协调开销；没有匹配单会话对照或账单，仍不能断言多代理节省。
本窗口暴露测试准备缺陷：预算1秒触发 capture 的 end-4 前置截止拒绝，
未到达预期 cleanup 注入路径。后继只修正该测试并验证受影响与未执行五项，
不重跑已通过四项、不增开代理或重复完整架构。后续成本从08:03:18Z继续累计。

## CORE 定向测试修复与关闭观察

[计数](metrics/native-core-local-repair-close-usage.json)：08:03:18–08:14:58Z。
包含首次失败复核、13行/946B单方法修复、限定源码审查、affected5绑定与两处计数措辞修正、
精确保护harness执行和最终证据接受；窗口内下一publication准备的少量前沿也保留。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|29321|2310656|6095|
|R Sol high|150104|1794176|13721|
|I Sol medium|19185|835456|5312|

合计198610非缓存输入、25128输出，缓存96.14%，62次计数调用；本窗无自动审批计数。
affected5实际PASS，同R接受此前4+新增5作为限定9项Python证据，Swift/整包/G0未通过。
这个小修复的审查占非缓存输入75.58%，明显存在合同/证据协调开销。
仍无同任务单会话对照，不能据此计算成本胜者；不能把一次160ms执行误称整链路便宜。
后续复用已审执行模板，固定命令由root处理；R集中处理新安全语义和最终证据，
限定修复只审精确diff及必要断言，避免反复生成大合同或完整架构。
新的观察窗口从08:14:58Z续计；提交与后继准备开销不消失。

## Fixture/nonce 纯输入链路观察

[计数](metrics/native-case-fixture-source-local-usage.json)：08:14:58–14:01:28Z。
包含前包提交尾部、纯输入收敛、UID边界澄清、三次源码预算修订、实现/父目录负例修复、
用量上限中断及恢复、执行模板遗留计数修正、临时AST基线缺失的预检失败、
已提交baseline后继和唯一实际2方法PASS，失败与协调均计入。时间窗包含暂停，不能当作持续执行耗时。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|293411|8428544|26724|
|R Sol high|432131|7608832|42965|
|I Sol medium|165926|3611136|27002|
|自动审批另列|31272|123648|550|

合计922740非缓存输入、97241输出，缓存95.54%，192次计数调用。
R接受纯SOURCE和实际两个纯语义方法，不包含真实writer/native adapter/完整Step2或G0。
无相同输入/验收的单会话对照和账单，仍不宣称成本胜者。
但成本问题明确：root+R占人类代理非缓存输入81.39%，准备/协调远大于实现，
短小纯函数包的多次冻结、字节压缩和临时模板重写不适合继续采用。
后续冻结包给予合理且有界源码余量；主会话处理机械额度和固定命令，
R集中审新安全语义/精确diff/终验，减少逐字段或逐字节往返。
基线必须来自已提交且有哈希的文件，执行前检查全部间接输入，不能依赖临时快照仍存在。
复用稳定测试工具与参数，避免每卡复制模板引入计数残留；source/安全门槛保持。
主会话本窗仍有大量分析和等待协调；同样必须削减，不能只要求子代理省token。
下一窗口从14:01:28Z续计，后续收尾/准备成本仍累计。

## C26 完整边界实现与限定 Python 关闭观察

[计数](metrics/native-c26-channels-source-local-usage.json)：2026-10-11T14:01:28Z–19:00:54Z。
包含前卡提交尾部、用户进度/优化回复、C26合同冻结、完整源码与故障测试、
一次集中安全修复、五方法实际失败、18B测试状态修复、受影响单方法通过，
以及用量上限中断/恢复；窗口含暂停，不代表持续处理五小时。收尾/下一卡继续从截止点计入。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|100364|8839936|25611|
|R Sol high|224156|4399616|45242|
|I Sol medium|158781|6049408|65130|
|自动审批另列|56457|72704|592|

总计539758非缓存输入/136575输出，缓存97.29%，216次计数调用。
C26限定SOURCE已接受；原前四项加修复后第五项组成Python证据，原LOCAL1失败保留，
不是五项单次通过，也不是Swift/kernel/整个guardian或G0验收。
人工代理root+R非缓存输入占67.15%，低于前纯输入窗81.39%；仍是主要开销。
本卡规模/安全复杂度不同，输出反而高于前窗；没有匹配单会话或账单，不能算节省比例或胜者。
完整边界派发、一次给足SOURCE余量避免了逐字节预算往返；仍存在可避免的测试状态缺项，
以及root频繁等待/进度协调。后续优先共享生产状态构造和测试fixture，准备时核对伴随状态，
主会话不重复审查/架构，也不把无变化等待包装成进展。安全评审与全链路失败成本继续保留。

## Fixture writer 完整边界与首轮六方法关闭观察

[计数](metrics/native-fixture-writer-source-local-usage.json)：2026-10-11T19:00:54Z–19:48:46Z。
包括C26恢复/关闭提交与CI尾部、writer合同/实现/集中评审/三项修复、一次SOURCE余量修订、
稳定工具扩展IO保护及唯一六方法实际通过；收尾/后继从截止点续计。

|角色/模型|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol medium|49308|8902016|12112|
|R Sol high|74626|3950336|27889|
|I Sol medium|127216|4403584|50243|
|自动审批另列|32223|126720|634|

总计283373非缓存输入/90878输出，缓存98.40%，150次调用。
六方法实际首次全部通过、68guards0、owned根移除；SOURCE及限定注入证据接受，
不等于真实文件系统/native/整个writer或G0通过。人工root+R非缓存输入占49.35%，
低于C26窗67.15%和纯fixture窗81.39%；此卡执行成本开始更多落在实现，协调比例下降。
任务不同且没有匹配单会话/账单，不能给省钱比例或多代理胜者。root仍79次调用/约8.9M缓存输入，
等待及重复进度更新有显著开销；减少无变化往返仍是后续优化目标。
本卡使用完整边界派发、一次集中三项修复、共享生产C26状态与一次六方法测试，
未出现前两卡的测试状态缺项/临时基线失败；仍需减少首次SOURCE缺陷和合理准备源码余量。

## Native consumer SOURCE-only观察

[计数](metrics/native-fixture-consumer-source-usage.json)：2026-10-11T19:48:46Z–2026-10-12T00:34:16Z。
含writer关闭尾部/提交CI、consumer依赖/合同准备与实现、用量中断恢复和限定SOURCE审查；
时间窗包含暂停，不能当持续开发耗时。未编译/未执行31项原生检查。

|实际计数角色/模型档位|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol low|123010|896128|995|
|root Sol medium|28969|5065728|6776|
|R Sol high|179157|1988992|18248|
|I Sol medium|49610|1820288|27300|
|自动审批另列|44278|141312|370|

总425024非缓存输入/53689输出，缓存95.89%，84次调用。
限定生产入口SOURCE首次接受，31项原生测试仅编写；没有运行PASS/完整G0证据。
root+R占人工非缓存输入86.97%，高于前卡49.35%，不能宣称优化持续省钱。
root低档计数7次即123010非缓存输入，说明低推理档位本身不能消除上下文输入开销；
本地计数不是账单，不能推断实际费用或缓存失效原因。应避免恢复后重发完整上下文/
合同或重复源码研究；恢复仅核对固定摘要/pins和未完成步骤。本窗仍记录全部开销，
不移除中断/准备成本以美化比例。各卡范围不同，无匹配单会话/价格账单，胜者仍未确定。
下窗从00:34:16Z续计，提交及下一前置准备也计入。

## Normal owner/epoch SOURCE与八方法闭环观察

[计数](metrics/native-normal-owner-epoch-source-local-usage.json)：2026-10-12T00:34:16Z–02:13:54Z，含consumer收尾、合同两次补充、SOURCE拒绝/修复、缺快照重建、LOCAL1失败与LOCAL2八项通过；最终审查/提交尾部从截止点续计。

|角色/模型档位|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol low|104275|20566784|22072|
|R Sol high|360713|10053376|69280|
|I Sol medium|246138|9297152|79939|
|自动审批另列|24056|77824|538|

总735182非缓存输入/171829输出，缓存98.20%，288次调用。root+R占人工非缓存输入65.39%，比consumer86.97%低，但比writer49.35%高；任务范围不同，不能证明费用下降或多代理胜者。约40M缓存输入仍有成本，不能以高命中率宣称便宜。
可避免成本来自接口补充、未先保留候选快照、测试keyword辅助函数错用、失败记录器触发IO格式化，以及频繁等待往返。后继在派发前检查实际测试helper签名、保存候选快照；复用本次稳定记录器；主会话不重复安全推演，也不为无状态变化反复读取。机械文档直接主会话，新增安全语义仍I/R；没有匹配单会话及账单，继续保留未确定结论。下一窗口从02:13:54Z连续计入收尾，不剔除成本。

## Compiler/publication与主线纠偏观察（未关闭）

[计数](metrics/native-compiler-publication-source-local-usage.json)：2026-10-12T02:13:54Z–06:34:09Z。含normal尾部、publication合同/实现/集中审查及返工、quota中断恢复、用户要求的主线审计、八方法失败与受影响单方法再次失败；未剔除协调、失败或中断。

|角色/档位|非缓存输入|缓存输入|输出|
|---|---:|---:|---:|
|root Sol low|85837|11078272|18916|
|R Sol high|221614|9387520|49417|
|I Sol medium|143641|7492480|55961|
|自动审批另列|46632|135680|772|

总497724非缓存输入/125066输出，缓存98.26%，270次调用。root+R占人工非缓存输入68.16%；root125次调用，说明等待往返仍然过多。SOURCE边界已接受、七个方法实际通过，最后集成方法两次失败；真实G0父gate没有新增关闭，不能称这张卡完成或优化有效。
此次观察支持停止逐字段修复/支撑工具扩展、把剩余链路一次冻结并集成验证。不能证明多代理比单会话更省；没有匹配对照或账单。保留I/R仅用于必要安全边界，短机械工作由root完成。下窗从06:34:09Z续计本次评审与提交尾部。
