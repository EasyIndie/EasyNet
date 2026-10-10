# NATIVE-INPUT-VALIDATION-SOURCE-1 concentrated review

Date: 2026-10-11; role R; branch `codex/feature/self-hosted-byos-byoc`.
Disposition: **accepted source-only** at the exact hashes below; behavior unqualified.
No candidate import, mock execution, compiler, SDK, guest, network or credentials used.

## Reviewed source and constraints

- `native-lab/build.py`:896 lines/44,935B;
  SHA256 `0d0c031a3eafa5999b37cfb89b30bbbe698e77d85763e9586ed54d6ac468fa77`.
- `native-lab/Tests/test_build.py`:954 lines/57,853B;
  SHA256 `91a107e46d3623eed594450b37ad3db4b8ff30b8c0bb81b952401523e96b08f5`.
- Paths above relative to `docs/planning/poc/client-framework/`.
- [Contract](../../poc/client-framework/native-input-validation-contract.md) SHA256
  `f1e5c761ca236100d7597a7ab9def510cc0fbd8413b3c0bc86933cb6c6edf3a4`.
- [Source binding](../../task-bindings/native-input-validation-source.json) SHA256
  `7e6c3bb899e7a4299eabdcac686597279bb0aebc754231ebc38e0ace4c05c240`.
- Pinned Swift and disabled workflow hashes unchanged; existing build contract unchanged.
  Driver/test source caps satisfied; AST/hash/count checks and `git diff --check` passed.
- Original21 method source-segment aggregate SHA256 remains
  `d4ae131abf586bb527bd1d5425da70d5c4ba0f04e09e9bc189f3048384a9b8d8`.
  Three new methods bring the statically enumerated total to24; no old method altered.

Exact new pair selects seven sources; old pairs retain five. Partial/crossed pairs refuse
before commands/root creation. `input_contract` verifies the new contract digest alongside
existing source/manifest/workflow/build-contract identities. New source caps and staging
caps match: fixture Host16,384B/Lifecycle12,288B; old Host8,192B remains unchanged.
Only the new argv adds Lifecycle after staged Host; identity/SDKSettings/SDKROOT/Swift6/
frameworks/target and120s compile/180s driver bounds stay intact. Artifact acceptance,
inode/device/digest/size/mode rechecks and inventory/adoption precede one harness capture.
The existing capture implementation is unchanged; one no-argument executable invocation
has14s including cleanup, within the whole deadline. No execution on prior refusal.
Strict finite parsing checks raw byte bounds, `bytes[1]==0`, duplicate keys, exact four
keys, integer-not-bool values, full JSON consumption and39 success count. Out-of-range/
nonfinite/extra/malformed/failed records cannot pass; raw rejected output is absent.
Independent static count: parse2+structure2+ports2+nonce4+refusal(20+4)+endpoints1+
whitespace1+size3=39. Pinned full Swift run/main covers all eight finite cases.
Nonzero capture maps locally to pure-test; timeout/overflow/spawn/cancel/cleanup remain
finite. Execution flag becomes true only after returned capture evidence; GUI candidate,
engine and NE remain unexecuted. Final adoption/cleanup is required for tested success.
Emit overflow retains closed phase/boolean values and clears the pure record.
Mocks cover grant/manifest/preflight, oversized staged Host, exact compile1/test1 success,
strict records/stderr/nonzero/timeout/overflow/spawn/cancel/artifact/cleanup and finite emit.
This supports the bounded local test grant below; it proves no actual compiler behavior.

## One local full-suite scope approved, pending exact binding check

Root may freeze one new local-only binding at these driver/test/Swift/contract hashes,
with local_remaining1/guest_remaining0; the source card and all old consumed grants stay0.
Command, from repository root:
`/usr/bin/python3 -I -B docs/planning/poc/client-framework/native-lab/Tests/test_build.py`.
One invocation only, <=60s inclusive wall bound, stdout<=16KiB, stderr empty; no retry.
Allow reviewed test/driver import and their existing owned synthetic Python subprocesses,
temporary fixtures/SDK metadata mocks, signals/drain/reap/cleanup; no real SDK/compiler/
Swift binary/network/GUI/NE/credentials or workflow activation. Verify exact hashes before
import, isolated/no-bytecode Python and stable regular sources. Root supplies the binding
for same-package check before executing; no extra source-preparation card is required.
Expected exact record: schema1/tests24/failures0/errors0/skipped0/result`passed`/
fixture_cleanup`passed`/failed_cases[]/captures{}. Any refusal/nonzero/timeout/failure consumes
this new attempt and stops; preserve bounded finite evidence and review instead of retrying.
Local pass qualifies only mocks. Later guest/launcher requires exact immutable checkpoint,
action/tool/environment identity and separate guest1 grant in this same work package.
Hosted compiler/test/engine/GUI/Q-B/guardian/Q-NE/signing/fullG0/final gates remain pending.

Exact [local binding](../../task-bindings/native-input-validation-local.json) now checked
and frozen by `native_input_validation_contract`; SHA256
`d45f3a5e25e97c536c5f3a50826887705f0dcc3516402e5cfca1f06e5aa771f9`.
The full nine-key success record and empty stderr are explicit. Root may execute its
single local mock invocation now; this reviewer has not executed or consumed the grant.

## Same-package local evidence and disabled launcher acceptance

Root's [local record](native-input-local-record.json) matches the exact nine-key24-case
pass, exit0/10.412s; SHA256
`d6bc2af24685ba78a868e6f40f8fa28367d64b950f298bd4390a208c9d81c839`.
Local binding is now consumed0; this is synthetic acceptance, Swift remains unexecuted.
Disabled input launcher accepted at SHA256
`b1eb2b458a7ab384c039ad6813420979e6b1c155333ac72164f5cfd5e3827225`.
Seven-source/input-contract/full24 gate, tested phase/pure39/GUI false, pinned action,
old consumed-binding guard and SDK predicates are preserved. Job timeout5min closes the
300s package cap; driver180s/compile120s/stdout16KiB bounds remain. `if:false`, empty inline
binding and placeholder checkout are intentionally inert until exact checkpoint activation.
Source binding completion-only update checked: scope/source allowed writes/zero runtime
unchanged;8,182B, SHA256
`ef02105f87904e34fee70e1df10eec651894df908960e1097f964a791e6ecf5d`.
Root may commit this immutable source checkpoint and supply planned guest1/local0 binding.
Activation may change only ref, inline binding, its source-SHA fields and one-commit gate;
same-package review must check those exact identities before any hosted execution.

## Same-package guest and activation freeze

Checkpoint `bd8aaf9341f5ed85d03d30a701980b87ead06957` and exact7-source manifest,
both contracts, consumed old0 guard, pinned action and unchanged BASE independently checked.
[Guest binding](../../task-bindings/native-input-validation-runtime.json) frozen by
`native_input_validation_contract`; SHA256
`3bf1434776d8de3b88589e9e597b6a73075fd9f208883b3ff8005a29e9e855fc`.
Scope local0/guest1, job300s/driver180s/compile120s/pure14s; report64KiB/driver16KiB.
Activation template permits only `if` equal to `github.event_name == 'push' &&
github.event.head_commit.message == 'Run one native input validation
bd8aaf9341f5ed85d03d30a701980b87ead06957'` (one continuous message string), checkout
ref equal to that checkpoint and FROZEN_BINDING equal to single-quoted compact sorted
JSON of this exact frozen binding. Driver manifest verifies the checked-out disabled
workflow; activation workflow is separate and cannot replace a source digest.
Root may push only this one trigger commit to the feature branch. No workflow_dispatch,
rerun/retry/alternate image or old-grant reset. Failure or identity drift consumes and stops.
Require full24 gate then tested/pure39/artifact/SDK/removed and GUI/engine/NE not-run.
After the attempt close disabled/empty-inline state and record consumed0; success is pure
input behavior acceptance only. This reviewer did not execute SDK/compiler/guest.

## Final evidence and closure: accepted pure-input qualification

Run38089484457/job114322791485: full24 PASS, one compile/one harness, pure39 PASS.
Finite [hosted records](native-input-hosted-records.json)9,670B; SHA256
`b94384e85d25674b3954a31211acd2277ad9e92eba3c191df0c5aa1cd75a8553`.
Checkpoint/source/manifest/contract/workflow/BASE and qualified SDK15.5 all match.
All11 commands exit0/drained/reaped/FDclosed; artifact passed162,608B, SHA256
`b41fbdb035dcfe9e53975069210b7c044f696d9332a16846676526d49918a9a6`.
Cleanup removed; candidate=false, GUI/engine/NE not-run. No guardian/engine/GUI claim.
Runtime consumed local0/guest0, old0 unchanged; workflow disabled/inline empty checked.
Closure commit/push accepted; no new run grant. FullG0/engine/Q-B/Q-NE/final gates remain.
