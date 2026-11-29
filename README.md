# StayProductive

An open-source focus and self-control app for Linux, built to be **behaviourally
compatible** with Stay Focused 13 on Android: app and website blocking,
time limits, schedules, profiles, strict mode, content filtering, usage
statistics, and the companion tools around them — reimplemented natively for the
Linux desktop.

This repository contains the **specification and a runnable local application**.
The behavioural model, parity matrix, Linux architecture, and acceptance criteria
define what to build; `crates/core` implements the deterministic engine,
`crates/daemon` owns local state, and `crates/ui` is a GTK 4 + libadwaita desktop
front end. Everything is written clean-room from these documents; no code,
resources, or assets from the reference app are included or licensed.

## Status

| Phase | State |
| --- | --- |
| Behavioural analysis (static) | complete, see `docs/parity/` |
| Product specification | complete for P0/P1, see `docs/spec/` |
| Linux architecture | decided, see `docs/architecture/` |
| Core engine | **implemented** — profiles, rules, limits, schedules, commitments, 38 acceptance scenarios |
| Local state service | **implemented** — SQLite with forward migrations, profiles, quick blocks, strict cool-down/text/QR exits, settings |
| Desktop UI | **implemented** — dashboard, profiles and editor, schedules, strict session, stats, settings |
| Desktop enforcement | **implemented for GNOME and X11 app windows** — opt-in Shell extension and a supervised X11 adapter covering app blocks, quick blocks, and daily/hourly app usage limits |
| Browser enforcement | **implemented for host rules, keyword replacement, and opt-in feed surfaces** — Manifest V3 extension plus a per-user native host; Chrome/Chromium live-tested for the core layers, Firefox manifest-reviewed; site limits and DNS filtering remain |
| Distribution | **Debian package built and validated**; RPM spec, Arch `PKGBUILD`, and a Flatpak manifest are present but have not been built here |
| Runtime parity verification | impossible against the reference without a device; parity is defined by the acceptance suite |

The current build is useful as a real, persistent focus planner: profiles,
schedules, limits, strict commitments, and state survive restarts. On GNOME it
can also block application windows and enforce daily/hourly application usage
limits once the bundled Shell extension is installed and enabled — the
extension reports the focused app, the daemon accumulates foreground time in
the engine's usage ledger, and a reached limit blocks like any other rule.
Website host rules and keywords work in Chrome/Chromium through the bundled
extension (see below): host blocks are applied before the request, and a
keyword-blocked page is replaced after it commits. Shorts/Reels/Stories and
other feeds can be replaced per profile without blocking the whole site; stale
selectors report `Degraded`. Site time limits, DNS filtering, and non-X11/GNOME
compositors are still missing. The GNOME extension does not yet report screen
lock, so pickups are counted from the X11 adapter (and from any heartbeat that
includes `locked`). The dashboard and Settings page report the adapter state
rather than pretending. The design note in
[`docs/design/evidence-based-focus.md`](docs/design/evidence-based-focus.md)
records the research behind if-then plans, progress records, pauses, and
breaks, and the claims the interface does not make.

### Implemented today

- Rust core with a pure `(state, event, now)` decision function.
- Local state service over newline-delimited JSON on a same-user Unix socket at
  `$XDG_RUNTIME_DIR/stayproductive/daemon.sock` (stdio stays for tests); the UI
  never writes the state file directly.
- The daemon is independent of the window: closing the UI keeps schedules,
  enforcement policy refresh, and blocks running. A systemd user unit
  (`stayproductive.service`, `Restart=always`) restarts a killed daemon, and
  Settings offers opt-in autostart. The unit is written per user; nothing is
  enabled without an explicit action.
- SQLite state at `$XDG_DATA_HOME/stayproductive/state.db` (fallback
  `~/.local/share/stayproductive/state.db`), with WAL, `0600` mode, and a
  `0700` parent. A pre-SQLite `state.json` is imported once and kept as a
  timestamped backup; migrations are numbered and transactional.
- GTK 4 + libadwaita UI: dashboard, profile CRUD and editor (installed-app
  chooser by display name, sites, keywords, allowlists, limits, pickup limits,
  six schedule kinds), schedules, quick blocks, strict sessions with a real
  cool-down, stats, and settings.
- Keyboard and screen-reader support: Control+1…6 switch pages in sidebar
  order, Control+N creates a profile, Control+? lists every shortcut; icon-only
  buttons and sidebar rows carry explicit accessible names, the decorative
  enforcement dot is not announced, and reduced-motion settings remove the page
  transition.
- Timezone defaults to the system zone through `iana-time-zone`; the start of day
  and timezone are editable.
- Lock mode: a locally hashed Argon2id password gates rule edits and asks for
  the password when the app opens. Leaving lock mode needs the password; wrong
  attempts back off and recover. It does not encrypt usage data or stop a user
  who edits the database from a terminal. Blocking a phone-settings app is a
  documented gap because Linux has no equivalent surface.
- Breaks: start a time-boxed break with no allowlist (everything allowed) or
  with a list (only those apps allowed, the rest show a break card with the end
  time). Breaks are durable, can be ended early, and are refused during a strict
  commitment.
- Goal-based unlock: a rule can grant target-app access after a chosen amount
  of time in an earning app while the target is blocked. Credit is consumed as
  the target is used, expires at the next start-of-day, survives a restart, and
  is shown as an allow-with-notice on the dashboard.
- Low-time alerts: at 10, 5, 2 and 1 minutes left on an app limit the daemon
  sends one desktop notification per threshold, records it across restarts, and
  offers an "Open" action that focuses the app. Delivery needs a running
  notification daemon; the click path is not yet measured on a live desktop.
- Strict commitments block profile edits and pauses in both the UI and the
  daemon, and survive restart. A session's exit method is chosen at setup:
  cool-down, an exact locally generated text phrase with a 30-second lockout
  after three wrong answers, or a saved QR code payload. Camera QR scanning and
  password lock mode are not available in this build.
- Foreground usage tracking for apps with rules: either adapter heartbeat (the
  GNOME extension or the X11 adapter) names the focused app, the daemon
  attributes intervals to the core usage ledger, and daily/hourly app limits
  enforce for real, even with the GTK window closed. Usage survives restart,
  stops behind the block overlay or a locked session, and drives launch limits.
  A locked-to-unlocked heartbeat counts one pickup, and a reached pickup limit
  blocks with `R-PICKUP`. The X11 adapter writes `locked`; the GNOME extension
  does not yet, so a GNOME-only session still records no pickups.
- A profile can be duplicated under a new name. The copy keeps the rules and
  does not take the original's usage. A clashing name is refused, and so is a
  duplicate during an active strict session.
- Pausing offers 1, 5, 10, 15, 30, and 60 minutes, the rest of today, or until
  you resume. Rest of today ends at the next start of day from the saved clock
  settings. Zero minutes stays paused until resume, including across a restart.
- Stats: today, week, and month screen time; top distractions ranked by time
  with share and previous-period trend; block, pickup, and launch counts; and
  block history with reason codes and end times. The dashboard shows today's
  total and top three distractions.
- Export and delete usage data from the Stats page. An export is a versioned
  zip of profiles, settings, commitments, and monthly usage, written with mode
  `0600`; deleting history asks first, removes intervals, launches, pickups, and
  block decisions, and keeps profiles plus any active strict session. Settings →
  Backup restores an export: a clean install is replaced, a used install is
  merged without shortening an active strict session, and usage counters are
  left in the archive rather than re-imported.
- IPC version negotiation: the client and daemon exchange a schema version; a
  newer daemon is reported to the user with an update message while blocking
  continues in the background. Settings → Reset clears profiles, rules, quick
  blocks, and history after a destructive confirmation; an active strict session
  refuses the reset, and ended commitments are kept.
- GNOME Shell integration: a short-lived `enforcement.json` policy, an opt-in
  extension that overlays blocked application windows on Wayland and XWayland,
  a runtime heartbeat, and an install/status flow in Settings.
- Browser extension for Chrome/Chromium, Brave, Edge, and Firefox: the daemon
  answers `browser_decision` for every navigation, `browser_policy` feeds
  dynamic `declarativeNetRequest` host rules refreshed once a minute, quick
  site blocks outrank normal allows, and a keyword block mounts a closed-shadow
  overlay without touching the address bar. Per-profile surface toggles use a
  versioned selector pack to replace Shorts/Reels/Stories/Spotlight/For-you
  feeds in place, and report `Degraded` when selectors go stale. The native host
  is a short Python proxy with a fixed command allowlist and a 1 MiB frame
  limit, installed per user without root. Site limits are reported as a
  limitation, not approximated.
- Hyprland and sway/i3 adapters: automatic detection via
  `HYPRLAND_INSTANCE_SIGNATURE`, `SWAYSOCK` or `I3SOCK`; focus tracking and
  blocked windows moved to scratchpad/hidden workspaces with the shared
  heartbeat contract. Their full-screen cards are best-effort overlays on
  native Wayland and have not been verified on a live compositor. sway
  tracks focus over the i3 IPC socket; Hyprland polls `hyprctl -j`.
- sway/i3 adapter: automatic detection via `SWAYSOCK`/`I3SOCK`, focus tracking
  over the i3 IPC socket, blocked windows moved to the scratchpad, and the same
  heartbeat/policy contract as the X11 adapter. The full-screen card is a
  best-effort overlay on native Wayland and has not been verified on a live
  compositor.
- Distribution packaging: a `make install` layout under `/usr` with launchers,
  desktop entry, AppStream metadata, scalable icon, and a disabled-by-default
  systemd user unit; a Debian builder that assembles and validates a `.deb`;
  RPM and Arch specs; and a Flatpak manifest. The Debian package is built and
  inspected here; the other formats are unbuilt specs, stated as such.
- The dashboard only says enforcement is active when the extension heartbeat is
  fresh and reports a loaded policy; otherwise it explains what is missing.
- An optional if-then plan on a profile ("when this happens, I will…"),
  shown again on the dashboard. It is a reminder, not an enforced rule.
- A five-step first-run wizard: purpose, a goal (Social, Work, Study, Sleep,
  Custom), an honest capability list, one editable starter profile, and a done
  screen. It appears only on a clean state, creates exactly one profile, and can
  be re-run from Settings → Help.
- Blocking warnings are dismissible per session so a known gap does not shout on
  every refresh — the underlying state is unchanged and reappears after a
  restart or once enforcement recovers and drops again.

### Not implemented yet

Site time limits, DNS sinkholing for adult domains (the extension applies a
neutral DNR block instead), non-X11/GNOME compositor adapters,
tray integration, usage timeline charts, a separate seven-day report, site usage,
restoring usage counters from a
backup, full translation catalogs, and manual screen-reader/high-contrast
verification. Keyword blocking happens after navigation commits because
`declarativeNetRequest` has no keyword filter, so a frame may paint first; host
rules do block before the request. The Firefox manifest is reviewed but the
extension has not been loaded in Firefox.
Notifications and the DNS helper are listed in
onboarding but deliberately unavailable, so nothing is enabled by clicking
through the wizard. Autostart is implemented through the systemd user unit, but
only for the default data file with a running systemd user manager. These
remain tracked as `todo`/`wip`/`gap`
in [`docs/parity/feature-matrix.md`](docs/parity/feature-matrix.md).

## Run the desktop app

Prerequisites: Rust stable, Python 3.10+, PyGObject, GTK 4, and libadwaita 1.

```sh
./stayproductive
```

The launcher builds the release state service if needed, starts or connects to
the background daemon, then opens the GTK window. To use a different data
location (for testing or a portable profile), point `STAYPRODUCTIVE_STATE` at
the file name; the database is created beside it:

```sh
STAYPRODUCTIVE_STATE=/tmp/stayproductive-test/state.json ./stayproductive
```

`STAYPRODUCTIVE_DB` overrides the database path directly.

Closing the window no longer stops blocking: the daemon stays connected to the
same socket below `$XDG_RUNTIME_DIR/stayproductive/`. Relaunching reuses it. To
stop it explicitly, use **Settings → Background service** or:

```sh
systemctl --user stop stayproductive.service
```

If you started it without systemd, send `shutdown` over the socket or kill the
`stayproductive-daemon --socket` process; it removes its socket on exit. The
state is persisted either way. There is no account, network call, or telemetry.

Custom data paths get a hashed socket name so a test instance never talks to the
login daemon. `STAYPRODUCTIVE_SOCKET` overrides the socket path entirely.

Autostart is opt-in: turn on **Settings → Background service → Start at login**,
or choose **Set up** in the onboarding capability step. It requires a running
systemd user manager and the default data path, and reports why it is
unavailable otherwise.

On a clean state the first-run wizard opens automatically and offers a goal-based
starter profile. Completing it writes `onboarding.json` next to `state.json`; to
see the wizard again, either run it from **Settings → Help** or delete that
marker. Re-running never resets profiles or commitments.

On distributions where the Python GTK bindings are packaged separately, install
`python3-gi`, `gir1.2-gtk-4.0`, and `gir1.2-adw-1` first. The app deliberately
does not use `pip` for PyGObject.

### Install from a package

The repository builds a Debian package without root:

```sh
packaging/deb/build.sh
sudo apt install ./packaging/out/stayproductive_*_*.deb
```

The same tree can be staged manually with
`sudo make -C packaging install PREFIX=/usr`. Installed files go to `/usr/bin`,
`/usr/lib/stayproductive`, `/usr/share/applications`, `/usr/share/metainfo`,
`/usr/share/stayproductive` (GNOME and browser companions), and a
`stayproductive.service` user unit that stays **disabled** until you enable it.
`make -C packaging uninstall` removes the files and leaves profiles, history,
and commitments alone.

RPM, Arch, and Flatpak files are included in `packaging/`; only the Debian
package was built and inspected on this machine, so the others are documented
specifications rather than tested artifacts. The Flatpak build additionally
cannot run the browser native host or install the GNOME extension from inside
the sandbox. See [`packaging/README.md`](packaging/README.md).

### Enable desktop blocking on GNOME

1. Open **Settings → Desktop integration** and choose **Install**.
2. Log out and back in once. GNOME Shell only loads a newly installed extension
   after a Shell restart.
3. Open StayProductive again. The sidebar and Settings page should show
   **Enforcement active**, and blocking an application in an active profile
   should cover its window.

The extension is optional and local. It enforces application `block` rules,
application quick blocks, and daily/hourly application usage limits (by
reporting the focused app so the daemon can attribute foreground time); sites
and keywords are covered by the browser extension below. Launch limits follow
foreground entries. Pickup limits follow a heartbeat `locked` edge, which the
X11 adapter writes; the GNOME extension does not send it yet. The daemon keeps refreshing the policy
while it runs, including when the window is closed, so enforcement continues
until the daemon is stopped.
See [`integrations/gnome/README.md`](integrations/gnome/README.md)
for the policy format, usage tracking, emergency unblock, privacy notes, and
uninstall steps.

### Enable desktop blocking on X11

On a plain X11 session there is nothing to install. When the environment has
`DISPLAY`, no `WAYLAND_DISPLAY`, and `XDG_SESSION_TYPE` is not `wayland`, the
daemon starts `stayproductive-x11` itself and restarts it if it exits. The
adapter watches EWMH focus, hides a blocked window, and covers every monitor
with the block explanation. The explanation card is shown on the monitor that
holds the blocked window, and keyboard focus follows it there. When
systemd-logind reports a screen lock or suspend, the overlay is released so it
cannot cover a lock screen or security prompt; the blocked window stays hidden
and the block resumes on unlock. It is a separate process so closing the
StayProductive window does not stop enforcement.

If the daemon cannot find the launcher, point it at the checkout script
explicitly (useful for a portable install or development build):

```sh
STAYPRODUCTIVE_X11_ADAPTER="$PWD/stayproductive-x11" ./stayproductive
```

`STAYPRODUCTIVE_X11_ADAPTER=0` disables the adapter. Diagnostics:

```sh
cat "${XDG_RUNTIME_DIR:-/tmp}/stayproductive/x11-adapter.json"
cat "${XDG_RUNTIME_DIR:-/tmp}/stayproductive/x11-adapter.log"
```

The adapter covers application windows only. It also reports the focused app so
daily and hourly application usage limits work on X11, including while the GTK
window is closed. A compositor without EWMH support and dynamic workspace
changes are not handled yet. Card placement across monitors and the lock/suspend
handshake are implemented, but Xvfb cannot present two monitors to GDK or lock a
real session, so those visuals still need a logged-in X11 desktop; the live test
asserts the single-monitor heartbeat fields.
Xvfb test runs use a direct unmap because there is no window manager; a real X11
login is still needed to judge iconification and overlay visuals. Start at login
also depends on the session exporting `DISPLAY`/`XAUTHORITY` to the systemd user
manager; enabling autostart from Settings imports them for the current manager,
and the unit passes them through with `PassEnvironment`. See
[`docs/spec/implementation-notes.md`](docs/spec/implementation-notes.md).

### Enable website and keyword blocking in the browser

The extension is a companion, not a second engine: the daemon still decides
every block, so site and keyword rules behave the same as app rules and carry
the same reason code and end time.

Chrome, Chromium, Brave, Edge:

1. Open `chrome://extensions`, enable **Developer mode**, choose **Load
   unpacked**, and select `integrations/browser-extension/extension`.
2. Copy the extension ID from the card.
3. Install the native host for that ID:

   ```sh
   python3 integrations/browser-extension/install.py \
     --browser chrome --extension-id <the-id-from-step-2>
   ```

4. Restart the browser and press **Reload** on the extension. A blank badge
   means the host and daemon are reachable; `!` means they are not.

Firefox: load `extension/manifest.firefox.json` from
`about:debugging#/runtime/this-firefox` as a temporary add-on, then run
`python3 integrations/browser-extension/install.py --browser firefox`. The
fixed ID is `stayproductive@local`; a signed permanent build is not packaged.

The extension asks for `nativeMessaging`, `declarativeNetRequest`, `storage`,
`alarms`, and `<all_urls>`. URLs and titles go only to the local daemon socket
for one decision and are not stored. Host blocks happen before the request;
keyword blocks replace the page after commit. Per-profile surface toggles are
available in the profile editor; stale selectors report `Degraded`. Site time
limits are not implemented and `browser_policy` says so. See
[`integrations/browser-extension/README.md`](integrations/browser-extension/README.md)
for uninstall, troubleshooting, and the full limitation list.

### Verify the engine

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The acceptance suite is `crates/core/tests/acceptance.rs`; every test names the
`A-*` identifier from `docs/acceptance/parity-tests.md`. The end-to-end service
test is `crates/daemon/tests/protocol.rs`; it drives the real daemon binary over
stdio and over the Unix socket, and checks strict locks, the cool-down refusal,
restart persistence, state-file permissions, socket privacy and single-instance
behaviour, the generated enforcement policy, the extension heartbeat gate, and
the browser decision/policy replies.
The GNOME matching helpers and browser extension have compositor-free tests:

```sh
gjs -m integrations/gnome/tests/matching.test.js
node --test integrations/browser-extension/tests/*.test.mjs
python3 -m unittest discover -s integrations/browser-extension/tests -v
python3 -m unittest discover -s packaging/tests -v
PYTHONPATH=crates/ui python3 -m unittest discover -s crates/ui/tests
```

The X11 adapter has a live check against a throwaway Xvfb display; it is opt-in
because it starts an X server and a second GTK process:

```sh
STAYPRODUCTIVE_X11_LIVE=1 PYTHONPATH=crates/ui \
  python3 -m unittest crates.ui.tests.test_x11_live
```

The Python suite covers desktop-entry discovery, the onboarding goal/starter
profile logic, the socket client (detach, reconnect, state mismatch), the
systemd unit text and service-state logic, and the display-free X11 matching,
monitor-card choice, and planner pause/resume rules. The GTK wizard itself is
construction-smoke-tested under Xvfb; visual inspection is not an acceptance
test. The browser extension's Node tests check host matching, rule priority,
redirect parameters, subframe handling, and block-page text; its Python tests
check native-messaging framing, the command allowlist, daemon failures, and the
installer in a temporary `HOME`. Chrome has been exercised live with the real
daemon; that run is evidence, not a CI browser test.

## What "identical behaviour" means here

The goal is feature and behaviour parity as a user experiences it, not
source-level similarity:

- the same **decisions** — what is blocked, when, for how long, and why;
- the same **flows** — onboarding, profile creation, schedule editing, breaks,
  strict-mode setup, deactivation;
- the same **edge cases** — pause/override, cooldowns, grace periods, clock
  changes, app restarts, multiple monitors, screen lock;
- the same **explanations** — the block screen says why and until when.

Android-only mechanisms are mapped to honest Linux equivalents; where no safe
equivalent exists, the spec says so instead of pretending. See
[`docs/architecture/linux-design.md`](docs/architecture/linux-design.md).

## Feature pillars

1. **Blocking engine** — per-app and per-site rules, allowlists, keywords, and
   in-app content surfaces (Reels, Shorts, Stories, …).
2. **Limits and schedules** — daily/hourly usage limits, launch limits, time
   windows, day-of-week schedules, start-of-day offset.
3. **Profiles** — named bundles of rules and schedules, activatable manually or
   by condition, with templates.
4. **Strict mode and lock mode** — commitments: delayed deactivation, QR or
   text challenges, friend approval, password-gated settings.
5. **Awareness** — usage stats, top distractions, pickups, weekly reports,
   low-time alerts.
6. **Focus tools** — Pomodoro sessions, break timers, ambient sounds, quick
   block.
7. **Desktop integration** — tray, notifications, GNOME/KDE/sway/Hyprland
   adapters, browser extension, optional system DNS filtering.

## Documentation map

| Document | Purpose |
| --- | --- |
| [`AGENTS.md`](AGENTS.md) | how an agent works in this repo; rules and definition of done |
| [`docs/parity/app-analysis.md`](docs/parity/app-analysis.md) | behaviour-focused analysis of the reference app |
| [`docs/parity/feature-inventory.md`](docs/parity/feature-inventory.md) | subsystem inventory with confidence labels |
| [`docs/parity/feature-matrix.md`](docs/parity/feature-matrix.md) | every feature → priority → Linux mechanism → acceptance ID |
| [`docs/spec/domain-model.md`](docs/spec/domain-model.md) | entities, fields, invariants, storage |
| [`docs/spec/blocking-engine.md`](docs/spec/blocking-engine.md) | detection, decision precedence, enforcement, timers |
| [`docs/spec/schedules-and-conditions.md`](docs/spec/schedules-and-conditions.md) | schedules, activation conditions, pause/extend/break |
| [`docs/spec/strict-and-lock.md`](docs/spec/strict-and-lock.md) | commitments, deactivation methods, lock mode |
| [`docs/spec/content-filtering.md`](docs/spec/content-filtering.md) | sites, keywords, in-app surfaces, adult filtering |
| [`docs/spec/ux-flows.md`](docs/spec/ux-flows.md) | screens and state transitions |
| [`docs/architecture/linux-design.md`](docs/architecture/linux-design.md) | components, stack, desktop support, threat model |
| [`docs/acceptance/parity-tests.md`](docs/acceptance/parity-tests.md) | Given/When/Then acceptance suite |
| [`docs/legal/clean-room.md`](docs/legal/clean-room.md) | IP rules for contributors |

## Implementation stack

- **Core**: Rust, no runtime, no desktop dependency.
- **Local state service**: Rust binary that owns `State` and persists it in
  SQLite with transactional, forward-only migrations. The desktop transport is
  newline-delimited JSON over a same-user Unix socket, owned by a systemd user
  unit; stdio remains for tests.
  The D-Bus surface in the architecture document replaces it without moving
  decision logic out of `core`.
- **Desktop UI**: GTK 4 + libadwaita through PyGObject. The Python layer only
  renders state and sends commands; it contains no blocking decisions.
- **Desktop integration**: an X11 EWMH adapter (a supervised standalone process
  that hides blocked windows and draws a per-monitor overlay) and an opt-in
  GNOME Shell extension for application windows, both driven by a short-lived
  policy file and a runtime heartbeat. Further adapters (sway/i3 IPC, Hyprland
  IPC, KWin script), the browser extension (Manifest V3), and the optional
  privileged DNS helper are planned.
- **Packaging**: the systemd user unit is written by the app today; Flatpak (user
  mode, no system-wide blocking), `.deb`, `.rpm`, and Arch packages are planned.

The architecture document still specifies D-Bus and gtk-rs as the target M1
stack. The runnable build uses newline JSON over a Unix socket and PyGObject as
a deliberate, documented first step; both are behind the same daemon boundary
and can be replaced without changing the core engine.

All features are free. There is no paywall, account requirement, telemetry, or
cloud dependency; sync and accountability are optional and self-hostable.

## Reference material

The analysis was performed on a locally held APK that is **not** part of this
repository. Heavy artifacts (decompiled sources, the decoded project, native
libraries) stay outside git; `scripts/link-reference.sh` links them into
`reference/` for local use. See [`reference/README.md`](reference/README.md).

## Contributing

Read [`AGENTS.md`](AGENTS.md) and [`docs/legal/clean-room.md`](docs/legal/clean-room.md)
first. Every behaviour change must update the parity matrix and the acceptance
suite.

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

StayProductive is not affiliated with, endorsed by, or derived from the source
code of any commercial product. Product names mentioned in analysis documents
are trademarks of their owners and are used only to describe compatibility
targets.
