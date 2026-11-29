"""Standalone sway/i3 enforcement adapter.

The adapter reads the compositor tree over the i3 IPC socket, matches the
focused application against the daemon's policy file, hides blocked windows with
`move to scratchpad`, and writes the same short-lived heartbeat format the
daemon already trusts for X11. It is a separate process so closing the GTK app
does not stop enforcement.

The full-screen card is a normal GTK window. On sway/i3-native Wayland it is a
best-effort overlay; a layer-shell surface would be needed for a strict
always-on-top guarantee, and the heartbeat reports `overlay: "best_effort"`.
"""

from __future__ import annotations

import json
import os
import socket
import struct
import sys
import time
from pathlib import Path
from typing import Any

MAGIC = b"i3-ipc"
GET_TREE = 4
RUN_COMMAND = 0
SUBSCRIBE = 3
POLL_SECONDS = 2.0
HEARTBEAT_SECONDS = 2.0
HEARTBEAT_FILE = "sway-adapter.json"


def socket_path() -> Path | None:
    for name in ("SWAYSOCK", "I3SOCK"):
        value = os.environ.get(name)
        if value:
            return Path(value)
    return None


class IpcError(RuntimeError):
    """The compositor did not answer an IPC request."""


def ipc_request(path: Path, message_type: int, payload: str = "") -> Any:
    """One length-prefixed i3 IPC message and its JSON reply."""
    body = payload.encode("utf-8")
    frame = MAGIC + struct.pack("<II", len(body), message_type) + body
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
        connection.settimeout(5.0)
        connection.connect(str(path))
        connection.sendall(frame)
        header = b""
        while len(header) < 14:
            chunk = connection.recv(14 - len(header))
            if not chunk:
                raise IpcError("compositor closed the connection")
            header += chunk
        if header[:6] != MAGIC:
            raise IpcError("not an i3 IPC reply")
        length, reply_type = struct.unpack("<II", header[6:14])
        if reply_type != message_type:
            raise IpcError(f"unexpected reply type {reply_type}")
        data = b""
        while len(data) < length:
            chunk = connection.recv(length - len(data))
            if not chunk:
                raise IpcError("truncated reply")
            data += chunk
    return json.loads(data.decode("utf-8"))


def focus_from_tree(tree: dict[str, Any]) -> tuple[str | None, int | None]:
    """Find the focused window's app id/class and its container id."""
    focused = tree.get("focused") or []
    by_id = {}

    def walk(node: dict[str, Any]) -> None:
        if "id" in node:
            by_id[int(node["id"])] = node
        for child in node.get("nodes", []) + node.get("floating_nodes", []):
            walk(child)

    walk(tree)
    for container_id in reversed(focused):
        node = by_id.get(int(container_id)) if isinstance(container_id, (int, str)) else None
        if not node:
            continue
        app = node.get("app_id") or node.get("window_properties", {}).get("class")
        if app:
            return str(app), int(container_id)
    return None, None


def policy_apps(policy_path: Path) -> set[str]:
    try:
        data = json.loads(policy_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()
    entries = data.get("apps") or data.get("policy") or []
    return {
        str(entry.get("app"))
        for entry in entries
        if isinstance(entry, dict) and entry.get("app")
    }


def hide_command(window_id: int) -> str:
    """Move a window to the scratchpad; `scratchpad show` restores it."""
    return f"[con_id={window_id}] move to scratchpad"


def show_command(window_id: int) -> str:
    return f"[con_id={window_id}] scratchpad show"


def heartbeat_payload(
    *,
    focus: str | None,
    window_id: int | None,
    policy_loaded: bool,
    blocked: bool,
    adapter: str,
    now: str,
) -> dict[str, Any]:
    """The daemon's heartbeat schema, with explicit capability reporting."""
    return {
        "adapter": adapter,
        "active": True,
        "policy_loaded": policy_loaded,
        "blocked": blocked,
        "focus": [focus] if focus else [],
        "focus_since": now,
        "checked_at": now,
        "window_id": window_id,
        "monitors": 1,
        "card_monitor": 0,
        "locked": False,
        "suspended": False,
        "session_aware": False,
        "overlay": "best_effort",
    }


def write_private_json(path: Path, data: dict[str, Any]) -> None:
    import stat

    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(data, sort_keys=True)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        handle.write(text + "\n")
    os.chmod(path, stat.S_IRUSR | stat.S_IWUSR)


def write_heartbeat(path: Path, payload: dict[str, Any]) -> None:
    try:
        write_private_json(path, payload)
    except OSError as error:
        print(f"stayproductive-sway: could not write heartbeat: {error}", file=sys.stderr)


def main() -> int:
    import gi

    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk

    path = socket_path()
    if path is None or not path.exists():
        print("stayproductive-sway: no SWAYSOCK or I3SOCK", file=sys.stderr)
        return 1

    state = os.environ.get("STAYPRODUCTIVE_STATE")
    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "stayproductive"
    policy_path = runtime / "enforcement.json"
    heartbeat = Path(
        os.environ.get("STAYPRODUCTIVE_SWAY_HEARTBEAT", str(runtime / HEARTBEAT_FILE))
    )
    adapter = "sway" if os.environ.get("SWAYSOCK") else "i3"
    hidden: set[int] = set()
    last_heartbeat = 0.0

    app = Gtk.Application(application_id="io.github.stayproductive.SwayAdapter")
    card: dict[str, Any] = {}

    def build_card() -> None:
        if card:
            return
        window = Gtk.ApplicationWindow(application=app, title="StayProductive")
        window.set_decorated(False)
        window.fullscreen()
        label = Gtk.Label(label="This application is blocked by StayProductive")
        label.add_css_class("title-1")
        window.set_child(label)
        card["window"] = window

    def enforce() -> None:
        nonlocal last_heartbeat
        now = time.time()
        try:
            tree = ipc_request(path, GET_TREE)
        except (OSError, IpcError, ValueError) as error:
            print(f"stayproductive-sway: {error}", file=sys.stderr)
            return
        focus, window_id = focus_from_tree(tree)
        apps = policy_apps(policy_path)
        blocked = bool(focus and focus in apps)
        if blocked and window_id is not None:
            try:
                ipc_request(path, RUN_COMMAND, hide_command(window_id))
                hidden.add(window_id)
            except (OSError, IpcError, ValueError):
                pass
        elif hidden:
            for old in list(hidden):
                try:
                    ipc_request(path, RUN_COMMAND, show_command(old))
                except (OSError, IpcError, ValueError):
                    pass
                hidden.discard(old)

        if time.time() - last_heartbeat >= HEARTBEAT_SECONDS:
            from datetime import datetime, timezone

            write_heartbeat(
                heartbeat,
                heartbeat_payload(
                    focus=focus,
                    window_id=window_id,
                    policy_loaded=bool(apps),
                    blocked=blocked,
                    adapter=adapter,
                    now=datetime.fromtimestamp(now, timezone.utc).isoformat(),
                ),
            )
            last_heartbeat = time.time()

    def on_activate(_application: Gtk.Application) -> None:
        build_card()
        card["window"].present()
        card["window"].set_visible(False)
        GLib_timeout()

    def GLib_timeout() -> None:
        from gi.repository import GLib

        GLib.timeout_add(int(POLL_SECONDS * 1000), tick)

    def tick() -> bool:
        enforce()
        return True

    app.connect("activate", on_activate)
    enforce()
    return app.run(sys.argv)


if __name__ == "__main__":
    raise SystemExit(main())
