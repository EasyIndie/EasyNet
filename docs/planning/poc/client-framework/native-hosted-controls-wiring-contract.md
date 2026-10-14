# Native hosted controls authority and terminal wiring

2026-10-14 · R SOURCE clarification · G0-06.2d support, no G0 increment or runtime grant.
Base `4de594e827e5a5eddb4334ee21ecfbf2a0cca056`; activation SHA TBD; guest/import/test/compiler/network budget0.
Only this contract is authored here. It supersedes the proposal's pre-import materialized identity equality
for starting controls; the existing stage helper remains dormant **prior-receipt snapshot eligibility only**.
Do not call `guardian_stage_eligibility` to authorize fresh-root controls or compare prior-root profiles to new ones.

## Independent launch permission, then actual observations

The existing immutable workflow launcher is the authority boundary. Its future reviewed bytes verify exact
feature/action/source/contract/manifest/target predicates and consume one separately granted attempt before import.
It calls verified code in-process with permission bytes held by that launcher, never synthesized from candidate
binding/report, environment PASS flags or observed tool/profile metadata. This requires a later workflow review.
Default script `main()` has no permission and rejects GUARDIAN_PAIR before root creation; old paths remain intact.
Thread permission=None unchanged: `build(repo,binding,permission)` → `build_owned(repo,binding,cancel,permission)` → `guardian_package(repo,binding,cancel,whole,permission)`.
SOURCE wiring may replace the first unconditional guard only with `guardian_controls_permission(binding,permission)`;
None/SOURCE/unknown/engine permission refuses producer-blocked before mkdir/spawn/compile/archive access.
Permission is canonical ASCII JSON bytes≤8192, duplicate/extra keys rejected, not a candidate-owned dictionary.
Exact keys: `schema,stage,feature,workflowSha256,sourceManifest,contractSha256,matrixSha256,schedule,names,
recipeSha256,targetPredicates,toolPolicy,seconds,guestRemaining`; schema int1, stage=controls, feature40hex,
hashes64lowerhex, exact ordered52 unique names derived by the trusted launcher from pinned matrix/source;
schedule=guardian-controls-first-v1, toolPolicy=trusted-vendor-bootstrap, seconds int180, guestRemaining int1.
Future binding: controls_permission_sha256=digest(permission bytes), bytes=C(decoded); feature=binding.feature;
workflowSha256=binding.workflow; contractSha256=binding.controls_contract (this contract,
old binding.guardian_contract remains sandbox); sourceManifest=digest(C(binding.sources));
targetPredicates=binding.controls_target_predicates; guestRemaining=binding.guest_remaining=int1; seconds=int180; matrix/schedule=frozen constants; names/recipe=actual pinned cases/paths before root.
Binding raw SHA is independently launcher-pinned; permission comes from launcher bytes, never decoded from binding.
`targetPredicates` exact baseline/compiler/sdk keys; baseline=BASE; compiler `path,hash_path,version,sha256,size`;
sdk `path,Version,CanonicalName,MaximumDeploymentTarget,sha256,size`; paths/version ASCII bounded by identity/read_sdk_metadata; hashes64lowerhex, positive bounded sizes; strict int excludes bool.
Actual validated compiler/SDK must equal these expected projections before compile; unknown/mismatch stops.
These three new binding fields are future only; no receipt/extraction fields, output acceptance or runtime grant.
`C(x)` means ASCII JSON sort_keys/separators comma-colon/ensure_ascii=True, no trailing newline.
sourceManifest is existing digest(C(binding.sources)); never include permission/report/receipt in that manifest.
recipeSha256=digest(C({sourceManifest,matrixSha256,schedule,profilePaths,recipe})); profilePaths is sorted
existing guardian_publication_paths(cases,True) keys (56); recipe literal `Guardian.swift/--prepare/v1`.
This freezes reviewed source/path recipe without predicting random root, ports, inodes or materialized hashes.
No new template parser/normalization/matrix copy. Match cases/names/recipe after guardian_sources, before root.

Actual lineage remains compile controller→held capture/wait→renderer manifest→writer exclusive publication→
controller render_and_publish/admit_tool/effect_authority→normal/B nominal closure→writer restore.
Read target from validated baseline/compiler/SDK, tool and symbols from controller's actual captured manifest,
profile hashes from controller/writer's admitted current-root immutable inventory, not permission or prior receipt.
Keep bootstrap signature, typed API/symbol, stable tool, profile grammar/hash/role/endpoints/CURRENT/effects checks.
Missing/changed tool/symbol/profile/identity or failed actual control blocks next epoch; no guessed hashes/fallback.
All52 controls must restore UNEXPOSED, empty active/owned state; retain exact inventories and no adoption.

## Controls-only terminal result and bounded proof projection

Reduce each epoch immediately after its restore before next row; after52 prepare pending payload, never receipt/grant; do not append raw owners/inventories
to external out.epochs/out.commands. Keep them in existing in-memory runner/controller records until reduced.
`guardian_controls_epoch(runner,controller,index,generation,epoch)` reduces only that runner's actual epoch:
verify identity to runner._completion and its retained NormalRestoreBarrier/GuardianBRestoreReceipt and writer
restore before reducing; no user-supplied Boolean/dict can substitute the nominal object. Controls include no C26.
Reuse existing parent validators with controller.effect_authority for actual record/effects/controlEvidence.
Projection exact keys: `index,generation,name,nonce,closure,proofSha256,effectsSha256,inventories,wait,drain,
closes,resources,control,engineSpawns`; each canonical projection≤1536B or fail overflow, never truncate.
proofSha256 hashes the existing canonical validated epoch; effectsSha256 hashes its validated effects (or null
only for the existing B-unexposed path). inventories=[digest(C(baseline)),digest(C(restored))] from actual restore; equal required.
wait is actual direct-wait tuples [pid,birthSha256,status] (empty only B-unexposed); drain actual [fdCount,
eofCount,stdoutBytes,stderrBytes]; closes=[actualCloseCount,nonzeroRcCount,nonzeroErrnoCount]; resources=
[actualResourceCount,nonzeroRcCount]. Counts must equal nominal held obligations, not candidate declarations.
control is null only where existing validator allows; otherwise exact `kind,stage,inputHash,expected,observed`:
retain each measurement's non-null fields; bytes become [byteLength,digest(bytes)], birth/identity become their
ordered existing-schema numeric tuples. Preserve rc/errno/count/stage/hashes/argvHash/envHash/at_ms verbatim.
Root/R rechecks exact ordered names/index/generation/nonce uniqueness, expected closure/zero engine spawns,
wait ownership counts/status, drain/close/resource closure, per-row measured control outcomes and digest shapes.
Digest-only effects are evidence of already validated actual proof, not a new assertion of unobserved effects.
Full raw effects/owner proof need not be exported; this is reviewed reducer trust plus finite measured summaries.
If necessary measured fields cannot fit, report overflow and stop; do not drop fields or add artifact framework.

Final schema2 payload exact keys: `schema,stage,result,error,primaryError,sourceManifest,recipeSha256,matrixSha256,
schedule,target,tool,symbols,profiles,names,epochCount,epochs,cleanup,runtimeEligible`; controls result=controls-tested
only after cleanup, error/primaryError=none, epochCount52, runtimeEligible=false. target exact baseline/compiler/sdk;
tool/symbols retain existing typed canonical dictionaries, profiles exact56 relative path→actual hash map.
Non-epoch metadata C(payload without epochs)≤12288B; actual full canonical payload+envelope≤65536B before emit; no uniform worst-case fit claim.
Return solely `{schema:2,phase:guardian-control-suite,report:payload,reportSha256:digest(C(payload))}`;
payload excludes reportSha256/receipt/review, so hashing is nonrecursive. No raw logs/private env/credentials.
Only after both exact owned root/decoy removals in existing finally set cleanup=removed/result=controls-tested.
Cleanup failure overrides success with finite failed/cleanup/primary error, cleanup retained, no eligible receipt;
other failure/overflow emits existing finite failure envelope, never partial52 success or raw fallback.
Control success returns after finally; the existing second unconditional archive producer-blocked guard stays,
and controls path cannot reach it/extractor/version/check/run. Engine runtime is still entirely blocked.

Root/R may later accept this cleanup-bound payload and construct/pin prior receipt+review; producer cannot do so.
Prior receipt materialized profiles remain historical evidence. Fresh engine roots require independently granted
same source/recipe/target/tool/symbol predicates, new actual profiles and52 rerun proofs, never cross-root hash equality.
Changed source/recipe requires independent disposition/new receipt, not automatic reuse; engine wiring is a later card.

## Next one SOURCE implementation card

`NATIVE-HOSTED-CONTROLS-WIRING-SOURCE-1`: I Sol medium; R high; only existing build.py/test_build.py,
≤240 changed lines total, preserving all existing validators/guards/default paths; exceeding scope stops for R.
Two targeted tests: `test_hosted_controls_permission_lineage` (None/SOURCE/binding-only copy/extra/unknown/stale
predicate refused before effects; independently supplied synthetic permission only enters controls) and
`test_hosted_controls_terminal_projection` (actual52 existing inert nominal closures' canonical aggregate fits≤64KiB, complex C16 hashes retained;
forged closure/missing measurement/overflow/cleanup failure never success; extractor guard zero calls).
Existing fixture/Mock harness only; SOURCE validation AST/hash/caps/diff without candidate imports/runs.
Both methods and runtime invocation require separate root frozen grants after source review; real runner later.
No workflow/binding/other source writes in this card; GUI/engine/NE/signing/G0–G6/final main gates preserved.
