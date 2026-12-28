# Deployment-intent and capability contracts — draft v1

JSON Schema 2020-12 defines the normative deployment JSON ingress shape.
TypeSpec models typed deployment intent and WIT defines proposed component
host imports. These draft files are not an implemented production API.

## Long-lived connection gateway intent v1 (additive proposal)

`v1/connection-gateway-intent.schema.json`, `v1/connection-gateway-intent.tsp`, and
`v1/connection-gateway-intent.wit` define a separate provider-specific intent for
a persistent connection edge plus an ephemeral worker bridge. It does not change
the existing generic deployment-intent v1 shape.

The contract admits four ingress/service combinations and supports two worker-dispatch modes for each (eight coherent profiles):
- AWS raw TCP: ECS/Fargate + NLB with either SQS event-source mapping -> Lambda or an Atto-resident SQS pull dispatcher -> Lambda.
- AWS managed WebSocket: API Gateway WebSocket with either SQS event-source mapping -> Lambda or an Atto-resident SQS pull dispatcher -> Lambda.
- GCP raw TCP: GKE + external TCP load balancing with either Pub/Sub push -> Cloud Run or an Atto-resident Pub/Sub pull dispatcher -> Cloud Run.
- GCP managed WebSocket: Cloud Run WebSocket with either Pub/Sub push -> Cloud Run worker or an Atto-resident Pub/Sub pull dispatcher -> Cloud Run worker.

The schema rejects cross-provider pairings and requires `raw_listener_min_replicas >= 1` for raw TCP (0 for managed WebSocket) plus `queue_dispatcher_min_replicas >= 1` for Atto-resident pull (0 for provider-managed triggers). It also bounds connections, frame size, in-flight requests, and heartbeat interval, with opaque
host-managed TLS/reply-channel profile IDs. It carries no private key, credential,
queue URL or arbitrary worker URL. A syntactically valid tenant ID still requires
independent principal-to-tenant authorization.

This is a control-plane request shape only. It does not create cloud resources,
implement listeners or workers, authorize a caller, or certify an AttoLang guest.
The Rust test suite checks JSON Schema and TypeSpec/WIT field projection plus
negative provider-pairing and resource-boundary cases.

## Connection gateway dispatch choices

The versioned connection-gateway intent distinguishes provider-managed triggers from an Atto-resident pull dispatcher. SQS event-source/Lambda and Pub/Sub push/Cloud Run are managed activation modes. SQS-pull/Lambda and Pub/Sub-pull/Cloud Run require a continuously running ChannelActor/dispatcher with a nonzero minimum replica count. A zero-replica process cannot consume a pull queue.

This is separate from the raw TCP listener's minimum serving replicas: managed WebSocket ingress may use zero Atto raw-listener replicas while still using an Atto-resident queue dispatcher if the pull mode is selected.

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
