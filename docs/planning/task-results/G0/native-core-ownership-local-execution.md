# NATIVE-CORE-OWNERSHIP-LOCAL-1 execution evidence

Outcome: **FAILED**, one candidate execution consumed; no retry. This is Python injected evidence only. CORE SOURCE acceptance does not qualify target Swift/syscalls/sandbox; the complete Guardian package remains rejected.

The exact binding SHA was `ae6f786ad3c3dcf8639eba8ca2aecc6e9cd4ae747d78ec24dad9b0623e752456`. All nine hash/byte pins passed before import and remained unchanged afterward. AST-only preflight verified the original BuildTests 32 method bodies and 24 test methods against the retained CORE checkpoint; none were executed. Exact requested suite: nine GuardianBuildTests instances in binding order, failfast, no discovery.

Executed identifiers (module prefix `core_injected_tests.GuardianBuildTests.`):

1. `test_guardian_partial_hook_acquisition_and_double_close` — passed
2. `test_guardian_inventory_does_not_adopt_mutation_or_unknown_effect` — passed
3. `test_guardian_hook_bind_close_failure_is_idempotent` — passed
4. `test_guardian_strict_inventory_ancestor_and_mode_observation` — passed
5. `test_guardian_hook_exception_keeps_direct_cleanup` — failed

Not executed after failfast:

- `test_guardian_hook_tick_and_close_faults_stay_in_cleanup`
- `test_guardian_report_nonempty_gap_and_short_matrix_refuse`
- `test_guardian_hook_actual_close_error_refuses_fd_proof`
- `test_guardian_publication_bool_and_ancestor_refused`

There were five tests run, one assertion failure, zero errors and zero skips. Test 5 expected Reject code `cleanup`, but received `timeout` at test_build.py:1087/923. Static inspection explains the mismatch: the test supplies whole deadline now+1 and budget1, while capture checks `checkpoint(end - 4, cancel)` before Popen. Thus this attempt did not reach the intended acquired-child hook fault. No repair or additional execution was performed. The finite next source correction must address this test's deadline fixture while preserving the cleanup reserve and then pass SOURCE review before another independently authorized local execution.

Sixty available API deny guards were retained before candidate import; every original guard call count remained zero. `signal.sigtimedwait` and `signal.sigwaitinfo` were unavailable on this host and explicitly recorded, not counted as guards. Only test 4 temporarily restored real os.read/os.close for the exact owned filesystem fixture. All other process/signal/network/selector/FD effects remained guarded outside authored mocks.

The external supervisor observed 0.192120 seconds of the 60-second allowance, 616 combined-output bytes of 16384, return code0, and no external limit trigger. The runner return code0 means it persisted a failed test result; it is not a test PASS. The exclusive mode0700 owned root `/private/tmp/easynet-core-local-00b46d20`, its empty tmp child, runner and result were removed; the temporary executor was also removed. Evidence copies below remain in this directory. No candidate source edits, Swift/SDK/compiler/vendor/network/guest/extraction/old24 execution occurred.

Retained exact evidence:

- `native-core-ownership-local-harness.py`: 5580 bytes, SHA256 `3830b8aea03f5c8b35e5e6b6066d710eb847d6a4442ccdd05abcbd420ec31742`
- `native-core-ownership-local-executor.py`: 10111 bytes, SHA256 `da058c1161f785c18ce476840c083d5ef5c274ee732327abdea436615b470b86`
- `native-core-ownership-local-result.json`: 8651 bytes, SHA256 `4a7173f24e7e7c30c8f6f974044adecc0dcb0d60389e35dae2483363b0a8da24`

The JSON records all requested names, executed IDs, full assertion traceback, all input hashes, guard counts, elapsed/output limits, grant consumption and cleanup disposition. No local grant remains from this card.
