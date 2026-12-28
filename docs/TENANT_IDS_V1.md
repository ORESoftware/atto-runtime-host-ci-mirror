# AttoCo tenant ID v1 — canonical shared boundary

This is an interoperability contract shared by `atto-cloud-control-plane.rs`,
`atto-identity.rs`, `atto-registry.rs`, `atto-runtime-host.rs`,
`atto-network.rs`, `atto-billing.rs`, `atto-deploy.rs` and the
`atto-durable-objects.atto` hosted reference. The actual authority remains
`contracts/v1/deployment-intent.schema.json` and TypeSpec on the chained
control-plane contract PRs #1 and #2.

**Accepted syntax:** `^[A-Za-z0-9][A-Za-z0-9_-]{0,127}(?![\s\S])`
(1–128 **ASCII bytes**). First character must be ASCII alphanumeric;
subsequent characters may be ASCII alphanumeric, underscore or hyphen.
Uppercase/lowercase and underscores are legal. The absolute-end assertion
rejects trailing newline as well as arbitrary extra bytes. This is an exact
byte identity: never trim, lowercase, Unicode-normalize, URL-decode and
silently reinterpret, or case-fold a tenant ID. `Tenant_42` and
`tenant_42` are distinct keys, not aliases.

The semantic/security precondition is **stronger** than syntax: the authenticated
principal and its scoped grants MUST independently be bound to that exact
tenant ID at the service ingress before any registry read, actor execution,
remote build, egress rule, journal replay or metering. A syntactically valid
string is not a credential or capability. This contract does not authorize
untrusted tenants, implement signed authentication, or prove that any backend
can run guest programs. Do not rely on ID formatting for OS path containment.

Only **tenant IDs** are relaxed. Package IDs, session IDs, actor IDs, event IDs,
deployment IDs and opaque request IDs have their own independent contract
and must not have their validators loosened implicitly. In particular, the
cross-repo M0 libraries still apply tighter syntactic rules for local resource
names and must expose those differences in API documentation.

`tenant-id-v1-vectors.json` supplies agreed acceptance and rejection cases
used in the contract Rust test. The actual service libraries include
mirroring positive/negative Rust tests. Any future grammar change should be a
versioned and coordinated migration, not a silent inter-service behavior
change.

## Deployment request IDs — same syntax, distinct authority

The deployment intent v1 `request_id` field has the same ASCII 1–128-byte
regular-expression syntax as `tenant_id`, but belongs to an independent
idempotency namespace. Build admission, reconciler, alpha deployment and
metering adapters must preserve the exact original request bytes. A billing
event key may use this deployment request ID only when its tenant-scoped
idempotency semantics, period, usage and tariff binding are consistent;
neither the request nor tenant string is an authorization credential.
Different case spellings remain different event identities. Service-local
actor or package IDs retain their own stricter grammars.

## Evidence boundary

After updating a service, rerun actual `cargo test` at its new exact PR head
and record run/job/attempt, executed steps and logs. For stacked PRs, merge
parents first, reconcile children, and repeat exact-head CI. A zero-step CI
job cannot prove contract conformance. The M0 crates are prototypes; native
Rust tests do not establish complete authenticated hosted integration.
