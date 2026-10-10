# Native Guardian / sandbox complete source package

Date: 2026-10-11. ID: `NATIVE-GUARDIAN-SANDBOX-1`. Branch: `codex/feature/self-hosted-byos-byoc`.
Disposition: **source-input frozen; ready I candidate implementation, no runtime qualification/grant**.
This succeeds only the guardian/Q-B source-input gap in [admission](native-engine-admission-contract.md).
The [binding](../../task-bindings/native-guardian-sandbox-source.json) freezes paths/caps under this SOURCE/INPUT disposition.
No local import/test/SDK/compiler/vendor/sandbox/network experiment, extraction, workflow activation, commit or push is granted.

## Evidence and finite retrieval closure

Preserve hosted15.7.9/24G830/arm64/image20260907.0337.1, Xcode16.4/16F6, Swift6.1.2, SDK15.5,
unsigned build and pure39 PASS from [input review](../../task-results/G0/native-input-validation-review.md).
All old grants remain0; disabled workflow remains pinned. GUI/engine/guardian/Q-B/NE/signing are unqualified.
The accepted [archive](../../task-results/G0/native-engine-archive-manifest.json) has exactly3 members; engine83818578B
SHA`d652879eed7e38b866fa980bc2e119dcdb13968fe5e6583670293a258686d0e7`; no extraction/runtime occurred.
Body plan, before requests: Apple spawn/wait/process-birth declarations and sandbox-exec primary manual.
Two official-domain queries located libproc but no exact primary sandbox manual; the unavailable manual slot
was used for libproc declarations. Four exact Apple OSS raw bodies attempted once each: `xnu/main/bsd/sys/`
`spawn.h`, `wait.h`, `proc_info.h`, and `xnu/main/libsyscall/wrappers/libproc/libproc.h`; all URLError,0 retained bytes.
Queries2/2, bodies4/4 including failures, SDK public headers2/2; no alternate transport/ref/retry or further research.
Ledger `/tmp/easynet-native-guardian-source-owned/ledger.json`, SHA
`21123b17677b45b6d3aebf4dc41d25d5ced8ab4c80425c2c5b297353e48c2327`; body ceilings128KiB each/384KiB aggregate.
Personal Xcode27 exact public `usr/include/spawn.h`8793B SHA`2d90f16beec60b2080553613234f004b58f384003feaa5eb809fe5e91b42b884`
and `usr/include/sys/wait.h`10351B SHA`59742f1ebee76c58ce7c36a44f4ee7cbf4faa6edfaad7a32208190e193d76bf6`
were read only under `/Applications/Xcode-27.0.0.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/`.
They declare spawn/file actions/pgroup/sigmask (spawn:L60-114) and waitid/WNOWAIT/waitpid (wait:L170-174,247-249).
These are **personal27 declarations**, not target15.5 qualification; no flags/kernel semantics inferred from declarations.
[Apple OSS libproc](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.h)
search excerpt proposes proc_pidinfo/listpgrppids; no retained body or target ABI claim. SDK/tool grammar gaps remain finite.

## Fixed safety topology and API predicates

One compiled `Guardian.swift` executable has immutable supervisor, guardian, host-shim, echo and control-helper roles.
Only the trusted build launcher selects roles; no role/executable/profile/argv/path comes from fixture text.
Supervisor S is the independent, directly held child of build.capture; S directly spawns Guardian G as a new group leader.
G survives host-shim H EOF/crash: G is never H's child and owns engine E spawn, readiness, signals, drain and wait.
S directly owns H and echo; G directly owns E. H has the sole H→G control writer, G the sole reader; no S duplicate writer.
S allocates E output pipes before G spawn, reserves inactive read duplicates for G-loss drain; G alone normally drains.
S→G lease is separate: S death/lease EOF causes G teardown; H death/EOF also causes G teardown without S assistance.
G and E share G's group. S holds G waitable until all owned work is absent, preventing leader PID/PGID reuse.
G holds E waitable through signaling/drain; SIGCHLD remains default, no SIG_IGN/SA_NOCLDWAIT, no early poll/reap.
S crash and G loss are separate controls; simultaneous loss of both surviving owners is outside this bounded topology.
No recursive supervisor, daemon, background engine, arbitrary child, management agent or automatic restart is permitted.
Candidates: absolute `posix_spawn`, attr SETPGROUP+pgroup0 for G, inherited G pgroup for E, SETSIGMASK/SETSIGDEF,
START_SUSPENDED for E registration before release; S validates/acks E birth/group, then G sends owned SIGCONT.
file-actions dup2/close/addfchdir_np; CLOEXEC-default plus explicit FD allowlist, never spawnp/shell/PATH lookup.
Read-only birth candidate: proc_pidinfo(PROC_PIDTBSDINFO) exact struct length, PID/PPID/UID/PGID/start sec+usec;
cross-check getpgid/getsid and bounded proc_listpgrppids inventory≤8 entries. Unavailable/short/drift is identity refusal.
Use waitid(P_PID,WEXITED|WNOHANG|WNOWAIT) for non-reaping terminal observation; EINTR retries only within deadline.
G normal teardown signals its held direct E with kill(E,TERM/KILL), verifies birth/group and no descendants;
G never KILLs its own group before E wait/reap. S emergency kill(-heldPGID,TERM/KILL) requires direct waitable G
and exact registered group/birth manifest. Unexpected descendants fail and S reclaims the held group. kill(pid,0) is not ownership.
Fresh PID observations alone do not close TOCTOU: the unreaped direct-child relation reserves the numeric identity.
Only after drain/identity/group predicates close may waitpid(directPID,...) reap; ECHILD/EPERM/ambiguous identity fails.
S on G loss: TERM2s/KILL2s to held group, concurrent drain, close owned FDs, waitpid(G), observe every registered E birth absent.
G loss reparents E: S cannot claim waitpid(E) success. Record `reap_owner=guardian|os_orphan|unproved` separately.
Explicit lab safety disposition: normal E requires G's successful waitpid; G-loss permits evidenced kernel OS reap,
not survivor wait. S retains G unreaped while signaling/draining; original E PID+birth must have been registered/acked.
After bounded TERM/KILL, original birth must be absent: either a complete proc_pidinfo result shows a different birth
(PID reuse implies the original PID was released), or proc_pidinfo(errno reset) and getpgid both report ESRCH.
Require two concordant observations≥10ms apart before final G wait; zombie/SZOMB, EPERM, short/error/unknown or
unregistered E fails `reap_unproved`, even when group is absent. Do not signal a reused PID; keep the held group reservation.
Target API/absence semantics and forced G-loss control must validate this predicate; this accepted source tradeoff is not live evidence.
S drains reserved readers only after terminal G observation; G-loss byte accounting is explicitly a lower bound,
never normal output/readiness PASS. All descriptors close and exact root/ports/registered identities must still be reclaimed.
Group/session escape is forbidden: fake fork/double-fork/setsid/setpgid probes must be denied or qualification fails.
Escaped direct helper stays held; any allowed fork helper child remains in its original group and has a1s self-exit guard.
No negative helper deliberately leaves a live unowned descendant; engine is never launched after failed escape controls.

## Exact owned input, control and teardown

Use existing FixtureSpec/config renderer unchanged; generation1..3 and runToken32 lowercase hex are controller-owned.
Control is ASCII NDJSON≤512B/frame,≤16 frames/case, exact keys `{v,run,generation,op}`; v1, op start/cancel/stop.
Reject duplicates/extra keys, invalid integer, stale/foreign run/generation, repeated start; EOF is teardown, not idle success.
G→H/S evidence uses exact versioned fields, state idle/starting/ready/stopping/failed and finite error enum:
invalid_fixture/identity/profile/denial/spawn/readiness/overflow/timeout/cancelled/cleanup/reap_unproved.
Ready requires SOCKS5 greeting+IPv4 CONNECT127.0.0.1:echo_port+HTTP exact active nonce, never a log/listen/spawn.
Fixed engine argv: version --name --disable-color; check -c CONFIG -D WORK --disable-color;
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
root filesystem read, blanket network/127/8, DNS, Mach lookup, GUI resources and external writes.
System dependency read roots above are broad candidates needing effects review; decoy inside an allowed runtime root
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
via Security SecStaticCodeCheckValidity with reviewed Apple anchor requirement. No pre-existing target hash is invented.
Collect bounded usage≤8KiB and exact target tool signature/CDHash/size/SHA; no version flag assumed. Compile helper API availability
and parse exact profiles as one aggregate control. Unsupported grammar/dependency/identity/effect → finite failed package, E not-run.
First accepted observed fingerprint is scoped to that one guest; record `identity_mode=trusted-vendor-bootstrap`, never “pre-pinned”.
Same-package R must approve this bootstrap and exact final sources/controls before any guest grant; runtime results require R review.
If strict policy requires pre-pinned target bytes instead, stop at this complete metadata+controls preparation; no self-authorized snapshot.

## Next unique source card and preserved gates

Next ready card `NATIVE-GUARDIAN-SANDBOX-SOURCE-1` I/medium authors only Guardian.swift,
build.py, Tests/GuardianTests.swift and Tests/test_build.py at binding caps; no Host/Lifecycle/plist/workflow edits.
Guardian.swift contains supervisor/guardian/fake/echo/H-shim dispatch, typed wire codec, process owner, profile emitter and finite report.
GuardianTests.swift owns pure injected-API faults/control matrix; test_build.py covers admission/bootstrap/inventory and exact count.
Validation now/source: AST only, exact pins/caps/links and git diff --check, no import/compile/test. One R reviews complete source
and all32 rows once; then separate exact local-fake1 and guest1 bindings may be proposed. No new facts agent or parameter loop.
GUI actual visible Button/event/render proof, own-window negatives, paid-org signing/notarization, missing NE profile/entitlements/
consent, real clients, final A/B ADR disposition, completeG0 and G0–G6/final-main gates remain mandatory.
