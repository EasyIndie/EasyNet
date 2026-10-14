# Native hosted controls CI review

Verdict: original entry BLOCKED; bounded repairs prepared, independent root acceptance PENDING.

Reviewed the fixed source/permission lineage, both canonical bindings, accepted wiring contract and relevant build.py predicates. No candidate import/execution, probe, network, dispatch or Git mutation. Runtime remains unverified.

Original blockers and repairs:

- Workflow worker extraction used unanchored `text.index`, matching the nested `regular()` try and omitting `verify()`. The worker parsed but inevitably failed before import. Workflow line 189 now anchors the outer boundary to a newline; static AST also checks required definitions.
- Original parent deadline equaled the driver’s 180 seconds, then killed its direct worker after 1.5 seconds; no outer cancellation handler existed. Workflow lines 172 and 196 now handle cancellation, isolate/retain the worker session, allow 185 seconds, verify session/group before signaling, and bound wait/drain. Existing driver owns its separate child sessions. Forced worker death proves no descendant cleanup and produces only failed/cleanup unknown; success still requires completed driver cleanup removed. No descendant tracking framework added.
- Original report predicate accepted empty symbols and omitted required tool identity/signature/hash fields. Workflow line 116 now validates exact tool/identity keys and typed canonical symbol namespaces using the frozen driver predicates.

Static validation: full launcher and constructed worker parse; worker contains verify/regular/main/report_ok; canonical binding/permission hashes and all pinned source/contract hashes match; whitespace check passes. No candidate function or test ran. Exact provider/image/compiler/SDK predicates remain unchanged; historical image mismatch must fail before import, never relax pins.

Current registered-entry workflow SHA256: `28d45951109cb2e6e04edb55ea0f423e7fe90e357b2faa28e0e8c4d6e3530b55`.
The reviewer authored these repairs at root request; root must independently inspect the final entry and pin its configuration commit before dispatch. approved_sha=github.sha authorizes W1; binding.workflow remains pinned W0 and is not the new entry hash. Root consumption of the sole attempt is required separately; run_attempt=1 alone is not a global budget ledger. G0/engine/GUI/NE/signing/final merge gates remain pending.

Routing delta review: root reports configuration245f66746c49f6afd5c34a4c02e5deb1b6433ff1 dispatch HTTP404 before any runner. Original allocation remains consumed0; no grant is reused. The feature-only registered entry g0-client-native-build.yml (id380204144) now contains the reviewed controls workflow with one self-read path substitution plus removal of inherited trailing whitespace; unregistered g0-native-controls.yml is removed. No push/PR/schedule trigger survives, and repository/ref/approved_sha/run_attempt gates are unchanged. SOURCE remains fixed ABE/W0; replacing authority W1 at the same relative filename does not change the separate source checkout’s manifest hash. Static AST, dispatch-only trigger, exact routing delta and authority pins pass. Final independent root review and any separate grant remain pending; no network or candidate execution was performed for this repair.
