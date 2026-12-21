# StayProductive

![StayProductive: make a focus plan, set a boundary, and review your time.](docs/assets/stayproductive-workflow.svg)

**A local-first focus app for Linux.** Plan study or work sessions, put limits on distracting apps and sites, and see how you spend your time. No account or cloud service is required.

[Run the app](#quick-start) · [Check desktop and browser support](#what-works-today) · [Setup and integration guide](docs/getting-started.md)

## Start with one small plan

1. **Choose a focus profile.** Start with the suggested setup or create a profile for something specific, such as a weekday study session.
2. **Set a boundary.** Add a schedule, a quick block, or a daily app limit. Enable only the desktop or browser integrations you want.
3. **Review and adjust.** Use the dashboard and usage stats to see what happened. A strict session is an optional commitment with a documented way out.

## Quick start

On Linux, install Rust 1.85 or newer, Python 3.10+, PyGObject, GTK 4, and libadwaita 1. Install the GTK bindings from your distribution, not through pip. For example, on Debian or Ubuntu:

```sh
sudo apt install git build-essential python3 python3-gi gir1.2-gtk-4.0 gir1.2-adw-1
```

With Rust installed, run:

```sh
git clone https://github.com/hassanraza-ai/StayProductive.git
cd StayProductive
./stayproductive
```

The launcher builds the Rust daemon and opens the GTK app. On first run, choose a starter profile. You can explore profiles and schedules before enabling any blocking integrations. Closing the window does **not** stop the background service or active rules; use **Settings → Background service** when you want to stop it. Start at login is opt-in.

For a Debian package build or detailed setup and removal instructions, see the [setup guide](docs/getting-started.md#install-from-a-package) and [packaging docs](packaging/README.md).

## What works today

| Area | Available |
| --- | --- |
| Focus planning | Profiles, schedules, quick blocks, app limits, strict sessions, and persistent usage stats. |
| Desktop blocking | Application-window enforcement on X11 and through the opt-in GNOME Shell extension. Other Wayland compositors are not supported. |
| Browser blocking | Host rules, keyword blocking, and opt-in feed filtering through the bundled browser companion. Chrome/Chromium have been live-tested; Firefox is documented as a temporary add-on, not a signed release. |
| Not shipped | Website time limits and system DNS filtering. RPM, Arch, and Flatpak packaging files are present but are not validated releases. |

For installation steps and limitations, see [GNOME](integrations/gnome/README.md), [X11](docs/getting-started.md#enable-desktop-blocking-on-x11), or the [browser companion](integrations/browser-extension/README.md).

## Local by design

A Rust decision engine evaluates the rules. A local daemon owns the SQLite state and speaks to the GTK desktop app over a same-user Unix socket. The browser and desktop integrations are optional. The app does not require sign-in, send telemetry, or depend on a cloud service.

Read the [Linux architecture](docs/architecture/linux-design.md), the [design evidence and its limitations](docs/design/evidence-based-focus.md), or the [feature compatibility matrix](docs/parity/feature-matrix.md).

## Contributing and license

Before changing behavior, read the [repository guide](AGENTS.md), [clean-room policy](docs/legal/clean-room.md), and [acceptance tests](docs/acceptance/parity-tests.md). See the [verification commands](docs/getting-started.md#verify-the-engine).

StayProductive is an independent project and is not affiliated with or endorsed by any commercial focus app. [Apache-2.0 + NO CLAUDE](LICENSE) · [Notices](NOTICE)
