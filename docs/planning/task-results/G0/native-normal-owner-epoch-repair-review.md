# Normal owner/epoch — F1–F3 focused SOURCE repair review

Disposition: **SOURCE REJECTED pending one normal-only cleanup catch correction.** First findings/history remain in native-normal-owner-epoch-source-review.md (SHA256 904507c6bd6c2c96c36ebbbfebedb43e848b94d2c2d48f6ea751f9adf9b58953). No candidate imports/tests/runtime/compiler/SDK/retrieval ran; all budgets remain 0. No mock card is ready.

| Repaired candidate | Lines/bytes | SHA256 |
|---|---:|---|
| Guardian.swift | 2033/157191 | 8e72da16068f54d68ff4628dd231fa58539a7344817fdf47cabd3dca76325b6b |
| build.py | 2360/154878 | fdb3bb1094fb4e4ecd79ebe87004f6352682b6442a47a5a4bb1bec779cba497b |
| GuardianTests.swift | 772/70270 | a9fbf813f9e36171881d968ecc49e005d47ffbf6d2e85b1f096a662a17062245 |
| test_build.py | 1968/145115 | 071a643b0f958b168f0795618c75694a24939c4fa307b050cb6ebf00a1c4bbb4 |

Review provenance: no historical first-candidate full snapshot was retained. R statically parsed the inert `/private/tmp/normal-f1-f3-repair.py` literal replacements, reversed them in memory (including the exact subsequently changed timeout wait/assertion text and two recognizer check lines), and obtained **all four exact original hashes from the first review**. The script was not executed and candidate files were not overwritten. Review used the resulting hash-verified reconstructed-original diff, not a mislabeled committed-baseline repair diff. Future repairs must retain four pinned inert pre-repair copies first.

Before the next I repair, R retained and hash-verified the current four full inert candidate copies at `/private/tmp/easynet-normal-owner-review-8e72da16/{Guardian.swift,build.py,GuardianTests.swift,test_build.py}`; every size/hash matches the table above. These are the exact next repair-only comparison checkpoint; candidate source is untouched.

F2 is closed at SOURCE: both normal orphan validators now require nonzero raw original G wait, matching the collector; an independent otherwise-valid zero-status G-loss vector is refused in both shared validator tests. Direct terminal wait0 remains accepted. F3 is closed at SOURCE: Swift's consumed-string limit is now `<256` before advancement, and actual recognizer boundary256/257 checks are authored in Swift and Python.

F1's work cutoff is corrected to `end-4` under the unchanged absolute end. Selected timeout/timeout-unreapable fixtures run the production capture/epoch calls with mocked process/signal/selector/IO and clock progression; they assert TERM at111, KILL at113, same held PID/handle, final drain/wait/close by115, consumed nonce retained, BLOCKED writer and no later epoch effects. No real process or filesystem fixture is involved. These assertions are authored, unrun.

**Remaining exact defect:** `build.py:423` final cleanup catch still treats wait failure and normal receipt refusal as the same event. The preceding actual `proc.wait` can return `-SIGKILL`, set `rec.reaped=True` and `ownership="released"`, then normal `record_wait` rejects nonzero status as required. The catch overwrites ownership to `ambiguous` and error to `cleanup`, contradicting that actual wait fact and the selected timeout test's released/reap_unproved expectations. This is observable statically; do not spend a mock attempt on the known mismatch.

Same I minimal repair: in **only this final cleanup catch**, when `normal_mode and rec["reaped"]` is already true from the actual wait return, retain released ownership and set error `reap_unproved`; otherwise keep the existing ambiguous/cleanup branch. Preserve the existing C26/generic behavior and the actual wait exception path. Do not issue another signal/wait, create a receipt for nonzero exit, publish a normal owner proof, restore the writer, advance an epoch or extend the deadline. Existing timeout and timeout-unreapable assertions distinguish both branches and suffice; no new method/card/architecture or cap amendment is necessary.

Delivered pins match; `git diff --check` passes. All four files remain inside frozen SOURCE caps. Existing unchanged-suite/protocol/matrix checks remain the reported static evidence from I plus the prior R verification; this focused review does not replay whole package acceptance. Eight Python methods and 50 Swift checks remain unrun. Whole70, actual native owner/profile/kernel/filesystem/compiler/GUI/signing/ADR/G0 qualification, producer-blocked and runtimeEligible=false are unchanged. Parent unrelated planning edits are preserved.
