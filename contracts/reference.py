"""Reference-only, fail-closed desired-state generation contract.

This is a portable test oracle, not the production control-plane reconciler.
"""
import re

MAX_GENERATION = (1 << 63) - 1
_TENANT = re.compile(r"[A-Za-z0-9][A-Za-z0-9_-]{0,127}\Z")


def _valid_generation(value):
    return type(value) is int and 0 <= value <= MAX_GENERATION


def can_advance_deployment(tenant, request_tenant, current, expected, next_generation):
    """An update is allowed only on the exact tenant and compare-and-swap generation."""
    if not isinstance(tenant, str) or not _TENANT.fullmatch(tenant):
        return False
    if tenant != request_tenant:
        return False
    if not all(_valid_generation(n) for n in (current, expected, next_generation)):
        return False
    return current == expected and current < MAX_GENERATION and next_generation == current + 1
