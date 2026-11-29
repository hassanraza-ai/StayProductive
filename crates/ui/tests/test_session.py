"""Session forwarding transitions; no display or system bus required."""

from __future__ import annotations

import unittest

from stayproductive.session import forward_commands


class ForwardCommandsTest(unittest.TestCase):
    def test_only_transitions_produce_commands(self) -> None:
        self.assertEqual(forward_commands((False, False), (False, False)), [])
        self.assertEqual(forward_commands((True, True), (True, True)), [])

    def test_lock_and_suspend_forward_separately(self) -> None:
        self.assertEqual(
            forward_commands((False, False), (True, False)), ["session_locked"]
        )
        self.assertEqual(
            forward_commands((False, False), (False, True)), ["session_suspended"]
        )
        # Suspension implies a lock a moment later; each gets its own event.
        self.assertEqual(
            forward_commands((False, True), (True, True)), ["session_locked"]
        )

    def test_resume_and_unlock_order(self) -> None:
        self.assertEqual(
            forward_commands((True, True), (False, False)),
            ["session_resumed", "session_unlocked"],
        )

    def test_an_unlock_is_exactly_one_pickup(self) -> None:
        # A throttled LockedHint refresh that re-reads the same state must
        # not record a second unlock (A-PLAT-09: no false pickups).
        self.assertEqual(forward_commands((True, False), (True, False)), [])
        self.assertEqual(
            forward_commands((True, False), (False, False)), ["session_unlocked"]
        )
        self.assertEqual(forward_commands((False, False), (False, False)), [])


if __name__ == "__main__":
    unittest.main()
