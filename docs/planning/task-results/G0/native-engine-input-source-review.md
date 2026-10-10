# NATIVE-ENGINE-INPUT-1 source review

- Date: 2026-10-10; role R; branch `codex/feature/self-hosted-byos-byoc`.
- Current disposition: **accepted source-only** at the final hashes below.
- Scope: inert static source review only. No imports, compilation, tests, SDK/engine/GUI,
  network, credentials, commit or push operations; local/guest remaining budgets stay 0/0.
- Binding: `docs/planning/task-bindings/native-engine-input-v1.json`, frozen/source-only.
- Contract SHA-256: `52e0f315ecaeadb5a18d679197fd1aaa4d1c2c0ccc5793e59fb25e7f3f04df20`.
- Reviewed `native-lab/Lifecycle.swift`: 116 lines / 4862 bytes;
  SHA-256 `0b5364a34327d0915a8ef6a615e20792cbc5b618072c0350193e88be3d80df4d`.
- Reviewed `native-lab/Tests/LifecycleTests.swift`: 81 lines / 5135 bytes;
  SHA-256 `957c3f714d6d5037eab654864632085b6d38630c2ad3a24499dfd2156cee93b7`.
- Source paths above are relative to `docs/planning/poc/client-framework/`.

The bounded recognizer appears to enforce the finite grammar: ASCII/size limits,
literal keys and nonce, unique exact key set, canonical integer tokens, complete
consumption, port bounds/distinctness and explicit nonce snapshot membership.
It has no global mutation or input publication. The renderer rechecks port/nonce
shape, emits only the two admitted port substitutions, and excludes nonce.
Its static JSON matches the frozen whitelist and ordered route/reject rules.
These are source findings, not compiler/test results or engine behavior qualification.

## Initial repair package (historical), same role C and same two-file caps

1. `Lifecycle.swift:13`: `fileprivate init` blocks callers in other files, but permits
   unchecked construction anywhere in this file; the contract requires a private
   initializer reachable only through validation. Make it `private`, and place a
   validating factory in `FixtureSpec` that checks ports/nonce and consumed snapshot
   before invoking it. The free parser delegates to that factory. Preserve immutable
   fields, the frozen external functions, and renderer validation; add no bypass hook.
2. `LifecycleTests.swift:7-38`: expected output repeats the renderer's fragment
   assembly and string replacements; it does not independently inspect JSON structure.
   Use the frozen expected JSON independently, parse rendered bytes as JSON, and assert
   exact key sets/cardinalities, one inbound/outbound, both ordered rules and all fixed
   fields. Retain a stable exact-byte assertion. Change socks and echo individually,
   checking only their assigned fields; change only nonce and require identical config
   bytes while the parsed nonce changes. Do not add assertions that only mirror code.
3. `LifecycleTests.swift:44-64`: add table-driven refusal coverage for null/bool/fraction/
   exponent ports, negative/zero/overflow ports, unsupported integer version, trailing
   comma, invalid UTF-8/non-ASCII bytes, and malformed literal nonce/escaped nonce.
   Existing version fractional/exponent cases do not exercise port tokens. Use a Data
   refusal helper for invalid bytes. Admit a valid fixture padded to exactly 1024 bytes,
   then refuse the otherwise-valid 1025-byte form; the existing whitespace-only oversized
   case cannot distinguish size rejection from invalid syntax. Cover accepted port
   endpoints 1024/65535 and permitted tab/LF/CR whitespace without combinatorial cases.
4. `LifecycleTests.swift:70-72`: ASCII filtering neither JSON-escapes arbitrary errors
   nor closes error vocabulary. Current throws use fixed labels, but this open path
   cannot guarantee finite redacted records once structural parsing throws. Emit only
   fixed finite error codes selected by error type (or one constant failure code);
   never interpolate `String(describing: error)` or input/config/parser diagnostics.

## Same-card repair review (historical)

- Rechecked `Lifecycle.swift`: 126 lines / 5321 bytes;
  SHA-256 `6f7e8f5fec4ed984e6f24a97137962b40e7b42a9642d7c306132a8eeea59cee1`.
- Rechecked `Tests/LifecycleTests.swift`: 146 lines / 7861 bytes;
  SHA-256 `c1b069aeec157b22819aab6f7fd164bc488698e4228726247b80640e51dff1f4`.
- Private validating factory, renderer recheck, structural assertions, independent port
  changes, 1024/1025 boundary, and finite JSON failure records are closed statically.
- Still restore string-port, leading-zero, same-port, lower-bound, escaped-key and
  reordered-key coverage removed during repair; add integer-token overflow (65536
  covers port range only). Assert the alternate parsed nonce equals the supplied nonce.
- Swift 6 planned compilation requires isolation of static mutable `active`/`count`;
  add `@MainActor` to the test enum or use local state. No compiler result is claimed.
- Disposition remains pending these bounded same-role-C source corrections, within caps.
  A new frozen card/grant is required for compiler/tests or helper changes; runtime
  semantics remain **unqualified**. No new driver or runtime budget is authorized.

## Final bounded source acceptance

- `Lifecycle.swift` unchanged: 126 lines / 5321 bytes;
  SHA-256 `6f7e8f5fec4ed984e6f24a97137962b40e7b42a9642d7c306132a8eeea59cee1`.
- `Tests/LifecycleTests.swift`: 157 lines / 8873 bytes;
  SHA-256 `ae7494e92b1f1771bfcd65a827b20db8715ae3fea0547cd5ec403a5e89e8ba41`.
- Restored leading-zero, same-port, 1023, escaped-key and reordered-key cases;
  added integer-token overflow, alternate parsed nonce equality and `@MainActor`.
- The string rejection case uses `version`, which shares the identical `integer()`
  branch with both ports; accepted as equivalent recognizer coverage at this source
  boundary. This is not a claim of executed string-port test acceptance.
- Fixed schema/result/counter/finite-case records contain no raw errors or fixture data.
- All source corrections are closed; both per-file line/byte caps are satisfied.
  Eligible for a source-only feature-branch checkpoint under root's existing commit
  authorization; this reviewer executed no commit, compiler, test or runtime operation.
- Next acceptance requires an independent frozen helper/compiler/offline-test grant.
  Preserve existing capture/artifact constraints; engine semantics remain **unqualified**.
