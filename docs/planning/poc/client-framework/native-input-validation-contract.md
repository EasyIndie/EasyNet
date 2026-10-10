# Native input hosted validation helper contract

Date: 2026-10-11; branch `codex/feature/self-hosted-byos-byoc`; base `c964f01`.
Status: **frozen source card / implementation planned / behavior unqualified**.
Accepted inputs: [input contract](native-engine-config-contract.md),
[final source review](../../task-results/G0/native-engine-input-source-review.md), and
[existing build contract](native-build-contract.md). This extension qualifies only the
already reviewed pure Swift parser/renderer; no engine/config runtime semantics are accepted.

## Single implementation card

ID `NATIVE-INPUT-VALIDATION-SOURCE-1`; role I `gpt-6.1-sol` medium; source-only ready.
Binding: [source card](../../task-bindings/native-input-validation-source.json).
Reuse `native-lab/build.py`: `sources`, `build_owned`, `result`, `emit`; reuse the existing
`Tests/test_build.py` manifest/binary/mock construction. No second driver or harness.
Allowed writes: those two Python files; optionally this existing build contract's successor
reference only. Driver <=950 lines/65,536B; tests <=1000 lines/65,536B;
build contract <=350 lines/40,960B. No Swift/plist/workflow/runtime-binding edits.
No import, tests, compiler, SDK, network, credentials, guest, git mutation or activation.
Source validation only: stdlib AST/JSON parsing, hashes, byte/line counts and whitespace.

Frozen baseline SHA256 (paths below relative to `native-lab/`):
- `build.py` 820 lines/40,288B: `5c90c9f83f1ccb299f98f7046dcfe1ae09404c2f1ce2f2a55f14286df7548a83`.
- `Tests/test_build.py` 801 lines/47,459B: `1bdd5a0942420ff5dbf4190b3e5a7d74b2826cc828c88102476170420b965313`.
- `Lifecycle.swift` 126 lines/5,321B: `6f7e8f5fec4ed984e6f24a97137962b40e7b42a9642d7c306132a8eeea59cee1`.
- `Tests/LifecycleTests.swift` 157 lines/8,873B: `ae7494e92b1f1771bfcd65a827b20db8715ae3fea0547cd5ec403a5e89e8ba41`.
Exact prerequisite/workflow/old-source hashes and read/write bounds are in the binding.

## Manifest, staging and compilation

Preserve existing five-source `FILES`, old grant pairs and all old result/error semantics.
Select a seven-source manifest only for exact pair
`one-fixture-compile-test-only` / `native-input-hosted-v1`; partial/crossed pairs reject
before vendor calls or owned-root creation. Seven sources = existing five plus exactly
`Lifecycle.swift` (<=12,288B) and `Tests/LifecycleTests.swift` (<=16,384B).
Keep existing schema/hash/mode/type, feature=checkout, manifest/workflow/build-contract
checks. Also check the new contract digest from the later immutable runtime binding;
all sources remain regular mode0644 with stable bounded reads and no link components.
Old pairs still admit exactly five sources, never the extra Swift inputs; no old grant resets.
New path stages `Tests/LifecycleTests.swift` as owned `src/Host.swift` and `Lifecycle.swift`
as `src/Lifecycle.swift`, mode0600/O_EXCL/O_NOFOLLOW with exact source digest rechecks.
New staged read caps: Host fixture16,384B, Lifecycle12,288B; old Host8,192B unchanged.
Do not stage or compile repository `Host.swift` on the new path; it stays in provenance.
Copy the same plist. Keep original compiler argv/Swift6/frameworks/module/output/target,
adding only `src/Lifecycle.swift` immediately after `src/Host.swift` on the new path.
Preserve identity/SDKSettings preflight/conditional SDKROOT, 120s compile and absolute180s
driver bounds. No flag, toolchain, environment, artifact-reader or cleanup relaxation.
Require the same Mach-O/plist/artifact digest, generated inventory and adoption predicates.
No harness execution on source/identity/preflight/compile/artifact/inventory refusal.

## One bounded pure harness capture

After artifact and inventory acceptance, recheck the executable's mode0700/regular identity,
size and SHA256 against the accepted artifact, then call the existing owned `run/capture`
exactly once with argv `[str(executable)]`, no arguments/stdin, same constructed SDKROOT env.
Budget14s (10s work + existing2s TERM/2s KILL/drain/reap), inside unchanged180s absolute cap.
Keep capture implementation and old callers unchanged:64KiB/stream, strict UTF8,
owned PID/group, sticky cancellation, EOF/drain/FD/reap, adoption and cleanup semantics.
Require last harness capture record `bytes[1]==0`. Decode stdout only: one JSON object <=1024 UTF8 bytes,
unique keys, no nonfinite values/trailing non-whitespace, exact four-key set
`schema,result,tests,failed_case`; integers exclude bool. No raw output or errors retained.
Success requires exit0 and exact `{"schema":1,"result":"passed","tests":39,"failed_case":null}`.
Static count from the frozen `run()` is parse2+structure2+ports2+nonce4+refusal24+
endpoints1+whitespace1+size3=39; refusal has20 table entries and4 additional calls.
The eight case blocks and full `run()`/`main()` remain byte-identical at the pinned hash.
A decoded failure record permits schema1/result`failed`, tests0..39 and failed_case only
`parse|structure|ports|nonce|refusal|size|endpoints|whitespace`; it never qualifies success.
Nonzero exit already raises in capture: map its tool-unavailable error at this call only
to finite `pure-test`, retaining no rejected stdout. Malformed/failed/incorrect-count/stderr
also use `pure-test`; preserve timeout/overflow/spawn/cancelled/cleanup primary errors.

## Result, mocks and completion

Only new path adds phase `fixture-compile-test`, success result `tested`, error `pure-test`,
`pure_test` defaultnull and `pure-test-executed` defaultfalse. Set the latter only after
capture returns with evidenced reaping/drain/FD closure; it records pure harness execution,
including a subsequently refused record. Store only validated four-key `pure_test`.
Existing `candidate-executed=false`, GUI/engine/NE=`not-run` remain: no GUI candidate launched.
Successful pure run requires final inventory/adoption and owned-root cleanup=`removed`;
failure retains finite primary error and existing cleanup behavior. `emit` stays <=16KiB;
overflow preserves only closed phase/boolean semantics and clears `pure_test` to null.
Do not alter/remove the existing21 test methods. Add <=3 meaningful mock methods for
grant/seven-source/preflight rejection with zero compile/test calls; exact compile1/test1
argv/staging/env/success; strict record/nonzero/artifact/cleanup refusals with no extra run.
Extend existing fake construction locally; no broad framework. Preserve all21 method bodies.
Static source checks must prove old bodies unchanged, <=3 additions and pinned Swift bytes;
new mock count/whitelist expected21+N (N1..3) is frozen mechanically before any execution.
One independent R high review covers final diff/new hashes/source caps and all predicates.
Only then freeze separate new local one-run pure-mock and guest one-run integrated grants:
local `/usr/bin/python3 -I -B native-lab/Tests/test_build.py` <=60s, expected full21+N pass;
guest <=300s/report64KiB, same mock gate then one driver package, expected tested/39/removed.
Use repository-relative full paths; pre-import trusted immutable bootstrap verifies sources,
feature/checkout, contract/manifest/action/tool/environment identities and finite mock record.
That later bootstrap/workflow activation is separately frozen; current workflow stays disabled.
This card grants neither run. Old local/guest remaining0 stay0; no retry or adaptive grant.
GUI/Q-B/guardian/engine/Q-NE/signing/system consent/real clients/fullG0/ADR/G0–G6/main gates
remain pending. If current bounded fake cannot express this extension, report the concrete
gap to R without adding a framework, second admission driver or more diagnostic packages.
