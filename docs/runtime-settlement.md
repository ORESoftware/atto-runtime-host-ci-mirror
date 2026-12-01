# Runtime settlement boundary (proposed contract)

The existing settlement ledger and private child owner do not authenticate
physical reclamation. A slot is kept occupied until a trusted runtime
authority confirms that the particular incarnation is settled.

A future backend-neutral receipt must bind the runtime instance, actor
identity, incarnation, owner/parent authority, and reserved slot generation.
The runtime, not actor DATA mail or a caller-supplied boolean, issues the
receipt. Consuming it must atomically validate the binding and release exactly
one settling slot. Duplicate, stale, wrong-owner and wrong-slot receipts
must not mutate the ledger.

Issuance requires: no in-flight spawn; no executable turns or continuations;
no outstanding resource loans or leases; completed child and mailbox cleanup;
successful resource release; retirement accounting completed. Incomplete or
ambiguous cleanup must keep the slot quarantined. A healthy completion
observer alone is insufficient.

The pinned Java runtime has host-side retirement barriers, native I/O loan
retirement gates, continuation resource tracking and generation fences.
Those are implementation ingredients, not an existing portable receipt API.
No guest-level receipt syntax or backend certification is asserted here.

Acceptance: real initialization failure, successful cleanup and deliberately
incomplete cleanup, duplicate delivery, wrong identity and generation,
concurrent cancellation/retirement, replacement only after validated receipt,
and exact-source execution independently on each supported backend.
