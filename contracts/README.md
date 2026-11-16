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
