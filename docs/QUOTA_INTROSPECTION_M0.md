# Logical quota introspection (M0)

`TenantBudget::remaining_tenant_bytes()` and
`TenantBudget::actor_charged_bytes(&ActorHandle)` expose
current **logical eight-byte-rounded** charges for scheduling and quota
diagnostics.

The per-actor query requires an active opaque handle issued by this exact
budget instance and actor generation. Retired and cross-instance handles
return `Denial::StaleHandle`. Failed admission cannot change a snapshot.

These helpers do not expose or protect physical memory, authenticate
external callers, provide zero-GC execution or authorize cross-tenant
inspection. The host must enforce tenant identity before granting access
to its budget instance.
