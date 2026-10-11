# Native Guardian / sandbox consolidated SOURCE disposition

Date2026-10-11; same `NATIVE-GUARDIAN-SANDBOX-1` / I source card; branch `codex/feature/self-hosted-byos-byoc`, HEAD01724db.
**SOURCE REJECTED; same I whole-patch repair is ready. Local/guest/extraction authorization remains0.**
Four-file source/new Python diff reviewed; no import/test/compile/runtime/retrieval.
43 authored branches/27 explicit refusals are source coverage counts, never43 PASS. All70 names/18 engine cases/all32 rows remain mandatory.
Original BuildTests class has32 AST methods (including helpers), unchanged against HEAD; accepted21/full24 and pure39 are separate suite facts.
Added tests unrun; old source does not establish new-path artifact/pure acceptance.

## Exact reviewed inputs and repair scope

| Candidate | Lines / bytes | SHA256 |
|---|---|---|
| native-lab/Guardian.swift |972 /73209|`da362669c0bada5c81169f19448f51a0233baf967b19f3eb61f6d4c1c77ff5f0`|
| native-lab/build.py |1336 /73016|`3679fd3fa2aba3dca4546e20f4056f583b40ea4de21054e7eb2381b9791fdd60`|
| native-lab/Tests/GuardianTests.swift |87 /8729|`0cd0d40a44d5a84e5567e29e440edede953b1e7a470109f3e7b6471f31e5f1aa`|
| native-lab/Tests/test_build.py |1050 /65147|`e041d113aa04513425a412e8e1bac0371d94e9e0db34cd81341e2bb716e96cb7`|
Contract180lines/20472B SHA`3eb8530a38c5d00b1a217a532790fed64ecab053b60132c9fafcba84dc98b416`.
Binding10239B SHA`ddb0ce64f18a4b358cc04531b65b341d9829aa1e7e568d7cd7c8bbb89fe70ea3`; candidate inputs are repair pins, not accepted runtime sources.
Original baseline/readonly pins intact; root progress doc excluded.
Same four files only. Coordinator approved build.py SOURCE cap1800lines/98304B; Swift1600lines/98304B remains.
Actual Swift headroom628lines/25095B; driver revised headroom464lines/25288B; tests retain1000/65536 and1500/98304 caps.
Reuse/refactor helpers; former64 driver lines are insufficient. These caps bound one complete repair.
Over-cap requires one exact whole-patch gap; no file split/row deletion/parameter jobs.

## Correctness findings and dependency-ordered repair

1. **P0 ownership/cleanup first:** Guardian.swift:550,607,727,792,887 and build.py:259,875.
G reaching work cutoff calls exactGroup with already-expired end-4; group/identity/signal/drain faults skip direct E TERM/KILL/reap.
S emergency without registered E throws before reclaiming G/H/echo; helper setsid/setpgid success makes full-group validation fail before cleanup.
Repair one finite owner cleanup state machine: preserve successful-spawn held child independently of registration; always attempt owned direct cleanup,
close/drain every acquired pipe on partial initialization and errors, and record each failure without claiming complete reap.
Only held direct-child PID may receive safe fallback signals; never arbitrary registered PID/group after ambiguity. Preserve unrelated-PID negatives.
Use one inherited absolute case deadline15s, reserve TERM2/KILL/drain/reap2, and bounded nonblocking pipe writes; no per-role now()+15 or spawn rollback now()+2.
Read terminal status through EOF before final wait, drain H/echo outputs, close/invalidate each FD once; fdClosed cannot be set before deferred closes.
Hook tick/parser/JSON/OSError failures must remain inside capture cleanup; isolate optional hook from original capture behavior and output schema.
Before registration, retain truthful partial ownership and block live; after S loss, incomplete orphan proof forbids successful acceptance/early held-S release.

2. **P0 isolated inputs/profiles/effects:** Guardian.swift:242,655,838,949; build.py:1199–1231.
Every sandbox role reads config/fixture.json but candidate policy allows only engine.json. G/H/echo startup exec grant is absent.
Explicitly enumerate exact role startup read/exec/metadata dependencies and intended child inheritance; do not add broad root/network allowances.
Helper policy's emitted SELF exec allowance contradicts execs=[] metadata; derive reported allowances from emitted rules and test them.
baseline-decoy-write leaves new.txt; next case requires ENOENT and final decoy manifest only allows read.txt. Restore verified owned baseline effects.
Publish fresh case/generation nonce and frozen config/profile/root identities before each spawn; consumed nonce ledger must reject stale readiness across cases.
Validate three distinct reserved ports, including sentinel, and avoid collisions with echo+1. Parent admission pins every ancestor/owned root, not only leaf.
Current run() adopts all non-src/fixture changes: it can bless profile/config/bin mutation and unknown effects. Replace with explicit finite expected effects,
immutable hashes/identities for executable/config/profiles/engine/LICENSE and bounded allowed work outputs; unexpected entries/modes/listeners/connections fail.
Baseline TCP-only sentinel does not prove wrong-IP/IPv6/UDP/DNS nondelivery. Each transport needs reachable owned positive baseline plus target denial/no delivery.
Record actual nonce/payload/listener/connection evidence; E SOCKS attempts to denied targets must be checked, not replaced by only direct helper syscalls.
Profile replacement O_EXCL on an existing file can merely return EEXIST; use a real bounded attempted mutation and verify unchanged identity/hash.
Domain resolver errors require exact resolver error semantics, not treating EAI values as POSIX errno. Unsupported target behavior is failed/unproved.

3. **P0 complete C26 registered owner interface:** Swift:827–842 and Python:875–968.
Native S/G never consume B pipe descriptors, register five-role births/ack before E SIGCONT, or supply terminal G→B record; forced S death currently refuses.
Implement accepted B-held-S/G-direct-E topology inside existing capture: sole G terminal writer, no inherited H/E/echo lease/terminal capabilities,
S→B/G registration barrier and B publisher after death. B signals only held S group; G directly waits E and emits native full-birth H/echo absence proof.
B additionally needs fresh getpgid+getsid ESRCH for H/echo/G twice≥10ms. Typed frame fields/state/order/unique roles must reject bool generation, repeated terminal,
trailing/partial frames, invalid observations, missing FD closure and ambiguous errors. Registered states must distinguish original birth from current reparenting.
Preserve original registration; report mutable parent/status observations separately.
G loss remains separately reported os_orphan; no survivor waitpid(E/H/echo) claim, no group-only absence, no extra recursive supervisor.

4. **P0 complete mandatory controls then strict result gate:** Swift:390–461,827–924; Python:1040–1095,1248–1269.
Implement all27 refusals: C09 inherited child; C13–16 actual finite admission/control/environment/argv injections; C20 stale-ready; C22 mutation/occupied restore;
C26 native bridge; C29 real early topology; C30–32 injected faults/limits. Injected seams require synthetic provenance.
Refusal/unrelated pure tests do not qualify live controls. All70 names/18 engine flags need trigger/outcome.
Remove broad emergency/expectedNegative success shortcuts; assert case-specific state, spawn count, ready/nonce count, raw exit/signal/wait and restoration.
Python must validate exact nested keys/types/bounds, births/topology, original identity observations, FD/drain/output counters, immutable effects and port probes.
Any nonempty gaps, missing/short/duplicate case set, changed tool/profile identity, contradictory booleans or missing observations fails SOURCE/runtime gate.
Extraction requires independently authorized binding plus complete validated pre-engine controls/effects/cleanup evidence, not caller-supplied controls_passed=True.
Reserve engine controls as conditional only after extraction; final acceptance additionally requires exact18 engine outcomes. Record attempted engine execution on failure.

5. **P1 admission/budgets and meaningful authored tests:** build.py:725,1239–1268; both new test files.
Guardian path currently inherits whole180s, lacks separate aggregate suite180s, skips existing Mach-O artifact predicate and only runs new pure tests.
Use closed pair job≤480s with suite≤180s inclusive of conditional engine phases/cleanup; preserve old pair180s behavior. Reuse existing native32MiB artifact predicates.
Preserve/require exact old pure39 and new exact named/count pure suite; compile/import availability remains future target gate. Add bounded tool usage evidence.
Before E run require deterministic version --name and check -c/-D, then run -c/-D/--disable-color; no HUP, inherited SUDO/proxy/user config or fixture argv/profile text.
Author injected tests for every cleanup failure stage, held-child drift/unrelated target, finite deadline/blocking/partial FD acquisition, C26 complete/missing/ambiguous frames,
cross-case baseline restoration/nonce, profile exact startup grants/inheritance, malformed nested reports and gaps/short matrix extraction refusal, manifest mutations,
and full suite cardinality/artifact/old suite preservation. Current tests miss these paths.

## Preserved evidence, finite external conditions and next action

Target remains15.7.9/24G830/arm64/image20260907.0337.1 Xcode16.4/Swift6.1.2/SDK15.5 unsigned/pure39 qualification only; engine83818578B hash unchanged.
Retrieval unchanged:2 official queries/4 failed bodies,2 original personalSDK27 headers, additional5 headers84235B and1 libproc body28996B; no new requests.
Ledger SHA`767b000e14c8a11fc444187d2088e1853c4f1104b125e385afdb63ee69e99a1e`; exact paths/bytes/hashes remain in binding. SDK27 is not target15.5.
Security exact anchor apple/default-create/StrictValidate|CheckAllArchitectures/typed SigningInformation and direct Darwin imported ABI remain source decisions.
Target exports/errno/truncation/OS-reap/SBPL grammar/tool signer/hash/effects remain conditional compile+single aggregate control qualifications, never assumed.
GUI/NE/signing/notarization/real clients/final ADR and G0–G6 gates remain mandatory; headless H cannot satisfy GUI. Workflow remains disabled.
Next real ready action: SAME I whole-patch repair with frozen inputs/caps, then one consolidated complete-source R. AST/caps/pins/diff only now; no local/guest grant.
