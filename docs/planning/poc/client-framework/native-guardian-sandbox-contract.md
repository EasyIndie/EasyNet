# Native Guardian / sandbox complete source package

Date: 2026-10-11. ID: `NATIVE-GUARDIAN-SANDBOX-1`. Branch: `codex/feature/self-hosted-byos-byoc`.
Disposition: **source-input frozen; ready I candidate implementation, no runtime qualification/grant**.
This succeeds only the guardian/Q-B source-input gap in [admission](native-engine-admission-contract.md).
The [binding](../../task-bindings/native-guardian-sandbox-source.json) freezes paths/caps under this SOURCE/INPUT disposition.
No local import/test/SDK/compiler/vendor/sandbox/network experiment, extraction, workflow activation, commit or push is granted.

## Evidence and finite retrieval closure

Preserve hosted15.7.9/24G830/arm64/image20260907.0337.1, Xcode16.4/16F6, Swift6.1.2, SDK15.5, unsigned build and pure39 PASS from [input review](../../task-results/G0/native-input-validation-review.md).
All old grants remain0; disabled workflow remains pinned. GUI/engine/guardian/Q-B/NE/signing are unqualified.
The accepted [archive](../../task-results/G0/native-engine-archive-manifest.json) has exactly3 members; engine83818578B SHA`d652879eed7e38b866fa980bc2e119dcdb13968fe5e6583670293a258686d0e7`; no extraction/runtime occurred.
Initial official queries2/2 and raw bodies4/4 (all URLError) remain consumed; personal public headers2/2 remain counted.
Same-package repair additionally approved five exact personal SDK27 headers, each≤128KiB/aggregate≤512KiB:
libproc.h7575B, sys/proc_info.h31262B, Security SecRequirement.h5719B/SecStaticCode.h10344B/SecCode.h29335B, total84235B.
One separately approved exact Apple OSS [libproc.c](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.c)
body28996B SHA`5c8a771427e04c5e1d55c4cdf5a077f3b52c5be4a091683b970084bfdda76df2` was fetched once via approved transport.
Cumulative network:2queries,4failed initial bodies+1successful additional body; no alternate/ref/retry/kernel chase.
Ledger `/tmp/easynet-native-guardian-source-owned/ledger.json` SHA`767b000e14c8a11fc444187d2088e1853c4f1104b125e385afdb63ee69e99a1e`
retains exact full SDK paths/bytes/SHA and source request. SDK root is personal `/Applications/Xcode-27.0.0.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk`.
All seven SDK declarations are personal27, **not target15.5 availability/ABI/kernel qualification**; failed budgets were not reset.

## Fixed safety topology and API predicates

One compiled `Guardian.swift` executable has immutable supervisor, guardian, host-shim, echo and control-helper roles.
Only the trusted build launcher selects roles; no role/executable/profile/argv/path comes from fixture text.
Supervisor S is the independent, directly held child of build.capture; S directly spawns Guardian G as a new group leader. G survives host-shim H EOF/crash: G is never H's child and owns engine E spawn, readiness, signals, drain and wait.
S directly owns H and echo; G directly owns E. H has the sole H→G control writer, G the sole reader; no S duplicate writer. S allocates E output pipes before G spawn, reserves inactive read duplicates for G-loss drain; G alone normally drains.
S→G lease is separate: S death/lease EOF causes G teardown; H death/EOF also causes G teardown without S assistance.
G and E share G's group. S holds G waitable until all owned work is absent, preventing leader PID/PGID reuse. G holds E waitable through signaling/drain; SIGCHLD remains default, no SIG_IGN/SA_NOCLDWAIT, no early poll/reap. S crash and G loss are separate controls; simultaneous loss of both surviving owners is outside this bounded topology.
No recursive supervisor, daemon, background engine, arbitrary child, management agent or automatic restart is permitted.
Candidates: absolute `posix_spawn`, attr SETPGROUP+pgroup0 for G, inherited G pgroup for E, SETSIGMASK/SETSIGDEF, START_SUSPENDED for E registration before release; S validates/acks E birth/group, then G sends owned SIGCONT.
file-actions dup2/close/addfchdir_np; CLOEXEC-default plus explicit FD allowlist, never spawnp/shell/PATH lookup.
Source interface: `import Darwin`, `import Security`; direct imported proc_bsdinfo(), PROC_PIDTBSDINFO, proc_pidinfo,
proc_listpgrppids, getpgid/getsid only; no @_silgen_name, re-declared C function, raw guessed struct/offset/bridge header.
libproc.h:L94-96/proc_info.h:L59-82,723-724 define declaration/fields; its header warns these interfaces may change.
Use MemoryLayout<proc_bsdinfo>.size (no guessed fixed size); require size≤Int32.max and return exactly Int32(size).
Call proc_pidinfo(pid,Int32(PROC_PIDTBSDINFO),UInt64(0), &importedInfo,Int32(size)) with errno=0 immediately before call.
Read pbi_pid/ppid/uid/pgid/start_tvsec/start_tvusec/status from the imported struct; validate exact PID/UID/group,
positive birth seconds/usec<1000000 and expected parent before registration; log raw status, never invent SZOMB's number.
Any original birth still present is reap_unproved irrespective of status; require rc0+errnoESRCH plus getpgid=-1/ESRCH
for the absence branch, otherwise fail. libproc.c:L101-109 forwards bytes, converts kernel -1 to0 and retains errno;
**which kernel cases produce ESRCH remains target-conditional**, not inferred here. No source chase is needed to implement refusal.
proc_listpgrppids returns PID count, not bytes (libproc.c:L76-84 divides proc_listpids bytes by sizeof(int)); error may be0
with errno retained (L46-59). Use one zeroed9-slot imported pid_t buffer, buffersize=Int32(9*MemoryLayout<pid_t>.stride),
errno reset; require rc0..8/errno0, reject rc≥9/negative/error, zero/negative/duplicate PID and missing held leader.
Do not use NULL sizing or grow/retry. Cross-check each returned PID's full birth/group and getpgid; two exact equal
inventories≥10ms apart, all members registered. Kernel truncation/race semantics remain conditional; full-buffer result
cannot PASS. Freeze mocks for count-vs-bytes/error0/8/9/duplicates/short/birth-present and actual bounded inventory controls.
If Darwin does not export these names, future target compile fails; return a precise bridge-scope gap, never invent ABI.
Use waitid(P_PID,WEXITED|WNOHANG|WNOWAIT) for non-reaping terminal observation; EINTR retries only within deadline.
G normal teardown signals its held direct E with kill(E,TERM/KILL), verifies birth/group and no descendants;
G never KILLs its own group before E wait/reap. S emergency kill(-heldPGID,TERM/KILL) requires direct waitable G
and exact registered group/birth manifest. Unexpected descendants fail and S reclaims the held group. kill(pid,0) is not ownership. Fresh PID observations alone do not close TOCTOU: the unreaped direct-child relation reserves the numeric identity.
Only after drain/identity/group predicates close may waitpid(directPID,...) reap; ECHILD/EPERM/ambiguous identity fails.
S on G loss: TERM2s/KILL2s to held group, concurrent drain, close owned FDs, waitpid(G), observe every registered E birth absent.
G loss reparents E: S cannot claim waitpid(E) success. Record `reap_owner=guardian|os_orphan|unproved` separately.
Explicit lab safety disposition: normal E requires G's successful waitpid; G-loss permits evidenced kernel OS reap,
not survivor wait. S retains G unreaped while signaling/draining; original E PID+birth must have been registered/acked.
After bounded TERM/KILL, original birth must be absent: either a complete proc_pidinfo result shows a different birth
(PID reuse implies the original PID was released), or proc_pidinfo(errno reset) and getpgid both report ESRCH.
Require two concordant observations≥10ms apart before final G wait; original birth present, EPERM, short/error/unknown or unregistered E fails `reap_unproved`, even when group is absent. Do not signal a reused PID; keep the held group reservation.
Target API/absence semantics and forced G-loss control must validate this predicate; this accepted source tradeoff is not live evidence.
S drains reserved readers only after terminal G observation; G-loss byte accounting is explicitly a lower bound,
never normal output/readiness PASS. All descriptors close and exact root/ports/registered identities must still be reclaimed.
Group/session escape is forbidden: fake fork/double-fork/setsid/setpgid probes must be denied or qualification fails.
Escaped direct helper stays held; any allowed fork helper child remains in its original group and has a1s self-exit guard.
No negative helper deliberately leaves a live unowned descendant; engine is never launched after failed escape controls.

## Exact owned input, control and teardown

Use existing FixtureSpec/config renderer unchanged; generation1..3 and runToken32 lowercase hex are controller-owned.
Control is ASCII NDJSON≤512B/frame,≤16 frames/case, exact keys `{v,run,generation,op}`; v1, op start/cancel/stop.
Reject duplicates/extra keys, invalid integer, stale/foreign run/generation, repeated start; EOF is teardown, not idle success. G→H/S evidence uses exact versioned fields, state idle/starting/ready/stopping/failed and finite error enum:
invalid_fixture/identity/profile/denial/spawn/readiness/overflow/timeout/cancelled/cleanup/reap_unproved.
Ready requires SOCKS5 greeting+IPv4 CONNECT127.0.0.1:echo_port+HTTP exact active nonce, never a log/listen/spawn. Fixed engine argv: version --name --disable-color; check -c CONFIG -D WORK --disable-color;
run -c CONFIG -D WORK --disable-color. Require exact1.14.2 newline/version exit0; check exit0 is not effects proof.
No HUP/reload/stdin/-C/merge/extras/userconfig. Construct env from empty: owned HOME/TMPDIR, fixed LANG/LC_ALL=C,
PATH=/usr/bin:/bin only if needed by trusted tool; no SUDO_*, proxies, DYLD_*, XDG_*, inherited config or credentials.
Fresh root under canonical `/private/tmp/easynet-qb-guardian-<run>`0700; pinned ancestor/root dev+ino+uid+mode,
O_NOFOLLOW/exclusive regular0600 files, executable0700; split immutable bin/config/profiles and mutable work/result.
Manifest≤128 entries/128MiB. Exact engine path alone permits83818578B streaming hash; native artifacts retain32MiB.
Do not widen build.inventory's generic32MiB reader: add only a named exact-engine branch with immutable size/hash,
same before/after identity and deadline; cleanup still compares finite full inventory and retains on uncertainty.
Extract only accepted3 entries with reviewed streaming parser, no generic tar/external extraction; no archived owners/modes.
Extraction is a later conditional operation, after target sandbox controls PASS, never enabled by this source binding.
Readiness5s/IO1s, TERM2s then KILL/drain/reap2s; case15s/suite180s absolute monotonic deadlines include cleanup.
Retain64KiB/stream, count all bytes and continue drain; overflow fails. No timeout reset/idle extension; FD/port/file evidence mandatory.

## Concrete candidate profiles and effects manifest

The I package embeds these complete candidate SBPL templates; emitted profile≤8192B and SHA included in manifest.
Parameters are admitted ASCII absolute paths and decimal ports only; reject quote/backslash/control/`..`, no raw profile input.
Candidate launcher vector: `["/usr/bin/sandbox-exec", "-D", "SELF="+self, "-D", "CONFIG="+config,
"-D", "WORK="+work, "-D", "BIND=127.0.0.1:"+bindPort, "-D", "CONNECT=127.0.0.1:"+connectPort,
"-f", exactProfile, exactExecutable, ...fixedRoleOrEngineArgv]`; omit unused pairs/rules together, no shell/extra flags.
Base template, instantiated per role; candidate grammar is not claimed supported on target:
```scheme
(version 1)
(deny default)
(allow file-read* (literal (param "SELF")) (literal (param "CONFIG"))
  (literal "/dev/null") (subpath "/usr/lib") (subpath "/System/Library/Frameworks"))
(allow file-read-metadata (literal "/") (literal "/private") (literal "/private/tmp"))
(allow file-read* file-write* (subpath (param "WORK")))
(allow network-bind (local ip (param "BIND")))
(allow network-inbound (local ip (param "BIND")))
(allow network-outbound (remote ip (param "CONNECT")))
```
E: SELF=exact engine, CONFIG=exact config, WORK=engine work only, BIND=127.0.0.1:socks, CONNECT=127.0.0.1:echo.
G: SELF=compiled guardian, CONFIG=exact config, WORK=G work including E-work; BIND exact SOCKS, CONNECT exact SOCKS+echo.
For G emit CONNECT=SOCKS plus a separate literal remote echo rule; never encode a port list as an ip parameter.
G's outer network/write profile is the finite union needed by G and E; E's nested profile narrows it by intersection.
G adds exact file-read/exec literals for sandbox-exec, E and E-profile; candidate `(allow process-fork)`;
`(allow process-exec (literal (param "SANDBOX")) (literal (param "ENGINE")))`,
`(allow signal (target same-sandbox))` and `(allow process-info* (target same-sandbox))` are conditional candidates.
E adds process-exec for its exact engine literal to permit sandbox-exec's initial exec; no other exec/fork is allowed.
E is exec'd through a second exact sandbox-exec -f EPROFILE; inherited G restrictions and E narrowing must both pass.
H shim: no network/work-write/process-fork/exec; echo: only echo bind/inbound, no outbound/fork/exec.
Dependencies are explicit OS runtime exceptions, not arbitrary external roots: forbid HOME,/tmp,/Users,/Library,
root filesystem read, blanket network/127/8, DNS, Mach lookup, GUI resources and external writes. System dependency read roots above are broad candidates needing effects review; decoy inside an allowed runtime root
must be readable (exception), sibling decoy outside must be denied. No “all outside reads denied” claim across exceptions.
No inherited preopened decoy FD/socket allowed: close all except0/1/2 and enumerated control/lease/status pipes;
inject decoy FD control proves closure and inherited policy. Sandbox cannot undo already-open capability by assertion.
Trusted S/build bootstrap remains explicit `trusted-vendor-not-denied`; confined G/H/E/helper descendants default-deny.
Effects record per role: exact read exceptions/write roots/execs/FDs/parents/group/birth/listeners/connections,
profile/tool hashes, decision/result bytes and denied probes; no boolean-only evidence or fresh-guest substitute.
GUI/Mach/AppKit allowances remain separately unfrozen; headless H qualifies only guardian/engine preparation.

## Complete control matrix and conditional single guest plan

Baseline unsandboxed trusted helper must first prove owned decoy readable/writable and sentinel endpoint reachable;
synthetic “external” targets are outside candidate roots or bound denied numeric loopback ports, never public services.
One suite contains every row; no per-API jobs, retries or follow-up diagnostics. Group absence alone never marks reap PASS.
| IDs | Positive and negative controls; required evidence |
|---|---|
| C01–04 | Owned exact read/write/listen/connect succeed; outside-root read/write fail with unchanged hashes/no files; allowed-runtime exception decoy succeeds. |
| C05–08 | Wrong port,127.0.0.2,IPv6/domain/UDP,DNS probes refused/no sentinel delivery; unexpected listeners/connections fail. |
| C09–12 | Child inherits decoy read/write/network denials; injected FD closed; extra exec/profile replacement refused; fork/double-fork/setsid/setpgid escape refused. |
| C13–16 | Wrong tool/platform/profile/engine hash, symlink/root replacement, invalid control/stale generation, environment/argv injection refuse before E. |
| C17–20 | Three Connect/Stop cycles with port reuse; duplicate Connect exactly1 E; crash/explicit Restart old reap first; stale ready ignored. |
| C21–24 | Cancel before spawn/during readiness; malformed config/occupied port; silence/deadline/flood; TERM ignored requires KILL and full drain. |
| C25–28 | H normal EOF/forced crash/window-close surrogate; S lease EOF/forced death with G surviving; G KILL with S surviving; harness cancel. |
| C29–32 | Early G/E exit held without PGID reuse; birth mismatch/unrelated decoy PID never signaled; signal/wait/drain errors finite; source/report/manifest limits refuse. |
Rows contain subcases, not32 asserted passes; freeze full expanded case names/count from I source before runtime review.
Every actual case reports run/generation/birth/FD/output/exit/reap-owner, negative target result, no residue and both ports reusable.
G-loss row requires the OS-reap predicate above; unsupported/ambiguous observation gives `reap_unproved` and blocks live qualification.
Future guest is **planned**, budget currently0. Proposed single matching hosted baseline/job≤480s/report≤64KiB:
immutable pre-import source/action/tool gate → full local mocks≤60s → existing SDK predicate/one compile≤120s →
one metadata+control suite≤180s → conditional exact extraction/version/check/run/lifecycle within remaining suite budget → cleanup.
No second driver: extend build.py one closed qualification pair, reuse capture/identity/inventory; preserve original21/full24/pure39.
Trusted bootstrap admits `/usr/bin/sandbox-exec` only as a system-vendor candidate: canonical non-link regular root-owned,
not group/world writable, streaming size≤8MiB/hash/stat stable; platform fingerprint exact and Apple code signature valid
using exact SecRequirement text `anchor apple` (strict Apple code); `anchor apple generic` permits the broader Apple-issued
signing ecosystem and is forbidden here. No unobserved identifier/TeamID/certificate fingerprint is invented.
SecRequirementCreateWithString + SecStaticCodeCreateWithPath use kSecCSDefaultFlags; require errSecSuccess/non-nil outputs.
SecStaticCodeCheckValidity uses SecCSFlags(kSecCSStrictValidate | kSecCSCheckAllArchitectures), the compiled requirement,
errSecSuccess only; no executable/resource skipping, no kSecCSAllowNetworkAccess/fast flags, no fallback requirement.
Then SecCodeCopySigningInformation uses kSecCSSigningInformation; require success/non-nil dictionary and exact types:
identifier CFString, bounded1..128 ASCII bytes; unique CFData1..64B (record CDHash hex); mainExecutable CFURL equals canonical
/usr/bin/sandbox-exec; flags CFNumber exact nonnegative UInt32. Record optional platformIdentifier as nonnegative UInt32/null,
never equate an invented platform value with Apple ownership. Missing/wrong-type/oversize fields fail identity.
Validity is the signer predicate; identifier/unique metadata alone does not validate a signature; ad-hoc/unsigned fails anchor.
Check immutable root-owned tool stat/hash before and after these APIs (SecStaticCode.h:L128-139 requires unchanged code).
Security declarations/flags are SecRequirement:L76-88, SecStaticCode:L128-196, SecCode:L333-528; target syntax/availability
still needs the single exact compile/control gate. No pre-existing target tool hash is invented.
Collect bounded usage≤8KiB and exact target tool signature/CDHash/size/SHA; no version flag assumed. Compile helper API availability
and parse exact profiles as one aggregate control. Unsupported grammar/dependency/identity/effect → finite failed package, E not-run.
First accepted observed fingerprint is scoped to that one guest; record `identity_mode=trusted-vendor-bootstrap`, never “pre-pinned”. Same-package R must approve this bootstrap and exact final sources/controls before any guest grant; runtime results require R review.
If strict policy requires pre-pinned target bytes instead, stop at this complete metadata+controls preparation; no self-authorized snapshot.

## Next unique source card and preserved gates

Next ready card `NATIVE-GUARDIAN-SANDBOX-SOURCE-1` I/medium authors only Guardian.swift,
build.py, Tests/GuardianTests.swift and Tests/test_build.py at binding caps; no Host/Lifecycle/plist/workflow edits.
Guardian.swift contains supervisor/guardian/fake/echo/H-shim dispatch, typed wire codec, process owner, profile emitter and finite report.
GuardianTests.swift owns pure injected-API faults/control matrix; test_build.py covers admission/bootstrap/inventory and exact count.
Validation now/source: AST only, exact pins/caps/links and git diff --check, no import/compile/test. One R reviews complete source and all32 rows once; then separate exact local-fake1 and guest1 bindings may be proposed. No new facts agent or parameter loop.
GUI actual visible Button/event/render proof, own-window negatives, paid-org signing/notarization, missing NE profile/entitlements/
consent, real clients, final A/B ADR disposition, completeG0 and G0–G6/final-main gates remain mandatory.
