# SSH-transport-v1 — one-operation observe/probe increment

2026-10-18; root accepted after `ssh_component_design` R Sol high review, frozen after M1
`875ac34`. One vertical package, `M3-ssh-transport`; no implementation or runtime
acceptance follows from this document. It exercises the real transport used by
the controller, rather than adding another fake adapter or language PoC.

## Scope and retained gates

Initially ordinary-user **darwin/arm64**, Go **1.27.2**, with the qualified M1
inventory and its existing platform/storage restrictions. Other platforms refuse
before creating state, networking or contacting an agent. Inventory remains
read-only throughout this package.

The component offers one explicit host-key observation or one explicitly
authorized, fixed read-only SSH probe of an ExistingServer snapshot. Authorization
and all bindings exist only in that request. There is no persistent credential
store, device identity service, trust enrollment, known-hosts import, rotation,
background connection, deployment, automatic retry or recovery engine.

This component does not complete ADR-003 trust/credential lifecycle or G1-02/03,
qualify a personal agent, or establish complete production authentication.
ADR-004's production secret-vault, no-UI locked-store, sandbox/ACL,
signing/update/export/recovery and other-platform gates remain open. Selecting a
signing-agent protocol for this component does not select or bypass a production
secret-vault backend. Deployment and unattended use stay gated on the missing
trust, credential, authorization, operation ownership and recovery contracts.

## CLI and immutable request binding

Keep the existing `--version` and inventory commands. New commands require an
explicit existing M1 state directory; no implicit HOME, SSH config, environment
agent, key file, Keychain or known-hosts lookup:

```text
easynet-controller --state-dir /absolute/private/inventory ssh observe ID --expected-generation N
easynet-controller --state-dir /absolute/private/inventory ssh probe ID --expected-generation N --credential-ref cred_... --expected-host-key-sha256 SHA256:... --confirm-host-key --agent-socket /absolute/private/agent/socket --agent-key-sha256 SHA256:... --allow-agent-confirmation
```

Both commands may accept `--timeout D`: default 5 seconds, positive and at most
15 seconds. The earlier caller-context deadline wins. No unbounded mode exists.
Reject duplicate/unknown flags, extra positional inputs, malformed or missing
values and unsupported combinations. Every probe binding/confirmation flag above
is mandatory; absence refuses before any network or agent interaction.
`observe` rejects agent and probe-authorization flags.

Read and validate the M1 snapshot before networking. Missing targets and a
generation differing from `--expected-generation` refuse without networking.
The application service captures an immutable target, its generation and its
resolved SSH host/port/user values from that snapshot. Do not retain an inventory
lock while connecting. Later inventory changes cannot redirect the request; the
result identifies its original target ID and generation. This is snapshot
binding, not a deployment approval or a guarantee that inventory remains current.

Probe requires the supplied syntactically valid credentialRef to equal that
target's reference exactly. This is an explicit request binding, not proof of
stored credential existence, ownership or lifecycle. The socket and selected key
are supplied independently for this one request and never persisted to inventory.
References, host/user and port cannot become shell fragments or SSH options.

Minimal application API, with typed validated request/result values:

```go
Observe(ctx context.Context, target TargetSnapshot) (ObservedHostKey, error)
Probe(ctx context.Context, request ProbeRequest) (ProbeResult, error)
```

`TargetSnapshot` holds the validated immutable target and generation.
`ProbeRequest` adds credentialRef, canonical SHA256 host-key fingerprint, explicit
one-operation host-key confirmation, explicit socket, canonical SHA256 agent-key
fingerprint, agent-confirmation permission and bounded timeout. No API accepts a
command, shell script, SSH option list, agent client supplied by imports, or
arbitrary result payload. Validation also occurs at the service boundary, not
only in the CLI. Runtime facts are not inferred from target privilege declarations.

## Host observation and one-operation trust

`observe` performs real SSH key exchange only far enough to receive and validate
the server host key. Its host-key callback records the algorithm/fingerprint and
deliberately terminates the handshake with an internal sentinel before userauth.
Only that observed-key path produces successful `observed-untrusted`; timeout,
protocol failure or another error does not become a successful observation.
No agent is contacted and no authentication request is sent.

Probe accepts only the exact supplied expected host-key fingerprint after actual
key exchange. The callback must succeed **before** any agent socket connection,
List or Sign. Use lazy credential resolution after that callback; do not open an
agent eagerly while constructing SSH configuration. A mismatch returns fixed
`hostkey-mismatch`, with zero agent interaction and zero authentication.

Fingerprints use canonical `ssh.FingerprintSHA256` encoding; validate shape and
canonical round trip rather than accepting arbitrary display strings. First
increment supports Ed25519 host keys and Ed25519 client authentication only, with
an explicit host-key algorithm allowlist. No fallback host algorithm or client key.

The CLI's explicit confirmation acknowledges the expected identity for this one
connection. An independently checked expected fingerprint can support that
operator decision; typing an observed fingerprint is only one-operation TOFU.
Neither is recorded as durable trust. Observe output must never automatically
authorize probe or be presented as verified identity. Without historical device
trust, this package detects mismatch with the supplied pin, not all historical
changed-key events; it must not call this complete changed-key/rotation protection.
Future GUI/background integration must implement the accepted trusted-local-UI
trust ceremony and persistent lifecycle before claiming those capabilities.

## Explicit agent source and bounded protocol

No default `SSH_AUTH_SOCK`, personal key, SSH config, Keychain or agent forwarding.
Resolve only the explicitly selected Unix socket after host-key match. Require
an absolute clean path without NUL, a current-UID-owned socket and a current-UID
private parent directory mode 0700. Apply the M1 private path/ancestor/ACL guards,
reject symlinks and unsafe/unknown ownership or ACL state, and require socket mode
to grant no permissions to other users. Recheck socket identity/device/inode and
its guarded parent before/after dialing; changed identity refuses. These are
limited local filesystem checks, not proof of agent executable identity,
hardware binding or safety against hostile same-UID races/processes.

The controller owns a fresh connection for this request. Agent response frames
are at most **8192 bytes** each, cumulative response bytes at most **16384**, and
cumulative writes at most **8192** bytes, including protocol framing. Read and
check each four-byte length header before exposing it to
`golang.org/x/crypto/ssh/agent.NewClient`, so an attacker-controlled size cannot
cause that client to allocate the advertised frame first. Invalid framing,
oversize/truncated responses, accounting overflow and limit exhaustion close the
owned connection and fail. Limits cover List, Sign and error responses together;
deadlines apply while reading headers as well as bodies and writes.

List yields public identities only; do not log/return comments or unselected
identities. Select exactly the supplied fingerprint and require its parsed key
to be Ed25519. Missing, duplicate/ambiguous or unsupported selection refuses.
Expose only the selected signer to SSH authentication. Refusal, locked/empty
agent, missing key, expired key and unavailable agent fail closed without another
key, socket, password, file or remote-policy fallback. Generic agent responses
cannot reliably distinguish all these causes: use `credential-unavailable` rather
than inventing precise locked/expiry evidence. Do not add/remove keys, unlock an
agent, enroll remote authorization or request an agent extension.

Prevalidate identities-answer key count before exposing that frame to the upstream
decoder: at most 32 and no greater than the number of minimal entries fitting the
actual frame. A small frame claiming millions of keys must not cause upstream
`List` to allocate its advertised slice. Do not call `Signers()` to select all keys;
provide only the exact chosen public key's signer.

Generic agents may display their own confirmation UI. Mandatory
`--allow-agent-confirmation` explicitly permits that possibility for this request;
it does not certify the agent or grant permission for arbitrary signing. Without
the flag, refuse before networking. There is no claimed no-UI mode. Timeout or
cancel closes the controller's connection and joins its workers; it does not
promise to dismiss UI or stop work inside an external agent process.

## Fixed probe, deadlines and outcomes

The sole command is the exact implementation constant:

```text
LC_ALL=C /usr/bin/id -u
```

No caller command, environment request, shell/PTY, subsystem, forwarding, sudo,
upload or privilege fallback. Opening the SSH session sends only the fixed exec
request. A named `root` account or inventory privilege does not prove EUID 0;
the parsed UID is an observation, not deployment privilege qualification.

The absolute operation deadline and caller cancellation cover DNS/dial,
host-key exchange, agent List/Sign, authentication, session setup, exec, output,
completion and application-owned cleanup. Cancellation takes ownership of closing
both SSH and agent connections. Every application-created worker and output drain
is explicitly joined before return; use exclusive per-request resources and no
detached application cleanup. Tests must establish bounded behavior through actual
blocked I/O, not only context checks.

The fixed SSH library does not expose a join for every internal handshake worker.
Its `NewClientConn` failure path closes the raw connection and returns no `Conn`
to wait on (`ssh/client.go:83–86`). Source review also identifies a potential
authentication-flood failure: `ssh/handshake.go` sends into a 16-entry incoming
queue without a cancellation select; if the consumer exits while that queue is
full, raw socket close alone may leave a library worker blocked. This is a source
inference, not a reproduced fault or a proven leak-free teardown. This package's
synthetic blocked-I/O evidence must not be generalized to arbitrary malicious SSH
peers, repeated long-lived/background use or complete production authentication.
That library resource-reclamation qualification remains an explicit gate before
such use; do not vendor a new runtime or claim it resolved by changing wording.

Stdout and stderr share a race-safe **4096-byte combined** cap. Exceeding it closes
the owned session/client and remains failure even if a valid UID prefix appeared.
Success requires fully drained streams, successful remote exit, empty stderr and
stdout containing exactly one newline-terminated canonical decimal UID line.
Accept `0` or a nonzero-leading decimal value fitting uint32; reject whitespace,
signs, leading zeroes, CR, extra lines/bytes, missing newline and overflow. Return
only the parsed UID, never raw output. Fixed command/parse success is not a
deployment receipt, preflight pass or VPN connectivity proof.

Before exec may have been sent, failures use fixed pre-dispatch errors. Once exec
may have been dispatched, timeout, cancel, output/parse/remote-exit failure or
observation loss returns `probe-outcome-unknown`; do not claim remote cancellation
or no execution and do not retry. Even a failed Start can lose its acknowledgment,
so Start error alone cannot establish non-dispatch. This read-only component has
no durable operation owner or journal and must not fabricate either. A fresh
explicit operator request is a separate intent, never automatic replay.

## Output and errors

Emit one bounded JSON result. Observe contains only targetId, generation, status
`observed-untrusted`, host-key algorithm and canonical fingerprint. Probe contains
only targetId, generation, status `success` and numeric UID. Do not emit host
banners, public-key comments, raw SSH/agent output, paths, environment, raw errors
or credentials. Errors are fixed codes without user input interpolation:
`invalid-request`, `unsupported-platform`, `target-not-found`,
`generation-conflict`, `credential-reference-mismatch`, `hostkey-mismatch`,
`unsupported-host-key`, `credential-unavailable`, `unsafe-agent-socket`,
`agent-protocol-limit`, `connection-failed`, `deadline-exceeded`, `cancelled`,
`probe-outcome-unknown`, and `output-failed`; existing fixed inventory errors may
propagate. Classifications after possible dispatch take unknown precedence.
Result encoding/write failures never silently succeed or trigger another probe.

## Dependencies and bounded implementation

Pin [golang.org/x/crypto v0.58.0](https://pkg.go.dev/golang.org/x/crypto@v0.58.0/ssh), official proxy metadata dated 2026-10-09,
commit `8fdf07b3114278fb3b78c1cf1814e08bd851eb4c`; module
sum `h1:COkYLr4k7nDI4r6QtMML2AfzeIswWHAJthLS6K/M/54=` and go.mod sum
`h1:Xh+kl5A+M0gMiWDytH2Hhr5Z7WbNCpv/eB/EFgfSk+w=` were checksum-database verified.
Pin its required `golang.org/x/sys v0.49.0`, commit
`b6b8557e8e2974925aec7a136ba0e323eedc5f43`, sum
`h1:XbzkgYJHdqh/8m2Uu0W/dQv8nktxx4BFHp1M0gROTXA=` and go.mod sum
`h1:hNLxWAXmnKAxqDtdwIYC4bM9oQPEecfsnNMuSxOs3og=`; no own module requirements.
Uncompiled x/crypto sibling packages may declare other modules; any additional
resolved source must be separately pinned/reviewed, not fetched by test execution. Keep Go
1.27.2 and existing pinned M1 SQLite. Include BSD-3-Clause dependency notices;
review actual dependency/license closure, rather than inheriting PoC acceptance.
No network dependency resolution occurs during implementation/test execution.

Allowed application files are
`controller/internal/sshtransport/model.go`, `transport.go`, `agent.go`, their
corresponding `_test.go` files, and
`controller/cmd/easynet-controller/main.go` / `main_test.go`. A minimal extraction
to `controller/internal/privatepath/guard.go` and its test is allowed to
reuse the existing M1 path/ACL guards; `controller/internal/inventory/store.go`
and its test may change only as necessary to consume that unchanged shared guard.
Do not duplicate the native C ACL code or weaken M1's accepted path/storage rules.
Necessary go.mod/go.sum, controller Makefile/README/THIRD_PARTY_NOTICES and
existing controller CI updates belong to this same reviewed vertical package.
No PoC/native experiment, Bash deployment, GUI framework or engine changes.

## Required real protocol evidence

Root reviews the source and exact runtime binding before executing the package.
Tests use only owned temporary private directories/Unix sockets, generated
in-memory Ed25519 keys, synthetic usernames, and `127.0.0.1` port-0 SSH listeners.
Use a real agent wire-protocol endpoint and Go `ssh.NewServerConn`; no system
sshd, OS user/PAM, shell subprocess, personal agent/key/Keychain, real VPS,
Security-framework experiment, candidate/native/R3 or deployment operation.
The fixture accepts only the fixed command and returns fixed bytes; this proves
transport command bytes, not real Ubuntu execution.

Required assertions include CLI through real M1 inventory snapshot into transport;
matching signed-key auth and UID success; missing flags/generation/ref failures
with zero network; observe real key exchange with zero userauth/agent contact;
pin mismatch with zero agent contact/authentication; only selected key signing;
wrong/missing/locked/refused/unsupported key and socket/path/ACL/identity failures;
malicious agent lengths refused before body allocation; frame/cumulative/write
limits; fixed command exactly once and prohibited request absence; handshake,
agent List/Sign, auth and session blocked-I/O deadlines/cancellation; stdout/stderr
combined cap and strict UID parsing; conservative dispatch uncertainty; joined
cleanup and no replay. Independent fixture counters establish order and effects,
not only client return codes. Preserve M1 tests and inventory read purity.

Owned local-network protocol testing qualifies only this component on the stated
host. Personal agent qualification, real Ubuntu/VPS read-only behavior, full
credential/trust lifecycle, GUI/system VPN and signed distribution remain separate
acceptance gates; no real external input is needed for this bounded package.
