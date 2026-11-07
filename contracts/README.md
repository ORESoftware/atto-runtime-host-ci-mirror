# Deployment-intent and capability contracts — draft v1

JSON Schema 2020-12 defines the normative deployment JSON ingress shape.
TypeSpec models typed deployment intent and WIT defines proposed component
host imports. These draft files are not an implemented production API.

## Rust-first tests and CI

Run cargo +1.88.0 test --all-targets to exercise the Rust strict decoder,
JSON Schema validation, negative security vectors, boundary cases, and
TypeSpec/WIT member-type drift checks. CI additionally compiles TypeSpec
using tsp and parses both WIT definitions using wasm-tools.

The Rust decoder disallows duplicate keys, nonintegral/nonfinite numbers,
malformed Unicode/UTF-8, and messages over 1 MiB. It validates a request's
shape, **not** a caller's authorization or downloaded artifact integrity.

## Security contracts

A tenant_id field is untrusted request data, not proof of identity. The
cloud host must derive the authorized tenant from the authenticated principal,
reject mismatches, and enforce per-tenant quotas and capability revocation.

Draft v1 ingress additionally requires canonical ASCII `request_id` and
`tenant_id` spellings: 1–128 bytes, beginning with an ASCII letter or digit
and otherwise containing only ASCII letters, digits, underscore or hyphen.
Do not normalize tenant identities on ingress; spaces, separators, control
characters, bidirectional markers and confusable Unicode spellings are denied.
This is a **proposed contract restriction**, not an authorization decision.
WIT's `string` type cannot enforce this grammar; the host must apply the
same policy after decoding WIT/component requests and before any lookup or
file, socket or other tenant resource access. This proposal is a breaking
change for consumers of unrestricted v1 IDs, so released contracts must
retain explicit versioning and compatibility tests.
The artifact_digest pattern is a syntax check; the host must verify the
artifact bytes, signatures, provenance, and compatibility before scheduling.

The capability-authority.wit proposal contains an opaque
deployment-capability resource with a borrowed authorize operation and a
consuming revoke operation. WIT does not by itself enforce authorization,
tenant binding, revocation, or ownership isolation. Only a verified host
implementation with executed negative lifecycle tests can establish these.

All five backend labels describe planned targets, not demonstrated backend
execution. Schema/TypeSpec/WIT parsing and Rust host tests are not a runtime
conformance certificate. Breaking changes require an explicitly versioned
contract and verified released-version compatibility fixtures.

All CI, tests, and validation scripts must remain Rust-first.
