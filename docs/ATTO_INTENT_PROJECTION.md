# Deployment-intent AttoLang scalar projection (proposed)

`contracts/v1/deployment_intent.atto` is a narrow, dependency-free AttoLang
source projection of numeric v1 deployment-intent bounds (version,
memory_bytes, cpu_millis). The canonical JSON Schema, TypeSpec and WIT
remain independently versioned contract artifacts.

`node --test tests/atto_projection.test.mjs` reads the normative JSON Schema,
checks the numeric projection bounds and exercises negative mutation controls.

This is **not** an AttoLang parser/compiled guest, a JSON decoder, backend
selection, tenant authentication, a capability grant, or deployment admission.
All request IDs, digest syntax, backend labels, tenant permissions and cross-
field rules must be checked by trusted ingress separately. Review stacked
dependency PRs before attempting to integrate this projection.
