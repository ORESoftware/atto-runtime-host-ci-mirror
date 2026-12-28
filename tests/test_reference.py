import unittest
from contracts.reference import reserve_actor_arena, MAX_ARENA_BYTES


class ArenaQuotaTests(unittest.TestCase):
    def test_exact_budget_admission(self):
        self.assertEqual(reserve_actor_arena(12, 8, 20), 20)
        self.assertEqual(reserve_actor_arena(0, 0, 1), 0)

    def test_exhausted_budget_is_atomic_rejection(self):
        with self.assertRaises(OverflowError):
            reserve_actor_arena(12, 9, 20)

    def test_bool_negative_and_over32_are_rejected(self):
        for value in (-1, True, MAX_ARENA_BYTES + 1):
            with self.subTest(value=value), self.assertRaises(ValueError):
                reserve_actor_arena(0, value, MAX_ARENA_BYTES)
        with self.assertRaises(ValueError):
            reserve_actor_arena(11, 0, 10)
