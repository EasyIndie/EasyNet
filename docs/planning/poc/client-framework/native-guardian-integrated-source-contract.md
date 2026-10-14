# Native Guardian integrated SOURCE contract

2026-10-12 · `NATIVE-GUARDIAN-INTEGRATED-SOURCE-1` · frozen review input · I / gpt-6.1-sol medium.
One SOURCE implementation package; [binding](../../task-bindings/native-guardian-integrated-source.json).
Architecture/safety review of this contract is required before dispatch. No runtime qualification is asserted.
This supplements [sandbox contract](native-guardian-sandbox-contract.md), preserving its safety predicates;
only the explicitly versioned schedule/report additions below supersede existing candidate interfaces.

## Goal, authority and closure

Close the shared-clock publication model failure, all implementation gaps in the retained 70-subcase matrix,
CURRENT/effects evidence and final wiring in existing `build.py`. No second admission driver, new runtime,
framework, language, general mock recorder, daemon, guest or research card. All 70 names/actions/order,
18 engine names and C01–C32 remain exact; canonical matrix SHA256 is
`ddd7999cd497d7adbc226e5efa1ef5c8c98af891acf9b192f07f95d11606e1f7`.
This supports G0-06.2a–f preparation; it closes none of their real engine/GUI/signing/NE acceptance gates.

The retained production-order method FAILED twice. LOCAL1 SHA256
`ca2c89849d2fb7eb026b26b0009acdae13f24a86ca081f7423a9ae863dd46f60` has seven separate method successes;
LOCAL2 SHA256 `e1aec50b7ceb3f0b15bbce4ce60170af60c41ca21e3b84513d8877e403d05911` failed before renderer spawn.
Its model compiler clock became100.05, controller selected114.05, but renderer installed100 and correctly
refused114.05>100+14. [Disposition](../../task-results/G0/native-compiler-publication-local-convergence-review.md)
remains authoritative: no third standalone retry, no deadline weakening, no aggregate8 PASS claim.
This package owns that failure and the five production-order variants through full model restoration.

Preparation and implementation are SOURCE-only: read/write/hash/JSON/AST/whitespace checks are allowed;
candidate import, tests, compiler, Swift, SDK, sandbox, network, extraction and execution remain0.
Tests are authored here, then run only under a separate exact reviewed local authorization. Full model acceptance
and concentrated SOURCE review precede any single aggregate hosted proposal; that proposal is another grant.
All old budgets, disabled workflow, producer-blocked, native independent runtimes and final main gate remain.
No credentials/Keychain/VPN/TUN/proxy/routes/firewall/production, commit, push, CI activation or main merge.

## Bounded room and snapshot before repair

Read exactly AGENTS/README/CONTRIBUTING, planning README/execution policy/mainline audit, the two linked
contracts/disposition and binding, plus the ranges/symbols and hashes in the binding. The four implementation/test
inputs total601140B. One sufficient source room is granted up front: final four-file total<=974848B,
changed added+deleted lines<=3000 and positive byte growth<=262144B, with per-file caps in binding.
Do not consult further SDK/header/OSS/upstream/architecture/task-card material or other implementations.
If an interface cannot be implemented within this room, preserve diff and emit the precise blocker in<=10lines;
no new field cards, cap bump, parameter research or speculative PASS.

Before any implementation edit, copy the four pinned files preserving relative names beneath
`/private/tmp/easynet-native-integrated-source-snapshot-b67ae233/`; create once, do not overwrite.
Write `manifest.json` with base SHA, path, bytes, lines and SHA256; verify against binding.
On an existing snapshot, require exact equality. Snapshot source only; no runtime binding/secret or temp output
from old experiments. Retain both failed attempts and historical accepted seven-method evidence.

## Exact existing seams and interface dispositions

| File/seam | Integrated requirement |
|---|---|
| build.py capture259 / PublicationHook2089 / PublicationIO2239 / Controller2321 | Keep exact deadline, argv/env/root, held process, nominal receipt, EOF/wait/close and publication gates. Model-only shared state below; no production clock injection. |
| build.py contexts1527 / replay1546 / Writer1685 / EpochRunner2560 | Optional closed schedule argument; default schema1 behavior unchanged. Integrated schema2 explicit and shared with native parser; no inferred schedule or ledger reset. |
| build.py guardian_record1326 / normal envelope1995 | Accept exact new evidence schema; validate recipe-specific assertions independently of candidate result booleans. Preserve old schema1 parsing for old fixtures; integrated result must use schema2. |
| build.py guardian_package2616 | Existing pair/publisher only; wire publication->fixture->controls->separate engine grant->normal/C26->restoration->cleanup. Public source binding must still fail producer-blocked before any effects. |
| Guardian.swift NativeFixtureContext650 / nativePublicationManifest825 / Profile896 | Retain canonical bytes/default-deny/immutable profiles; emit schedule2 and recipe-specific profiles/config in existing renderer, not case-time profile writes. |
| Guardian.swift DarwinKernel320 / HeldChild408 / cleanupHeldChildren431 / exactGroup485 | Add bounded observation and closed injected-API faults; retain direct hold, no early reap, no signal on mismatched birth, no orphan wait or guessed ABI. |
| Guardian.swift CaseRecord1140 / socksReady1187 / echoRole1200 / guardianRole1520 | Add typed effects/control proofs, hold readiness sockets during CURRENT sample, correlate active nonce and status. |
| Guardian.swift helperProbe1661 / supervisedEngine1763 / supervisorCase1959 / GuardianMain2052 | Replace unimplemented dispatch refusals with the exact recipes below. Faults selected only by frozen case action/index and trusted role, never fixture text/env/extra argv. |
| Tests/test_build.py publication fixtures1932–2044 / production order2216 | Reuse existing dictionary IO/capture fixtures; pass one shared state across phases, no new mock framework. |
| Tests/GuardianTests.swift guardianPureTests / c26InjectedTests / nativeFixtureInjectedTests / normalOwnerInjectedTests / publicationInjectedTests | Extend existing injected checks and preserve each retained check; clearly label synthetic evidence. |

No readonly source edits. `GUARDIAN_FILES` named source-size ceilings may change to the binding's exact
four final caps; generic inventory limits, engine exception83818578B, compiler/tool IDs and runtime grants may not.
All new types/functions below belong in these seams; names can differ locally only if signatures and exact wire
schema match and the reviewer receives a symbol mapping. No dynamic handlers/plugin registry or arbitrary hooks.

## One shared monotonic publication model

Extend existing test fixtures with optional `shared=None`, whose one dictionary contains `clock`, `files`,
`handles`, `nextfd`, `inode`, `events`, `closes`, `counts`, `fault`; clock starts100.0 and never goes backwards.
`publication_io_fixture(shared)`, `publication_capture_fixture(shared)` and `normal_capture_fixture(...,shared)`
reuse that same clock/files/handles for the same canonical root, uid7 and inherited dictionary namespace.
A missing named slot is FileNotFoundError(ENOENT); all unrelated KeyError remains an error, not absence.
IO.clock and patched time.monotonic read the same cell; every select/IO advancement updates it. Native
injected KernelAPI.clock/NativeFixtureReadAPI.clock in corresponding Swift tests use one owned epoch.
Production Python time.monotonic and native systemUptime remain their existing sources: target same-epoch
comparability is a qualification gate, not proven by these fixtures or by copying timestamps.

Distinct compiler/renderer/S processes are held for their own phase. Each receipt must be the actual nominal
object belonging to that phase hook and exact process, not a copied/rebuilt receipt or a cross-phase process.
One immutable package end; compiler end<=min(package,now+120), renderer<=min(caseEnd,now+14), normal
case end<=min(package,now+15); work ends4s earlier and TERM2/KILL+drain+reap2 stays reserved.
No fresh clock installation between compiler wait, chmod/re-hash/inventory handoff, writer.prepare,
renderer stdout/EOF/actual wait/close, publication additions, S capture, owner proof and fixture restore.
The success trace must reach all of those existing functions in production order; a stub returning a sealed
owner or successful publication is not acceptance. Same dictionary identity and exact source/binary/template/
fixture/context hashes must be observed at each handoff. Renderer argv carries its exact selected end;
normal argv carries the original case end. Phase env differences are only those already defined by controller.

`test_publication_production_order` retains None/manifest/slots/renderer-close/partial-publish variants.
None reaches normal owner restoration and cleanup. Manifest corruption refuses before profile writes;
slot drift refuses before renderer consumption; renderer-close failure refuses before publication; second profile
write failure retains exact partial IO/close evidence, blocks both controller/writer and never starts S.
Every failure consumes the attempted nonce, blocks future epochs and retains uncertain inventory/resources.
Add shared-clock and deadline boundary negative controls: detached100 renderer clock must reproduce114.05
refusal; end114.05 admitted at100.05 but rejected at100; no extension to114.06; mutated receipt/env/argv/root,
late IO, missing EOF/close and copied manifest must refuse. Keep these failures visible, never mark cleanup proved.

## Explicit controls-first schedule, preserving v1

Add `schedule=None` to contexts/replay/fixture-epoch/Writer construction; None retains schema1 all210
case-major prefix and current tests. Integrated driver uses only constant `guardian-controls-first-v1`.
Its immutable tuple is: all52 nonengine indices in original order at generation1; then all18 engine indices
in original order, generation1 each except restart/crash-restart which have generation1,2,3 consecutively.
Exactly74 epoch reservations; all210 original generation nonces remain derived and collision-checked.
No added case, changed canonical hash, reused nonce, skipped generation in restart, or synthesized completed case.
Schema2 context keys equal schema1 keys plus `schedule`, whose value is exactly the constant above;
`schema=2`. No caller-provided tuple/order/hash. Python and Swift compute the identical tuple from the frozen
70-table. Before reservation, consumedNonces is exactly the scheduled nonce prefix preceding(index,generation);
after reservation writer ledger extends once. An attempted failed epoch stays consumed and suite BLOCKED.
Reject duplicate/reordered/missing-prefix nonce, wrong case/generation, unknown schedule, schema downgrade,
foreign package and replay. Context admission retains canonical byte equality and full210 collision guard.
Schema1 helpers remain available for historical model fixtures, but integrated driver/result cannot downgrade.
Document affected old order tests as schema1 tests; do not relabel their meaning unchanged for schema2.

EpochRunner has one cursor for this plan. `run` owns normal cases; add `run_c26(index,generation,fixture,end,
records,cancel,publication_controller)` restricted to supervisor-death. It uses existing GuardianCaptureHook,
writer.arm, capture, hook.publish then writer.restore_c26. It never invents NormalOwnerEnvelope for dead S.
The next cursor advances only after nominal C26WaitReceipt, full current C26 terminal/absence/channel proof
and actual restore. Normal next-epoch barrier stays nominal NormalRestoreBarrier. Record closure kind
`normal|c26|b-unexposed` and its actual proof by identity in the existing runner; no interchangeable receipt.
Add run_refusal with the same run signature, restricted to B-owned C13/14/16/32 and bad-config recipes.
It reserves the same cursor, prepares/renders3slots, executes only its frozen admission/check recipe and
rolls back the still ACTIVE_UNEXPOSED writer. It cannot call writer.arm or forge an S envelope. A no-child
recipe records actual IO closes/inventories; bad-config uses existing capture with exact check argv/env/root,
counted stdout/stderr/actual exit/EOF/wait/FD record before rollback. The actual capture record object and
restore receipt are retained on runner, no copied flags substitute for this reached call. Any capture/close/
restore uncertainty blocks the cursor. The next epoch requires this same runner-owned b-unexposed proof,
writer.state=UNEXPOSED, no active/hook/resources and actual restored baseline; no other caller supplies it.
Reordered cursor, copied C26 receipt, missing terminal/EOF, stale fixture and restoration failure block.
C26's B/G registration, held S-group signal rules, native/B absence and all existing checks remain unchanged.

## Per-epoch engine config and native binding

The existing57-entry publication includes `config/engine.json`; retained renderEngineConfig validates nonce
but emits only ports, so equal ports with fresh nonces legitimately give equal config hashes. The third-slot
transaction below owns C22 mutation/restoration and verifies exact active ports/config, while HTTP readiness
independently verifies active nonce. Keep historical schema1 behavior
and its57 paths; add explicit `epoch_config=True` to publication-path/manifest/publication admission seams
only for schedule2. Schema2 publishes56 immutable profiles (4 role+52 probe), and transports engineConfig
as a separately verified renderer template, never as an immutable baseline addition. Expected path set/count
is selected by this closed mode, not accepted from input. No widening generic publication allowlist.

Writer schema2 active transaction has exactly3 slots: fixture.json<=1024B, case.json<=16384B and
engine.json<=32768B, all canonical config children, regular0600/no links and same ancestor identity pins.
Prepare writes first2 slots; compiler/controller renderer reads them under existing nominal read lease.
After actual renderer EOF/wait/FD closure and manifest hash validation, writer installs engine.json via its
existing named exclusive transaction and records its bytes/hash/inode as third slot. Re-render everyepoch;
cache only identical immutable profile templates/hashes. Profiles may be published once after first renderer,
then must remain byte-identical for same root/ports/binary; changed profile bytes block. No S exposure until
all3 slots verified/closed and exact manifest fixture/context hashes match active epoch. Extend arm's2-slot
predicate to exactly3 only in schema2, keep schema1 exactly2. Late partial engine write blocks with retained
prefix/identity and no S; never adopt it into baseline. Normal/C26 restore removes registered engine.json and
case.json, restores baseline fixture bytes/new inode, and verifies absence of engine.json before next epoch.

NativeFixtureReadAPI/read admits a third bounded engine config read for non-prepare schema2 roles, with the
same open/no-follow/fstat/read/hash/close/ancestor rules. --prepare still reads exactly2 inputs. Compare
actual engine config bytes with renderEngineConfig(active FixtureSpec); nonce freshness remains the exact
SOCKS/HTTP challenge, not a claimed nonce field in engine JSON. `engineConfigHash` is an exact64lowerhex additional schema2 normal-owner/
C26-effects field, compared by B to writer's third-slot hash. Normal/C26 ownership wire predicates remain
otherwise intact; C26 registered/terminal frames themselves do not change. Native config equality and B
slot identity must hold before E spawn. bad-config recipe instead runs B's exact check process against its
owned invalid config and owns no S/normal-envelope claim; its actual check closure permits restoration.

Tests: two distinct case/generation nonces produce distinct readiness requests; same-port config hashes may
match, while changed-port config must change. Wrong-port old config/missing third slot/hash drift/close failure
reject before E; old nonce response fails readiness even when active config bytes are equal.
Manifest failure/second profile failure/partial third-slot write/restore failure consume nonce and block future
reservation. Default schema1 publication tests retain their original meaning; add schema2 assertions in the
integrated methods. This package owns this repair, not a subsequent card.

## SOURCE amendment2: pre-supervisor C13 tool observation

C13 wrong-tool means sandbox-exec ToolEvidence, not compiler identity. B observes it through the existing
trusted held --prepare renderer; no new role, metadata command, admission driver or sandbox execution.
The original prepare v1 manifest remains unchanged. For schedule2, nativeFixtureAdmission first reads its
exact2 canonical inputs; GuardianMain.prepare then calls existing bootstrap(until:renderEnd-4), including
stable before/after stat+hash, anchor apple Security validity/signing-info predicates, and successful actual
owned hash-FD closures. Only then may nativePublicationManifest(input,tool:observed,toolCloses:closes)
encode the integrated manifest. Optional arguments default absent for v1; v2 exact root keys are existing
publication keys plus `tool,toolCloses,currentSymbols`, schema2. currentSymbols has the exact amendment4 shape below.
tool is exact existing ToolEvidence (including explicit-null
platformIdentifier); toolCloses is a nonempty<=64 unique-fd NormalClose list `{fd,rc,errno}`, all rc/errno0.
No empty placeholder/hash-close skip, copied external metadata, extra flag, network lookup or type coercion.
The read-only bootstrap hash helper must record each acquired FD's actual close once and throw cleanup on
any close failure, retaining primary/cleanup evidence before manifest; its other callers must not suppress a
close failure. Security object lifetime does not pretend to prove hidden vendor FD/history behavior.

Renderer follows its existing stdout EOF/actual wait/stderr/output and FD/selector close path. B controller
receives the actual immutable stdout bytes from that same hook.consume(renderer), validates complete exact
manifest/input hashes and sandbox_tool_metadata(tool), and retains the raw bytes object/hash and native
close list attached to that actual hook/PublicationWaitReceipt. Store first accepted tool canonical bytes as
the package baseline, bound to the first renderer raw bytes/receipt; store current observed bytes/receipt for
each later rendering. Current tool must equal first tool exactly; runtime drift blocks before any sandbox/S/E
spawn or publication. Manifest versions cannot downgrade or mix v1 evidence with schedule2.

Add controller.admit_tool(candidate) in the existing controller: require the current raw bytes object is its
actual renderer-consumed object, reparse/rehash it, revalidate exact manifest context/fixture/config linkage,
actual nominal receipt identity (`hook.wait_receipt is hook._actual_wait`, same held proc/status0), complete
EOF/close/record facts, and the same first-observation receipt/raw hash. Then require sandbox_tool_metadata
and canonical equality of candidate with that current observed tool and package baseline. Only the received
observation has evidence authority; parsed/copied candidate dictionaries are values being compared, never
replacement proof. This function cannot construct/reseal receipts or invoke bootstrap/S/engine.

C13 wrong-tool runs this same admit_tool call while writer stays ACTIVE_UNEXPOSED: change the first
lowerhex SHA256 nibble in the candidate dictionary to a different nibble; retain original observed raw bytes,
receipt and real artifact. Expected identity refusal precedes writer.arm/S/E; controlEvidence.kind is boundary-
injection and records original/mutated canonical hashes and refusal stage. Unchanged candidate reaches the
next gate. This is boundary fault handling with real observed trusted tool input, not an actual damaged Apple
tool/signature experiment. Actual Security rejection/import/tool facts remain target qualification.

Required negatives in the integrated controls/publication methods: missing tool/close list, unknown/duplicate
keys, changed tool after first epoch, copied raw-manifest object, copied/foreign/early wait receipt, unclosed
hash FD, stdout/selector close failure, missing EOF, stale fixture/context, and mutated candidate must reject
before publication/S/E. Unchanged tool through two different fixture epochs succeeds with distinct actual
renderer receipts. This amendment was checked with I against existing fixed seams; no new readscope, file,
cap, source dependency or local/guest/SDK/network/extraction authority is added.

## Controls: fixed triggers, raw observations and negative controls

These are implementation definitions; future target execution is still required. Each recipe is fixed by existing
action/index, with no fault selector accepted from fixture/env or appended argv. Actual owned mutations and
injected API returns are explicitly distinct. A denial rc alone is insufficient when a decoy/sentinel is specified.
All recipes must close bounded resources and satisfy actual parent wait/EOF/FD/port/root predicates. If closure
is unproved, a scenario expected to refuse is still FAILED/blocked. A helper absence or exit is not PASS.
Existing C01–08/C10–12/C17–19/C21/C23–28 recipes remain, with the effects additions in the next section.

| Gap / names | Exact trigger and required observation | Positive and negative controls |
|---|---|---|
| C09 inherited-read/write/network | Existing control-helper is launched under the prepublished exact G policy, forks exactly one child without exec; child sets1s self-exit alarm, remains same group/session, performs the existing decoy read/write/sentinel send probe. Parent holds/reaps that direct child, records Birth, syscall rc/errno, drain and exact wait. Require EPERM/EACCES, unchanged decoy/no outside file/no sentinel payload. S holds parent until child's terminal proof/EOF, then reaps parent. No grandchildren. | Trusted unsandboxed owned helper child must prove all three effects; confined child denied. Unknown child birth/allowed outside effect/child missing proof blocks. This qualifies inheritance of G policy, never E fork support. |
| C13 wrong-tool/platform/profile/engine | At the same pre-effect admission calls, mutate one field of the owned observed tool identity/platform fingerprint/profile digest/engine digest, respectively. Keep actual artifact unchanged; label boundary injection. Evidence records original+mutated canonical hash, gate and refusal identity/profile before E spawn. | Unchanged observed input reaches next gate; bool/extra/missing key or mismatch fails. Engine hash control uses owned finite inert bytes and expected digest gate; no engine extraction to run controls. Actual archived engine identity remains later gate. |
| C14 symlink/root-replacement | B creates an owned symlink in a permitted fixture slot, or swaps only its owned root/slot ancestor with a distinct dev/inode directory before native fixture read; observed fstat/lstat/path pins reject. Never replace /private/tmp or touch foreign tree. Save both inventories; restore only exact owned identities after no child is exposed. | Normal inode chain accepted; dangling link, nlink>1, alias and altered root refused. Any uncertain ownership retains both trees and blocks cleanup. |
| C15 invalid-control/stale-generation | Trusted H sends existing duplicate-key invalid frame, or generation+1 frame, on actual H->G pipe before any valid start; G uses Control.parse and tears down. Record raw bounded bytes/hash, generation, parse fault, zero E spawns and final terminal/EOF. | Valid start reaches registration; invalid/stale must not release E. A retained valid status cannot hide the parse fault. |
| C16 environment/argv | At exact native invocation admission, inject one forbidden DYLD_INSERT_LIBRARIES key or one extra argv item through trusted source test/owned helper invocation; never propagate it to another child. Record constructed env/argv hash and identity refusal before E. | Exact constructed env/6args accepted. Present-empty forbidden key, inherited proxy key and extra -C also refused. No broad environment inheritance. |
| C20 stale-ready | Schema2 canonical index44 at active generation1: S constructs a well-formed same-run ready Status with generation3 and feeds its actual bounded encoded bytes through the existing status-validation seam before current status. Do not counterfeit G's pipe ownership or claim a prior observed frame. Current G independently passes fresh SOCKS greeting/CONNECT/HTTP active nonce. Record constructed bytes/hash, generation mismatch refusal, actual current status/nonce response and E birth. | Mismatch Status alone/old nonce cannot set ready; foreign run, invalid schema and valid-shape/no current socket evidence fail. Actual current response succeeds. This is trusted status-boundary injection, not historical wire arrival evidence. |
| C22 malformed-config | B publishes bounded invalid JSON to only exact owned engine config using existing transaction, runs exact engine check; require nonzero exit, counted stdout/stderr, no run/spawn and normal closure. Restore original bytes/hash only after actual wait/FD proof. | Exact rendered config passes check under later engine grant. A simulated nonzero check is model evidence only; missing actual check, exit0 on bad config or changed unrelated file fails. |
| C22 occupied-port | S holds owned CLOEXEC TCP listener on exact socks port before E release; record sockaddr/birth/FD identity. E check may pass, but run must fail/readiness never occurs. Close blocker only after E closure, then both ports bindable. | Without blocker actual readiness succeeds. Blocker wrong port, mere log/error text or connected old nonce cannot satisfy test. Never SO_REUSEPORT/share listener. |
| C29 early-guardian/early-engine | Use existing control-helper in G/E position with fixed action-selected immediate exit, not vendor E. G position: S holds direct group leader, sees non-reaping terminal before registration. E position: helper G holds/reaps its direct E surrogate and reports terminal before readiness. Record hold-before-signal/drain-before-wait/actual exit. | Normal surrogate waits until explicit stop; premature reap or PGID reuse, registration fabricated after exit, or absence substituted for wait fails. This is topology/fault qualification, not18-engine evidence. |
| C30 birth-mismatch/unrelated | Closed KernelAPI adapter substitutes one seconds/micros in observed birth or supplied owned decoy PID immediately before HeldChild.signal. Record expected/observed Birth and target; require identity rejection and zero signal calls to mutated/unrelated target. Underlying real owned child is still reclaimed via unmodified retained owner. | Matching held birth receives expected signal; no arbitrary foreign PID, kill0, inferred ownership or reaped-child signal. Do not run successful setsid/group escape to manufacture mismatch. |
| C31 signal/wait/drain | Existing per-call adapters throw once before underlying first TERM, first non-reaping terminal/reap operation, or first output read, respectively, retaining exact call/errno/stage. Unmodified trusted cleanup must still attempt bounded direct TERM/KILL/drain/wait and retain primary+cleanup causes. | Nonfault path closes; injected fault remains scenario evidence even if cleanup succeeds. Repeated EINTR allowed only within original end. ECHILD/EPERM/close failure/late cleanup/unreaped handle => reap_unproved, never PASS. No monkeypatch of ownership assertions or signal-to-foreign-process. |
| C32 source/report/manifest | Exercise actual bounded admission/encoder/inventory functions with one owned inert source byte over its exact named ceiling, a65537B encoded report, or129 bounded entries (pre-filesystem injected inventory). Record cap/observed count+hash/overflow and no compile/engine launch/successful publication. No filesystem129-entry growth or dropped evidence. | Exact cap accepted by same boundary; bool count, negative, hash mismatch, size+1 refuses. Bounded refusal<=64KiB retains digest/count and cause; not a successful effects report. |

For C09 and C29 early-engine (index61), extend existing normal owner proof only with `controlChild` in
integrated schema2, containing
exact keys `birth wait drain writers resources`; shapes equal NormalEngine. Its Birth.parent is the held helper/G
PID, same UID/group/session, actual wait.pid matches, full EOF and writer/resource closure required. One child
maximum, no grandchildren. S's existing one-helper/three-children shape remains; it validates the nested proof
before helper/G release. No simulated nested proof may authorize live ownership. C12 successful fork fails;
it must still directly reap its bounded child before reporting failure rather than bypass normal closure.

For refused admission recipes C13/14/16/32, B owns the refusal record before S/E spawn; do not manufacture
NormalOwnerEnvelope with missing S. CaseRecord schema2 includes typed `controlEvidence` and effects;
B's own no-spawn+IO closure is checked directly. Other controls use normal hook. None may be skipped merely
because it needs a different owner topology. Expected refusal is distinct from unproved reclamation.

## SOURCE amendment6: C20 generation-one boundary frame

For integrated schema2 canonical index44/name=stale-ready-ignored/action=stale-ready/engine=true only,
active generation is1 under the unchanged fixed schedule. S uses existing Status encoding to construct one
same-run/state=ready frame with generation3; all other fields satisfy the retained Status schema/512B limit.
Generation0 is invalid and no earlier S/frame exists: generation3 is a deliberately mismatched valid generation,
not an assertion of earlier traffic. No cross-epoch/channel state, extra S/G role or fixture topology option.
Pass actual encoded bytes through the same production run/generation validation seam before any registration/
readiness/state mutation; require identity refusal. Catch only this expected boundary refusal and continue the
actual current-G protocol; any other failure retains normal cleanup/error handling. Neither constructed frame
nor a same-generation positive admission control can set actual readiness or supply E ownership evidence.
Use existing controlEvidence kind=boundary-injection, inputHash and observed.sha256 equal SHA256 of exact
constructed bytes, observed.bytes their lowerhex, observed.stage=generation-refused; unused fields null per
existing rules. Python independently checks these bytes/hash, same active run, fixed injected generation3 and
refusal stage, alongside actual current-generation Status/E birth, fresh HTTP nonce, CURRENT effects and full
normal terminal/EOF/drain/direct waits/resources/restoration. No stale-frame hash/PASS flag substitutes.
Required negatives: injected active generation1, generation0/4, foreign run, altered bytes/hash, missing refusal,
old nonce/no actual current status/birth/socket proof and skipped closure refuse; valid generation3 mismatch is
rejected by the same seam while actual fresh generation1 flow succeeds. V1 semantics and all other cases,
nonce reservations/schedule/caps/grants remain unchanged; SOURCE fixtures do not qualify actual wire traffic.

## SOURCE amendment5: C29 early-guardian single-helper group leader

Only integrated schema2 canonical index60, name=early-guardian-exit-held/action=early-guardian/engine=false,
uses exactly one direct child role helper with Birth.parent=S.pid, UID=S.uid, group=helper.pid and session=S.pid.
Use existing spawnAbsolute group=true process-group creation; no setsid/session escape or role/channel change.
S registers/retains the actual helper Birth and direct owner before release, then observes its actual non-reaping
terminal before any surrogate G protocol/E registration. The table's "before registration" never permits missing
S ownership registration. No E/G/H/echo child is added; controlChild, engine, registeredEngine and normal G
terminal are null. Existing terminal/hold, output EOF/drain, actual direct wait and resource/reclaim proof remain
mandatory; observed exit/hold stage is retained in existing held-topology controlEvidence, never inferred absence.
NormalDirect/NormalOwnerCollector/NormalOwnerEnvelope receive the actual admitted NativeFixtureInput where
needed and derive this exception solely from schema2 schedule plus exact canonical index/name/action/engine.
Python normal owner validation derives the same rule from its independently checked ctx/cases/envelope linkage;
no caller group/cardinality option or candidate Birth claims select topology. All other schema2 cases keep
existing group rules (including C15); v1 helpers remain in S's group. C09/index61 nested-child rules are unchanged.
Required injected positives: index60 leader with S parent/session closes through held terminal/drain/wait; v1
and other-case helper in S group remain valid. Negatives: index60 helper in S/foreign group, changed parent/
session/UID, extra child/controlChild/E registration, missing hold/terminal/EOF/wait/resource proof, mismatched
index/name/action/schema, leader helper at index61/other case or v1, and post-reap signal/PGID reuse all refuse.
SOURCE acceptance establishes this fixed topology only; actual spawn/group/import/reclamation qualification
remains unobserved. No cap/readscope/runtime/import/SDK/network authority is added.

## SOURCE amendment3: C15 owner shape and socket-calibration disposition

Only integrated schema2 invalid-control/stale-generation (canonical indices34/35) use this fixed nonengine
shape: S directly holds exactly G and H, no helper/echo/E. Existing guardian and host-shim roles are reused.
G is a separate unreaped group leader; H remains in S's group/session. NormalOwnerCollector and Python
normal envelope validation derive this exception from the frozen case index/action plus schema2; no caller-
selected cardinality/topology. Schema1 retains its original one-helper nonengine behavior. Other schema2
nonengine shapes retain their existing definitions except index60 amendment5; C09/index61 controlChild does
not substitute for C15.

S constructs the existing actual H->G control pipe, S->G lease, G->S status/normal-terminal, S->H trigger
and owned stdout/stderr drain channels. G's unused E-output channels remain enumerated owned pipes so
it closes its unused E-output writers before terminal emission and proves zero bytes/EOF; no E release/
registration/spawn is allowed.
S's valid start trigger selects the frozen H action: invalid-control sends the fixed duplicate-v frame using
active run/generation; stale-generation sends the otherwise exact frame with generation+1. H writes it on
its actual sole-writer H->G descriptor, then exits/closes. No raw frame comes from fixture/env/extra argv.
G reads that pipe and uses existing Control.parse before any engine operation. It hashes actual received
bytes before parse; integrated normal-terminal v2 adds exact `controlInputHash` (64lowerhex for C15,
explicit null otherwise), error=invalid_fixture, engine=null and zero output. This extends the existing typed
normal-terminal frame via existing normalData<=8192B only; ordinary v1 Status512B/exact keys remain unchanged; schema2 has only the bounded amendment7 exception.
No new IPC channel/state/op. S compares received hash with its frozen expected recipe;
its CaseRecord.controlEvidence.inputHash is this received hash, not a locally constructed substitute.

S admits the actual G terminal for its registered Birth, consumes terminal/status EOF and all output EOF,
then releases/reaps held G and H only through existing DirectOwner/NormalDirect wait/drain/resource proof.
Required children exactly {G,H}; G group=G.pid, H group=S.pid, both session=S.pid; actual wait PID/status,
normal resource/FD closure and both reusable ports remain mandatory. registeredEngine and engine proof are
null; G terminal error invalid_fixture is expected refusal evidence, not a cleanup waiver. Outer passed
scenario is permitted only with this exact expected parse fault and actual complete closure. Missing terminal,
wrong input hash/error, copied G/H Birth, premature wait, unexpected descendant/E, late FD close or missing
EOF fails/reap_unproved. Unchanged valid-control SOURCE positive may reach the next parser state, but a
C15 qualification case cannot succeed through a direct helper parse or synthetic terminal.

The CURRENT baseline clarification below is the second and final feasibility correction: direct owned-socket
layout calibration plus independent registered E/G/echo endpoint correlation. It does not demand impossible
direct vendor E FD access and does not relax any snapshot/endpoint/denial/identity or target qualification gate.
No new role/framework/research/readscope/cap or runtime/SDK/network/extraction grant is added.

## Exact effects/CURRENT interface and scope

Add `EffectSnapshotAPI.snapshot(birth,until) throws -> CurrentSample` in Guardian.swift with injected default
`Darwin` adapter; use only retained direct imported proc_fdinfo/socket_fdinfo symbols and predicates from sandbox
contract. No ABI offset, fallback syscall, permission expansion, dynamic buffer growth or tool research.
`CurrentSample` exact keys: `at_ms,birth,fds,sockets`; fd array records exact `fd,type`; socket array records
`fd,generation,family,type,protocol,kind,state,vflag,localRaw,remoteRaw,class`. Int fields must be exact integers,
raw endpoint byte strings lowercase hex from imported address/port members; class is one of
`owned-listener|socks-inbound|echo-outbound|echo-inbound|other`. Canonical sort by fd; unique fd/socket;
all sockets must correspond to an fd of imported socket type. Bounds64fd/64socket, birth before+after same.
Two complete equal snapshots>=10ms apart (except at_ms), within case end, are required. No snapshot omission,
short/count65, duplicate fd, unknown type/kind/family/state, changed generation/birth, errno or race can PASS.

SOURCE amendment1 (closed non-socket FD disposition): the only admitted imported FD type symbols are
`PROX_FDTYPE_SOCKET`, `PROX_FDTYPE_PIPE`, `PROX_FDTYPE_VNODE`; use direct Darwin imports, no numeric
values, ABI aliases or header lookup. PIPE/VNODE symbol availability is a target compiler qualification
requirement, not an asserted retained-header fact. Missing import/unsupported result fails closed.
For non-sockets, acceptance is also conditional on the exact role/destination FD in the immutable trusted
spawn/file-action manifest: PIPE only for named stdio output/error or enumerated control/lease/status/ack/
output channels actually passed to that role; VNODE only for stdin fd0 explicitly opened from exact /dev/null.
No blanket PIPE/VNODE acceptance, additional inherited FD, arbitrary role manifest or candidate-supplied
allowlist. Build/S records source descriptor acquisition, dup2 destination and source close using existing owned
resources; those records must link the same held role Birth and actual spawn mapping before snapshot.
If a role does not receive that destination, its presence fails even with an admitted type; a socket in a
pipe/vnode destination fails. Missing required mapped FD also fails. An intentionally closed mapped FD is
permitted only when its actual successful close is recorded before the sample; no disappearance inference.
Runtime-opened vnode/other non-socket FDs not in this finite manifest are unproved and block qualification,
including otherwise legitimate engine library/work files. No new vnode_info/path API is required or assumed.
All other imported type results are unknown and refuse; UNIX socket/unknown family/kind still fails socket
rules. This adds no file-read or pipe-history claim: FD/type is CURRENT, while the manifest proves trusted
capability delivery and closure. Preserve the full sampled entries in effects; never filter non-sockets out.
Injected SOURCE tests use distinct symbolic labels mapped by the adapter (not guessed Darwin numbers):
expected pipe/vnode pass; unregistered pipe, vnode on fd1, socket in control fd, unknown type, missing source
mapping/close/birth, unexpected fd0, and changed type between snapshots refuse. Target positive controls
must later confirm actual imported labels and mapping/closure behavior before engine qualification.

SOURCE amendment4 (raw CURRENT symbol binding; same retained prepare/receipt seam): v2 publication adds
exactly `currentSymbols` with these exact namespace/key sets and direct imported-symbol derivations:
`fdType:{socket:PROX_FDTYPE_SOCKET,pipe:PROX_FDTYPE_PIPE,vnode:PROX_FDTYPE_VNODE}`;
`family:{inet:AF_INET}`; `type:{stream:SOCK_STREAM}`; `protocol:{tcp:IPPROTO_TCP}`;
`kind:{tcp:SOCKINFO_TCP}`; `state:{listen:TSI_S_LISTEN,established:TSI_S_ESTABLISHED}`;
`vflag:{ipv4:INI_IPV4}`. Wire values are Int(symbol), exact uint32-range integers, never symbol strings.
Only fdType/state have multiple keys: values must be pairwise distinct within each namespace; equality across
namespaces is permitted. ipv4 must be nonzero and one-bit. No missing/extra/duplicate namespace/key is allowed.
Native nativePublicationManifest derives this fixed object after successful bootstrap/close proof; no optional
candidate map, numeric literal, SDK read or inference from observed FDs. Canonical JSON sorts all object keys.
Missing import/conversion/shape/predicate failure refuses; symbol availability is unqualified. V1/ToolEvidence
are unchanged; no CurrentSample/effects/CaseRecord/PackageRecord field authorizes a map. Native CURRENT
checks its own direct imported constants and trusted role/file-action manifest, independently of parsed maps.
B parses currentSymbols only from actual held renderer-consumed canonical raw v2 manifests, after complete
manifest/nominal wait/EOF/FD-close proof and before any publication/writer.arm/S/E. Retain immutable canonical
symbol-object bytes with first/current raw bytes/hash/nominal receipt, alongside existing tool pins. Scope the
baseline to this controller's pinned compiled Guardian identity/hash and exact canonical ToolEvidence bytes;
never a global sandbox-exec/SDK ABI assumption or reusable cross-target registry. Every later renderer must
match both first tool and first symbols exactly before publication. admit_tool retains its candidate ToolEvidence
argument/return shape but also reparses/rehashes actual first/current manifests, checks symbol pins and nominal
receipts with existing proof checks; it cannot establish/update a baseline from candidate claims. Copied
objects/raw bytes/receipts cannot replace held observation authority.
Add optional trailing `publication_controller=None` to guardian_record; schema1 calls/validation remain unchanged.
Schema2 requires the existing nominal GuardianPublicationController from the same runner/package, calls its
admit_tool on the record's tool, then decodes the validated immutable B symbols for raw integer classification.
Reject non-exact integers and out-of-namespace values: fd.type uses fdType with socket records iff socket and
pipe/vnode manifest/close rules above; socket family/type/protocol/kind/vflag must equal inet/stream/tcp/tcp/ipv4
respectively. Socket state is raw tcpsi_state: owned-listener requires listen, the three held connection classes
require established; `other` cannot PASS. No silent semantic labels, accepted SOCKINFO_IN/IPv6/UDP alternative,
bitmask superset or broad TCP-state range. Native enforces the same predicates using its own imported symbols.
Candidate/sample/package map or internally consistent relabeling cannot change B classification. Generation,
FD number and timestamp remain retained typed/range/identity checks, not ABI symbols. No new role/command/
receipt/framework. C26 uses this same B controller authority after its unchanged preloss/absence/wait gates.
Required integrated publication/controls negatives: missing/extra/duplicate namespace/key; bool/string/float/null;
out-of-uint32 value; within-namespace collision; zero/multi-bit ipv4; first/current symbol drift with unchanged
tool and inverse tool drift; copied/foreign/early receipt or copied raw object; mutated retained canonical symbol
bytes; package/sample map injection; unknown fd/socket integer; socket-record/fd.type mismatch; swapped
pipe/vnode/socket or listener/connection state; internally consistent candidate relabeling; IPv6/UDP/IN kind or
vflag superset. Fail symbol/receipt admission before publication/arm/S/E. Stable tool+symbols across distinct
held renderer epochs passes this binding gate; cross-namespace collisions are valid; v1 stays byte/schema
compatible. SOURCE fixtures use distinct synthetic labels within namespaces and alternate maps to prove B
uses receipt-bound symbols, never guessed Darwin numbers. This establishes symbol-derived wire binding and
independent candidate validation only; target compiler imports/raw kernel/layout/closure/endpoint and actual
controls qualification remain unobserved. No total cap, readscope or runtime/import/SDK/network grant changes.

Owned socket baseline is a same-suite layout calibration in trusted B/S-owned TCP sockets. B/S directly
calls getsockname/getpeername only on its own live listener/accepted/outbound descriptors and compares those
sockaddr facts with imported proc socket fields for those same owned descriptors. This qualifies raw address/
port/state encoding, not access to vendor E descriptors or E behavior. B/S/G cannot call direct FD APIs on
vendor E FDs after exec: no FD transfer, remote getpeername fiction, new API, byte offsets or guessed endian/
TCP constants. Actual E CURRENT evidence is solely imported proc_fdinfo/socket_fdinfo under held Birth; amendment8
labels pre-release launcher observations separately and never attributes them to vendor readiness.
Calibration mismatch/import/zero-size/error fails target qualification; no empty-inventory fallback. SOURCE
injected layouts prove parser decisions only. No target calibration has run under this SOURCE binding.

At actual sample time independently correlate exact endpoints: E socks listener local equals active configured
socks endpoint; E SOCKS inbound remote/local equals the reverse endpoints of the held G readiness client;
E echo outbound remote/local equals the reverse endpoints of the held echo accepted connection. G owns its
client FD and echo owns its accepted FD, so their direct local/peer facts may be collected within those roles,
but never attributed to E. Their existing proc snapshots must match those facts and the same-suite calibrated
encoding, registered Birth and stable socket generation. All3 correlated pairs stay open for both>=10ms
samples and fresh HTTP nonce; missing peer, reversed/wrong port/address, other socket or changed generation
refuses. Use existing effects/current/status/terminal records, no new channel/op or descriptor passing. Claim
scope is calibrated CURRENT correlation at those samples; no atomic/all-history/attempt or direct E FD claim.

Change socksReady to retain the connection after fresh nonce response until S/G completes the two snapshots;
echo retains its corresponding accepted connection through the same bounded readiness/observation barrier.
Use existing control/status pipes: G publishes the existing ready Status only after fresh nonce response,
retains its readiness FD while S takes both samples, then S sends existing stop through H after sampling.
Echo retains the accepted connection until peer EOF or its existing S lease EOF; no new op/state; only amendment7
adds the fixed schema2 Status/effects keys.
Never close readiness connection immediately after response or grant new sockets to H.
At a successful-readiness sample point (excluding amendment8 no-readiness recipes): E has only exact socks
listener, current SOCKS inbound peer and echo outbound; echo has only
exact echo listener/inbound; G only current readiness connections; H no sockets. No DNS/upstream/UDP/IPv6,
other listeners or endpoints. E/group identity and descendant observations must agree with registered manifest.
Observe close/rebind after terminal proof; both ports reusable cannot stand in for captured listener evidence.
For supervisor-death, S emits exactly one bounded canonical preloss stdout packet before B is permitted to
force S death: keys `v,kind,run,generation,caseIndex,fixtureHash,contextHash,engineConfigHash,effects`,
v2/kind=c26-effects, bound to registered births and current epoch. GuardianCaptureHook consumes it only
after its existing complete terminal/absence/EOF/actual wait receipt, then B publishes final schema2 case;
missing/duplicate/late/foreign packet or changed hashes fail. S stdout packet does not replace G terminal,
B absence or any C26 gate, and preloss observations are explicitly scoped before S death.

CaseRecord schema2 adds exact `effects` keys `scope,profiles,current,files,fdCloses,denials,fdManifest` and
`controlEvidence` (null when no injected control). scope is constant `CURRENT-plus-owned-denial-controls`.
Profiles maps exact used role to existing immutable profile hash/read exceptions/write roots/exec list;
current maps observed role to two CurrentSamples. files uses existing exact before/after inventories, including
decoy and owned work mutations; fdCloses reuses NormalClose raw results; denials lists exact existing probe
name,target,rc,errno,sentinelBytes (<=1),beforeHash,afterHash. Absent fields are explicit null only where the
recipe lacks that target. Each effects list/map has existing64/128 limits and no extra keys. `controlEvidence`
keys are exactly `action,kind,stage,inputHash,expected,observed,subject,child`, with kind
`owned-mutation|boundary-injection|injected-api|held-topology|inherited-child`; expected/observed have exact nullable keys `rc,errno,count,sha256,birth,identity,argvHash,envHash,stage,bytes,at_ms`:
integers are exact within existing syscall/count/time bounds; hashes64lowerhex; Birth/FileIdentity use retained
exact shapes; stage ASCII<=64B; bytes lowerhex<=512B. Each object<=4096B, relevant fields required by table,
all other fields null, unknown keys refused. subject is Birth or null;
child is the exact controlChild proof or null. Hash pins actual bounded injected bytes/input, not a PASS flag.

SOURCE amendment7 (actual launch-FD provenance, including C26): schema2 effects adds mandatory fdManifest,
not a candidate allowlist. Exact role keys derive solely from admitted case/schema/table, with this precedence:
B-unexposed={}, index45 cancel-before={G,H,echo}, C15 indices34/35={G,H}, remaining engine={G,H,E,echo},
other S controls={helper}. Amendment8 fixes the no-readiness stages; no caller selects roles/destinations.
Each role entry has exact keys `birth,launch,nullClose,closed,registeredRaw`; bound4096B/entry,16384B/map,
within unchanged effects/report/preloss packet caps. Birth uses retained exact shape and matches registered
held identity/parent/group/session/UID for that role; no PID-only association or inferred file capability.
launch is <=12 ordered exact six-integer tuples `[originFD,dupFD,destinationFD,importedType,closeRC,closeErrno]`,
strict ascending destination, unique dupFD/destination; all FD integers0..4096, dupFD distinct from origin and
all destinations, importedType exact uint32, closeRC=closeErrno=0 from actual dupFD closure. Expected destinations
are fixed: G0..10 (C26 adds11), H0..4, echo0..3, E/helper0..2; only fd0 is imported vnode, all others pipe under
amendments1/4. Record actual source acquisition/fstat, file-action adddup2 success, and owned clone close; never
synthesize tuples from destination numbers or CURRENT snapshots. nullClose is exact `[actualDevNullFD,rc,errno]`,
rc=errno=0, FD equals fd0's origin, actual /dev/null open/close under retained source policy. E origins for fd1/2
are exactly registered G destinations7/8. closed is <=64 unique NormalClose records, role/Birth-bound actual
successful destination closes BEFORE the samples; never later-close/disappearance inference. At registered E
observation G.closed is exactly7/8, E.closed=[]; H/echo/helper=[] at their retained sample points. C15 uses only
actual pre-sample closures, not an inferred7/8 list. Terminal cleanup closes stay in existing owner/effects proof.
G alone owns E spawn resources. Explicit schema2 Status v2 exact keys are the existing `v,run,generation,state,
error,birth,reapOwner,bytes,drained,exit` plus `launch,nullClose,closed`; nullable fields encode explicit null.
Only the actual starting Status with newly registered held E Birth has the three added fields nonnull: launch
is E's three actual tuples, nullClose its actual /dev/null close, closed exactly compact `[7,rc,errno],[8,rc,errno]`
from G's successful actual source-writer closes before this send. Other v2 Status frames have these three null;
v1 encoding/schema is unchanged. No new channel/op/role/receipt or general IPC framework. This is an explicit
bounded wire exception, not previously available evidence: max-width fixed starting frame is <=483B including
LF (32hex run, retained Birth bounds, count<=65536, uint32 types,FD<=4096,exit=null,reapOwner=G); actual encoder
still enforces512B/canonical ASCII. No extra strings, negative/coerced integers, variable tuple keys or chunking.
S receives that actual canonical frame on the held G sole-writer existing status pipe, validates E/G held Birth,
fixed mappings/type symbols/acquisition/close facts BEFORE registration ACK/SIGCONT, and retains raw bytes/hash.
E.registeredRaw is this exact raw frame's lowerhex<=1024 characters; every other role registeredRaw=null.
S obtains G/H/echo/helper launch/nullClose from its actual owned spawn resources. For E-registered cases G.closed
must equal the conversion of actual raw.closed; E launch/nullClose equal raw.launch/nullClose, never S-created
substitutes. G/E Birth and all role manifests are immutable across both samples; no update after release.
For C26, S puts these same actual records in existing preloss effects; B only uses the actual nominal receipt-
bound captured packet after unchanged registration/terminal/native+B absence/EOF/wait gates. B revalidates the
same publication controller/tool/currentSymbols, independently parses canonical registeredRaw<=512B, checks
same run/gen/state=starting/E Birth and maps G/E to the nominal C26 registered births (preserving birth status
observation scope), and enforces the fixed destinations/symbols/close conversions. Copied/foreign receipt/raw
object or candidate map cannot establish authority. Normal cases additionally retain existing owner resource/
registeredBirth links; no fabricated NormalOwnerEnvelope for C26. This proves trusted capability delivery/close
records and CURRENT classification, not complete kernel FD history or target qualification.
Required negatives: missing/extra role/key/tuple, wrong order/destination/type/source, absent actual acquisition/
adddup2/dup/null/writer close, close error, missing/mutated/foreign/late raw frame, hash/Birth/run/gen drift,
registration ACK/release before proof, role-close substitution or post-sample close all refuse; actual unchanged
bound proofs pass only this SOURCE gate. Status512, source/report/aggregate caps and zero grants are unchanged.

SOURCE amendment8 (fixed no-readiness observations; same table and existing control/ACK seams): role rules
must not fabricate E or successful readiness. Exact B-unexposed set is indices28..33,36..37,67..69 plus47
bad-config; its fdManifest/current={} and existing no-S/no-E IO/refusal/restoration proof remains mandatory.
Only schema2 canonical index45/name=cancel-before-spawn/action=cancel-before/engine=true has S's three
children G/H/echo with no E. S captures two complete stable idle/pre-cancel samples >=10ms apart from actual
held G/H/echo BEFORE sending its existing cancel frame through H, within original deadline. fdManifest/current
are exactly {G,H,echo}; each actual launch/nullClose is S-owned and each closed=[], registeredRaw=null.
G/H have no sockets; echo has at most its exact owned echo listener, no inbound connection. No G readiness
connection, E Birth/role/manifest, E registration Status, three correlated pairs or HTTP nonce response may be
invented. Require engineSpawns=0 and normal terminal.engine/registeredEngine/engine=null, followed by actual
G cancel terminal, channel EOF, drains, direct waits, resource closure and restoration. Engine flag remains true
for the retained matrix/schedule, not evidence of spawn. Admission/validation derives this only from canonical
schema/index/name/action and independent context linkage, never candidate-role omission or topology option.
Table/seam sweep also freezes indices46 cancel-ready and48 occupied as E-registered/no-readiness recipes.
Use their existing starting-E registration->ACK seam: after actual launch/close proof, before ACK/SIGCONT,
S captures two stable held-launch G/H/E/echo samples >=10ms apart within original ACK deadline. CURRENT here
is explicitly pre-release launcher state, not vendor E behavior/readiness. G/H/E have no sockets; echo has only
its possible exact owned echo listener, no inbound; full raw FD/type/manifest/Birth checks remain. E launch/raw
and G.closed7/8 provenance remain amendment7; H/echo/E.closed=[]. Then release through unchanged ACK,
perform actual cancel-during-readiness or owned occupied-port run/refusal, and require no ready/nonce success,
actual expected terminal/exit plus all original EOF/drain/direct wait/resource/reclaim/port restoration gates.
Occupied S blocker remains separately owned until E closure and does not become an E/G listener claim.
The successful-readiness three-pair/fresh-HTTP gate applies to other E-registered recipes; it cannot be used to
turn these negative recipes into fabricated ready success or to remove any actual target engine/control gate.
Required negatives: E/registration/raw present at45, omitted E at other E-registered cases, missing G/H/echo,
post-cancel/post-release or mismatched sample stage, stale Birth/FD/type, false ready/old nonce, close inference,
missing actual cancel/occupied outcome or any closure all refuse. The70-case/32-row scan found no other
engine=true/no-E S topology:47 is explicitly B-unexposed; C15/C09/C29 exceptions remain as already frozen.
V1, matrix/hash, role count, reservations/order, caps and zero grants are unchanged; no new channel/framework.

Python guardian_record enforces action-specific payload, same run/gen/context/fixture, profile hash, raw sample
limits/equality/class allowlist, amendment4 B-authoritative raw CURRENT symbol mapping and all cleanup facts. Synthetic source/model reports retain
runtimeEligible=false. schema1 result compatibility remains; schema2 is mandatory for integrated collection.
Do not report actual API failure as implemented gap deletion. Package schema2 separates `gaps` (unimplemented
SOURCE recipes) from `qualificationGaps` (imports/grammar/signature/kernel/effects/target clocks/actual controls
not observed). Source gaps are cleared only when each recipe is implemented with negative controls and reviewed;
qualificationGaps are still required until actual target evidence. `externalEffects=trusted-vendor-not-denied`.
CURRENT is not history or atomic observation; no claim of no historical DNS/upstream attempts. Mandatory numeric/
resolver denial probes, no-sentinel-delivery and owned FD/file manifests complement it. There is no portable
complete file-read history inventory; read exceptions are policy scope plus exact probes, not invented tracing.
Domain/UDP/DNS baselines use owned loopback sentinel payloads and retained getaddrinfo(localhost) semantics;
resolver failure without qualifying raw error and sentinel facts cannot count as a sandbox denial.

## Final wiring, grants and honest completion

Keep GUARDIAN_PAIR and the public producer-blocked gate. Within its existing deferred body, construction order
is source/tool identity->one compiler controller/compile/closed inventory handoff->writer(schema2)/runner->first
fixture prepare->renderer read/close->56 immutable profiles+per-epoch engine slot->52controls/restore->control report->STOP without
independent exact engine grant. Do not fabricate controls_passed into a copied source binding to grant extraction.
A later reviewed runtime binding may select closed `controls|engine` stage under the same existing pair;
engine stage must require separately accepted control receipt bound to exact source/tool/profile/target hashes,
all52 names and cleanup, plus exact archive/extraction grant. Source binding matches neither runtime stage.
If accepted control receipt or future runtime field is undefined, code fails producer-blocked; implementation
must not invent an authorized binding or pre-pin unknown tool facts. No new runtime binding/workflow file.

Engine stage then uses the same74 schedule's complete retained control prefix, exact extraction/version/check,
18 engine cases, restart3-generation closure, normal and C26, final owned cleanup; new root requires fresh
package-derived nonces and re-established immutable profiles/identity, never importing another root's ledger.
The control prefix may be reconstructed only by rerunning its actual52 controls under the separately reviewed
engine-stage grant; a receipt is eligibility, not evidence that this new root already ran those controls.
C13/14/16/32 B refusals and bad-config still occupy their exact nonce reservations; publication/config restoration must precede
any next row. Root cleanup compares exact inventories; no adopting arbitrary compiler/profile/work additions.
Unplanned mutable work effects fail; accepted recipe-generated files must be explicitly registered and removed.
Final summary is70 case outcomes/32rows, engine18 only after engine grant, plus generation-specific74 epoch
proofs. No claim of210 executions; reservations and unused nonces are distinct. Full70 may span separately
authorized stages; no control-only52 report can be called aggregate70 or platform acceptance.

Model acceptance uses actual existing Python controller/capture/writer/normal/C26 functions with the shared
inert dictionary/process fixtures, never monkeypatches require, publish, owner admission or receipt constructors.
The public driver still returns producer-blocked; deferred final body receives SOURCE/AST wiring review,
not an executed-driver claim. Full model chain closes its74 schedule under inert mocks; actual target driver,
compiler descendants, real filesystem, kernel isolation/reclaim and APIs remain separately unqualified.

## Validation and finite escalation

SOURCE now: verify branch/base/input hashes/readonly pins, JSON binding syntax, Python ast.parse of both Python
files without imports, exact70/18/32 table/hash, caps, snapshot hashes and `git diff --check`. Swift is source
review only; do not run swift, xcrun, SDK lookup, clang, sandbox-exec or candidate CLI. Static checks are not tests.

Future local command (NOT AUTHORIZED HERE), cwd native-lab/Tests:
`PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest test_build.GuardianBuildTests.test_publication_production_order test_build.GuardianBuildTests.test_integrated_shared_clock_chain test_build.GuardianBuildTests.test_integrated_schedule_v2 test_build.GuardianBuildTests.test_integrated_controls_effects test_build.GuardianBuildTests.test_integrated_final_wiring`
All five methods must exist; new names are frozen. Shared-clock chain includes success and five publication
variants through normal/C26 restore, deadline/receipt/IO negatives; schedule_v2 covers all74, v1 regression,
all210 uniqueness and wrong-prefix/downgrade/failed-reservation blocks; controls_effects covers each listed
recipe and CURRENT positive/negative samples; final_wiring checks gates/controls-first ordering and source
binding producer-blocked. No skips/unrun/expectedFailure; result/model-only, no kernel/engine/Swift claim.
Tests use the existing inert subprocess/Mock/patch harness and bounded recorder, not another framework.

Affected regression command list is in binding: publication8 plus contexts/fixture/normal/C26/inventory/report/
extraction-gate methods whose semantics are changed. Original21/full24/pure39 identities/checks remain;
unchanged prior seven PASS may be retained only for unchanged inputs/reached paths. Do not rerun unrelated
suites by default. New Swift injected checks extend existing functions, SOURCE-reviewed now, compiled/executed
only by a future separately authorized target aggregate; no personal SDK proof substitutes.

Review acceptance requires every recipe implemented, strict typed effects, full model flow plan, exact diff/pins/
caps and explicit qualification blockers. After separate local acceptance, freeze one exact aggregate proposal
then return to actual engine/GUI comparison, organization signing/notarization, NE material/system consent/VPN,
A/B disposition/final ADR and complete G0–G6. These final gates are unchanged and not closed by this document.
Undefined safety/interface, new source dependency, cap excess or same local failure after two directed repairs:
preserve snapshot/diff/trace and return<=10line blocker. No further standalone publication retry or research loop.
