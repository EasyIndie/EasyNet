# Native Guardian bounded safety SOURCE checkpoint

2026-10-11. Same guardian package; current feature HEAD8d16bd4afe25313ef7c28f34cc8a1994e1e0afeb.
Disposition: **limited candidate safety changes may be retained; core ownership/admission still incomplete; whole SOURCE rejected**.
No import/test/compile/SDK/API/vendor/engine/network/signals/extraction/credential/commit actions. All runtime grants remain0.
This review reads the changed ownership/admission regions against previously reviewed first-candidate behavior, not another whole-source audit.
No retained complete first-candidate byte-diff was supplied; historical exact four-file diff is not independently certified.
Current four-file checkpoint is retained by hash for the next exact increment comparison; no incomplete-source PASS.

## Reviewed checkpoint

| Source under native-lab | Lines/bytes | SHA256 |
|---|---|---|
| Guardian.swift |1054/78676|`72230b45473b6c8657cca9810848f29f28d2c6a64de5d5e98c16276e6766ba57`|
| build.py |1418/78993|`a9cbb10752fc86f595c6b650d10c8ee04e2a4290c9e1a2f9d8ef73bcfd6321c6`|
| Tests/GuardianTests.swift |115/10503|`8beb085a243655c1ec6c392887228e0aff4ff35b5914171a34835728fd374a14`|
| Tests/test_build.py |1107/69632|`8b4410a1f70fcb6be3f7cc54404c66566df0ec344c8ed22a32ed7646b0342113`|
Original32 BuildTests AST methods (24 tests plus helpers) unchanged; all70 names/18 engine cases/32 rows retained.
Five added Python/five Swift fault tests are authored, unrun; their assertions are not qualification evidence.
Source snapshots: `/tmp/easynet-native-guardian-source-owned/core-checkpoint-72230b45/`, exact paths/hashes in next binding.
Previous full findings retained at `/tmp/easynet-native-guardian-source-owned/whole-source-review-before-core.md`,
SHA`847f1e2e84b8e3b259a7d731a1c65f6cfd04138091cc51f188033f24f4126167`; all unresolved findings still apply.

## Limited improvements and remaining core defects

Retain source candidates: Pipe FD transfer/idempotent close; partial attrs/Drainer/hook initialization cleanup; current-parent checks;
nonblocking send; inherited absolute end; H/echo drain; optional-hook errors contained; gaps/nonexact pre-engine matrix refuses;
immutable inventory transition replaces arbitrary adoption. These changes reduce failure surface but do not complete ownership safety.
Guardian.swift:405/778: spawn succeeds before caller Drainer creation; a thrown Drainer initialization can bypass held G cleanup.
Echo/host spawn can succeed but output Drainer fail; cleanup currently requires both optional child AND Drainer, losing the child-only path.
HeldChild.cleanupDirect:159 runs each child's TERM2/KILL2 sequentially; G then H then echo can exhaust shared four-second reserve.
It resets SIGCHLD instead of proving existing no-autoreap policy. A reset cannot reconstruct lost ownership or reserve a reused PID.
Expired mock test can reap even though DarwinKernel.reap checks deadline before its first wait; assertion does not model real adapter behavior.
Spawn registration failure kills/waits within end but throws even when reap unproved, discarding the pending direct owner and its evidence.
FD-close/report flags need separate counters/evidence; partial mappings and source-target dup2 collision behavior are not proven by current tests.
build.py:1247 publication admission checks path/type only, not expected bytes/uid/mode; inventory does not pin full ancestor/mode evidence.
Compiler module-cache outputs and per-probe profile names are not a frozen complete publication set. Refusal is safer than unbounded adoption,
but compiler/probe invocation must stop BEFORE unplanned effects, not discover them only afterward. Unknown compiler cache names stay blocked.
Native C26 observations/schema, CURRENT socket/nonce/effects,27 missing controls/artifact/pure/version gates remain pending; core unit excludes them.

## Exact next ready SOURCE unit

[NATIVE-CORE-OWNERSHIP-1 binding](../../task-bindings/native-core-ownership-source.json):7968B,
SHA`226ba9665cdf1a1f6a4cf66ba88ab0779fac07768dcb294569068ec850ba835c`; SAME I/Sol/medium, one ready increment.
It references the old guardian binding unchanged/rejected, exact current four inputs, contract and both evidence ledgers; no whole-package acceptance.
Only20 named functions/necessary KernelAPI declarations and related injected tests may change. No global rewrite/native bridge/socket/matrix/profile work.
Existing whole caps stay Swift1600/98304,driver1800/98304,SwiftTests1000/65536,PythonTests1500/98304.
Increment growth caps: Swift+200lines/14336B,driver+150/12288,SwiftTests+120/12288,PythonTests+180/14336; rewrites remain inside allowed functions.

1. Immediately retain numeric direct owner after successful spawn, before birth/Drainer/FD work; failed registration has no invented birth.
Retain and clean every acquired child even without Drainer; never throw-and-forget, never signal an unrelated/uncertain owner.
2. One shared absolute end/controller: TERM all held children, common TERM2 phase, KILL survivors, common drain/reap2 phase.
After deadline only finite nonblocking owned attempts; no reset or extra budget. Incomplete reaping remains unproved/retained, never mock PASS.
3. Read existing SIGCHLD policy with imported Darwin sigaction getter(null new action), success only; default handler and no NOCLDWAIT/SIGINFO.
Query/ignore/nondefault/auto-reap/unknown state refuses before spawn and before held fallback; never reset SIGCHLD to manufacture ownership.
4. Complete partial FD/attrs/Drainer/dup2 cleanup and truthful closed-vs-drained/wait evidence; preserve generic capture behavior when hook absent.
5. Strict finite inventory/publications: exact typed keys, owned nonsymlink ancestors, UID/mode/inode/size/hash; expected bytes/mode/path before invocation.
Unknown compiler-cache and probe publication sets block those calls; this core uses only exact injected fixture sets, with no guessed cache filenames.
6. Author focused tests: successful-spawn partial failure; child without Drainer; shared multi-child clock/deadline; default/ignored/NOCLDWAIT/SIGINFO/query error;
unrelated target; duplicate/colliding FD maps; hook bind/tick/close failures; real-adapter deadline semantics; wrong publication bytes/mode/ancestor/unknown effects.
Current gaps/short/duplicate-case extraction refusal remains mandatory; no tests run now.

## Source declaration repair and preserved gates

Coordinator explicitly approved one more inert exact personalSDK27 `usr/include/sys/signal.h`;16830B,
SHA`46001a703a66591b9adc873dcdfe4a545bb26cd5fc52b31ede9e0cda9ddbac7a`. Struct/union/flags anchored:L131-138,270-306.
Direct imported sigaction.__sigaction_u.__sa_handler/sa_flags and SA_NOCLDWAIT/SA_SIGINFO, no cloned ABI/offset/numeric constants.
Swift field import and sigaction(null action) export remain future target compile/control conditions; this is source preparation only.
Additional ledger `/tmp/easynet-native-guardian-source-owned/core-signal-input-ledger.json`,882B,
SHA`98f3070f28d86a536cacdc5d23308f1a7517f8534d89ed95f78fc02b415136b7`; old ledger SHA767b000e... remains unchanged.
Cumulative counts:2 queries/4 failed raw bodies; original2+repair5+core1=8 personal headers; official libproc body1/28996B; no remaining retrieval.
Contract167lines/20478B SHA`73627299a8219de588e772a7202dd03fbce39491d858a85033e7881291ef4456` includes this minimal read-only policy extension.
Old guardian binding retains its earlier contract pin and stays superseded for dispatch; only the new exact core input is ready.
Next dependencies: core R→native C26→CURRENT socket/nonce/effects/publications→remaining controls/artifact/old pure39/version/check→whole R.
Only after core R may exact preimport-pinned Python injected subset/count/60s/16KiB be proposed; no grant now, no Swift/compiler/SDK/subprocess/socket/vendor.
Whole70 qualification still requires all32 rows plus later exact local/mock and single hosted guest grants. GUI/NE/signing/real clients/final ADR gates remain.
Static hashes/AST/old-method preservation/pins/caps/matrix/diff checks only; no runtime outcome. Root measured580075 uncached/137690 output/cache97.31% through prior rejection/dispatch; not a runtime result.
