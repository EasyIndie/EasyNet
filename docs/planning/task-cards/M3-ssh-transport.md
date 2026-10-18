# M3-ssh-transport — one-operation real SSH observe/probe

Status: **verified within the local component matrix**; 2026-10-18; dependency M1-inventory @875ac34.
Implementation gpt-6.1-sol medium; architecture/security review gpt-6.1-sol high.
Contract: [SSH-transport-v1](../contracts/ssh-transport-v1.md), accepted by root
after independent `ssh_component_design` review; scope and exact commands in
[binding](../task-bindings/M3-ssh-transport.json).

Deliver a real CLI→inventory snapshot→SSH key observation or explicit bounded
read-only probe via a selected agent key. Single-request authority only; no
persistent trust/credential store, personal agent, VPS, deployment, GUI or R3.
Real wire-protocol tests use only owned Unix sockets, in-memory keys and loopback
port-0 listeners. Root reviews source before executing; no worker runtime/network.
Stop on new unresolved trust/secret boundaries or two failed repairs; do not
create another platform or fakeadapter. Full G1-02/03 and MVP gates remain open.

[Result](../task-results/G1/M3-ssh-transport.md): ordinary and race suites,
development build and source hash checks passed. The source-inferred fixed-library
authentication-flood reclamation risk remains unqualified for long-lived/background
production use. This component does not complete milestone M3 or authorize a VPS run.
