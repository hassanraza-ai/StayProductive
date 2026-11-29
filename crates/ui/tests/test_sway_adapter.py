"""Tests for the sway/i3 adapter's pure logic and IPC framing."""

from __future__ import annotations

import json
import socket
import struct
import tempfile
import threading
import unittest
from pathlib import Path

from stayproductive.sway_adapter import (
    MAGIC,
    GET_TREE,
    RUN_COMMAND,
    IpcError,
    heartbeat_payload,
    hide_command,
    focus_from_tree,
    ipc_request,
    policy_apps,
    show_command,
    write_private_json,
)

TREE = {
    "id": 1,
    "nodes": [
        {
            "id": 10,
            "app_id": "firefox",
            "nodes": [],
            "floating_nodes": [],
        },
        {
            "id": 20,
            "window_properties": {"class": "Steam"},
            "nodes": [],
            "floating_nodes": [],
        },
    ],
    "floating_nodes": [],
    "focused": [1, 20],
}


class SwayAdapterTest(unittest.TestCase):
    def test_focus_prefers_the_deepest_focused_window(self) -> None:
        self.assertEqual(focus_from_tree(TREE), ("Steam", 20))
        self.assertEqual(focus_from_tree({**TREE, "focused": [1, 10]}), ("firefox", 10))
        self.assertEqual(focus_from_tree({"focused": []}), (None, None))

    def test_policy_reads_app_names_tolerantly(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "enforcement.json"
            path.write_text(
                json.dumps({"apps": [{"app": "firefox"}, {"app": "steam"}]}),
                encoding="utf-8",
            )
            self.assertEqual(policy_apps(path), {"firefox", "steam"})
            path.write_text("not json", encoding="utf-8")
            self.assertEqual(policy_apps(path), set())
            self.assertEqual(policy_apps(path.parent / "missing.json"), set())

    def test_hide_and_show_are_container_commands(self) -> None:
        self.assertEqual(hide_command(20), "[con_id=20] move to scratchpad")
        self.assertEqual(show_command(20), "[con_id=20] scratchpad show")

    def test_heartbeat_reports_the_daemon_schema_and_best_effort_overlay(self) -> None:
        payload = heartbeat_payload(
            focus="firefox",
            window_id=10,
            policy_loaded=True,
            blocked=True,
            adapter="sway",
            now="2026-11-29T09:00:00Z",
        )
        self.assertEqual(payload["adapter"], "sway")
        self.assertEqual(payload["focus"], ["firefox"])
        self.assertIs(payload["blocked"], True)
        self.assertIs(payload["policy_loaded"], True)
        self.assertEqual(payload["overlay"], "best_effort")
        for key in ("checked_at", "monitors", "card_monitor", "locked", "suspended"):
            self.assertIn(key, payload)

    def test_ipc_framing_round_trips_one_request(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "sway.sock"
            server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            server.bind(str(path))
            server.listen(1)

            def serve() -> None:
                connection, _ = server.accept()
                with connection:
                    header = b""
                    while len(header) < 14:
                        header += connection.recv(14 - len(header))
                    if header[:6] != MAGIC:
                        return
                    length, kind = struct.unpack("<II", header[6:14])
                    if length:
                        connection.recv(length)
                    body = json.dumps(TREE).encode("utf-8")
                    connection.sendall(
                        MAGIC + struct.pack("<II", len(body), kind) + body
                    )

            thread = threading.Thread(target=serve, daemon=True)
            thread.start()
            try:
                reply = ipc_request(path, GET_TREE)
                self.assertEqual(reply["focused"], [1, 20])
                self.assertEqual(focus_from_tree(reply), ("Steam", 20))
            finally:
                thread.join(timeout=2)
                server.close()

    def test_a_mismatched_reply_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "sway.sock"
            server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            server.bind(str(path))
            server.listen(1)

            def serve() -> None:
                connection, _ = server.accept()
                with connection:
                    header = b""
                    while len(header) < 14:
                        header += connection.recv(14 - len(header))
                    length, _ = struct.unpack("<II", header[6:14])
                    connection.recv(length)
                    body = b"{}"
                    connection.sendall(MAGIC + struct.pack("<II", len(body), RUN_COMMAND) + body)

            thread = threading.Thread(target=serve, daemon=True)
            thread.start()
            try:
                with self.assertRaises(IpcError):
                    ipc_request(path, GET_TREE)
            finally:
                thread.join(timeout=2)
                server.close()

    def test_heartbeat_is_written_privately(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "sway-adapter.json"
            write_private_json(path, {"adapter": "sway"})
            self.assertEqual(json.loads(path.read_text()), {"adapter": "sway"})
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)


if __name__ == "__main__":
    unittest.main()
