# Native engine admission / guardian / Q-B boundary

Date: 2026-10-11. Task: `NATIVE-ENGINE-ADMISSION-1`.
Branch: `codex/feature/self-hosted-byos-byoc`. Status: **archive inspection accepted/consumed0; extraction/runtime0**.
This successor accepts the four retained CLI texts and selected release-asset facts below;
it freezes required source boundaries, not a guardian/Q-B implementation or runtime grant.
Existing qualified compile/pure39 evidence does not qualify engine, GUI, NE or sandbox effects.

## Evidence disposition

[CLI facts](../../task-results/G0/native-engine-cli-facts.md) SHA256
`32af35bae98a2fff3049ec9dc35b32f72592fdc7e7453c6ffb90dc250bceeebc` was checked against retained text.
`cmd.go`2298B, `cmd_run.go`5385B, `cmd_check.go`743B, `cmd_version.go`1252B:
4/4 successful bodies, total9678B; each SHA/size/local Git blob matches ledger and directory API SHA.
Ledger `/tmp/easynet-native-cli-facts-owned/retrieval-ledger.json` SHA256
`21726a50841ad96cb8a8d18a453a4ec36d505d70a64f6cd1d300cffaf896d72c`.
Directory91671B SHA`0a14a9daa978389cef886434ce9845ec911137727c01674ac65608513b52a569`;
release283399B SHA`a367d05a655a10925dc5a3e4448a1264849694841462fc5e1f5fc9656213892c`.
Original DNS failures2 plus approved root gh metadata2 = cumulative4. Release exceeded131072B;
**nonconforming retrieval remains nonconforming**, notwithstanding393216B successor retention ceiling.
Only selected asset facts are accepted here; no original-budget verified claim or reset.
No new metadata/source/transitive research is authorized; main/Cobra/box/namespace effects remain unknown.

## One inert archive inspection grant

Binding: [native-engine-archive-inspection.json](../../task-bindings/native-engine-archive-inspection.json).
Root may perform **one** direct official URL fetch, including failure, using only the reviewed helper;
no discovery metadata, alternate URL/version/asset, retry, guest or download-and-run pipeline.
URL `https://github.com/SagerNet/sing-box/releases/download/v1.14.2/sing-box-1.14.2-darwin-arm64.tar.gz`.
Expected compressed size29161521B; SHA256
`925c5382eca8492b0150f868a6db20b18290a38700e621724b3703fd453e032d`.
Transport: `/usr/bin/python3 -I -B /tmp/easynet-native-engine-inspect.py`, approved network escalation.
Helper209lines/10027B SHA`9d2cf7ccda7f44d0ea164a315f381b9aaf183a68158477039b300630e56c9718`;
root rechecks source hash/regular identity and exact binding before invoking once; no old helper or raw curl/gh.
HTTPS only; before-follow≤3 redirects to exact github.com/release-assets.githubusercontent.com/
objects.githubusercontent.com hosts, no userinfo/non443/proxy/credentials; two hard60s stage deadlines.
Helper consumes fetch+inspection remaining to0 in binding before network; no counter reset.
Fetch absolute wall deadline60s/max33554432B; no retries. Record request/failure monotonically first.
New exclusive root `/tmp/easynet-native-engine-archive-owned`, owner-only0700, no links/adoption;
download regular0600 file only. Enforce cap during transfer, not only after buffering.
Before decompressing: require exact size and SHA, recheck regular-file identity/size and unchanged bytes.
Any mismatch/timeout/limit/path uncertainty stops; retain owned evidence, never execute or refetch.
Inspection deadline60s; streaming bounded inert gzip/tar parsing only; no archive extraction/import/exec.
Count every physical tar header≤64 including terminator/trailing zero512 blocks, excluding member
data/padding; all decompressed bytes including padding≤201326592B; single gzip stream/eof required.
Reject malformed/truncated/checksum-invalid tar, unsupported extension/sparse headers, trailing payload,
links (hard/symbolic), device/FIFO/socket, absolute/empty/NUL/`..`/`.`/backslash path components,
duplicate normalized paths, and any parent/type conflict; ordinary trailing directory slash is permitted.
Only directories and regular files are eligible as **observed facts**, never extraction approval.
Reject setuid/setgid/sticky or group/world-write mode, bits outside0777, nonzero directory payload,
member size/aggregate overflow; report numeric owner IDs without applying ownership/permissions.
Expected vendor basename/directory `sing-box-1.14.2-darwin-arm64`; accepted actual list follows below.
Stream every regular member hash under the same decompression cap; do not materialize member content.
Report exact member order/name/type/size/mode/uid/gid/SHA256, archive identity, parser/tool identity,
caps/counts/denials and complete-consumption status; manifest JSON≤8192B, finite failure otherwise.
Manifest retained under owned root; parent sends exact path/hash back to this same task for review.
Observed binary member hash must be distinguished from compressed archive hash and API-published digest.
Exact extraction whitelist/source FILES admission is frozen **only after** manifest acceptance;
inspection alone grants no extraction, Mach-O parsing, binary `version`, check or run.

## Later CLI and owned input predicates — no execution grant

After accepted exact binary provenance/extraction and qualified inherited Q-B, admit explicit argv only:
`[engine, "version", "--name", "--disable-color"]` → exit0/exact `1.14.2\n`;
`[engine, "check", "-c", config, "-D", ownedWork, "--disable-color"]` → exit0;
`[engine, "run", "-c", config, "-D", ownedWork, "--disable-color"]` → owned foreground child.
These spellings derive from retrieved flags; actual dispatch/exit/foreground behavior is still unqualified.
One exact absolute regular config/hash from [config contract](native-engine-config-contract.md), no stdin,
`-C`, repeated config, merge, positional extras, HUP/reload, defaults, user config or shell expansion.
`check` invokes box.New/Close without Start and ignores Close error; exit0 alone proves no teardown/effects.
Minimal fixed env removes SUDO_*, inherited search/config/proxy injection; ownedWork exists before launch.
Executable/config/work paths are controller-admitted immutable values, never fixture-supplied paths.
Actual numeric SOCKS5 greeting+IPv4 CONNECT127.0.0.1:echo_port+HTTP exact active nonce is mandatory.
Also actual wrong-port, different numeric-host, domain, IPv6 and UDP negatives: bounded refusal/no echo;
all destinations are owned loopback or reviewed synthetic denied fixtures, no public upstream targets.
DNS defaults/registry/conjunction/no-daemon unknowns close through these finite effects predicates,
not unlimited source tracing. Any extra listener/DNS/upstream/system effect fails, even with valid nonce.

## Independent guardian ownership — source design obligation

Guardian survives host death; it owns spawn, child wait/reap, stdout/stderr drain and restricted control pipe.
Host cannot inherit guardian's control writer elsewhere; EOF/harness death closes the owner channel.
Bind runToken/generation, held child handle, PID+birth identity, group/session and root/port manifest;
never signal PID alone, adopt unrelated process/root, or trust unverified numeric group membership.
Before spawn freeze exact Darwin APIs/launch topology for group inheritance and identity verification;
spawn establishes group before exec, no child daemon/session escape, negative controls cover descendants.
Stop/Cancel/window close/control EOF/forced host death/guardian supervision failure trigger teardown.
Guardian independently enforces monotonic TERM2s then KILL/reap2s with concurrent bounded drain;
engine Go Close/fatal timeout does not own this deadline. Failure to reap/drain or identity ambiguity fails.
Readiness5s/IO1s; each case15s and suite180s include teardown. Retain64KiB per stream, count and drain
overflow, then fail; close FDs, prove group absent, both ports reusable, exact owned files removed.
Keep three cycles, crash/Restart, duplicate/stale Connect, both Cancel timings, bad config/occupied port,
hang/flood/timeouts and harness cancel/death/EOF; stale completions cannot publish current ready.
Guardian loss needs an independently surviving owner/supervisor with the same bounded reclamation;
exact supervisor topology/host-death detection remains a source precondition, not assumed API behavior.

## Q-B default deny and ready boundary

Freeze a reviewed concrete system sandbox tool logical/resolved path, size/hash/version/platform identity,
profile grammar/launcher argv and source/effects manifest before authoring its enforcement mechanism.
Default deny external reads+writes+network for guardian, host, engine and every descendant from exec;
fresh hosted guest, relocated HOME or effects booleans do not replace inherited denial.
Allow only exact executable/runtime dependencies and immutable config reads, exclusive owned-root writes,
numeric SOCKS/echo listeners and the exact echo destination; no blanket `/tmp`, HOME,127/8 or network rule.
Owned root means exclusive0700 non-link root, finite regular manifests, pinned ancestors/FD identities,
no sibling adoption or outside-root cleanup; missing/changed identity retains evidence and fails closed.
Synthetic sibling read/write decoys and denied external read/write/network attempts must fail in host
and a spawned child; prove baseline fixture accessibility separately and no destination delivery.
Profile changes/escape, inherited-FD access, descendants and no-daemon controls remain explicit tests.
GUI/Mach/window resources need exact reviewed allowances; visible own-window Button events/rendered
generation/state and all admission negatives stay mandatory; headless `check` cannot qualify GUI.
No root/deployment/VPN/TUN/system proxy/routes/firewall/system change/private Keychain/credential grant.
Archive grant is consumed0. CLI/guardian/Q-B implementation remains planned until fixed sandbox
tool identity/profile/launch APIs and exact source/build manifest are supplied and reviewed.
Root may return that bounded manifest plus exact proposed tool identity/profile/API input to this card;
do not split parameter diagnostics, add research fan-out, or implicitly unlock full Guardian/GUI code.
Subsequent source/build/runtime need exact reviewed files/hashes/negative controls and a separate grant.
Signing/NE provisioning/consent, real-client gates, ADR dispositions, fullG0/G0–G6/final main gates remain.

## Accepted actual archive facts and next source input

Root inspection exit0; [retained manifest](../../task-results/G0/native-engine-archive-manifest.json),
1637B SHA`5652d3e6eb3808ced4f1945d71df34c56872c6f0083616901a194b02bb1aa2f3`;
1fetch/0failure,5physical headers,83822592decompressed bytes, complete; no extract/execute.
Exact ordered members: root directory0755/0B; `LICENSE`0644/791B SHA
`650d5e3b99a446fb38e820fa87a49562e0c79eab868fff58618ac487a58e554c`; `sing-box`0755/83818578B SHA
`d652879eed7e38b866fa980bc2e119dcdb13968fe5e6583670293a258686d0e7`; all under vendor root, uid501/gid20.
Later extraction disposition: exactly these3, fresh exclusive0700 root, new regular files0600, never
honor archived owners/modes; verify exact binary hash/size then chmod0700; no generic tar extraction.
No extraction is granted here. Engine83818578B gets its own exact member cap; native artifact32MiB remains.
[Retained helper](../../task-results/G0/native-engine-archive-inspector.py.txt) matches reviewed SHA.
Parser Python3.9.6/Xcode27 Python path proves no SDK/compiler/GUI qualification.
Next single SOURCE/INPUT preparation can specify `/usr/bin/sandbox-exec` as a candidate, fixed profile/
launcher/effects plus guardian/supervisor topology, proposed Darwin spawn/group/wait/signal APIs and
all synthetic inherited read/write/network/daemon/EOF/host-death controls in one bounded package.
Do not assert tool/API efficacy from the path. Freeze source/layout/hash before any metadata+controls
single-guest proposal; that future contract must admit observed tool/fingerprint before controls/engine.
Preparation may reuse the existing inert helper pattern; no new driver, research fan-out, job or guest
is granted here. Tool exact identity/profile grammar and Darwin owner API evidence are still missing.
