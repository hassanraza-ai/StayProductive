"""StayProductive GTK4 / libadwaita application."""

from __future__ import annotations

import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")

from gi.repository import Adw, Gio, GLib, Gtk  # noqa: E402

from .engine import Engine, EngineError  # noqa: E402
from .window import MainWindow  # noqa: E402

APP_ID = "io.github.stayproductive.StayProductive"


class StayProductiveApp(Adw.Application):
    def __init__(self) -> None:
        super().__init__(
            application_id=APP_ID,
            flags=Gio.ApplicationFlags.DEFAULT_FLAGS,
        )
        self.engine: Engine | None = None
        self.window: MainWindow | None = None
        self.connect("activate", self._activate)
        self.connect("shutdown", self._shutdown)
        GLib.set_application_name("StayProductive")

    def _activate(self, _application: Adw.Application) -> None:
        if self.window is not None:
            self.window.present()
            return
        try:
            if self.engine is None:
                self.engine = Engine()
        except EngineError as error:
            self._show_startup_error(str(error))
            return
        try:
            locked = bool(self.engine.snapshot().get("lock_mode", False))
        except EngineError as error:
            self._show_startup_error(str(error))
            return
        if locked:
            self._show_unlock_dialog()
            return
        self._open_window()

    def _open_window(self) -> None:
        assert self.engine is not None
        self.window = MainWindow(self, self.engine)
        self.window.present()

    def _show_unlock_dialog(self, message: str | None = None) -> None:
        """Lock mode gates opening the app, not just its settings."""

        assert self.engine is not None
        dialog = Adw.AlertDialog(
            heading="StayProductive is locked",
            body=message
            or "Enter your local password to open the app. Nothing is sent anywhere.",
        )
        entry = Gtk.PasswordEntry()
        entry.set_placeholder_text("Password")
        dialog.set_extra_child(entry)
        dialog.add_response("quit", "Quit")
        dialog.add_response("unlock", "Unlock")
        dialog.set_default_response("unlock")

        def respond(_dialog, response: str) -> None:
            if response != "unlock":
                self.quit()
                return
            try:
                if self.engine is not None and self.engine.verify_password(
                    entry.get_text()
                )["verified"]:
                    self._open_window()
                else:
                    self._show_unlock_dialog("That password was not accepted.")
            except EngineError as error:
                self._show_unlock_dialog(str(error))

        dialog.connect("response", respond)
        dialog.present(self)

    def _shutdown(self, _application: Adw.Application) -> None:
        if self.engine is not None:
            self.engine.close()
            self.engine = None

    def _show_startup_error(self, message: str) -> None:
        window = Adw.ApplicationWindow(application=self, title="StayProductive")
        window.set_default_size(620, 420)
        toolbar = Adw.ToolbarView()
        toolbar.add_top_bar(Adw.HeaderBar())
        page = Adw.StatusPage(
            icon_name="dialog-error-symbolic",
            title="The local state service could not start",
            description=message,
        )
        quit_button = Gtk.Button(label="Quit")
        quit_button.add_css_class("suggested-action")
        quit_button.set_halign(Gtk.Align.CENTER)
        quit_button.connect("clicked", lambda _button: self.quit())
        page.set_child(quit_button)
        toolbar.set_content(page)
        window.set_content(toolbar)
        window.present()
        self.window = window  # type: ignore[assignment]


def main() -> int:
    app = StayProductiveApp()
    return app.run(sys.argv)


if __name__ == "__main__":
    raise SystemExit(main())
