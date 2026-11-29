"""Pure-logic tests for the Hyprland adapter (no compositor needed)."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from stayproductive.hyprland_adapter import (
    HIDDEN_WORKSPACE,
    HyprctlError,
    active_window,
    focus_from_window,
    heartbeat_payload,
    hide_command,
    policy_apps,
    restore_command,
    run_hyprctl,
)

WINDOW = {
    "address": "0x1234",
    "class": "firefox",
    "workspace": {"name": "2"},
}


class HyprlandAdapterTest(unittest.TestCase):
    def test_focus_extracts_class_address_and_workspace(self) -> None:
        self.assertEqual(focus_from_window(WINDOW), ("firefox", "0x1234", "2"))
        self.assertEqual(
            focus_from_window({"appid": "Alacritty", "address": "0x99"}),
            ("Alacritty", "0x99", None),
        )
        self.assertEqual(focus_from_window({}), (None, None, None))

    def test_hyprctl_json_and_errors(self) -> None:
        self.assertEqual(
            run_hyprctl("-j", "activewindow", runner=lambda *_: json.dumps(WINDOW)),
            WINDOW,
        )
        self.assertEqual(active_window(runner=lambda *_: json.dumps(WINDOW)), WINDOW)
        with self.assertRaises(HyprctlError):
            active_window(runner=lambda *_: "not json")

    def test_hide_and_restore_are_dispatch_commands(self) -> None:
        self.assertIn(HIDDEN_WORKSPACE, hide_command("0x1234"))
        self.assertIn("address:0x1234", hide_command("0x1234"))
        self.assertEqual(
            restore_command("0x1234", "2"),
            "dispatch movetoworkspace name:2,address:0x1234",
        )

    def test_policy_and_heartbeat_shape(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "enforcement.json"
            path.write_text(json.dumps({"apps": [{"app": "firefox"}]}), encoding="utf-8")
            self.assertEqual(policy_apps(path), {"firefox"})
            path.write_text("bad", encoding="utf-8")
            self.assertEqual(policy_apps(path), set())

        payload = heartbeat_payload(
            focus="firefox",
            address="0x1234",
            policy_loaded=True,
            blocked=True,
            now="2026-11-29T09:00:00Z",
        )
        self.assertEqual(payload["adapter"], "hyprland")
        self.assertEqual(payload["focus"], ["firefox"])
        self.assertIs(payload["blocked"], True)
        self.assertEqual(payload["overlay"], "best_effort")
        for key in ("checked_at", "monitors", "card_monitor", "locked", "suspended"):
            self.assertIn(key, payload)


if __name__ == "__main__":
    unittest.main()
