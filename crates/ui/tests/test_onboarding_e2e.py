"""A-UX-01 driven end-to-end against the real state service.

The wizard's own call path (``StarterProfileCreator`` through a real
``Engine``) runs against a freshly spawned daemon in a throwaway XDG tree, so
the test proves what a clean first run actually does: exactly one profile
persists, the marker is written, and no optional capability is silently
enabled. Skips when the daemon binary has not been built.
"""

from __future__ import annotations

import os
import socket
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from stayproductive import paths, service
from stayproductive.apps import DesktopApp
from stayproductive.engine import Engine
from stayproductive.onboarding import (
    GOAL_BY_KEY,
    StarterProfileCreator,
    mark_onboarding_complete,
    onboarding_complete,
    should_show_onboarding,
)


def app(key: str, name: str, desktop_id: str) -> DesktopApp:
    return DesktopApp(key=key, name=name, desktop_id=desktop_id)


STEAM = app("steam", "Steam", "steam.desktop")


class OnboardingEndToEndTest(unittest.TestCase):
    def setUp(self) -> None:
        if service.daemon_binary() is None:
            self.skipTest("stayproductive-daemon binary has not been built")
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.data_home = root / "data"
        self.config_home = root / "config"
        self.runtime = root / "run"
        for directory in (self.data_home, self.config_home, self.runtime):
            directory.mkdir()
        self.state_path = self.data_home / "stayproductive" / "state.json"

        # A custom state file keeps systemd out of the picture (can_manage is
        # false for anything but the default data file) and the XDG overrides
        # keep every optional-capability side effect inside the temp tree.
        env = mock.patch.dict(
            os.environ,
            {
                "STAYPRODUCTIVE_STATE": str(self.state_path),
                "XDG_DATA_HOME": str(self.data_home),
                "XDG_CONFIG_HOME": str(self.config_home),
                "XDG_RUNTIME_DIR": str(self.runtime),
            },
        )
        env.start()
        self.addCleanup(env.stop)

        self.engine = Engine(state_path=str(self.state_path))
        self.addCleanup(self._stop_engine)

    def _stop_engine(self) -> None:
        # The test spawned this daemon directly, so it also reaps it after
        # the shutdown command; waiting for the per-instance socket to
        # disappear proves the process actually stopped.
        child = self.engine._child
        try:
            self.engine.shutdown_service()
        except Exception:  # noqa: BLE001
            pass
        self.engine.close()
        socket_path = paths.default_socket_path(str(self.state_path))
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            probe = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            probe.settimeout(0.2)
            try:
                probe.connect(str(socket_path))
            except OSError:
                break
            finally:
                probe.close()
            time.sleep(0.1)
        else:
            self.fail("the spawned daemon did not stop after the shutdown command")
        if child is not None:
            status = child.wait(timeout=5)
            self.assertEqual(status, 0, "the daemon exits cleanly on shutdown")

    def test_a_ux_01_clean_run_creates_one_profile_and_enables_nothing(self) -> None:
        snapshot = self.engine.snapshot()
        self.assertEqual(snapshot["profiles"], [])
        self.assertTrue(should_show_onboarding(snapshot))

        creator = StarterProfileCreator(self.engine, snapshot)
        goal = GOAL_BY_KEY["work"]
        created = creator.create(
            goal, [STEAM], selected_apps=[STEAM], name="  Work hours  "
        )
        self.assertIsNotNone(created)
        # The run guard keeps a double click or re-entry from adding another.
        self.assertIsNone(
            creator.create(goal, [STEAM], selected_apps=[STEAM], name="Work hours")
        )

        after = self.engine.snapshot()
        profiles = after["profiles"]
        self.assertEqual(
            len(profiles), 1, f"onboarding creates exactly one profile: {profiles}"
        )
        profile = profiles[0]
        self.assertEqual(profile["name"], "Work hours")
        self.assertEqual(profile["activation"], "scheduled")
        self.assertEqual(profile["schedule"]["kind"], "days")
        self.assertEqual(
            profile["schedule"]["days"], ["Mon", "Tue", "Wed", "Thu", "Fri"]
        )
        self.assertEqual(profile["schedule"]["windows"], [{"start": "09:00", "end": "17:00"}])
        self.assertEqual(
            [rule["key"] for rule in profile["apps"]], ["steam"]
        )
        self.assertEqual(
            [site["pattern"] for site in profile["sites"]], list(goal.sites)
        )
        self.assertEqual(profile["keywords"], list(goal.keywords))
        self.assertFalse(profile["strict_eligible"])

        # The marker lands beside the state file and the wizard never
        # auto-shows on the next start.
        self.assertTrue(onboarding_complete(after))
        self.assertFalse(should_show_onboarding(after))

        # No optional capability was silently enabled: autostart untouched,
        # no GNOME extension copied, and no other files appeared in the
        # config tree.
        self.assertNotEqual(
            service.service_state(str(self.state_path)),
            "enabled",
            "autostart must stay off unless the user chose Set up",
        )
        self.assertEqual(
            list(self.config_home.rglob("*")),
            [],
            f"nothing was written to the config tree: {list(self.config_home.rglob('*'))}",
        )
        self.assertFalse(
            (self.data_home / "gnome-shell").exists(),
            "no desktop adapter was installed by completing the wizard",
        )

    def test_a_ux_01_a_marker_with_profiles_never_reboards(self) -> None:
        snapshot = self.engine.snapshot()
        creator = StarterProfileCreator(
            self.engine, snapshot
        )
        creator.create(
            GOAL_BY_KEY["sleep"], [], selected_apps=[], name="Evening wind-down"
        )
        self.assertTrue(mark_onboarding_complete(self.engine.snapshot()))
        later = self.engine.snapshot()
        self.assertEqual(len(later["profiles"]), 1)
        self.assertFalse(should_show_onboarding(later))


if __name__ == "__main__":
    unittest.main()
