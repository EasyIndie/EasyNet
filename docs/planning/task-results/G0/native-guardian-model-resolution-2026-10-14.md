# Guardian injected model failure resolution

The selected eight model methods have cumulative PASS evidence. This is not a single eight-method run and is not native G0 acceptance. The final two full-chain methods each reached all 74 scheduled epochs over 70 cases; the second also exercised its per-epoch negative assertions.

## Defects resolved

Production defects: receipt inventory repetition exceeded the existing bounded receipt; lossless ancestor pooling preserves identity/hash checks and existing caps. An integer capture command index was incorrectly treated as argv for a deadline; the normal hook now passes its trusted deadline. C26 capture recomputed a deadline different from the writer/hook deadline; it now uses the exact trusted hook deadline within the original budget. Invalid C26 deadlines close already-owned pipes before rejecting.

Model defects: rollback expectations contradicted actual exclusive rollback; the nonce was appended twice; three-byte writes artificially exhausted fixed-slot stages; stdin origin conditional precedence was wrong; helper socket samples were missing; Python 3.14 Path.exists bypassed the modeled stat adapter; dict insertion order changed restored inventory order; C26 synthetic pipes lacked set_blocking; source-limit tiny writes wasted model wall time; C26 observation PIDs retained old identities after births were updated. These fixes preserve production validators and the deny guards.

## Actual evidence

| Result file | Successful selected methods |
| --- | --- |
| native-guardian-receipt-repair-local-result.json | integrated_final_wiring; fixture_writer_publish_and_nonce; fixture_writer_unexposed_restore; fixture_writer_exposed_C26_gate |
| native-guardian-model-alignment-local-result.json | publication_production_order; integrated_schedule_v2 |
| native-guardian-model-c26pid-local-result.json | integrated_shared_clock_chain; integrated_controls_effects |

The first two result files retain their other failed methods; only the named success IDs are reused. All intermediate failures and consumed one-shot allocations remain preserved. There was no replay of an exhausted allocation.

Final run: PASS, exactly two started/completed/success IDs, zero errors/failures/skips/unrun methods; 68 installed deny guards called zero times; only signal.sigwaitinfo and signal.sigtimedwait unavailable as expected; 49.303465 seconds; 240 external output bytes; no external limit; owned temporary root removed. Result SHA-256: e075a359a140753fe818059d896ba3ae9527f45bab6eb591915ed96ca277ed91.

## Qualification and next step

Python AST and git diff whitespace checks pass. Native Swift/compiler/SDK, actual engine, GUI, kernel privileges, signing/notarization, Network Extension, VPN and hosted target behavior remain unverified by these model tests. The G0 ledger therefore stays 85 verified / 10 blocked / 7 locked. No merge into main, commit or push was performed in this repair run.

Close the model repair after bounded result review; return to the route-reset mainline with a separately frozen hosted macOS validation package. Do not add a new mock framework or treat this support repair as product completion.

Result convergence review: ACCEPTED, [review](native-guardian-model-resolution-review.md). No runtime qualification beyond the injected model.
