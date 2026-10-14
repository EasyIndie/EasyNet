# Native hosted controls CI review

Verdict: original entry BLOCKED; bounded repairs prepared, independent root acceptance PENDING.

Reviewed the fixed source/permission lineage, both canonical bindings, accepted wiring contract and relevant build.py predicates. No candidate import/execution, probe, network, dispatch or Git mutation. Runtime remains unverified.

Original blockers and repairs:

- Workflow worker extraction used unanchored `text.index`, matching the nested `regular()` try and omitting `verify()`. The worker parsed but inevitably failed before import. Workflow line 189 now anchors the outer boundary to a newline; static AST also checks required definitions.
- Original parent deadline equaled the driver’s 180 seconds, then killed its direct worker after 1.5 seconds; no outer cancellation handler existed. Workflow lines 172 and 196 now handle cancellation, isolate/retain the worker session, allow 185 seconds, verify session/group before signaling, and bound wait/drain. Existing driver owns its separate child sessions. Forced worker death proves no descendant cleanup and produces only failed/cleanup unknown; success still requires completed driver cleanup removed. No descendant tracking framework added.
- Original report predicate accepted empty symbols and omitted required tool identity/signature/hash fields. Workflow line 116 now validates exact tool/identity keys and typed canonical symbol namespaces using the frozen driver predicates.

Static validation: full launcher and constructed worker parse; worker contains verify/regular/main/report_ok; canonical binding/permission hashes and all pinned source/contract hashes match; whitespace check passes. No candidate function or test ran. Exact provider/image/compiler/SDK predicates remain unchanged; historical image mismatch must fail before import, never relax pins.

Current workflow SHA256: `f8b26961dcac8228eda941daa63095d8f8c201fc10cdc1620c3f987f466db139`.
The reviewer authored these repairs at root request; root must independently inspect the final entry and pin its configuration commit before dispatch. approved_sha=github.sha authorizes W1; binding.workflow remains pinned W0 and is not the new entry hash. Root consumption of the sole attempt is required separately; run_attempt=1 alone is not a global budget ledger. G0/engine/GUI/NE/signing/final merge gates remain pending.
