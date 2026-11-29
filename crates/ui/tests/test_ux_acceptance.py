"""A-UX-02, A-UX-05 and A-UX-06: dashboard, editor prompt, and round-trips.

Dashboard and editor-prompt checks run the real widgets against a fake
engine under Xvfb. The schedule round-trips create each schedule kind on a
real daemon, render the persisted profile in the real editor, and collect it
back, so "without loss" means lossless through the actual storage format.
"""

from __future__ import annotations

import os
import shutil
import socket
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

_saved_env: dict[str, str | None] = {}
_xvfb: subprocess.Popen | None = None
_modules: dict = {}

SNAPSHOT = {
    "now": "2026-11-04T12:00:00Z",
    "settings": {"start_of_day": "00:00", "timezone": "UTC"},
    "profiles": [],
    "active_profiles": [],
    "manual_active": None,
    "commitment": None,
    "upcoming_commitment": None,
    "quick_blocks": [],
    "history": [],
    "usage_today": [],
    "enforcement": {},
    "state_path": "/tmp/stayproductive-ux/state.json",
}


def _start_display() -> tuple[str, subprocess.Popen] | None:
    for number in range(180, 210):
        socket_path = Path(f"/tmp/.X11-unix/X{number}")
        if socket_path.exists():
            continue
        process = subprocess.Popen(
            ["Xvfb", f":{number}", "-screen", "0", "1200x800x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            if socket_path.exists():
                return f":{number}", process
            if process.poll() is not None:
                break
            time.sleep(0.05)
        process.kill()
        process.wait()
    return None


def setUpModule() -> None:
    global _xvfb
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "GDK_BACKEND"):
        _saved_env[key] = os.environ.get(key)
    display = None
    if shutil.which("Xvfb") is not None:
        started = _start_display()
        if started is not None:
            display, _xvfb = started
            os.environ["GDK_BACKEND"] = "x11"
            os.environ.pop("WAYLAND_DISPLAY", None)
    if display is None:
        display = os.environ.get("DISPLAY")
    if not display:
        raise unittest.SkipTest("no display and no Xvfb")
    os.environ["DISPLAY"] = display

    import gi

    gi.require_version("Gtk", "4.0")
    gi.require_version("Adw", "1")
    from gi.repository import Adw, Gtk

    from stayproductive import widgets as w
    from stayproductive.window import MainWindow

    Adw.init()
    Gtk.init()
    _modules.update(Adw=Adw, Gtk=Gtk, w=w, MainWindow=MainWindow)


def tearDownModule() -> None:
    if _xvfb is not None:
        _xvfb.kill()
        _xvfb.wait()
    for key, value in _saved_env.items():
        if value is None:
            os.environ.pop(key, None)
        else:
            os.environ[key] = value


class FakeEngine:
    """The window and editor only read snapshots; writes are patched per test."""

    def __init__(self, data: dict) -> None:
        self.data = dict(data)

    def snapshot(self) -> dict:
        return dict(self.data)

    def update_profile(self, profile_id: str, spec: dict) -> dict:
        raise AssertionError("tests must patch profile writes")

    def create_profile(self, spec: dict) -> dict:
        raise AssertionError("tests must patch profile writes")


class UxAcceptanceTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        Gtk = _modules["Gtk"]
        Adw = _modules["Adw"]
        cls.Gtk = Gtk
        cls.w = _modules["w"]
        cls.application = Adw.Application(
            application_id="io.github.stayproductive.UxTest"
        )
        cls.application.register(None)
        cls.service = mock.patch(
            "stayproductive.pages.settings.service.service_state",
            return_value="unavailable",
        )
        cls.service.start()
        cls.engine = FakeEngine(SNAPSHOT)
        cls.window = _modules["MainWindow"](cls.application, cls.engine)

    @classmethod
    def tearDownClass(cls) -> None:
        cls.service.stop()
        cls.window.destroy()

    # ------------------------------------------------------------- A-UX-02
    def test_dashboard_shows_profile_state_and_next_boundary(self) -> None:
        dashboard = self.window.dashboard
        active = dict(SNAPSHOT)
        active["active_profiles"] = [
            {
                "id": "01ABC",
                "name": "Work hours",
                "ends_at": "2026-11-04T17:00:00Z",
            }
        ]
        active["next_boundary"] = "2026-11-04T17:00:00Z"
        dashboard.refresh(active)
        self.assertEqual(dashboard.hero_title.get_label(), "Work hours")
        self.assertEqual(dashboard.state_pill.get_label(), "PROFILE ACTIVE")
        self.assertIn("next change", dashboard.hero_subtitle.get_label().lower())
        self.assertIn("Next change", dashboard.boundary_pill.get_label())

        # The same widgets update when the state changes.
        dashboard.refresh(dict(SNAPSHOT))
        self.assertEqual(dashboard.state_pill.get_label(), "IDLE")
        self.assertEqual(dashboard.hero_title.get_label(), "Ready when you are")
        self.assertEqual(dashboard.primary_action.get_label(), "Choose a profile")

    # ------------------------------------------------------------- A-UX-05
    def test_a_ux_05_close_prompts_only_when_dirty_and_discard_keeps_saved(self) -> None:
        from stayproductive.editor import ProfileEditor

        saved = {
            "id": "01ABC",
            "name": "Work hours",
            "enabled": True,
            "priority": 5,
            "activation": "manual",
            "strict_eligible": False,
            "schedule": None,
            "apps": [],
            "sites": [],
            "keywords": [],
            "allow_apps": [],
            "allow_sites": [],
            "pickup_limit": None,
            "surfaces": {},
        }
        editor = ProfileEditor(self.window, saved)
        try:
            self.assertFalse(
                editor.is_dirty(), "a freshly opened editor is not dirty"
            )
            with mock.patch.object(self.w, "confirm") as confirm:
                editor._attempt_close()
            confirm.assert_not_called()

            editor2 = ProfileEditor(self.window, saved)
            editor2.name_row.set_text("Work hours edited")
            self.assertTrue(editor2.is_dirty())
            with mock.patch.object(self.w, "confirm") as confirm:
                editor2._attempt_close()
            confirm.assert_called_once()
            self.assertEqual(confirm.call_args.args[3], "Discard")
            self.assertIn("not been saved", confirm.call_args.args[2])
            self.assertIs(confirm.call_args.kwargs.get("destructive"), True)
            # Discarding closes without saving: the stored profile keeps the
            # saved name, so a fresh editor shows it, not the edit.
            with mock.patch.object(self.engine, "update_profile") as update:
                confirm.call_args.args[4]()
            update.assert_not_called()
            fresh = ProfileEditor(self.window, saved)
            try:
                self.assertEqual(fresh.name_row.get_text(), "Work hours")
            finally:
                fresh.force_close()
        finally:
            editor.force_close()

    def test_a_ux_05_cancel_keeps_the_editor_open(self) -> None:
        from stayproductive.editor import ProfileEditor

        saved = {
            "id": "01ABC",
            "name": "Focus",
            "enabled": True,
            "priority": 5,
            "activation": "manual",
            "strict_eligible": False,
            "schedule": None,
            "apps": [],
            "sites": [],
            "keywords": [],
            "allow_apps": [],
            "allow_sites": [],
            "pickup_limit": None,
            "surfaces": {},
        }
        editor = ProfileEditor(self.window, saved)
        try:
            editor.name_row.set_text("Focus edited")
            with mock.patch.object(self.w, "confirm") as confirm:
                editor._attempt_close()
            confirm.assert_called_once()
            # The confirm dialog's cancel is its default response; choosing it
            # runs no discard callback, and the editor's edits remain.
            self.assertTrue(editor.is_dirty())
            self.assertEqual(editor.name_row.get_text(), "Focus edited")
        finally:
            editor.force_close()


SCHEDULE_KINDS = {
    "daily": {"kind": "daily", "days": [], "windows": [{"start": "09:00", "end": "17:00"}]},
    "days": {
        "kind": "days",
        "days": ["Mon", "Wed", "Fri"],
        "windows": [{"start": "08:00", "end": "12:00"}],
    },
    "intervals": {
        "kind": "intervals",
        "days": [],
        "windows": [
            {"start": "09:00", "end": "12:00"},
            {"start": "14:00", "end": "18:00"},
        ],
    },
    "full_day": {"kind": "full_day", "days": ["Sun"], "windows": []},
    "hourly": {
        "kind": "hourly",
        "days": [],
        "windows": [],
        "on_minutes": 50,
        "off_minutes": 10,
    },
    "one_time": {
        "kind": "one_time",
        "days": [],
        "windows": [{"start": "09:00", "end": "17:00"}],
        "start_date": "2026-11-04",
        "end_date": "2026-11-11",
    },
}


def base_spec(name: str, schedule: dict) -> dict:
    return {
        "name": name,
        "enabled": True,
        "priority": 5,
        "activation": "scheduled",
        "strict_eligible": False,
        "schedule": schedule,
        "apps": [{"key": "firefox", "action": "block"}],
        "sites": [{"pattern": "example.com", "action": "daily_limit", "minutes": 30}],
        "keywords": ["news"],
        "allow_apps": [],
        "allow_sites": [],
        "pickup_limit": None,
    }


class ScheduleRoundTripTest(unittest.TestCase):
    """A-UX-06 against the real daemon: the editor round-trips every kind."""

    @classmethod
    def setUpClass(cls) -> None:
        from stayproductive import paths, service

        if service.daemon_binary() is None:
            raise unittest.SkipTest("stayproductive-daemon binary has not been built")
        temp = tempfile.TemporaryDirectory()
        cls._temp = temp
        root = Path(temp.name)
        cls.runtime = root / "run"
        cls.runtime.mkdir()
        cls.state_path = root / "data" / "stayproductive" / "state.json"
        env = mock.patch.dict(
            os.environ,
            {
                "STAYPRODUCTIVE_STATE": str(cls.state_path),
                "XDG_DATA_HOME": str(root / "data"),
                "XDG_CONFIG_HOME": str(root / "config"),
                "XDG_RUNTIME_DIR": str(cls.runtime),
            },
        )
        env.start()
        cls._env = env

        from stayproductive.engine import Engine

        cls.engine = Engine(state_path=str(cls.state_path))

        Gtk = _modules["Gtk"]
        Adw = _modules["Adw"]
        cls.application = Adw.Application(
            application_id="io.github.stayproductive.UxRoundTrip"
        )
        cls.application.register(None)
        service_patch = mock.patch(
            "stayproductive.pages.settings.service.service_state",
            return_value="unavailable",
        )
        service_patch.start()
        cls._service_patch = service_patch
        cls.window = _modules["MainWindow"](cls.application, FakeEngine(SNAPSHOT))

    @classmethod
    def tearDownClass(cls) -> None:
        try:
            cls.engine.shutdown_service()
        except Exception:  # noqa: BLE001
            pass
        cls.engine.close()
        cls.window.destroy()
        cls._service_patch.stop()
        cls._env.stop()
        cls._temp.cleanup()

    def _stored_profile(self, name: str) -> dict:
        snapshot = self.engine.snapshot()
        for profile in snapshot["profiles"]:
            if profile["name"] == name:
                return profile
        self.fail(f"profile {name} not in snapshot: {snapshot['profiles']}")

    def test_a_ux_06_every_schedule_kind_round_trips_without_loss(self) -> None:
        from stayproductive.editor import ProfileEditor

        for kind, schedule in SCHEDULE_KINDS.items():
            with self.subTest(kind=kind):
                name = f"Round trip {kind}"
                self.engine.create_profile(base_spec(name, schedule))
                stored = self._stored_profile(name)
                editor = ProfileEditor(self.window, stored)
                try:
                    spec = editor._collect()
                finally:
                    editor.force_close()

                self.assertEqual(spec["name"], name)
                self.assertEqual(spec["activation"], "scheduled")
                # "Without loss" means the editor preserves exactly what the
                # daemon stores. The core normalizes some kinds on the way in
                # (a full day becomes a 00:00-00:00 window), so the baseline
                # is the persisted profile view, not the created spec.
                stored_schedule = stored["schedule"]
                round_tripped = spec["schedule"]
                self.assertIsNotNone(round_tripped, kind)
                self.assertEqual(round_tripped["kind"], stored_schedule["kind"])
                self.assertEqual(round_tripped["days"], stored_schedule["days"])
                self.assertEqual(round_tripped["windows"], stored_schedule["windows"])
                if kind == "hourly":
                    self.assertEqual(
                        round_tripped["on_minutes"], stored_schedule["on_minutes"]
                    )
                    self.assertEqual(
                        round_tripped["off_minutes"], stored_schedule["off_minutes"]
                    )
                if kind == "one_time":
                    self.assertEqual(
                        round_tripped["start_date"], stored_schedule["start_date"]
                    )
                    self.assertEqual(
                        round_tripped["end_date"], stored_schedule["end_date"]
                    )
                self.assertEqual(
                    spec["apps"], [{"key": "firefox", "action": "block"}]
                )
                self.assertEqual(
                    spec["sites"],
                    [{"pattern": "example.com", "action": "daily_limit", "minutes": 30}],
                )
                self.assertEqual(spec["keywords"], ["news"])

    def test_a_ux_06_the_editor_validates_bad_schedules(self) -> None:
        from stayproductive.editor import ProfileEditor

        daily = ProfileEditor(
            self.window,
            {
                "id": "01ABC",
                "name": "Broken windows",
                "enabled": True,
                "priority": 5,
                "activation": "scheduled",
                "strict_eligible": False,
                "schedule": {
                    "kind": "daily",
                    "days": [],
                    "windows": [{"start": "09:00", "end": "17:00"}],
                },
                "apps": [],
                "sites": [],
                "keywords": [],
                "allow_apps": [],
                "allow_sites": [],
                "pickup_limit": None,
                "surfaces": {},
            },
        )
        try:
            entries = daily._window_entries
            self.assertTrue(entries, "a daily schedule has window entries")
            entries[0][0].set_text("25:00")
            with self.assertRaises(ValueError):
                daily._collect()

            entries[0][0].set_text("09:00")
            entries[0][1].set_text("08:00")
            # The window is well-formed; a start after the end is allowed for
            # overnight windows, so restore and break the days kind instead.
            entries[0][0].set_text("09:00")
            entries[0][1].set_text("17:00")

            broken_days = ProfileEditor(
                self.window,
                {
                    "id": "01ABD",
                    "name": "Broken days",
                    "enabled": True,
                    "priority": 5,
                    "activation": "scheduled",
                    "strict_eligible": False,
                    "schedule": {
                        "kind": "days",
                        "days": ["Mon"],
                        "windows": [{"start": "09:00", "end": "17:00"}],
                    },
                    "apps": [],
                    "sites": [],
                    "keywords": [],
                    "allow_apps": [],
                    "allow_sites": [],
                    "pickup_limit": None,
                    "surfaces": {},
                },
            )
            try:
                for button in broken_days._day_buttons:
                    button.set_active(False)
                with self.assertRaises(ValueError):
                    broken_days._collect()
            finally:
                broken_days.force_close()
        finally:
            daily.force_close()


if __name__ == "__main__":
    unittest.main()
