# Candidate: identity-bound slot lifecycle

Status: abstract single-slot contract, not an actor spawning implementation or authorization mechanism.

A serialized population owner has 64 fixed slots. Each reservation advances the slot's incarnation counter (0..65535, never wraps). A token contains the slot index and incarnation. These identifiers are scoped to the owning ledger instance; an external runtime must also authenticate the ledger instance and child handle. A number or a guest-supplied Boolean is not authority.

| Operation | Before | After | Required runtime fact |
|---|---|---|---|
| Reserve | Free | Reserved | Owner authorizes allocation; generation has headroom |
| Attach | Reserved | Prepared | Creation of the child associated with this incarnation is confirmed |
| Publish | Prepared | Live | Child admission is confirmed |
| Cancel | Reserved | Free | No child exists and no spawn is in flight |
| Retire | Live | Free | Matching child has terminated and resources have been reclaimed |
| Abort | Prepared | Free | Matching unpublished child has terminated and resources have been reclaimed |

All active phases consume a slot, including prepared. An exhausted free slot is permanently unavailable until a separately specified safe ledger replacement; an exhausted active slot still permits cleanup. The model assumes serialization and trustworthy phase-specific runtime witnesses. A failed operation leaves the slot unchanged. It does not prove global population conservation, actual resource reclamation, nonforgeability, runtime synchronization, liveness, or compiler refinement. Do not expose the witness Boolean as a public actor-message authorization mechanism.

## Model replay

Run `z3 -T:30 proofs/identity-slot.smt2`. Expected: 8 UNSAT responses followed by 6 SAT edge witnesses. Some obligations restate transition definitions; SAT controls show individual edges are satisfiable, not that every edge is reachable from a full initial runtime state. Local replay via libz3 4.13.3.0 produced that sequence. Git blob expected: `2c55744a867371a493b70ff5f16d7b535c6e5619`. Hosted CI and implementation refinement remain separate gates.

Next: verify all 64 slots against an independent occupancy oracle, bind the token to a real runtime lifecycle handle, serialize attach/publish/cleanup acknowledgements, and test the unchanged guest across target compilers.
