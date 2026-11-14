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
