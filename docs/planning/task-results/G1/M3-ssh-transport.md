# M3-ssh-transport result — bounded one-operation SSH

2026-10-18; **verified only within the local SSH-transport-v1 matrix below**.
Base `875ac34`; branch `codex/feature/self-hosted-byos-byoc`.
Implementation `ssh_transport_impl` (gpt-6.1-sol medium); design/source review
`ssh_component_design` (gpt-6.1-sol high); root froze dependencies, executed checks
and maintained support/docs. This completes a component of milestone M3, not
the management milestone, full G1 or GUI/VPN MVP.
Independent post-run review accepted this finite result and its retained gates;
the reviewer read the actual logs and binding without running another test.

## Delivered behavior

The real controller CLI reads an immutable M1 inventory generation, then either
observes an untrusted Ed25519 host key before userauth or performs one explicitly
bound probe. Probe checks the host pin before opening the explicit private Unix
agent socket, selects only the requested Ed25519 key, verifies its signature and
requires that signature before creating a session. A peer accepting SSH `none`
cannot bypass that requirement.

Only `LC_ALL=C /usr/bin/id -u` can be sent. Strict UID output, combined 4096-byte
stream cap, exact successful exit and absolute timeout/cancellation apply. Once
exec may have been sent, failures—including result-output loss—are
`probe-outcome-unknown`; there is no automatic replay. Application watcher,
connection drains and stream/status workers are explicitly joined. M1's shared
private path/ACL guard was extracted without weakening File/Directory behavior.
There is no persistent trust/credential store or ambient key/agent discovery.

## Actual verification

- Ordinary UID 501, macOS **27.0.1 arm64**, SHA-verified Go **1.27.2**;
  `GOMAXPROCS=2`, `GOFLAGS=-p=2`, offline module sources and isolated caches.
  Existing SQLite pin retained; SSH dependencies and license closure are frozen
  in the [contract](../../contracts/ssh-transport-v1.md) and
  [19-file binding](../../task-bindings/M3-ssh-transport.json).
- `make -C controller check`: main **0.386s**, inventory reused the unchanged
  successful **1.243s** run, privatepath **0.133s**, sshtransport **2.021s**.
- `go test -race -mod=readonly -tags sqlite_omit_load_extension -timeout 90s ./...`:
  all four packages passed; main **1.992s**, inventory **3.393s**, privatepath
  **1.451s**, sshtransport **3.743s**. No race diagnostic was reported. These
  timings describe tests, not total engineering effort or cost.
- Real `ssh.NewServerConn` and agent wire protocols exercised matching signed-key
  success; observe/mismatch before auth; no-client-auth bypass refusal; wrong,
  missing, locked, refused, ambiguous and unsupported selected credentials;
  unsupported host key and selected-key-only signing. Owned socket/path/ACL
  checks passed; raw frame/key-count, cumulative and write limits were tested
  directly on the wrapper over owned `net.Pipe` streams before upstream exposure.
  Socket replacement
  tests establish differing identity facts; they do not force an adversarial
  before/dial/after race or prove safety against hostile same-UID processes.
- Server-initiated global requests and reverse channels were refused while one
  fixed exec still succeeded. Output overflow, stderr, malformed UID, failed,
  missing, malformed and duplicate exit status, and refused exec were unknown
  with exactly one exec. Seven real blocked-I/O stages exercised deadlines and
  cancellation, with fixture stage-reached assertions and no replay.
- CLI through real SQLite and both protocols passed, including generation/ref/
  flag refusal before networking, a captured target surviving later inventory
  changes, unchanged inventory DB bytes and failed result output without replay.
  All affected M1 regression tests passed, including actual-process CAS and
  closed-stdout-pipe confirmation loss. This is not a real Ubuntu command run.
- Development build, `--version`, offline `go mod verify`, formatting and
  `git diff --check` passed. All **19** frozen source/support/contract hashes
  remained unchanged through execution; no test fixture directories remained.
  Artifact SHA256 `c67b26a779c24f923d12a2a6446db0a09cf486be32d3e24897a83631faa8bf6f`.

Initial execution under the restricted sandbox compiled, passed inventory and
refused Unix/TCP binds with `operation not permitted`. The same frozen source
passed in the approved ordinary-user unsandboxed local-protocol environment;
this was an executor boundary correction, not an application repair or an
external-network run. The earlier host `os error 35` prevented process creation
before testing; after environment recovery branch/HEAD were rechecked. Account
quota recovery was not treated as a native R3 authorization.

Local evidence: `/private/tmp/easynet-inventory.iCT6Tq/m3-unit.log`,
`m3-unit-local-protocol.log`, `m3-race.log`, `m3-result.json` in that directory.
These are temporary execution records, not durable release artifacts.

## Repairs and remaining gates

Static review corrected the four-byte frame-header accounting, SSH `none`
credential bypass and local signature verification, hidden high-level client/
session workers, connection-drain ordering, and cancellation-stage assertions.
There were no application code repairs after the first runtime execution.

**An unresolved library qualification remains:** fixed x/crypto handshake failure
has no public join for every internal worker. Source review identifies a possible
16-entry incoming-queue send stall during malicious authentication flooding.
This is a **source inference, not a reproduced failure or a proven fix**. The
passing matrix cannot establish leak-free behavior against arbitrary malicious
SSH peers, repeated long-lived/background use or complete production auth. That
resource-reclamation gate must be resolved before claiming such qualification;
the contract's narrower wording does not resolve the risk.

Still unqualified: real Ubuntu/VPS behavior, personal/external agent behavior and
UI lifetime, durable trust/rotation and credential lifecycle, unattended/background
authentication, deployment/preflight/operation ownership and recovery, other
platforms, GUI/engine/system VPN, signing/distribution and full G0–G6 acceptance.
Generic agent UI may appear only with the explicit request flag; cancellation
cannot promise to dismiss it. CI is configured but was **not remotely run**.
No real VPS, personal credential, Keychain, deployment, engine or native R3 ran.
The known rebuildable VPS is availability evidence, not deployment authorization.

Suggested intensity: **Medium** for frozen implementation; **High** for the next
authentication/resource boundary and real-target acceptance. Exact full-chain
token/cost totals are unavailable; no saving claim is made.
