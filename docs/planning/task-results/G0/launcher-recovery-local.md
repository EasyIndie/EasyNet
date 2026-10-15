# RECOVERY-LAUNCHER-1 local result

Completed on `codex/feature/self-hosted-byos-byoc`; local support qualification only.
`regular()` now compares device, inode, mode, link count, uid, gid, size,
mtime_ns and ctime_ns across descriptor/path snapshots, excluding access time.
Symlink/NOFOLLOW, regular-file/mode/size checks and surrounding byte/hash checks remain.
The outer `launch-or-report` record adds only a whitelisted parent stage and finite
exception category; no exception messages, paths or environment values are emitted.
`worker-exit` names the parent lifecycle stage and proves no internal worker stage.
Driver ABE, binding/permission hash pins, successful report schema and literal false job gate remain.

Validation: `python3 -B -m unittest discover -s tests -p test_g0_controls_launcher.py -v`
passed all 9 tests on 2026-10-15; `git diff --check` passed.
Fixtures execute only three AST-extracted helpers; launcher and actual assembled
worker are parsed statically, with required definitions and fixed pins checked.
Read-induced atime changes use snapshot mocks because `os.utime` also changes ctime.
No main/verify/worker, candidate import, compiler, network, dispatch or native-lab test ran.

This removes a conditional fragility; it does not attribute run 38654553310 to atime.
Runtime/cleanup qualification remains unverified, consumed budgets remain closed,
and the workflow remains disabled.

Independent review: ACCEPT, delivery_recovery_review / gpt-6.1-sol high.
Confirmed unchanged permissions, identity/content protections, finite nonsecret error
output and helper-only fixtures. Reviewer did not repeat passed tests or run candidates.
Implementation: launcher_recovery_impl / gpt-6.1-sol medium; root handled scheduling,
planning links and whitespace checks. Per-package input/output/cached token totals and
invoice cost are unavailable in this result, not zero; no agent-versus-main savings claim.
Current queue and the R2 decision point are recorded in route-reset-2026-10-13.md.
