"""Actor-owned arena quota admission oracle (not the production runtime ledger)."""

MAX_ARENA_BYTES = (1 << 32) - 1


def reserve_actor_arena(used_bytes, requested_bytes, budget_bytes):
    """Return the new usage only when a 32-bit bounded reservation can be admitted."""
    values = (used_bytes, requested_bytes, budget_bytes)
    if any(type(n) is not int or n < 0 or n > MAX_ARENA_BYTES for n in values):
        raise ValueError("arena values must be unsigned 32-bit-bounded integers")
    if used_bytes > budget_bytes:
        raise ValueError("current usage exceeds budget")
    if requested_bytes > budget_bytes - used_bytes:
        raise OverflowError("actor arena quota exhausted")
    return used_bytes + requested_bytes
