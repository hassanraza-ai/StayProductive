"""Focus: strict sessions with a real cool-down."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone

from gi.repository import Gtk

from .. import widgets as w
from ..formatting import countdown, error_text, local_time, relative, remaining_seconds

DURATIONS = [(25, "25 minutes"), (45, "45 minutes"), (60, "1 hour"), (120, "2 hours"), (240, "4 hours")]
BREAK_DURATIONS = [(5, "5 minutes"), (10, "10 minutes"), (15, "15 minutes"), (30, "30 minutes")]
COOLDOWNS = [(5, "5 minutes"), (10, "10 minutes"), (15, "15 minutes"), (30, "30 minutes")]
WHEN = [
    (0, "Now"),
    (15, "In 15 minutes"),
    (30, "In 30 minutes"),
    (60, "In 1 hour"),
    (180, "In 3 hours"),
    (480, "In 8 hours"),
]

RESTRICTION_TEXT = {
    "block_edits": "Rules cannot be edited",
    "block_pause": "Pausing is blocked",
    "block_settings": "Settings are locked",
    "password_gate": "Password gate required",
}


class FocusPage:
    def __init__(self, window) -> None:
        self.window = window
        self.root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20)
        self.root.set_margin_top(28)
        self.root.set_margin_bottom(40)
        self.root.set_margin_start(28)
        self.root.set_margin_end(28)
        self._build()
        self.widget = w.page_scroller(self.root, max_width=900)

    def _build(self) -> None:
        copy = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        copy.append(w.label("Strict session", "page-title"))
        copy.append(
            w.label(
                "A strict session commits you to the rules that are active right now. "
                "Starting one records a local commitment; ending it early needs the "
                "exit method you choose: a cool-down, an exact text phrase, or a saved "
                "QR code. Nothing is uploaded and no account is involved.",
                "muted",
            )
        )
        self.root.append(copy)

        self.banner = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        self.banner.add_css_class("banner-warning")
        self.banner.set_margin_top(2)
        self.banner_label = w.label("", "muted small")
        self.banner.append(self.banner_label)
        self.root.append(self.banner)

        self.upcoming_area = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        self.upcoming_card = w.Card(spacing=14)
        self.upcoming_area.append(self.upcoming_card)
        self.upcoming_area.set_visible(False)
        self.root.append(self.upcoming_area)

        self.break_card = w.Card(hero=True, spacing=16)
        self.root.append(self.break_card)

        self.commitment_card = w.Card(hero=True, spacing=16)
        self.commitment_area = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        self.commitment_area.append(self.commitment_card)
        self.root.append(self.commitment_area)

        self.form = w.Card(spacing=14)
        header = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        header.append(w.icon_badge("channel-secure-symbolic", 20))
        header_text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        header_text.append(w.label("Start a strict session", "card-title"))
        header_text.append(
            w.label(
                "The commitment locks matching rules. The cool-down is the documented, "
                "working way out; it is not a root-level lock.",
                "muted",
            )
        )
        header_text.set_hexpand(True)
        header.append(header_text)
        self.form.append(header)

        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        row.append(w.label("Duration", "row-title"))
        self.duration = Gtk.DropDown.new_from_strings([label for _, label in DURATIONS])
        self.duration.set_selected(1)
        row.append(self.duration)
        spacer = Gtk.Box()
        spacer.set_hexpand(True)
        row.append(spacer)
        row.append(w.label("Cool-down", "row-title"))
        self.cooldown = Gtk.DropDown.new_from_strings([label for _, label in COOLDOWNS])
        self.cooldown.set_selected(1)
        row.append(self.cooldown)
        self.form.append(row)

        method_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        method_row.append(w.label("Exit method", "row-title"))
        self.method = Gtk.DropDown.new_from_strings(
            ["Cool-down", "Text phrase", "QR code"]
        )
        self.method.set_selected(0)
        method_row.append(self.method)
        method_row.append(
            w.label(
                "Chosen now; it cannot be changed while the session is active.",
                "muted small",
            )
        )
        self.form.append(method_row)

        when_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        when_row.append(w.label("Start", "row-title"))
        self.when = Gtk.DropDown.new_from_strings([label for _, label in WHEN])
        self.when.set_selected(0)
        when_row.append(self.when)
        when_spacer = Gtk.Box()
        when_spacer.set_hexpand(True)
        when_row.append(when_spacer)
        when_row.append(
            w.label(
                "A scheduled start stays armed until the chosen time and can be "
                "cancelled while it waits.",
                "muted small",
            )
        )
        self.form.append(when_row)

        restrictions = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        for text in ("Lock rules", "Block pausing", "Cool-down to exit"):
            restrictions.append(w.Pill(text, "neutral"))
        self.form.append(restrictions)

        self.start_button = w.button(
            "Start strict session",
            "channel-secure-symbolic",
            css="suggested-action",
            on_click=self._start,
        )
        self.form.append(self.start_button)
        self.form_hint = w.label("", "muted small")
        self.form.append(self.form_hint)
        self.root.append(self.form)

        self.break_form = w.Card(spacing=14)
        self.break_form.append(w.label("Take a break", "card-title"))
        self.break_form.append(
            w.label(
                "A break pauses profile rules for a short time. Leave the app list "
                "empty to allow everything, or list apps (comma separated) that may "
                "be used while everything else stays blocked.",
                "muted",
            )
        )
        break_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        break_row.append(w.label("Length", "row-title"))
        self.break_duration = Gtk.DropDown.new_from_strings(
            [label for _, label in BREAK_DURATIONS]
        )
        self.break_duration.set_selected(2)
        break_row.append(self.break_duration)
        self.break_allow = Gtk.Entry()
        self.break_allow.set_placeholder_text("Allowed apps, comma separated")
        self.break_allow.set_hexpand(True)
        break_row.append(self.break_allow)
        break_row.append(
            w.button(
                "Start break",
                "appointment-new-symbolic",
                css="suggested-action",
                on_click=self._start_break,
            )
        )
        self.break_form.append(break_row)
        self.root.append(self.break_form)

    def refresh(self, snapshot: dict) -> None:
        commitment = snapshot.get("commitment")
        active = snapshot.get("active_profiles", [])
        tz = snapshot.get("settings", {}).get("timezone", "UTC")
        now = snapshot.get("now")
        self._render_break(snapshot.get("break"), commitment, now, tz)
        self._refresh_upcoming(snapshot, tz, now)

        if active:
            names = ", ".join(profile.get("name", "?") for profile in active)
            self.banner.set_visible(False)
            self.form_hint.set_label(f"Locks the active rules from: {names}.")
            self.start_button.set_sensitive(True)
        elif commitment is not None:
            # An existing commitment owns the screen; a profile may legitimately
            # have left its schedule since the session started.
            self.banner.set_visible(False)
        else:
            self.banner.set_visible(True)
            self.banner_label.set_label(
                "No profile is active. Activate or schedule a profile before starting a "
                "strict session, otherwise there are no rules to lock."
            )
            self.form_hint.set_label("Activate a profile first to enable strict sessions.")
            self.start_button.set_sensitive(False)

        if commitment is None:
            self.commitment_area.set_visible(False)
            self.form.set_visible(True)
            return

        self.commitment_area.set_visible(True)
        self.form.set_visible(False)
        w.clear(self.commitment_card)

        top = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        top.append(w.icon_badge("channel-secure-symbolic", 22))
        state = commitment.get("state", "active")
        state_labels = {
            "cooling_down": "Cooling down",
            "awaiting_challenge": "Challenge required",
            "ready_to_end": "Ready to end",
        }
        top.append(
            w.status_pill(
                state_labels.get(state, "Strict active"),
                "warning" if state != "active" else "active",
            )
        )
        spacer = Gtk.Box()
        spacer.set_hexpand(True)
        top.append(spacer)
        ends = commitment.get("ends_at")
        if ends:
            top.append(w.Pill(f"Ends {local_time(ends, tz)}"))
        self.commitment_card.append(top)

        if state == "awaiting_challenge":
            kind = commitment.get("challenge_kind", "text")
            prompt = commitment.get("challenge_prompt") or ""
            self.commitment_card.append(
                w.label("Type the exact code to continue", "hero-title")
            )
            self.commitment_card.append(
                w.label(
                    (
                        "Scan the saved QR code and enter its payload below. "
                        "The code was generated and stored locally at setup."
                        if kind == "qr"
                        else "Type the phrase below exactly, including case. "
                        "Three wrong answers cause a 30-second pause."
                    ),
                    "muted",
                )
            )
            if prompt:
                display = Gtk.Label(label=prompt)
                display.set_selectable(True)
                display.set_wrap(True)
                display.add_css_class("monospace")
                self.commitment_card.append(display)

            entry_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            self.answer_entry = Gtk.Entry()
            self.answer_entry.set_placeholder_text("Paste or type the code")
            self.answer_entry.set_hexpand(True)
            entry_row.append(self.answer_entry)
            entry_row.append(
                w.button(
                    "Submit",
                    "input-enter-symbolic",
                    css="suggested-action",
                    on_click=self._submit_challenge,
                )
            )
            self.commitment_card.append(entry_row)

            lockout = commitment.get("lockout_until")
            if lockout:
                seconds = remaining_seconds(lockout, now)
                if seconds > 0:
                    self.commitment_card.append(
                        w.label(f"Try again in {countdown(seconds)}.", "muted")
                    )
                else:
                    self.commitment_card.append(
                        w.label("You can try again now.", "muted")
                    )
            self.commitment_card.append(
                w.button(
                    "Cancel this exit request",
                    "edit-undo-symbolic",
                    css="flat",
                    on_click=self._cancel_deactivation,
                )
            )
        elif state == "ready_to_end":
            self.commitment_card.append(
                w.label("Challenge accepted", "hero-title")
            )
            self.commitment_card.append(
                w.label(
                    "The exit method is satisfied. The commitment still enforces "
                    "until you confirm the end below.",
                    "muted",
                )
            )
            self.commitment_card.append(
                w.button(
                    "End strict session",
                    "channel-secure-symbolic",
                    css="suggested-action",
                    on_click=self._finish,
                )
            )
            self.commitment_card.append(
                w.button(
                    "Cancel this exit request",
                    "edit-undo-symbolic",
                    css="flat",
                    on_click=self._cancel_deactivation,
                )
            )
        elif state == "cooling_down":
            self.commitment_card.append(
                w.label("Cool-down in progress", "hero-title")
            )
            cooldown_end = commitment.get("cooldown_ends_at")
            seconds = remaining_seconds(cooldown_end, now)
            remaining_commitment = remaining_seconds(ends, now)
            if seconds > 0 and remaining_commitment > seconds:
                self.commitment_card.append(
                    w.label(
                        f"You can end the session in {countdown(seconds)}. Until then, "
                        "the commitment keeps enforcing the locked rules.",
                        "muted",
                    )
                )
                self.commitment_card.append(
                    w.button(
                        f"End session in {countdown(seconds)}",
                        "channel-secure-symbolic",
                        css="suggested-action",
                    )
                )
            else:
                self.commitment_card.append(
                    w.label(
                        "The cool-down has finished. You can end the session now.",
                        "muted",
                    )
                )
                self.commitment_card.append(
                    w.button(
                        "End strict session",
                        "channel-secure-symbolic",
                        css="suggested-action",
                        on_click=self._finish,
                    )
                )
        else:
            self.commitment_card.append(w.label("Strict session in progress", "hero-title"))
            self.commitment_card.append(
                w.label(
                    f"The session ends {relative(ends, now)} at {local_time(ends, tz)} "
                    f"({tz}). Requesting an early exit starts the exit method chosen "
                    "at setup.",
                    "muted",
                )
            )
            self.commitment_card.append(
                w.button(
                    "Request early exit",
                    "process-stop-symbolic",
                    css="destructive-action",
                    on_click=self._request_end,
                )
            )

        restrictions = commitment.get("restrictions", [])
        if restrictions:
            chips = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
            for restriction in restrictions:
                chips.append(
                    w.Pill(RESTRICTION_TEXT.get(restriction, restriction), "neutral")
                )
            self.commitment_card.append(chips)

    def _refresh_upcoming(self, snapshot: dict, tz: str, now: str | None) -> None:
        upcoming = snapshot.get("upcoming_commitment")
        if upcoming is None:
            self.upcoming_area.set_visible(False)
            return
        self.upcoming_area.set_visible(True)
        w.clear(self.upcoming_card)

        starts = upcoming.get("starts_at")
        starts_text = ""
        if starts:
            starts_text = f"Starts {local_time(starts, tz)} · {relative(starts, now)}"

        top = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        top.append(w.icon_badge("alarm-symbolic", 22))
        top.append(w.status_pill("Scheduled", "accent"))
        spacer = Gtk.Box()
        spacer.set_hexpand(True)
        top.append(spacer)
        if starts_text:
            top.append(w.Pill(starts_text))
        self.upcoming_card.append(top)

        self.upcoming_card.append(
            w.label(
                "A strict session will start on its own at the chosen time and lock "
                "the rules that are active then. It enforces nothing until it starts "
                "and can be cancelled while it waits.",
                "muted small",
            )
        )

        actions = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        actions.append(
            w.button(
                "Cancel scheduled start",
                "window-close-symbolic",
                css="flat",
                on_click=lambda _button: self._cancel_armed(upcoming.get("id")),
            )
        )
        self.upcoming_card.append(actions)

    def _render_break(self, break_state, commitment, now, tz) -> None:
        self.break_card.set_visible(break_state is not None)
        self.break_form.set_visible(break_state is None and commitment is None)
        if break_state is None:
            return
        w.clear(self.break_card)
        self.break_card.append(w.label("Break in progress", "hero-title"))
        seconds = remaining_seconds(break_state.get("until"), now)
        self.break_card.append(
            w.label(
                f"Ends in {countdown(seconds)} at "
                f"{local_time(break_state.get('until'), tz)} ({tz}).",
                "muted",
            )
        )
        allowed = break_state.get("allowed")
        self.break_card.append(
            w.label(
                "Everything is allowed during this break."
                if allowed is None
                else "During this break: "
                + (", ".join(allowed) if allowed else "nothing is allowed"),
                "muted",
            )
        )
        if commitment is None:
            self.break_card.append(
                w.button(
                    "End break early",
                    "process-stop-symbolic",
                    css="destructive-action",
                    on_click=self._end_break,
                )
            )
        else:
            self.break_card.append(
                w.label(
                    "A strict commitment is active, so this break cannot be ended early.",
                    "muted small",
                )
            )

    def _start_break(self, _button=None) -> None:
        minutes = BREAK_DURATIONS[self.break_duration.get_selected()][0]
        allowed = [
            item.strip()
            for item in self.break_allow.get_text().split(",")
            if item.strip()
        ]
        try:
            self.window.engine.start_break(minutes, allowed or None)
            self.window.refresh()
            self.window.toast("Break started")
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Could not start break", error_text(error))

    def _end_break(self, _button=None) -> None:
        try:
            self.window.engine.end_break()
            self.window.refresh()
            self.window.toast("Break ended")
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Could not end break", error_text(error))

    def _start(self) -> None:
        minutes = DURATIONS[self.duration.get_selected()][0]
        cooldown = COOLDOWNS[self.cooldown.get_selected()][0]
        method = ("cooldown", "text", "qr")[min(self.method.get_selected(), 2)]
        delay = WHEN[self.when.get_selected()][0]
        start_at = None
        if delay:
            start_at = (datetime.now(timezone.utc) + timedelta(minutes=delay)).isoformat()
        try:
            self.window.engine.start_strict(minutes, cooldown, method, start_at=start_at)
            self.window.refresh()
            self.window.toast(
                "Strict session scheduled" if start_at else "Strict session started"
            )
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Could not start strict session", error_text(error))

    def _cancel_armed(self, commitment_id: str | None) -> None:
        if not commitment_id:
            return
        try:
            self.window.engine.cancel_armed_commitment(commitment_id)
            self.window.refresh()
            self.window.toast("Scheduled strict session cancelled")
        except Exception as error:  # noqa: BLE001
            self.window.show_error(
                "Could not cancel the scheduled session", error_text(error)
            )

    def _request_end(self) -> None:
        commitment = self.window.snapshot.get("commitment") or {}
        commitment_id = commitment.get("id")
        if not commitment_id:
            return
        kind = (commitment.get("method") or {}).get("kind", "cooldown")

        def request() -> None:
            try:
                if kind == "cooldown":
                    self.window.engine.request_commitment_end(commitment_id)
                    message = "Cool-down started"
                else:
                    self.window.engine.request_commitment_challenge(commitment_id)
                    message = "Challenge shown"
                self.window.refresh()
                self.window.toast(message)
            except Exception as error:  # noqa: BLE001
                self.window.show_error("Could not request an exit", error_text(error))

        detail = {
            "cooldown": (
                "This starts the committed cool-down. The rules stay locked "
                "until it finishes."
            ),
            "text": (
                "A locally generated phrase is shown. Type it exactly to "
                "satisfy the exit method; three errors pause retries for 30 seconds."
            ),
            "qr": (
                "The saved QR payload is shown. Enter it exactly to satisfy "
                "the exit method; a camera scan is not available in this build."
            ),
        }.get(kind, "The configured exit method is required.")
        w.confirm(
            self.window,
            "Request an early exit?",
            detail + " The commitment keeps enforcing until the exit is confirmed.",
            "Show exit method",
            request,
            destructive=True,
        )

    def _submit_challenge(self, _button=None) -> None:
        commitment = self.window.snapshot.get("commitment") or {}
        commitment_id = commitment.get("id")
        if not commitment_id:
            return
        answer = self.answer_entry.get_text() if hasattr(self, "answer_entry") else ""
        if not answer:
            self.window.toast("Enter the code first")
            return
        try:
            self.window.engine.submit_commitment_challenge(commitment_id, answer)
            self.window.refresh()
            self.window.toast("Code accepted")
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Challenge not accepted", error_text(error))

    def _cancel_deactivation(self, _button=None) -> None:
        commitment = self.window.snapshot.get("commitment") or {}
        commitment_id = commitment.get("id")
        if not commitment_id:
            return
        try:
            self.window.engine.cancel_commitment_deactivation(commitment_id)
            self.window.refresh()
            self.window.toast("Exit request cancelled")
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Could not cancel exit request", error_text(error))

    def _finish(self) -> None:
        commitment = self.window.snapshot.get("commitment") or {}
        commitment_id = commitment.get("id")
        if not commitment_id:
            return
        try:
            self.window.engine.finish_commitment_end(commitment_id)
            self.window.refresh()
            self.window.toast("Strict session ended")
        except Exception as error:  # noqa: BLE001
            self.window.show_error("Could not end session", error_text(error))
