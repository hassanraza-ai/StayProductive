"""Standalone Hyprland enforcement adapter.

Hyprland exposes its state through `hyprctl -j` and an event socket. This
adapter polls the active window, compares it with the daemon's policy, and
moves blocked windows to a hidden workspace until the policy lifts. It writes
the same short-lived heartbeat as the X11 and sway adapters so the daemon can
report enforcement and attribute foreground time.

The block card is a normal full-screen GTK window: a best-effort overlay on
native Wayland, reported honestly in the heartbeat.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path
from typing import Any, Callable

POLL_SECONDS = 2.0
HEARTBEAT_SECONDS = 2.0
HIDDEN_WORKSPACE = "stayproductive:hidden"
HEARTBEAT_FILE = "hyprland-adapter.json"


class HyprctlError(RuntimeError):
    """hyprctl failed or returned something unusable."""


def run_hyprctl(*arguments: str, runner: Callable[..., str] | None = None) -> Any:
    """Run `hyprctl` and parse its JSON output (`-j` for state queries)."""
    if runner is None:
        result = subprocess.run(
            ["hyprctl", *arguments],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
        text = result.stdout
        if result.returncode != 0:
            raise HyprctlError(result.stderr.strip() or "hyprctl failed")
    else:
        text = runner(*arguments)
    try:
        return json.loads(text)
    except ValueError as error:
        raise HyprctlError(f"hyprctl returned invalid JSON: {error}") from error


def active_window(runner: Callable[..., str] | None = None) -> dict[str, Any]:
    data = run_hyprctl("-j", "activewindow", runner=runner)
    if not isinstance(data, dict):
        raise HyprctlError("activewindow was not an object")
    return data


def focus_from_window(window: dict[str, Any]) -> tuple[str | None, str | None, str | None]:
    """Return (app class, window address, workspace name)."""
    app = window.get("class") or window.get("appid")
    address = window.get("address")
    workspace = (window.get("workspace") or {}).get("name")
    return (
        str(app) if app else None,
        str(address) if address else None,
        str(workspace) if workspace else None,
    )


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


def hide_command(address: str) -> str:
    return f"dispatch movetoworkspacesilent name:{HIDDEN_WORKSPACE},address:{address}"


def restore_command(address: str, workspace: str) -> str:
    return f"dispatch movetoworkspace name:{workspace},address:{address}"


def heartbeat_payload(
    *,
    focus: str | None,
    address: str | None,
    policy_loaded: bool,
    blocked: bool,
    now: str,
) -> dict[str, Any]:
    return {
        "adapter": "hyprland",
        "active": True,
        "policy_loaded": policy_loaded,
        "blocked": blocked,
        "focus": [focus] if focus else [],
        "focus_since": now,
        "checked_at": now,
        "window_address": address,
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
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        json.dump(data, handle, sort_keys=True)
        handle.write("\n")
    os.chmod(path, stat.S_IRUSR | stat.S_IWUSR)


def main() -> int:
    if not os.environ.get("HYPRLAND_INSTANCE_SIGNATURE"):
        print("stayproductive-hyprland: no Hyprland instance", file=sys.stderr)
        return 1

    import gi

    gi.require_version("Gtk", "4.0")
    from gi.repository import GLib, Gtk

    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "stayproductive"
    policy_path = runtime / "enforcement.json"
    heartbeat = Path(
        os.environ.get(
            "STAYPRODUCTIVE_HYPRLAND_HEARTBEAT", str(runtime / HEARTBEAT_FILE)
        )
    )
    hidden: dict[str, str] = {}
    last_heartbeat = 0.0

    app = Gtk.Application(application_id="io.github.stayproductive.HyprlandAdapter")

    def on_activate(_application: Gtk.Application) -> None:
        window = Gtk.ApplicationWindow(application=app, title="StayProductive")
        window.set_decorated(False)
        window.fullscreen()
        window.set_child(Gtk.Label(label="This application is blocked by StayProductive"))
        window.present()
        window.set_visible(False)

    def enforce() -> bool:
        nonlocal last_heartbeat
        try:
            window = active_window()
        except (OSError, HyprctlError) as error:
            print(f"stayproductive-hyprland: {error}", file=sys.stderr)
            return True
        focus, address, workspace = focus_from_window(window)
        apps = policy_apps(policy_path)
        blocked = bool(focus and focus in apps and address)
        if blocked:
            if address not in hidden:
                hidden[address] = workspace or ""
                try:
                    subprocess.run(
                        ["hyprctl", hide_command(address)],
                        capture_output=True,
                        timeout=5,
                        check=False,
                    )
                except (OSError, subprocess.TimeoutExpired):
                    pass
        elif hidden:
            for old_address, old_workspace in list(hidden.items()):
                if old_workspace:
                    try:
                        subprocess.run(
                            ["hyprctl", restore_command(old_address, old_workspace)],
                            capture_output=True,
                            timeout=5,
                            check=False,
                        )
                    except (OSError, subprocess.TimeoutExpired):
                        pass
                hidden.pop(old_address, None)

        from datetime import datetime, timezone

        if time.time() - last_heartbeat >= HEARTBEAT_SECONDS:
            try:
                write_private_json(
                    heartbeat,
                    heartbeat_payload(
                        focus=focus,
                        address=address,
                        policy_loaded=bool(apps),
                        blocked=blocked,
                        now=datetime.now(timezone.utc).isoformat(),
                    ),
                )
            except OSError as error:
                print(f"stayproductive-hyprland: {error}", file=sys.stderr)
            last_heartbeat = time.time()
        return True

    app.connect("activate", on_activate)
    enforce()
    GLib.timeout_add(int(POLL_SECONDS * 1000), enforce)
    return app.run(sys.argv)


if __name__ == "__main__":
    raise SystemExit(main())
