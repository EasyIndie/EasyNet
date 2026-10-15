# R2 route-only scope and local result

Baseline: feature `codex/feature/self-hosted-byos-byoc`, HEAD
`8c262d68529fee97fb5001aeeb05640f155ae78e`; clean working tree before this card.
R1 nine passing fixtures are existing evidence, not candidate qualification.

## Bounded local implementation

- Modify `.github/workflows/g0-client-native-build.yml`,
  `tests/test_g0_controls_launcher.py`, this result/scope document and the R2 row
  of `docs/planning/route-reset-2026-10-13.md` only. No guardian/driver changes.
- Keep the existing controls job literal false and its source/binding/permission
  pins and candidate execution code unchanged. Add a separately disabled route-only
  job in the same workflow; no active runner path in the local delivery.
- Use the existing pinned checkout action, driver SHA ABE and authority checkout.
  Route-only accepts an exact reviewed authority SHA; requires workflow_dispatch,
  expected repository/feature ref, run_attempt=1 and matching checkout identities.
- The route entry extracts only fixed constant assignments and helper definitions
  needed by `verify()` from the authority workflow using AST allowlists. Reject
  missing/duplicate/unexpected definitions within that selected surface. Never
  execute the full launcher, main, WORKER, report_ok or any candidate source.
  Execute only canonical/digest/pairs/decode/stable_stat/regular/verify plus an
  independently bounded route failure formatter. Imported modules are stdlib only;
  subprocess is limited to fixed git rev-parse identity checks, never worker calls.
- Reuse verify's exact source bytes, manifest, contract and old permission identity
  checks as historical integrity predicates only. Do not interpret guest_remaining=1
  in the consumed historical binding as current authority or mutate that binding.
- Then check the existing exact target image predicates and stop. Success records
  route-validated, reached=target-baseline, cleanup=not-created, candidateImported=false,
  workerStarted=false, runtimeEligible=false. Failure uses finite stage/category
  fields only, nonzero exit; no traceback, exception text, file paths or environment
  values. Reached describes completed checks, stage identifies attempted check.
  Checkout/action failures remain GitHub step failures, never route success.

## Local acceptance and review

- Positive inert fixtures build a synthetic source/authority tree and valid pinned
  manifest data; execute the actual extracted route entry under isolated Python,
  with no native driver import or execution. A trap candidate must remain untouched.
- Negatives cover context/SHA/attempt, checkout identity, malformed or mismatched
  binding/permission, changed source/contract, target mismatch and extraction refusal.
  Assert finite redacted failure and no worker/import/compiler path on every case.
- Run `python3 -B -m unittest discover -s tests -p test_g0_controls_launcher.py -v`
  and `git diff --check`; statically inspect YAML job gates and actual route assembly.
  Reuse unchanged R1 results unless the shared fixture changes require rerun.
- One implementation pass plus one reasoned local repair maximum; unexpected trust
  change or need for a fifth file stops scope expansion. I Sol medium implementation,
  R Sol high independent boundary review; no additional preparation subcards.

## Separate hosted execution gate

This scope authorizes local inert work only. No push, dispatch, rerun, guest,
compilation, native candidate import/start, credentials, download or engine operation.
After local acceptance freeze the resulting commit's full SHA, exact route gate diff,
macos-15 target/image predicate, approved_sha input and one new dispatch budget for
independent review and explicit fresh user authorization. Old grants stay consumed.
A hosted failure without actionable stage evidence stops; no automatic retry.

## R2 exit and R3 decision

R2 is not complete from local fixtures: one newly authorized route-only hosted result
must be attributable. At R2 exit decide whether R3 can be frozen immediately with a
usable target, unchanged 52 controls and independent fresh execution authority.
Otherwise stop additional support implementation and present concrete environment or
dependency choices. Route success never qualifies controls, engine, GUI or full G0.

## Review clarifications

- Exact selected assignments: SOURCE_SHA, BINDING_SHA, PERMISSION_SHA, BASE, FILES,
  CONTRACTS; exact helpers: canonical, digest, pairs, decode, stable_stat, regular,
  verify. Require each exactly once; reject rebinding/collisions, decorators,
  annotations and non-frozen definition-time defaults/constant expressions. Other
  AST nodes are parsed only, never compiled/executed (including imports and WORKER).
- Restrict subprocess access to the two fixed git rev-parse checkout identities;
  capture stderr with finite timeout and bounded/redacted failure output. Do not
  change the original verify/controls path to achieve this route-only restriction.
- Inert fixture subprocess harness: clean environment, fixed short timeout and
  stdout/stderr caps, timeout cleanup, stderr empty for all completed cases.
  Synthetic hashes/identities are injected only in tests into the extracted
  namespace, never production pins. Trap candidate/worker/compiler sentinels
  must remain untouched. No native-lab test is permitted.

Scope review: ACCEPT, r2_scope_review / gpt-6.1-sol high, 2026-10-15.
Bounded local implementation only; no hosted execution authority.


## Local delivery attempt — not accepted

2026-10-15: I `r2_local_impl` / gpt-6.1-sol medium added a disabled
route-only job and inert fixtures in the two frozen implementation/test files.
Original controls job remains unchanged. No commit/push/dispatch was performed.

First suite: 19 tests; five route cases refused at python-entry because the local
`python3` is 3.14, outside the unchanged 3.9–3.13 predicate. The single allowed
repair changed the fixture's isolated route interpreter to `/usr/bin/python3`.
Second suite: 19 tests, 22 failures including subtests; system Python emitted
`confstr()` startup warnings under the clean environment, violating the empty
stderr assertion before route assertions. This does not establish that all route
logic is correct or that interpreter choice is the only outstanding defect.
`git diff --check` passed. No further repair or hosted attempt is authorized by
this card. R1 historical nine passing fixtures remain historical evidence; R2
has no accepted positive route result. Diff is preserved for read-only review.

R3 readiness: **cannot directly enter R3**. Local route acceptance and the single
newly authorized hosted route result are absent. Existing target image facts are
historical, not current target availability or compiler/SDK qualification.
No extra support implementation will be scheduled. Required decision: use a
compatible isolated Python 3.9–3.13 environment with clean startup for the existing
fixtures, or explicitly review adapting the fixture host environment; neither
choice relaxes production version/error guards or authorizes controls/engine.
After local acceptance, a separate reviewed exact-SHA route-only hosted grant
is still required. Historical controls allocations remain consumed.

Independent delivery review: REVISE / not accepted, r2_scope_review /
gpt-6.1-sol high (read-only; no tests repeated). Disabled gate and frozen AST
surface keep candidate execution closed. Two concrete fixture issues also remain:
permission-null schema case retains the duplicate-key malformed binding, so it
fails before permission validation; harness timeout cleanup only kills the test
session while its leader is alive, leaving the descendant-held-pipe case uncovered.
These findings need explicit disposition within any renewed bounded local scope;
changing interpreter alone is insufficient. No further repair was performed.
No local or G0 acceptance claimed.
Per-package input/output/cache tokens and invoice costs unavailable, not zero;
no cost-savings claim. One local implementation pass and one repair were used.

## 2026-10-15 continuation — renewed bounded local scope

User asked to continue toward a concrete milestone such as G0 completion after the
previous stop. This accepts resolving the explicit local environment/fixture choice;
it does not recycle old hosted grants or relax any product gate. This is continuation
of R2, not a third support package.

Root found existing Homebrew Python 3.13 at `/opt/homebrew/bin/python3.13` and
confirmed `-I -B` startup with a clean PATH/LANG/LC_ALL/HOME environment prints only
`(3, 13)` without stderr. No interpreter download/installation is needed.

Frozen delta: only `tests/test_g0_controls_launcher.py` for (1) selecting the
already-running compatible test interpreter via sys.executable for route and inert
children, (2) restoring valid binding before permission-schema negative,
(3) owned inert child lifecycle cleanup with a regression for leader exit and held
pipes. No production workflow changes, system settings, native-lab or candidates.
The test runner must be Python 3.9–3.13; fail clearly on unsupported interpreter,
never skip or weaken unchanged verify's production version predicate.

Validation: `/opt/homebrew/bin/python3.13 -B -m unittest discover -s tests -p test_g0_controls_launcher.py -v`
and `git diff --check`. One bounded implementation pass and one cause-specific
repair maximum; if still failing preserve evidence and stop. I Sol medium; same
R Sol high reviewer for final acceptance. No commit/push/dispatch/hosted grant yet.

### Renewed attempt outcome and bounded review disposition

Renewed implementation run: 20 tests/errors23 from Darwin exited-leader getpgid
ESRCH; one repair added a startup gate and retained the leader unreaped. Next run:
20 tests/errors23 at killpg EPERM. Independent review caught null-permission's
actual failure stage (source-manifest) and required default SIGCHLD before spawn.
Root applied those two exact reviewed corrections; one elevated unchanged suite
still ran 20 tests/errors23 in 6.971s at killpg EPERM. No automatic approval rejection
occurred. None of these failures establishes sandbox causation or route acceptance.

Root and reviewer then inspected [Apple XNU killpg implementation](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_sig.c):
the group iteration filters SZOMB and may return EPERM when no live member is
counted. Exact installed-kernel correspondence and actual causation are unproved,
but unconditional group signaling after EOF is a concrete test portability defect.
Ordinary Terminal alone is not an adequate fix. Historical failures remain failed.

Current user requested sustained progress toward a milestone after the initial
local stop. Same R2 review disposition permits only a small test-file correction:
keep a live owned direct supervisor while an inner child executes the unchanged
route script; use a private bounded status pipe, close supervisor output copies,
release on normal completion and signal still-live owned group on failure/timeout
before reap. Preserve SIGCHLD default, session identity, timeout/output caps and
held-pipe regression. No process enumeration, guessed IDs, EPERM suppression,
workflow/guardian changes or new support package. Implementation first; independent
static review of the exact diff before one acceptance run. No hosted authority.


## Accepted local checkpoint

2026-10-15: exact reviewed live-supervisor fixture passed all **20 tests** in
7.729s using `/opt/homebrew/bin/python3.13 -B -m unittest discover -s tests -p test_g0_controls_launcher.py -v`.
`git diff --check` passed. R `r2_scope_review` / gpt-6.1-sol high ACCEPTS bounded
local R2 delivery; previous failures remain above. Root executed the reviewed
acceptance and the two precise reviewer-directed corrections; I implemented the
bounded fixtures. No candidate import/native compiler/engine/guest/network ran.
Python AST compilation of trusted helpers and inert scripts is not native engine
compilation. Both jobs remain literal false, original controls bytes unchanged.

This closes local route preparation, not all R2 or any G0 product gate. Root will
save an explicit feature-branch checkpoint, then prepare the exact route activation
diff and independently reviewed SHA for a fresh user runtime decision. No push,
dispatch or historical controls reuse follows from local acceptance.


## Proposed exact hosted route activation — no runtime authority yet

Registered workflow read-only check: id380204144 at
`.github/workflows/g0-client-native-build.yml`; remote feature HEAD still
8c262d68529fee97fb5001aeeb05640f155ae78e. Local accepted preparation checkpoint
2f6a6fc7b3d9dce122a4730be7034c5d30a62a3f, no push yet.

Prepare only route job's literal-false gate -> exact workflow_dispatch/repository/
feature-ref/run_attempt=1/approved_sha==github.sha condition. Controls stays literal
false; sourceABE, full route script, input pins, action SHA, permission and all
candidate code stay unchanged. Update only the existing static gate assertion to
recognize precisely the disabled/accepted active route guard. Run that static test
and diff check, then independent R review before saving an exact local commit.
No guest, push or dispatch is included in this preparation.

Runtime proposal for fresh user authorization after exact SHA review:
- Public repository EasyIndie/EasyNet; existing workflow id380204144; feature ref
  codex/feature/self-hosted-byos-byoc. Verify remote exact approved commit before
  dispatch. No main/default branch change, tag, release or signing material.
- Push the reviewed feature checkpoint (ordinary Tests CI is expected, including
  its pinned real-client config validation; this is separate from the route-only
  job and never qualifies the native client candidate);
  exactly one new `gh workflow run g0-client-native-build.yml --ref
  codex/feature/self-hosted-byos-byoc -f approved_sha=<reviewed full commit SHA>`.
  One request allocated/consumed at dispatch; rejection also consumes it. No retry,
  rerun, alternate OS, pin relaxation or follow-up guest is included.
- Only route-only job may run, macos-15, 2min job timeout. Pinned checkout action
  may fetch the public reviewed authority and historical ABE source; Python stdlib
  checks only. Exact expected image_os=macos15/image_version=20260907.0337.1;
  mismatch is a finite target-baseline failure, never an automatic rebind.
- No candidate import, native compile, worker/engine/GUI/NE/signing/secret access.
  At most the two fixed git rev-parse children; no artifacts uploaded by this job.
- At most 8 read-only run-metadata requests, each capped at 64KiB and projected to
  finite IDs/SHA/status/conclusion/step fields; wait up to30s between unchanged
  snapshots, total observation window at most4min. One log read capped at1MiB;
  cap exceedance stops reading and marks evidence incomplete, no automatic retry.
  Retain the bounded raw log under /private/tmp, record
  run/head SHA and finite route result in this report. Failure stage/reached/category
  and cleanup=not-created are required; no route success inferred from job status.
  Checkout/action failure remains distinctly unqualified. Runner disposal is not
  controls/runtime cleanup proof. Restore route gate to literal false after the
  attempt and save a deactivation feature checkpoint, then push that checkpoint
  to restore the remote workflow too. This second ordinary push is part of the
  requested grant and triggers normal Tests CI only; it is not a second dispatch.
  Never enable controls. If deactivation push fails report remote state explicitly.

At result, decide R3 immediately: only attributable route success plus usable exact
target permits freezing the unchanged52 controls with separate fresh authority.
Otherwise stop support code and present concrete target/dependency choices.
R2 route success alone never closes controls/engine/UI/fullG0.


Activation preparation scope: ACCEPT, r2_scope_review / Sol high. Root changed
only the route job gate and exact static gate assertion. Runtime revisions include
remote deactivation push, finite observation caps and separate incidental client CI.
Runtime approval still pending independent exact-SHA review and fresh human grant.

## Fresh hosted grant and allocation

User explicitly confirmed execution after the exact one-route authorization prompt
on 2026-10-15. Independent R review ACCEPTED commit
`1d81fe8e432e6d3ce9a9463d27f28ab100dfa917`, workflow SHA256
`db6327c82f9663806703d426036b0b24f9e2c91aa1f00dd7fa6f70fc6bb111c9`.
Activation push completed; remote feature identity verified before dispatch.
Fresh R2 allocation1, reserved/consumed1, remaining0: exactly one dispatch request
on this SHA. Rejection consumes the request too; no retry/rerun. Old controls
allocations remain consumed0. Deactivation commit + remote push are authorized.
Runtime result pending; no controls/engine/G0 acceptance from this allocation.


## Hosted outcome — route validated

[Run38668142051](https://github.com/EasyIndie/EasyNet/actions/runs/38668142051)
completed successfully on exact approved commit
`1d81fe8e432e6d3ce9a9463d27f28ab100dfa917`; route-only job success, controls skipped.
Both checkouts and route validation succeeded. Sole finite terminal route record:

```json
{"candidateImported":false,"cleanup":"not-created","phase":"route-only","reached":"target-baseline","result":"route-validated","runtimeEligible":false,"schema":1,"workerStarted":false}
```

This proves the original source/input/contract integrity checks and exact image
predicates were reached and accepted on the fresh hosted entry. It does not
qualify compiler/SDK, guardian controls, cleanup of candidate resources, engine,
GUI, NE, signing or full G0. No native candidate imported, compiled or executed.
Historical controls allocations and failures remain unchanged.

Execution budget: one fresh request consumed, remaining0; no rerun/retry.
Observation:2 projected job-metadata requests (64KiB cap each),1 log read
(1MiB cap); raw log68786bytes at
`/private/tmp/easynet-r2-route-38668142051.log`, SHA256
`9f5c4791cc427d4d8a27a85003568568d736d0422525136b383e2f5176e282af`.
Original log is not added to the repository. Both job gates are literal false in
this deactivation checkpoint; root verifies the remote ref after its authorized
push and records that verification in the handoff. No R3 execution authorized.

Independent result review: ACCEPT, r2_scope_review / gpt-6.1-sol high. Reviewer
independently checked log bytes/hash, actual timestamped terminal JSON, exact
source/authority checkouts and macos-15-arm64 image20260907.0337.1, OS15.7.9 build24G830.
R2 closes once remote deactivation is verified. There is no new G0 product pass.

R3 route decision: **directly preparable, execution not authorized**. No third
support package or additional environment-observation job is needed. Freeze a new
R3 execution scope/ledger and exact reviewed entry SHA, tied to unchanged sourceABE,
source manifest, binding/permission identities, ordered52 controls, recipe/matrix,
180s control limit, worker/report deadlines and output bounds, no-engine/archive
boundary and a fresh one-dispatch allocation with activation/deactivation pushes.
Old binding/permission files remain immutable historical integrity projections;
the independently reviewed launcher and fresh human grant supply new authority.
Never interpret their old guest_remaining=1 as a restored allocation.
Compiler/SDK/tool/symbol identity,56 current-root profiles, all52 actual control
closures and final owned-root removal stay mandatory inside the existing R3 path.
R2 does not establish those qualifications. R3 activation must preserve the32768B
workflow self-read cap. No pins, controls or cleanup requirements may be relaxed.

Reasoning recommendation: ordinary mechanical preparation can use I Sol medium;
finite status/document bookkeeping can use low where the task role permits.
Keep independent authority/target/cleanup review at R Sol high. Full-session high
is unnecessary; no client setting or model was silently changed.
