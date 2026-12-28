# Canonical supervisor admission M1

This change composes (does not replace) the existing M0 LocalEpochAuthority
and FencedTenantBudget.

- The local protected, fsynced per-tenant epoch journal is the single
  host-process incarnation authority. Every mutation remains fenced by it.
- A separately provisioned Ed25519 public key verifies the canonical
  attoepoch1 permit emitted by durable-objects M1.
- The actor generation is compared to the independently authenticated
  durable-object snapshot supplied by the trusted control-plane adapter.
  It is not extracted and trusted from the signed permit alone.
- FencedTenantBudget::open_supervised enables signed admission, and start
  refuses all unsupervised fallback. start_verified is the only activation
  path in this mode.
- Allocation, retirement and accounting continue to use the same
  FencedTenantBudget and TenantBudget. No second supervisor or quota manager
  is introduced.

The tests share exact signed bytes with durable-objects M1. The trusted
expected generation, key provisioning, trusted clock and durable tail
authority remain caller dependencies. The reference is Linux Unix-local
host code and advisory locking protects only cooperating processes. It
does not prove cross-machine consensus, native actor heaps, compiled .atto
execution or production certification.
