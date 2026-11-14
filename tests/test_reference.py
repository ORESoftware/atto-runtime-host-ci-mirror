import unittest
from contracts.reference import can_advance_deployment, MAX_GENERATION


class DeploymentGenerationTests(unittest.TestCase):
    def test_exact_generation_advances(self):
        self.assertTrue(can_advance_deployment("tenant-a", "tenant-a", 8, 8, 9))

    def test_stale_and_skipped_generations_are_rejected(self):
        self.assertFalse(can_advance_deployment("tenant-a", "tenant-a", 8, 7, 9))
        self.assertFalse(can_advance_deployment("tenant-a", "tenant-a", 8, 8, 10))

    def test_cross_tenant_or_invalid_values_fail_closed(self):
        self.assertFalse(can_advance_deployment("tenant-a", "tenant-b", 8, 8, 9))
        self.assertFalse(can_advance_deployment("tenant-a", "tenant-a", True, 1, 2))
        self.assertFalse(can_advance_deployment("../bad", "../bad", 1, 1, 2))
        self.assertFalse(can_advance_deployment("tenant-a", "tenant-a", MAX_GENERATION, MAX_GENERATION, MAX_GENERATION + 1))

class CanonicalTenantV1Tests(unittest.TestCase):
    def test_native_v1_tenant_namespace_and_length(self):
        for tenant in ("Tenant_42", "A", "0", "T" + "x" * 127):
            with self.subTest(tenant=tenant):
                self.assertTrue(can_advance_deployment(tenant, tenant, 1, 1, 2))
        self.assertFalse(can_advance_deployment("Tenant_42", "tenant_42", 1, 1, 2))
        for tenant in ("", "../tenant", "X" * 129, "é"):
            self.assertFalse(can_advance_deployment(tenant, tenant, 1, 1, 2))

