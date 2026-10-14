# G0 当前状态与后继推进清单

> 当前调度以 [2026-10-13 路线重规划](route-reset-2026-10-13.md)为准；本文保留任务范围、门槛与历史证据，不自动授权运行。

日期：2026-10-11。分支：`codex/feature/self-hosted-byos-byoc`。
本清单是执行顺序与证据要求，不改变 G0–G6 范围，不表示新增验收通过。

## 已取得与尚未取得的证据

- G0-01–05 的限定门槛、G0-07 Go 骨架/离线 CI 已有接受记录。
- 原生候选在固定 hosted 基线上完成限定构建，后继 24 项构建回归、39 项纯输入测试实际通过。
- sing-box 固定版本归档摘要和三成员清单已核验；未提取、未执行。
- guardian/sandbox 首轮四文件源码被拒绝：70 个子例中 43 个候选分支、27 个明确拒绝。
  数量不是 PASS。最新核心所有权六项修复已通过限定 SOURCE 审查，
  九项 Python 隔离测试已执行一次：前四项通过，第五项错误分类断言失败，
  failfast 后四项未运行；真实效果 guard 均为零、临时目录已清理。
  原因是测试的短截止时间先触发前置拒绝，未进入预期注入路径。
  单方法修复经审查后，受影响与原先未运行五项实际通过；R 已接受限定本地证据。
  原失败保留，未重跑前四项，未运行 Swift/系统行为或完整控制矩阵。
- G0-06 真实 GUI/engine、权限、签名、公证、系统 VPN 和最终 A/B ADR 尚未闭合。
  G0 台账仍为 85 verified / 10 blocked / 7 locked，完整 G0 未完成。

## 顺序推进

下列是同一工作包的有界实施增量；一次只推进一个已冻结输入的单元。
未审源码不能授权 runner；完整矩阵仍必须全部验收。

|顺序|具体实施内容|交付与进入下一步的条件|执行/审查|
|---|---|---|---|
|1 限定证据已关闭|held-child 清理、SIGCHLD 处置检查、截止时间内 drain/wait、partial FD 回滚；关闭 hook 错误绕过清理的路径|限定 SOURCE 和九项 Python 证据已接受；前四项复用、单方法修复后的五项通过；Swift/系统行为留给完整包|同一 I Sol medium；同一 R Sol high|
|2 纯语义与writer限定证据已关闭|先实现逐例上下文、nonce 台账、固定输入文件与恢复计划；之后补实际写入与编译缓存/probe profile 的发布规则|[纯输入卡](task-bindings/native-case-fixture-input-source.json)源码及两个纯方法已接受，永远 runtimeEligible=false；[关闭证据](task-results/G0/native-case-fixture-input-local-2-review.md)保留旧预检失败；[writer SOURCE与六方法注入证据](task-results/G0/native-fixture-writer-local-closure-review.md)已接受；真实FS/nativeowner、normal69恢复/context消费、compiler/probe仍待后继，不代表完整Step2关闭|同一 I/R；实际写入需第3项所有权证明，不把计划当效果|
|3 限定SOURCE与Python证据已关闭|完成 B/S/G/H/echo/E 登记与 ack、sole G→B 终态 pipe、S 故障后的 B 发布|限定SOURCE与4+1注入证据已接受，旧失败保留；[关闭报告](task-results/G0/native-c26-channels-local-closure-review.md)。真实Swift/FD/OS-reap资格仍未完成；下一卡接第2项实际writer，不冒充系统通过|I/R 安全边界|
|4|实现有界当前 FD/socket 快照、owned socket 校准、实际传输哨兵及文件效果清单|端点、generation、身份/双快照可核对；默认拒绝/继承拒绝与实际负控共同验收；不声称历史尝试全跟踪|I/R；仅使用已冻结公开接口|
|5|逐项实现剩余控制和 engine 条件阶段，复用原 artifact/pure39；完成 version/check/run gate|所有 32 行、70 子例、18 个 engine 用例保留真实 trigger/outcome；非空 gaps、缺例、布尔矛盾及缺失证据拒绝|I/R；不再一次派发所有未定义边界|
|6|完整 SOURCE 审查；冻结精确 synthetic mock 与一次 aggregate hosted binding|精确源码/action/tool/platform/hash、完整 fixture 清单、独立执行计数与截止时间；旧额度不复活|R；root 固定命令与关闭记录|
|7|实际完整 engine 生命周期和 GUI 事件/渲染验证，候选 A 同样取得证据或正式 ADR 处置|headless shim 不算 GUI；真实 Connect/Stop/restart/cancel 与无残留验证；失败保留证据，不逐参数盲试|按后继卡分配|
|8|组织 Developer ID 签名和公证准备/验证|先冻结凭据名称映射与编码、可信 source SHA、精确产物、临时 Keychain 和清理；只在已审 CI 使用，不读取本地私有 Keychain|I/R 凭据边界|
|9|补齐 Network Extension profile/entitlements/系统同意，实际路由/DNS/VPN 验收|profile 当前缺失；需用户补齐及提供 Secret 名称；公证、代理模式或 GUI 通过不能替代系统 VPN|外部材料前置条件；后继 I/R|
|10|G0-06 最终 A/B ADR 与 G0-01–07 汇合验收|证据逐项对应；候选方向明确处置；不得删除未完成 scope；完成后按已同意依赖进入 G1|架构 R；root 台账|

## 本轮调整与成本约束

首次完整源码包存在未冻结接口和拓扑缺口，导致中途暂停及昂贵返工。
现把下一个实现交付收敛为完整的安全边界增量，先审输入，再生成代码；
保留同一 I/R 上下文，不新增细小代理，不把 70 个用例拆成逐参数 runner 实验。
机械文档、摘要、固定命令和进度记录由主会话完成。
接口未冻结的安全任务继续用 Sol I/R；只把输入明确的低风险任务按既有卡交给 Luna。

截至首次 SOURCE 拒绝和修复派发的非缓存输入 580075、输出 137690，缓存 97.31%。
这是未验收、含补查与返工的成本样本；没有匹配单会话或账单对照，不能声称代理更省。
后继窗口需续计，包含失败、协调和审查，不只统计实现代理。
详见 [成本记录](agent-cost-comparison.md)、[进度台账](progress-review-2026-10-09.md)
与 [整包 SOURCE 审查](task-results/G0/native-guardian-sandbox-review.md)、
[限定核心审查](task-results/G0/native-core-ownership-review.md)。

所有演进继续留在 feature 分支；仅完成全部 G0–G6 与最终验收后提出一次合入 main。

## 推进缓慢的复盘与后续执行调整

用户指出逐轮推进缓慢。已有证据表明，除真实平台安全边界必须验证之外，
执行方式也造成可避免的开销：首轮完整源码包接口未冻结导致拒绝和返工；
后继小卡又产生多次预算修订、重复合同和主会话/评审协调；短截止测试与临时 AST
依赖造成两次可避免的验证失败。fixture 窗口 root+R 占人工代理非缓存输入81.39%，
不是实现本身占主要成本。不能用高缓存率证明多代理更省，也不能用纯测试通过数表示G0完成比例。

后续在既有一次一张 ready 卡、安全审查和真实验收门槛内调整：

1. 每张卡覆盖一个完整可验证边界，包含实现、失败路径和定向测试；不再按参数、字段或
   少量字节拆卡。SOURCE 余量在派发前一次给足，明确上限，不逐次压缩往返。
2. 派发前一次核对接口、验收断言、时间预算、已提交基线及所有间接依赖。
   测试工具尽量复用；新测试应确认实际到达目标注入路径。
3. 主会话负责固定命令、机械元数据和台账；I负责实现；R集中审新增安全语义、精确diff
   与最终证据，主会话不重复推演同一架构。低风险机械工作直接在主会话完成。
4. 已授权工作关闭后直接准备下一张依赖就绪卡，不把进度汇报变成新的开始许可。
   外部阻塞单独列出，继续推进独立工作；不扩大运行额度或绕过审查。
5. 每卡记录全链路非缓存输入、输出、返工原因，以及实际关闭的验收边界。
   下一张完整卡关闭后比较准备/协调是否下降；若未下降，继续调整粒度和重复步骤，
   不以更换昂贵模型或新增代理替代流程修正。没有匹配样本时不声称费用胜者。

当前 C26 输入已冻结，按该完整边界实现和审查；未完成系统验证仍明确保留。

2026-10-12 后继依赖明确：native fixture/context生产消费SOURCE已接受（31项原生检查未运行）；
compiler/cache/probe不独立ready。先补normal-case完整owner退出证明/fresh B epoch接线，
再冻结缓存/probe发布。真实FS/原生编译/profile/回收与全部70资格仍留给完整验收，不删范围。

2026-10-12 前置更新：normal owner/fresh B epoch限定SOURCE及8项字典mock已在`fde1eb1`关闭（原失败完整保留；原生50项未运行）。因此`NATIVE-COMPILER-PUBLICATION-1` SOURCE-only卡已冻结并开始实现编译输出/缓存来源、有限prepare模板、B独占发布及启动前probe检查。解锁的是源码工作，不是编译器/真实FS/descendant/kernel/native/整个70项或G0验收。后继运行仍需逐项冻结目标与定向预算。

## 2026-10-12 主线纠偏（优先于上述细化执行记录）

用户要求检查支线膨胀；[主线审计](mainline-audit-2026-10-12.md)确认产品方向未变但实验工具占据推进，G0父gate未关闭。限定R已接受调度调整：当前publication仅收尾F1–F3；此后剩余controls/CURRENT/effects/driver作为一个完整有界集成包一次冻结、集中审查，复用稳定mock后进入一次aggregate提案，再直接返回engine/GUI/签名/NE/最终ADR。停止逐字段新卡、额外监管/通用测试框架和无缺陷依据的重复验证；保留全部70/18/32与安全gates。未定接口显式阻塞，不能假定大包ready或自动授权runner。

publication收敛更新：SOURCE接受但实际7PASS+最后集成项两次失败，R定位为model时钟链路不一致。停止独立LOCAL3，失败项与统一clock/phase receipt/IO模型纳入下一完整集成SOURCE的强制要求。只能独立准备精确范围，未冻结接口前保持planned；不得假报前置verified或运行ready。详见native-compiler-publication-local-convergence-review.md。

主线集成实施已开始：唯一[冻结合同](poc/client-framework/native-guardian-integrated-source-contract.md)与[绑定](task-bindings/native-guardian-integrated-source.json)。fresh I/R有界上下文，一次完整候选/集中审查；原生目标资格与单次aggregate另冻，无运行授权。
