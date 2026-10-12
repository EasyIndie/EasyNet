# G0 主线与支撑工作审计（2026-10-12）

用户要求继续，并检查是否支线过多。基线 `fde1eb1`，演进分支保持不变。

## 结论与证据

产品方向没有改变；执行范围已膨胀到实验基础设施，主线验收增量不足。最近10个提交
从 guardian sandbox/source interfaces 到 owner/fixture/normal epoch，均围绕原生实验工具。
它们解决实际隔离、回收、输入及恢复缺口，有必要的部分；但没有关闭原 G0-06.2a–f
真实 engine/GUI、权限与签名门槛，也没有解锁最终 G0-06.3 ADR。
G0台账仍85 verified /10 blocked /7 locked。mock通过及源码接受不计为真实平台完成。

原主线依据：[候选B生命周期卡](task-cards/G0/G0-06.2d.md)、
[最终ADR卡](task-cards/G0/G0-06.3.md)、
[hosted路线](poc/client-framework/hosted-ci-qualification-route.md)。
最近normal卡的完整窗口735182非缓存输入/171829输出，288次调用；
root+R占人工非缓存输入65.39%。高缓存率并不能证明这种拆分省钱。
具体执行问题：多层SOURCE/合同/执行工具往返；前置接口遗漏后反复补卡；
候选快照与测试辅助函数错误造成返工；频繁等待/状态更新；缺少直接映射产品gate的完成判据。

## 已接受的调度纠偏

同一R针对调度的限定审查确认：改变任务粒度不减少既有gate。后续按以下顺序执行：

1. 只收尾当前publication F1–F3与定向模拟验证，不再扩展其通用能力。
   quota中断留下driver/tests部分修复，已保存在
   `/private/tmp/easynet-compiler-publication-quota-checkpoint`；未接受、未运行、未提交。
2. 把剩余controls、CURRENT观察/实际效果、最终driver接线组织为一个完整有界集成工作包。
   派发前一次冻结具体输入/输出/故障触发与验收矩阵；存在未定语义就列出具体阻塞，
   不循环生成逐字段SOURCE卡或额外监管层。
3. 集中SOURCE审查，复用稳定mock记录器，仅运行新增/受影响定向检查。
   随后冻结一次aggregate hosted提案；没有SOURCE接受和精确授权不得运行。
4. 实验保护通过后直接回到真实engine/GUI候选比较、签名公证、系统权限/VPN和最终ADR。
   每个后续包必须列出它关闭的G0父gate；仅支撑源码完成单列，不报告为G0验收增量。

停止新增第二admission driver、通用mock框架、逐参数诊断、新工具身份研究和无新增缺陷的
已通过suite复跑。状态更新只报告新结论/故障/交付，减少无变化协调。
保留70子例/18 engine/32行及现有隔离、实际退出证明、输入校验、回滚和所有最终门槛。
本调整不删除承诺范围，不授予新guest/提取/凭据操作，也不改变main最终一次合并约束。

## 真正阻止下一次原生验收的缺口

| 缺口 | 完成判据 |
|---|---|
| 当前publication F1–F3 | FD关闭/权限/清单handoff与实际字典IO发布恢复审查接受、定向检查通过 |
| C09、C13–16、C20、C22、C29–32等sourceGaps | 对应真实fault/场景trigger及可核对outcome，不能以布尔值代替 |
| CURRENT监听/连接、DNS/upstream、decoy/FD/ports效果 | 正负控与限定观察范围对应；不声称snapshot追踪所有历史attempt |
| Swift/libproc/Security/工具/profile与回收 | 冻结目标后实际qualification；失败停止，不用本机SDK/模拟结果替代 |
| 引擎取得与运行 | 控制门槛通过后独立精确归档/提取授权，再实际18例 |
| 产品最终gate | 实际engine/GUI、签名、NE材料/系统VPN、候选处置与ADR；均仍未闭合 |

Network Extension profile仍缺失；这是外部材料门槛，不应阻塞独立源码或无凭据准备。
如果原生集成失败没有可行动证据，保存具体失败并报告环境/设计决策，停止盲目扩充实验框架。

## 本次执行的最终收敛状态

publication SOURCE边界修复已接受；实际8方法仅7PASS，最后集成方法在model文件缺失语义修复后仍失败。R定位第二次失败为compiler/controller与renderer使用不同model时钟，导致deadline114.05超过renderer100+14的生产门槛。保留两次失败和消费local0，不启动第三次独立重试。

[收敛审查](task-results/G0/native-compiler-publication-local-convergence-review.md)允许独立准备下一个集成SOURCE范围，尚不允许实施未冻结接口或guest。下一个工作包必须一次给出：统一compiler/controller/writer/renderer/normal的clock与phase receipt/IO模型；既有未实现controls的逐例真实trigger；CURRENT/effects正负控；最终driver串联与既有70/18/32矩阵对应。生产deadline/权限/回收保护不放宽。派发前区分已定义接口与待设计缺口，集中审查后只派一个ready实现包。

完成这个集成包的验收判据是SOURCE接受、完整模型链路及受影响故障检查通过、可冻结精确一次aggregate提案；不是新增文档/源码字节数。aggregate仍先control后独立engine提取授权，再实际engine/GUI主线。
