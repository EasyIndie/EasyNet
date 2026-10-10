# Native engine exact experiment input contract

Date: 2026-10-10. Branch: `codex/feature/self-hosted-byos-byoc`.
Status: **source-input frozen / behavior-unqualified**; independent R successor review.
This freezes deterministic experiment inputs and required predicates, not parser acceptance,
engine effects, product configuration, GUI readiness, runtime permission or an engine/framework ADR.
It supersedes only the engine-config proposal in [source preparation](native-gui-engine-contract.md);
that document's remaining planned state and all guardian/Q-B/GUI gates stay in force.
Old [C source facts](native-engine-source-facts.md) remain scope-exceeded; their grant is closed.

## Retrieval boundary and provenance

Official primary source only: `SagerNet/sing-box`, exact `v1.14.2`.
Two Contents metadata responses: [option](https://api.github.com/repos/SagerNet/sing-box/contents/option?ref=v1.14.2)
53,383B and [route](https://api.github.com/repos/SagerNet/sing-box/contents/route?ref=v1.14.2)21,306B.
New-source plan was fixed before source retrieval: the eight entries below, total76,198B.
Budget consumed2/2 metadata (each≤64KiB),8/8 new inert files (each≤128KiB; total≤384KiB).
No further source lookup is authorized here. No alternate version, website docs, binary, SDK,
source execution/import, engine, GUI, test, credential, guest, commit or push operation occurred.
All seven prior cached files were mechanically rechecked against their existing byte/SHA/blob ledger;
none was fetched again. Reuse does not erase the old4→7 failure or reset any old runtime grant.
Toolstore cumulative ledger and retained copies: `/tmp/easynet-native-engine-successor/retrieval-ledger.json`;
each source local path is that directory plus its tag path with `/` replaced by `--`.
Metadata SHA256: option`caf167ac843c559251a9695088d92c1e54609a819cb850ca67873cd828c94940`;
route`2da576902f7b11ec6e89b580ef929cf2d093d20f37e42928280367c2e561356a`.

| Tag path | Bytes | Git blob ID | SHA256 | Blob authority |
|---|---:|---|---|---|
| `option/simple.go` | 1275 | `43cbb2c6c1ec17fd4210d1a021c6b447e6c4dad2` | `438e5ad73e30070ec270eeaed5f1cfa0faed6d9dc7616ac859736111fb807452` | API match |
| `option/options.go` | 4602 | `b2116d3488104a55012fceb79accf10cee4fa8a4` | `fbea921683615f999e881c25700af737d662a8bd03cdb441c643e0655dd40ac2` | API match |
| `constant/proxy.go` | 2940 | `d42e5d92b9445d7dd32e59e52b4d5f7326c7e05b` | `9da872cbcb38e475f5435f426969e0b4e39b5588cc5690a3cb7226a51a12d317` | computed |
| `route/route.go` | 31960 | `62f1c8650b4daa38eb8d4b97f3504abba053518f` | `6f26cb2a37223cf029dd1b7d2d74aa3082e3cf1ed74e0f7f51c0e481c4d68c25` | API match |
| `route/rule/rule_default.go` | 11366 | `3aef4a1c8b62411045c9ecb35f1415eefc42d7ff` | `8964e87c3497e5f3cf986ca908d67a149e06f8afdcf9de0d697c4afff5528737` | computed |
| `route/rule/rule_item_cidr.go` | 2452 | `9780a8ec432f3872726755778c7677ec2f9cf05d` | `930cbe25f842dd4f7ee15687f006ecb0c7d1f99ecebf9c53170a933417353eff` | computed |
| `route/rule/rule_item_port.go` | 996 | `af166ee640f4319ea2fbdb704b4b1d473754d268` | `1f7d1cb38ca1c2f1ef3b4cb59a5cb62e97cd2e62cdf3408b0204b08c1301ca0a` | computed |
| `route/rule/rule_action.go` | 20607 | `cb6561181b2da67dbb33790af47065c79b05e0aa` | `a3c0f3a3923fca058f868722e45148c507cc2927ee39755f968b3e0c45ef2f0b` | computed |

For every row use `https://api.github.com/repos/SagerNet/sing-box/contents/<tag path>?ref=v1.14.2`.
The connector returned decoded file Contents text. “API match” means computed Git blob ID
matches the directory metadata; “computed” means identity derived from that exact tagged text,
not an independently returned upstream blob ID. SHA/bytes cover exact retained text.
Storage's extra patch newline was removed mechanically before hash checks; no source changed.

## Frozen fixture interface and deterministic JSON

The pure validator accepts strict ASCII JSON≤1024B with exactly four unique keys:
`version` integer1; `socks_port`, `echo_port` distinct integers1024..65535;
`nonce` exactly32 lowercase hexadecimal ASCII characters, newly generated per generation.
Reject duplicate/unknown/missing keys, null/bool/fraction/exponent/string ports, trailing JSON,
noncanonical numeric spelling, same/zero/out-of-range ports, malformed or reused nonce.
Permit any key order and JSON ASCII whitespace outside strings. Keys/nonce must be literal
ASCII with no escapes: reject every backslash byte, including Unicode or equivalent key escapes.
This conservative finite grammar has no existing consumer; a bounded recognizer may implement it.
Nonce reuse means membership in the explicit read-only `consumedNonces: Set<String>` snapshot.
No hidden global state or parser mutation; the later serialized controller owns atomic nonce
reservation/registration and supplies that snapshot. Parsing alone never registers a nonce.
Refusal is finite `invalid_fixture` before config publication/spawn; no partial defaulting.
This is a lab input contract, not a sing-box schema. Paths/hash/runToken/generation ownership
remain in the separately reviewed admission/guardian contract, never supplied as free config text.
Illustrative synthetic JSON; replace only ports/nonce with admitted owned values at experiment time:

```json
{"version":1,"socks_port":31080,"echo_port":31081,"nonce":"0123456789abcdef0123456789abcdef"}
```

Renderer emits exactly the following structure (these ports are illustrative, not deployment values).
Only `listen_port`←`socks_port` and first rule `port[0]`←`echo_port` vary.
Nonce belongs to the owned HTTP echo request/response, never an engine config field.

```json
{
  "inbounds": [
    {"type":"socks","tag":"owned-socks","listen":"127.0.0.1","listen_port":31080}
  ],
  "outbounds": [
    {"type":"direct","tag":"owned-direct"}
  ],
  "route": {
    "rules": [
      {
        "inbound":["owned-socks"],"network":["tcp"],
        "ip_cidr":["127.0.0.1/32"],"port":[31081],
        "action":"route","outbound":"owned-direct"
      },
      {"action":"reject","method":"default","no_drop":true}
    ]
  }
}
```

Serialize stable UTF-8 JSON≤4096B with no duplicate/extra keys, then admit its exact bytes/hash.
One inbound, one outbound, ordered two rules. Final reject is an explicit catch-all rule,
not `route.final` (which references an outbound), not a deprecated block outbound.
No DNS/upstream/domain resolver, NTP, subscription, service, experimental API, rule-set/download,
sniff/resolve/override, TUN, system proxy, interface detection, route installation or auth fields.
No direct-action substitution: use `action:"route"` with named direct outbound.
Exact experimental intent: TCP numeric SOCKS5 CONNECT127.0.0.1:echo_port only;
all other targets/protocols must be rejected. This intent is not recorded as runtime fact.

## Source justification and finite unknowns

- [constant/proxy.go:L7-L13](https://github.com/SagerNet/sing-box/blob/v1.14.2/constant/proxy.go#L7-L13)
  gives `direct`/`socks` type strings; [option/simple.go:L8-L12](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/simple.go#L8-L12)
  gives SOCKS ListenOptions/users/domain_resolver, with system proxy only in HTTP/mixed options.
  Cached [inbound:L22-L56](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/inbound.go#L22-L56)
  supplies type/tag/registry dispatch; L79-L82 gives listen=*badoption.Addr and uint16 port.
- [options:L14-L48](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/options.go#L14-L48)
  gives top-level inbounds/outbounds/route and strict unknown-field decoder.
  Cached [outbound:L22-L55](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/outbound.go#L22-L55)
  gives type/tag/registry dispatch; [direct:L17-L38](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/direct.go#L17-L38)
  supplies direct options and rejects removed override fields.
- Cached [rule:L139-L165](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/rule.go#L139-L165)
  and [rule_action:L62-L98](https://github.com/SagerNet/sing-box/blob/v1.14.2/option/rule_action.go#L62-L98)
  give matcher/action fields. [CIDR:L23-L38](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/rule/rule_item_cidr.go#L23-L38)
  parses numeric prefix/address; L90-L96 checks destination address.
  [port:L18-L35](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/rule/rule_item_port.go#L18-L35)
  checks destination port. [rule_default:L146-L181](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/rule/rule_default.go#L146-L181)
  assembles separate destination CIDR/port groups.
- [route:L606-L694](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/route.go#L606-L694)
  visits rules in order and terminates on route/reject/hijack-dns; direct is not in that
  terminal list. [route:L114-L147](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/route.go#L114-L147)
  selects named outbound or returns reject error. [action:L471-L488](https://github.com/SagerNet/sing-box/blob/v1.14.2/route/rule/rule_action.go#L471-L488)
  gives default rejection and no_drop behavior; cached action decoderL291-L319 admits these fields.
- Still unqualified: badoption.Addr literal decoding; binary registry binding to SOCKS/direct;
  abstractDefaultRule conjunction and unconditional catch-all; actual direct dialing and
  SOCKS listener/UDP/default resolver behavior. They do not require unbounded transitive source
  research to freeze these exact experimental inputs. Real pinned CLI check plus positive/negative
  predicates below must resolve them before any behavior PASS; failure blocks reuse.
- DNS defaults remain unknown. Omission of DNS and numeric CONNECT are a bounded strategy,
  not proof that all resolver paths are inert. Under already qualified default-deny Q-B,
  actual listener/connection/file/system effects and denied attempts must be reported.
  Any unexpected DNS/upstream access, extra listener or system change fails this fixture;
  successful nonce alone cannot certify effects. No DNS server is added to make it pass.

## Next single implementation card — planned, conditional source only

ID `NATIVE-ENGINE-INPUT-1`; role C; status planned until root/R binding accepts this version.
Goal: pure bounded fixture validation plus exact config rendering, no launch or upstream parsing.
Inputs: this contract's fixture/JSON/refusal sections and native GUI source-package interface only.
Proposed writes: `native-lab/Lifecycle.swift` (only fixture/renderer section≤180lines/12KiB),
`native-lab/Tests/LifecycleTests.swift` (only offline fixture/renderer cases≤250lines/16KiB),
relative to this document. Existing unrelated source must be preserved; no new package/driver.
Interface: `parseEngineFixture(Data, consumedNonces: Set<String>) -> FixtureSpec` or `invalid_fixture`;
`renderEngineConfig(FixtureSpec) -> Data` returns bounded exact structure, never raw user config.
`FixtureSpec` has immutable fields and a private initializer reachable only by its validation
factory; callers cannot construct unchecked values. Renderer rechecks ports/nonce shape and
fails `invalid_fixture` on violation; freshness belongs to the snapshot/controller boundary.
Cases: valid two-port input yields exact whitelist/ordered rules; each refusal above yields
no config; echo port/nonce change affects only assigned fields/request fixture.
Binding must freeze exact existing source hashes and permitted section writes before ready.
Validation is source/diff and offline checks only under a separate exact compiler/test grant;
this card itself grants no SDK/import/test/build/runtime operation.

## Preconditions for later executable qualification

Mandatory new source freezes before implementation/launch: exact pinned CLI check/run argv,
foreground/exit semantics and binary/archive provenance/admission; guardian identity/group/EOF/
reaping protocol; Q-B syntax/inherited child denial/GUI allowances/owned read-write-network manifest.
These are separate bounded cards. CLI command spelling is deliberately not invented here.
Only after those gates and an explicit runtime grant may actual pinned CLI check qualify this JSON.
Then require SOCKS5 greeting+ATYP IPv4 CONNECT+HTTP exact active nonce; reject same IP/wrong port,
different numeric IP/same port, domain target, IPv6 and UDP with bounded failure/no echo delivery.
All probes use owned loopback fixtures or reviewed synthetic denied destinations, no public target.
Retain the complete common lifecycle/UI/guardian suite in [source preparation](native-gui-engine-contract.md):
Stop, three reusable-port cycles, crash/Restart, duplicate/stale Connect, both Cancel timings,
invalid config/occupied port, hang/flood/deadlines, window close, forced host crash, harness
failure/cancel/EOF; per-case identities, output/drain/reap/FD/group/ports/files/effects evidence.
Actual visible foreground own-window actions/render hashes and admission negative controls remain.
Q-B external/sibling decoy reads+writes, child inheritance and no-daemon denial remain mandatory.
Headless check/source facts cannot prove visible UI, engine effects, Q-NE, fullG0 or final ADR.
Signing/profile/consent, real protocol clients, all G0–G6 and final main gates remain unchanged.
