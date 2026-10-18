# Product planning

- [已确认MVP范围与交付复盘（2026-10-18）](mvp-delivery-review-2026-10-18.md) — 保留GUI/应用内系统VPN和管理闭环；用户接受重排首发日期，10月20日作阶段检查

- [当前推进路线与工作队列（2026-10-18复盘）](route-reset-2026-10-13.md) — 唯一调度入口；M1本地库存已完成，当前为有界SSH组件，GUI/VPN条件仍待满足，不自动续跑R3

- [Native hosted successor package](poc/client-framework/native-hosted-package-proposal-2026-10-14.md) — historical controls/engine/GUI proposal; current execution follows the recovery queue

- [Native controls execution wiring](poc/client-framework/native-hosted-controls-wiring-contract.md) — independent launch permission and cleanup-bound reports; source/model accepted; real guest failed, entry disabled; see current queue

Proposals are not evidence of implementation; accepted increments are identified
by their task results. The existing deployment implementation remains the Bash
tool documented in the root README. The feature controller's completed local
inventory is an internal increment, not the GUI/VPN MVP. Technical choices require
evidence and an ADR before implementation.

- [2026-10-09 progress review and proposed sequencing](progress-review-2026-10-09.md) — review baseline and subsequent accepted execution updates
- [2026-10-11 G0 next execution checklist](g0-next-execution-plan-2026-10-11.md) — current evidence, unresolved source boundaries and ordered implementation/acceptance steps

- [Agent execution and feature branch policy](agent-execution-policy.md) — low-cost task cards and final merge gate
- [Task cards and per-card models](task-cards/README.md) — 281 independent cards with prerequisites, behavior cases and unlock conditions
- [Model routing and cost calibration](model-routing.md) — Luna/Sol/Astra roles, review and escalation
- [Main-session/subagent usage comparison](agent-cost-comparison.md) — measured cache/token baseline and per-task comparison method; cost winner unproven
- [Atomic task catalog](atomic-task-catalog.md) — 168 original entries mapped to the concrete task cards
- [Executable phased backlog](execution-backlog.md) — current task IDs, dependencies, deliverables and gates
- [Product evolution roadmap](product-evolution-roadmap.md) — consolidated product direction and staged capabilities
- [Frozen capability baseline](capability-matrix.md) — code eligibility, tested fixtures, and unknown live support
- [Reviewed application-service contract examples](contracts/README.md) — six bounded examples and production extension gates
- [Reviewed local-state lab contract](poc/local-state/state-lab-contract.md) — common owned JSON/SQLite experiment cases; JSON and SQLite Darwin fixtures qualified; ADR-005 accepted direction; production gates pending
- [SQLite owned storage gate](task-results/G0/G0-05.2b.md) — reviewed crash/CAS/migration and hot-journal recovery passed; ADR-005 accepted direction; production gates pending
- [JSON owned storage gate](task-results/G0/G0-05.2a.md) — reviewed crash/CAS/migration matrix passed; includes end-to-end observed usage, no backend winner
- [Accepted controller language decision](adr/ADR-004-controller-language.md) — Go service foundation, candidate evidence and production gates; current Bash preserved
- [Accepted local inventory storage decision](adr/ADR-005-local-state-storage.md) — SQLite inventory direction accepted; common evidence, candidate disposition and production gates
- [Go SSH candidate gate](poc/controller-language/go-ssh-results.md) — reviewed loopback SSH fault matrix; production language selection pending
- [Go scoped vault evidence](poc/controller-language/go-vault-results.md) — owned temporary file-Keychain pass; production vault selection pending
- [Go result CLI and host packaging](poc/controller-language/go-result-results.md) — strict redacted record and actual host artifact facts
- [Go–Rust IPC gate](poc/controller-language/go-rust-ipc-results.md) — owned child lifecycle passed; Rust SSH sessions remain pending
- [Rust KEX transport gate](poc/controller-language/rust-transport-results.md) — reviewed owned-loopback success/refusal/deadline/cancel pass; auth and dispatch pending
- [Rust signed-auth gate](poc/controller-language/rust-auth-results.md) — actual signed success/refusal/deadline/cancel pass; commands pending
- [Rust fixed-command gate](poc/controller-language/rust-command-results.md) — six actual completion/overflow/deadline/cancel cases passed; full fault qualification pending
- [Rust candidate B SSH gate](poc/controller-language/rust-ssh-results.md) — 33 actual SSH scenarios, full command exit semantics; Rust vault/result and language choice pending
- [Rust SSH bridge contract](poc/controller-language/rust-ssh-lab-contract.md) — reviewed design; dependency/frame/control gates passed, full SSH runtime pending
- [Rust SSH source preparation](poc/controller-language/rust-ssh-preparation.md) — pending candidate, ack and task-join pitfalls
- [Native vault experiment contract](poc/controller-language/vault-lab-contract.md) — scoped temporary helper and safety gates
- [Controller language candidate evidence](progress-2026-10-07.md) — three reviewed candidates and SSH PoC prerequisites
- [G0 first-batch completion](progress-2026-10-06.md) — accepted design decisions, checks and next ready card
- [Repository audit and gap analysis](repository-audit-2026-10-06.md)
- [Phase 1 proposed issues](phase-1-issue-plan.md)
- [Total Epic body](self-hosted-epic.md) — published as [#13](https://github.com/EasyIndie/EasyNet/issues/13)

The initial handoff has been consolidated into these project documents and removed.
Future work should update the roadmap, ADRs and linked issues rather than preserve
one-off execution prompts. Proposed issues remain proposals until explicitly opened.

- [Accepted G0 closure and qualification dependencies](poc/client-framework/g0-closure-decision.md) — independent candidate preparation, preserved final gates and once-only diagnostic budget

- [Hosted macOS CI and organization signing route](poc/client-framework/hosted-ci-qualification-route.md) — user-directed fresh-runner baseline, bounded compatibility matrix and separate Apple signing/NE gates; old observation budgets remain closed.

- [2026-10-12 主线与支撑工作审计](mainline-audit-2026-10-12.md) — 实验基础设施范围膨胀的纠偏、必须保留的安全缺口及回到产品验收的执行顺序
