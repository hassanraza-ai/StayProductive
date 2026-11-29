# Parity matrix

Single source of truth for **what must exist** and **how it is proven**. Every
row has an ID used by specs, tests, commits, and PRs.

Priorities: **P0** = required for first usable release; **P1** = required for
behavioural parity; **P2** = platform extra / honest gap.

Status values: `todo`, `wip`, `done`, `gap` (documented, deliberately not
implemented), `decision` (blocked on a product/architecture decision).

`wip` means some implementation exists (core, daemon, or GTK UI) but at least
one required layer or automated acceptance evidence is still outstanding. See
[`../spec/implementation-notes.md`](../spec/implementation-notes.md).

The runnable build (November 2026) has the core engine, an autonomous local JSON
state service behind a same-user Unix socket and an opt-in systemd user unit, a
GTK 4 + libadwaita UI, and a five-step first-run onboarding wizard. A supervised
X11 adapter enforces application `block` rules, application quick blocks, and
daily/hourly application usage limits on real windows; an opt-in GNOME Shell
extension does the same for native Wayland and XWayland. The observer reports
the focused app, the daemon attributes foreground intervals to the engine's
usage ledger, and a reached limit produces a policy entry like any other block.
It does **not** yet enforce sites system-wide, site time limits, in-page
surfaces, or other compositors. A daily pickup limit is enforced when a
heartbeat reports the screen unlocking; the GNOME extension does not yet send
that bit, and an hourly pickup limit has no separate test. A Manifest V3 browser
extension is implemented for Chrome/Chromium and Firefox (reviewed, not yet
loaded there): it applies host rules before the request through
`declarativeNetRequest`, asks the daemon for every navigation, and replaces a
keyword-blocked page after commit. Every row whose user-visible result depends
on those missing layers remains `wip` or `todo`. The app reports enforcement as
active only when an adapter heartbeat is fresh and has loaded a valid policy.

## 1. Profiles and rules

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-PROF-01 | Create, rename, duplicate, delete profiles | P0 | core + SQLite | domain §3 | A-PROF-01 | done |
| F-PROF-02 | Activate a profile manually; deactivate it | P0 | D-Bus + UI | sched §6 | A-PROF-02 | done |
| F-PROF-03 | Only one manually activated profile at a time | P0 | engine invariant | domain §4 | A-PROF-03 | done |
| F-PROF-04 | Profile templates (Focus, Sleep, Detox, Exam, …) | P1 | bundled presets | sched §7 | A-PROF-04 | wip |
| F-PROF-05 | Copy items from an existing profile | P1 | UI | ux §4 | A-PROF-05 | done |
| F-PROF-06 | Mark profile as strict-mode eligible | P1 | engine | strict §3 | A-PROF-06 | done |
| F-RULE-01 | Block selected apps | P0 | compositor adapter | block §5 | A-RULE-01 | done |
| F-RULE-02 | Block selected websites | P0 | DNS + extension | content §2 | A-RULE-02 | done |
| F-RULE-03 | Block selected keywords | P1 | extension + URL pipe (after commit) | content §3 | A-RULE-03 | wip |
| F-RULE-04 | Allowlist apps (override non-strict rules) | P0 | engine | block §4 | A-RULE-04 | done |
| F-RULE-05 | Allowlist websites | P1 | engine + resolver | content §2 | A-RULE-05 | done |
| F-RULE-06 | Goal-based unlock (spend time to earn access) | P1 | engine counters | block §6 | A-RULE-06 | done |
| F-RULE-07 | Wait timer after usage | P1 | engine timer | block §6 | A-RULE-07 | done |
| F-RULE-08 | Quick block for N minutes | P1 | UI + engine | block §6 | A-RULE-08 | done |

## 2. Limits and counters

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-LIM-01 | Daily usage limit per app | P0 | event log + counters | block §4 | A-LIM-01 | done |
| F-LIM-02 | Hourly usage limit per app | P0 | event log + counters | block §4 | A-LIM-02 | done |
| F-LIM-03 | Daily/hourly launch limits | P1 | tracker | block §4 | A-LIM-03 | done |
| F-LIM-04 | Daily/hourly pickup (unlock) limits | P1 | logind | block §4 | A-LIM-04 | done |
| F-LIM-05 | Limits survive restart and crash | P0 | persisted events | block §7 | A-LIM-05 | done |
| F-LIM-06 | Counter day boundary honours start-of-day | P0 | period calculator | sched §2 | A-LIM-06 | done |
| F-LIM-07 | Low-time alerts at thresholds | P1 | notifications | block §8 | A-LIM-07 | done |

## 3. Schedules and activation

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-SCH-01 | Daily time window | P0 | scheduler | sched §3 | A-SCH-01 | done |
| F-SCH-02 | Day-of-week windows (per-day) | P0 | scheduler | sched §3 | A-SCH-02 | done |
| F-SCH-03 | Multiple intervals per day | P1 | scheduler | sched §3 | A-SCH-03 | done |
| F-SCH-04 | Full-day and one-time/custom windows | P1 | scheduler | sched §3 | A-SCH-04 | done |
| F-SCH-05 | Hourly pattern | P1 | scheduler | sched §3 | A-SCH-05 | done |
| F-SCH-06 | Start-of-day offset | P0 | period calculator | sched §2 | A-SCH-06 | done |
| F-SCH-07 | Pause profile for 1/5/10/15/30 min, 1 h, today | P0 | engine state | sched §5 | A-SCH-07 | done |
| F-SCH-08 | Indefinite pause (no duration) | P1 | engine state | sched §5 | A-SCH-08 | done |
| F-SCH-09 | Extend an active block | P1 | engine state | sched §5 | A-SCH-09 | done |
| F-SCH-10 | Schedule change detection (no restart needed) | P0 | scheduler invalidation | sched §4 | A-SCH-10 | done |
| F-SCH-11 | Location activation | P2 | GeoClue2 | sched §6 | A-SCH-11 | decision |

## 4. Strict mode and lock mode

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-STR-01 | Activate strict mode until an expiry time | P0 | commitment state | strict §4 | A-STR-01 | done |
| F-STR-02 | Activate strict mode for a schedule | P1 | commitment state | strict §4 | A-STR-02 | wip |
| F-STR-03 | Cool-down deactivation with visible timer | P0 | timer + state | strict §5 | A-STR-03 | done |
| F-STR-04 | Random-text challenge | P1 | challenge | strict §5 | A-STR-04 | done |
| F-STR-05 | QR challenge using a saved code | P1 | challenge | strict §5 | A-STR-05 | wip |
| F-STR-06 | Friend approval (optional, self-hosted) | P2 | HTTP + state | strict §5 | A-STR-06 | decision |
| F-STR-07 | Password gates app/settings/edits | P1 | argon2id + policy | strict §6 | A-STR-07 | wip |
| F-STR-08 | Block phone-settings access while locked | P1 | portal/overlay | strict §6 | A-STR-08 | gap |
| F-STR-09 | Block restriction edits while locked | P0 | policy | strict §6 | A-STR-09 | done |
| F-STR-10 | Lock mode with normal-mode exit | P1 | state machine | strict §6 | A-STR-10 | done |
| F-STR-11 | Survive restart; commitment cannot be silently cleared | P0 | atomic store | strict §7 | A-STR-11 | done |
| F-STR-12 | Uninstall/settings hardening | — | no safe equivalent | strict §8 | — | gap |
| F-STR-13 | Strict alarm with challenge | P2 | timer + challenge | strict §9 | A-STR-13 | todo |

## 5. Content filtering

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-CON-01 | Detect and block short-video surfaces in web clients | P1 | extension DOM rules | content §4 | A-CON-01 | done |
| F-CON-02 | Detect and block Stories/Spotlight/Reels surfaces | P1 | extension | content §4 | A-CON-02 | done |
| F-CON-03 | Per-surface toggles (Shorts, Reels, Stories, …) | P1 | settings | content §4 | A-CON-03 | done |
| F-CON-04 | Adult-domain filtering | P1 | DNS lists | content §5 | A-CON-04 | wip |
| F-CON-05 | Block unsupported browsers (policy) | P2 | engine | content §6 | A-CON-05 | todo |
| F-CON-06 | Keyword matching is case-insensitive | P0 | engine | content §3 | A-CON-06 | done |
| F-CON-07 | Native mobile surfaces | — | not reproducible | content §7 | — | gap |
| F-CON-08 | In-app browser webviews | — | not inspectable | content §7 | — | gap |

## 6. Awareness and statistics

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-STA-01 | Record foreground intervals per app/site | P0 | tracker + SQLite | block §7 | A-STA-01 | done |
| F-STA-02 | Today / week / month totals | P1 | queries | ux §7 | A-STA-02 | done |
| F-STA-03 | Top distractions ranking | P1 | queries | ux §7 | A-STA-03 | done |
| F-STA-04 | Usage timeline | P2 | queries + chart | ux §7 | A-STA-04 | todo |
| F-STA-05 | Pickup and launch counts | P1 | logind/tracker | ux §7 | A-STA-05 | done |
| F-STA-06 | Seven-day report and comparison | P2 | report view | ux §7 | A-STA-06 | wip |
| F-STA-07 | Block/deny history with reasons | P1 | event log | block §7 | A-STA-07 | done |
| F-STA-08 | Export and delete usage data | P0 | store | ux §8 | A-STA-08 | done |

## 7. UX, onboarding, settings

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-UX-01 | Onboarding: purpose, permissions, first profile | P0 | GTK wizard | ux §2 | A-UX-01 | done |
| F-UX-02 | Dashboard: status, profile, remaining time, quick actions | P0 | GTK | ux §3 | A-UX-02 | done |
| F-UX-03 | Block screen explains reason and end time | P0 | GNOME overlay | ux §5 | A-UX-03 | wip |
| F-UX-04 | Break countdown screen | P1 | overlay | ux §5 | A-UX-04 | done |
| F-UX-05 | Profile editor with apps, sites, keywords, limits | P0 | GTK | ux §4 | A-UX-05 | done |
| F-UX-06 | Schedule editor per schedule type | P0 | GTK | ux §4 | A-UX-06 | done |
| F-UX-07 | Strict-mode setup and deactivation flows | P1 | GTK | ux §6 | A-UX-07 | wip |
| F-UX-08 | Settings: start of day, notifications, autostart, theme | P1 | GTK | ux §8 | A-UX-08 | wip |
| F-UX-09 | Tray icon with pause/resume/quick block | P1 | StatusNotifier | ux §9 | A-UX-09 | todo |
| F-UX-10 | Keyboard-first navigation and screen-reader labels | P0 | GTK/a11y | ux §12 | A-UX-10 | done |
| F-UX-11 | Localisation-ready strings | P1 | gettext | ux §12 | A-UX-11 | todo |
| F-UX-12 | Backup/restore of all state | P1 | JSON archive | ux §8 | A-UX-12 | wip |

## 8. Platform integration

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-PLAT-01 | Daemon autostart and restart | P0 | systemd user unit | arch §5 | A-PLAT-01 | done |
| F-PLAT-02 | X11 foreground detection and enforcement | P0 | EWMH | arch §4 | A-PLAT-02 | done |
| F-PLAT-03 | sway/i3 adapter | P1 | IPC | arch §4 | A-PLAT-03 | wip |
| F-PLAT-04 | Hyprland adapter | P1 | IPC | arch §4 | A-PLAT-04 | wip |
| F-PLAT-05 | GNOME Shell adapter | P2 | extension + policy file | arch §4 | A-PLAT-05 | wip |
| F-PLAT-06 | KDE/KWin adapter | P2 | script + D-Bus | arch §4 | A-PLAT-06 | todo |
| F-PLAT-07 | System-wide DNS filtering (optional helper) | P1 | polkit + resolver | arch §7 | A-PLAT-07 | decision |
| F-PLAT-08 | Browser extension (URL + DOM signals) | P1 | WebExtension + native host | content §2 | A-PLAT-08 | wip |
| F-PLAT-09 | Idle/lock/suspend awareness | P0 | logind | arch §4 | A-PLAT-09 | wip |
| F-PLAT-10 | Multi-monitor lock overlay | P0 | compositor adapter | arch §6 | A-PLAT-10 | wip |
| F-PLAT-11 | Notifications and low-time alerts | P1 | D-Bus | arch §5 | A-PLAT-11 | wip |
| F-PLAT-12 | Distribution packages (deb, rpm, Arch, Flatpak) | P1 | dpkg-deb, rpmbuild, makepkg, flatpak-builder | arch §6 | packaging tests | wip |

## 9. Data and lifecycle

| ID | Behaviour | P | Linux mechanism | Spec | Test | Status |
| --- | --- | --- | --- | --- | --- | --- |
| F-DATA-01 | Atomic migrations; never lose rules/history | P0 | SQLite | domain §6 | A-DATA-01 | done |
| F-DATA-02 | Clock change and DST handled without double counting | P0 | monotonic + wall clock | block §7 | A-DATA-02 | done |
| F-DATA-03 | Daemon/UI version skew tolerated | P1 | IPC versioning | arch §8 | A-DATA-03 | done |
| F-DATA-04 | Full local reset with confirmation | P1 | store | ux §8 | A-DATA-04 | done |

## Current build evidence (November 2026)

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo test` | pass, including 38 acceptance tests and the daemon protocol tests |
| `cargo build --release -p stayproductive-daemon` | pass |
| GTK app launch | pass on X11/XWayland with GTK 4 and libadwaita |
| Dashboard, profiles, schedules, strict, stats, settings | rendered from live daemon state and manually inspected under Xvfb |
| Profile editor round-trip | created and updated a scheduled profile with apps, site daily limit, keywords, allowlist, and multiple windows; persisted state re-read correctly |
| Strict cool-down | core test rejects `finish_commitment_end` before the cool-down and accepts it afterwards; locked edits/pauses are rejected. A-STR-03 is complete: `cool_down_pauses_for_suspend_and_shifts_its_deadline` and `suspend_outside_a_cool_down_changes_nothing` cover the timer semantics, and `suspend_pauses_the_cool_down_of_a_strict_session` drives the real daemon through suspend → resume, proving the deadline moves by the suspended time, the finish is still refused before the shifted deadline, and the shifted deadline survives a restart |
| Enforcement policy | daemon protocol test checks active/inactive app entries, policy path, and `0600` mode |
| Enforcement heartbeat | daemon protocol test checks active only with a fresh `active:true`/`policy_loaded:true` heartbeat with the expected `adapter`, and refuses stale, inactive, policy-less, or foreign files |
| Usage tracking → limits | daemon protocol tests drive the real binary: reported focus over a daily limit blocks with `R-LIMIT-DAILY` and records history; the block overlay suspends accrual; counters survive restart (A-LIM-05 seed); the same works from either the GNOME extension or the X11 adapter heartbeat, including the daemon's own five-second pulse with no client attached |
| Allowlist override (`F-RULE-04`) | `a_rule_04_allowlist_overrides_a_non_strict_rule` proves an app that is both blocked and allowlisted returns `R-ALLOW`; `allowlisted_app_is_never_put_in_the_enforcement_policy` in `crates/daemon/tests/protocol.rs` creates a blocking profile with an app allowlist, activates it, reports the app as focused, and checks the policy stays empty and no block history is recorded |
| Launch limits (`F-LIM-03`) | `a_lim_03_launch_limit_ignores_quick_switches_and_blocks_the_third_launch` covers the 5 s anti-thrash window and the third launch; `launch_limit_blocks_from_the_persisted_launch_count` seeds two counted launches, starts the real daemon, and checks a `R-LAUNCH` policy entry ending at the end of the hour |
| Export and delete (`F-STA-08`) | `export_and_delete_usage_data` in `crates/daemon/tests/protocol.rs` exports a versioned zip, parses its central directory (offsets and CRC), checks the manifest version, profiles, settings, and monthly usage entries, refuses an unconfirmed delete, and proves the deletion survives restart; the archive also opens cleanly in Python's `zipfile`; `test_engine.py` checks the client's `include_usage`/`path`/`confirm` intent; the Stats page shows both actions with a destructive confirmation |
| SQLite migration (`F-DATA-01`) | `a_data_01_sqlite_migration_preserves_profiles_rules_and_history` writes the old JSON wrapper with profiles, app/site/keyword/allowlist rules, a schedule, a commitment, quick blocks, extensions, intervals, launches, a pickup, and a block, then opens the store: every field round-trips, `schema_version` is 1, the `rules`/`schedules`/`usage_events` projections exist, and the JSON is renamed to a backup. `a_data_01_a_failed_write_leaves_the_database_unchanged` pushes a duplicate quick-block target and proves the transaction rolls back. `a_data_01_a_newer_schema_is_refused_instead_of_guessed` inserts schema 99 and proves the open fails |
| IPC versioning (`F-DATA-03`) | `a_data_03_a_newer_protocol_is_refused_while_enforcement_continues` drives the real daemon with an active site block, sends `schema_version: 99`, and checks a clear refusal naming the supported version and that blocking continues, while the same daemon still answers current and version-less peers. The client attaches `schema_version` to every request and refuses a newer greeting or reply without guessing; `test_engine.py` checks both directions, including reconnection after the version matches again |
| Full reset (`F-DATA-04`) | `a_data_04_reset_needs_confirmation_and_strict_commitments_refuse_it` proves an unconfirmed reset is refused, an active commitment blocks the confirmed reset, and rules/quick blocks/settings stay intact; `a_data_04_a_confirmed_reset_clears_rules_and_history_but_keeps_commitments` clears every profile, quick block, and ledger count, restores default clock settings, and proves the reset survives a daemon restart. `test_engine.py` checks the client's `confirm` intent; `test_accessibility.py` checks the Settings page wires the action to a destructive confirmation |
| Text challenge (`F-STR-04`) | `text_challenge_exact_match_and_lockout` in `crates/core/src/domain.rs` proves a case-sensitive exact phrase is required, two wrong answers are refused, the third starts a 30-second lockout during which the commitment still enforces, and the correct answer after the lockout moves to `ReadyToEnd` and then `Ended`. `a_text_challenge_can_end_a_commitment_after_the_exact_phrase` drives the real daemon: `start_strict(method:"text")` generates a 64-character phrase, `request_commitment_challenge` shows it, a wrong answer is refused, the exact answer satisfies the method, and `finish_commitment_end` ends the commitment. The client and focus-page tests cover command forwarding and the three-method selector |
| QR challenge (`F-STR-05`) | `qr_challenge_uses_the_saved_payload_and_can_be_cancelled` in core checks that the saved payload is required and cancellation returns to `Active`; `a_qr_challenge_uses_the_saved_payload_and_can_be_cancelled` in the protocol suite checks the daemon generates a 66-character payload (32 bytes hex + checksum), shows it on request, cancels, then accepts the exact saved payload. **Camera scanning is not implemented** (`D-4`): the payload is entered as text, so `A-STR-05`'s "scanning it" is not met and the row stays `wip` |
| Stats ranges (`F-STA-02`) | `a_sta_02_day_week_month_totals_use_the_clock_boundaries` checks today/week/month against a 04:00 start-of-day, week and month boundaries, and DST-length weeks; `stats_report_today_week_month_rankings_and_counts` seeds the real daemon state and checks the snapshot totals add up; the Stats page renders all three ranges |
| Top distractions (`F-STA-03`) | `a_sta_03_ranking_is_by_time_with_stable_ties` proves ranking order and tie stability; the daemon snapshot carries seconds, share, and previous-period seconds; the Stats page shows the ranked list and trend |
| Duplicate profile (`F-PROF-01`) | `a_prof_01_rename_duplicate_preserves_rules_without_duplicating_history` checks the engine copy. `duplicate_profile_copies_rules_and_refuses_a_clash_or_a_lock` drives the daemon: the copy has the app rule and a different profile id, recorded usage seconds stay the same, a case-insensitive name clash is refused, and an active strict session refuses the command. `test_engine.py` checks the client sends `duplicate_profile` with the name |
| Pause durations (`F-SCH-07`, `F-SCH-08`) | `a_sch_07_pause_suppresses_then_resumes_at_the_deadline` pauses for 15 minutes, sees rules suppressed, and sees them resume at the deadline. `a_sch_08_indefinite_pause_survives_restart` keeps an indefinite pause across a serde round-trip until resume. `pause_for_fifteen_minutes_until_end_of_day_and_until_resume` checks the daemon: 15 minutes stores a deadline 900 seconds ahead and clears the policy; `until_end_of_day` with start-of-day 04:00 UTC stores `paused_until` at that day's `day_period` end; minutes 0 stays paused across a snapshot and a daemon restart, and resume restores `R-PROFILE`. The dashboard and profiles page offer 1, 5, 10, 15, 30, and 60 minutes, rest of today, and until resume. The daemon does not fast-forward to a deadline; automatic resume is the engine test |
| Pickup limits (`F-LIM-04`, `F-STA-05`) | `a_lim_04_pickup_limit_reports_r_pickup` is 20 daily unlocks then `R-PICKUP`. `a_sta_05_pickups_and_launches_count_once_per_event` is one pickup per unlock and one launch per foreground entry. `an_unlock_records_one_pickup_and_a_reached_limit_blocks` writes heartbeat files: suspend, a missing file, and a lock that stays locked add no pickup; locked then unlocked adds one; the policy names `R-PICKUP` for the ruled app and includes an end time; a second unlocked heartbeat leaves the count at 1. An exhausted pickup limit is reported ahead of a plain block rule so the end time stays visible. Hourly pickup limits use the same counter with an hourly period and have no separate protocol case. The X11 adapter writes `locked`; the GNOME extension does not. No logged-in session was locked |
| Clock jump (`F-DATA-02`) | `a_data_02_backwards_clock_jump_does_not_double_count_or_shorten_a_commitment` covers a backwards jump and keeps the commitment end. It does not include a DST transition; DST day length is covered by period unit tests, so the row stays `wip`. `clock::tests` checks a backwards step, a forward step, and 1 second of drift (no jump); exactly 2 seconds is not a jump. The daemon calls `clock_discontinuity` on each request and pulse and then `handle_clock_jump`. A live NTP step was not measured |
| Pickups and launches (`F-STA-05`) | See Pickup limits. Launches were already counted from foreground entries and still are. Pickups now have a runtime source: the heartbeat `locked` edge, not a live lock |
| Block history (`F-STA-07`) | The stats protocol test seeds a `R-LIMIT-DAILY` block and checks the snapshot history keeps the target, reason, and end time and has no title; the Stats page renders target, reason code, and timestamp |
| Restore (`F-UX-12`) | `a_clean_install_restores_an_export` exports from one daemon and imports into a second clean one, checking the restored profile, clock settings, and active strict session; a non-archive is refused with no state change; the restore survives restart. Unit tests refuse a newer manifest version and keep the longer active commitment when merging into a used install. Usage counters are **not** re-imported, so the row stays `wip` |
| Keyboard and a11y (`F-UX-10`) | `crates/ui/tests/test_accessibility.py` starts Xvfb, builds the real window, profile editor, and onboarding dialog with a fake engine, and walks the tree: every control we place has an explicit or native accessible label and is focusable; all six sidebar rows are labelled, described, and switch pages through `<Control>1`…`6`; `<Control>N`/`<Control>?` are bound; the status dot is `PRESENTATION`; reduced motion sets a zero transition. An unlabelled icon button raises at construction. GTK-internal composite controls are excluded |
| Onboarding end-to-end (`F-UX-01`, `A-UX-01`) | `test_onboarding_e2e.py` drives the wizard's own call path through a real `Engine` against a freshly spawned daemon in a throwaway XDG tree (custom `STAYPRODUCTIVE_STATE` keeps systemd out): a clean snapshot auto-shows, the created profile round-trips name, scheduled activation, the Mon–Fri 09:00–17:00 window, app/site/keyword rules, and exactly one profile persists; a second create is refused by the run guard; the marker is written and the wizard never auto-shows again; autostart stays off, `XDG_CONFIG_HOME` stays empty, and no adapter is copied into `XDG_DATA_HOME`; the spawned daemon exits status 0 on shutdown. Pure goal logic in `test_onboarding.py`, widget labels under Xvfb in `test_accessibility.py` |
| Dashboard, editor prompt, and schedule round-trips (`F-UX-02`, `F-UX-05`, `F-UX-06`) | `test_ux_acceptance.py` runs the real widgets under Xvfb. A-UX-02: the dashboard shows the active profile's name, `PROFILE ACTIVE` with the next change in the subtitle and boundary pill, and updates to `IDLE`/onboarding copy when the state changes. A-UX-05: the editor tracks dirty state against a pristine baseline captured at open; a pristine close skips the prompt, a dirty close raises a destructive "Discard unsaved changes?" confirmation, discarding never calls `update_profile` and a fresh editor shows the saved name, and the edits survive choosing to keep editing. A-UX-06: every one of the six schedule kinds is created on a real daemon, rendered in the editor, and collected back equal to the stored view (kind, days, windows; hourly on/off; one-time dates), and malformed windows or a dayless `days` schedule raise validation errors before anything is saved |
| X11 adapter matching (`F-PLAT-02`) | `crates/ui/tests/test_x11_policy.py` covers aliases, expiry, hide-then-overlay ordering, dedupe, re-block, allowed-window hide, and Back |
| X11 adapter supervision (`F-PLAT-02`) | `crates/daemon/tests/protocol.rs` kills a fake adapter and checks that the daemon removes its stale heartbeat, restarts it, and reports `active`/`x11`; shutdown leaves no orphan |
| X11 adapter live (`F-PLAT-02`) | opt-in `crates/ui/tests/test_x11_live.py` under Xvfb: blocked window unmapped, allowed window lowers the block, refocusing re-blocks, expiring policy restores the window, and the heartbeat carries `monitors`, `card_monitor`, `locked`, `suspended`, and `session_aware` |
| X11 adapter end-to-end (`F-PLAT-02`) | real daemon + real adapter under Xvfb: active profile produced the policy, the focused window was blocked, snapshot reported `active`/`x11` |
| Block screen content (`F-UX-03`) | Both overlays now show the rule name alongside the reason and end time: `rule_line` in `x11_policy.py` and `ruleText` in `app-id.js` render "Rule: <profile>" for named profile rules and nothing for quick blocks (unit-tested in `test_x11_policy.py` and `matching.test.js`), the X11 card gained a rule label wired in `Overlay.show`, and the GNOME overlay gained a rule line. The Back-focuses-previous-window behaviour is covered by the X11 adapter tests. **Not measured**: the overlays' on-screen rendering in a real GNOME/X11 session still needs a logged-in desktop, so the row stays `wip` |
| X11 card placement (`F-PLAT-10`) | `PreferredMonitorTest` in `crates/ui/tests/test_x11_policy.py` covers single monitor, left/right monitor, a spanning window's majority, off-screen and missing geometry, and no monitors; live Xvfb run asserts one monitor and card on monitor 0 |
| X11 lock/suspend (`F-PLAT-09`) | `PlannerPauseTest` covers pause hiding the overlay, focus/Back ignored while paused, resume re-blocking the still-hidden window, and restoring a policy that expired during the pause; `SessionMonitor` reads logind `Lock`/`Unlock`/`PrepareForSleep` plus a throttled `LockedHint` fallback and reports `session_aware`. The daemon now owns the state side: `session_locked`/`session_unlocked`/`session_suspended`/`session_resumed` commands drive the engine (`ScreenLocked` closes the foreground interval, an unlock records exactly one pickup), the GTK window forwards logind transitions through `forward_commands` — real transitions only, so a throttled `LockedHint` re-read never records a false pickup (`test_session.py`) — and a suspend while a cool-down runs pauses the timer (`strict-and-lock.md` §5, protocol-tested) |
| X11 multi-monitor visuals (`F-PLAT-10`) | **not measured**: Xvfb rejects RandR monitor objects, so GDK always sees one monitor; card position and focus on a real two-monitor X11 session still need a logged-in desktop |
| X11 real lock/suspend (`F-PLAT-09`) | **not measured** by locking a live session; logind wiring is exercised against the system bus in the heartbeat, the release/resume handshake is unit-tested, and the daemon-side suspend pause is protocol-tested, but no live lock/suspend cycle was recorded |
| X11 WM iconification and overlay visuals | **not measured**: Xvfb has no window manager and no logged-in X11 session was available |
| Socket transport (`F-PLAT-01`) | daemon protocol tests check `0600` socket / `0700` dir, single instance, clean socket removal, and a policy refreshed with no client |
| Daemon autonomy (`F-PLAT-01`) | Xvfb end-to-end: `SIGKILL`ed the UI, daemon stayed alive and advanced the policy timestamp; relaunch reused the same daemon PID; explicit shutdown removed process and socket |
| systemd unit and restart (`F-PLAT-01`) | `crates/ui/tests/test_service.py` covers unit text, quoting, socket naming, service states, and handover order; a transient unit restarted a `kill -9`ed daemon with a new PID and stayed active; and the **installed** unit was measured live on a real session via the service module's own start path: `systemctl --user start` launched exactly one daemon (`Restart=always`, `RestartSec=2`), `kill -9` flipped the unit to `activating` and systemd brought it back with a new PID, the Unix socket served snapshots again after the restart, and `service.stop()` restored the machine (inactive, not enabled, unit file kept) |
| Autostart toggle | **not measured** with a real `systemctl --user enable` + logout/login; requires a human session. A-PLAT-01's scenario ("starts once and restarts after a kill") is covered by the measured installed unit above |
| GNOME matching helpers | `gjs -m integrations/gnome/tests/matching.test.js` pass, including the `FocusTracker` interval rules |
| Installed-app chooser | `PYTHONPATH=crates/ui python3 -m unittest discover -s crates/ui/tests` pass; GTK construction smoke-tested under Xvfb |
| First-run onboarding | five steps implemented; goal/app selection, starter profile, marker, and the “exactly one profile” guard covered by `crates/ui/tests/test_onboarding.py`; GTK flow construction-smoke-tested under Xvfb. Autostart, notifications, and the DNS helper are listed as unavailable and cannot be enabled from the wizard. |
| GNOME install flow | exercised with an isolated `XDG_DATA_HOME` and keyfile settings backend; copied the extension and enabled it without touching the host session |
| GNOME extension load | pass in headless GNOME Shell 49: loads, reads policy, writes heartbeat, drops expired/removed policy |
| GNOME overlay focus/visuals | **not measured** in headless Shell because it has no seat; requires a logged-in session |
| Browser decision (`F-RULE-02`, `F-RULE-03`, `F-CON-06`) | `browser_decision_blocks_sites_and_keywords_with_daemon_reasons` in `crates/daemon/tests/protocol.rs` starts the real daemon over the socket, checks an exact and a suffix site hit, a case-folded keyword hit, an allowlisted host, an inactive profile, and that the reply carries the same `R-*` reason and end time as the app path; `keyword_blocks_case_insensitively` and `keyword_matching_folds_unicode_and_case` in `crates/core` cover NFKC full-width forms |
| Browser policy feed (`F-PLAT-08`) | The same protocol suite checks that `browser_policy` lists active-profile site blocks, suffix flags, quick site blocks, allowlist hosts, and keywords, that a paused or inactive profile contributes nothing, and that it returns `limitations: ["site_limits", "surface_rules"]` instead of claiming coverage |
| Browser extension units (`F-PLAT-08`) | `node --test integrations/browser-extension/tests/*.test.mjs` (10 tests) covers exact/suffix host matching, allow-vs-block priority, quick-block priority, redirect parameters, subframe blocking, and block-page wording; `python3 -m unittest discover -s integrations/browser-extension/tests` (11 tests) covers native-messaging framing, the command allowlist, malformed and oversized frames, socket-name parity with the UI client, and the installer under a temporary `HOME` |
| Browser extension live (`F-PLAT-08`, `A-PLAT-08`) | **observed** on Chrome 157 with a throwaway profile under `/tmp/opencode`: the unpacked extension loaded, the Python native host connected, dynamic DNR rules were applied, `bad.example.com` redirected to `blocked.html?reason=R-SITE&target=example.com` with the daemon's wording, a local page containing `GaMe` got the closed-shadow keyword overlay with the address bar unchanged, and the block page's countdown and buttons worked |
| Browser keyword timing (`F-RULE-03`) | **limited**: `declarativeNetRequest` has no keyword filter, so a keyword block is applied by the content script after commit and a frame can paint first. `A-RULE-03` asks for a block "before paint where observable"; that part is not met and is recorded in `docs/spec/implementation-notes.md` |
| Firefox extension (`F-PLAT-08`) | **not measured**: `manifest.firefox.json` is manifest-reviewed only (classic scripts, fixed `stayproductive@local` ID, temporary add-on instructions); it has not been loaded in Firefox |
| Browser privacy | URLs and titles are used for one `browser_decision` call and are not written by the extension, native host, or daemon; `storage.local` keeps counts, the last check time, and a degraded message. Site limits are absent from the policy feed rather than approximated |
| Web surfaces (`F-CON-01`…`F-CON-03`) | `surfaces.test.mjs` (4 tests) checks URL matching for Shorts/Reels/Stories/Spotlight/For-you, rejects malformed and lookalike hosts, verifies the versioned selector pack and `Degraded` report, and that enabled kinds come only from the daemon policy. `a_surface_policy_only_carries_enabled_toggles_from_active_profiles` drives the real daemon: inactive profiles contribute nothing, off toggles stay off, and `limitations` is now only `site_limits`. The GTK editor's five switches default off and round-trip through `_collect`. The content script replaces only the matched surface in a closed shadow card and leaves the rest of the page usable. **Stale packs degrade** rather than silently allow; no live site DOM was exercised here |
| Adult domains (`F-CON-04`) | `SiteAction::Adult` already feeds `browser_policy` as an `R-ADULT` DNR host block, and `blockpage.test.mjs` checks the block card is neutral: the title is "This site is blocked", the destination is hidden, and the detail does not say "adult". DNS sinkholing and maintained category lists are not implemented, so `A-CON-04`'s DNS requirement is unmet and the row stays `wip` |
| Scheduled strict start (`F-STR-02`, picked start) | `armed_commitment_activates_at_its_start_time`, `armed_commitment_requires_an_end_after_its_start`, `armed_commitment_activates_when_due_and_locks_edits`, and `cancel_armed_commitment_removes_only_armed_ones` cover the state machine in `crates/core`. `scheduled_strict_starts_armed_activates_when_due_and_cancels` drives the real daemon: a future `start_at` returns an armed `upcoming_commitment` that leaves `commitment` `null` and edits allowed, `cancel_armed_commitment` removes it (a second cancel fails), a due start activates it into an enforcing commitment that locks edits, and `scheduled_strict_rejects_a_past_start` rejects a past `start_at`. The Focus page adds a Start dropdown (Now…8 hours) and renders the upcoming card with a cancel button; the armed start feeds `next_boundary`. **Not implemented**: A-STR-02's recurring schedule binding (re-arm each window, no pause between windows) — only the picked start of `strict-and-lock.md` §4 |
| Engine acceptance sweep (`F-PROF-01/02/03/05/06`, `F-RULE-01/02/04/05/07/08`, `F-LIM-01/02/04/05/06`, `F-SCH-01…10`, `F-STA-01/05`, `F-DATA-02`) | `crates/core/tests/acceptance.rs` names every `A-*` scenario for these rows and passes: rename/duplicate preserves rules without duplicating history, manual activation is one shared state, allowlist precedence over non-strict rules, wildcard vs subdomain site rules, wait timers, quick-block expiry, daily/hourly/launch/pickup limits with start-of-day boundaries and restart-resumed counters, all six schedule kinds with half-open boundaries, pause/extend semantics, foreground attribution to exactly one app, pickup/launch counting, and backwards clock jumps. Daemon protocol tests additionally drive the real binary: daily limits from reported focus (`usage_tracking_enforces_daily_limit_and_records_history`, `x11_focus_reports_feed_usage_limits`), counters across restart (`usage_counters_survive_restart`), allowlist exclusion from the enforcement policy, and persisted launch counts |
| Strict commitment lifecycle (`F-STR-01/09/11`) | `a_str_01_a_strict_session_ends_at_expiry_and_lifts_restrictions` proves the session ends automatically at its wall-clock expiry and every restriction lifts; `a_con_commitment_cooldown_keeps_rules_locked_until_it_finishes` and the protocol test `strict_commitment_locks_rules_and_survives_restart` prove edits and pauses are rejected by the real daemon while enforcing, the cool-down cannot be skipped, and no restart or crash clears a commitment (its deadline is absolute) |
| Low-time alerts (`F-LIM-07`, `F-PLAT-11`) | `low_time_alerts_fire_once_per_threshold` in `crates/core` drives a 30-minute daily limit: at 25 minutes used the 5-minute threshold fires, marking it fired suppresses a repeat, and the distinct 2-minute threshold still fires. `a_lim_07_a_low_time_threshold_is_delivered_once_per_period` drives the real daemon with a GNOME heartbeat: one alert is returned with the right threshold, a second query returns none, and a delivered threshold does not reappear after restart because fired keys live in SQLite `meta`. The daemon sends a desktop notification through `notify-send` with an `open` action that launches the GTK app. **Not measured**: no live click of the notification action, and a session without a notification daemon drops the bubble while still recording the threshold, so `F-PLAT-11` stays `wip` |
| Hyprland adapter (`F-PLAT-04`) | `test_hyprland_adapter.py` (4 tests) covers `hyprctl` JSON parsing and errors, app/address/workspace extraction, hide/restore dispatch strings, policy reading and the heartbeat schema. `a_plat_04_a_hyprland_heartbeat_reports_enforcement_and_feeds_usage` drives the real daemon: a fresh `hyprland-adapter.json` heartbeat yields `active`/`hyprland` and foreground attribution. The daemon supervises `stayproductive-hyprland` when `HYPRLAND_INSTANCE_SIGNATURE` is set. **Not measured** on a live compositor; the full-screen card is a best-effort overlay, so the row stays `wip` |
| sway/i3 adapter (`F-PLAT-03`) | `test_sway_adapter.py` (7 tests) exercises i3 IPC framing against a fake Unix socket, deepest-focused-window selection, policy reading, scratchpad hide/show commands, the heartbeat schema and private file mode. `a_plat_03_a_sway_heartbeat_reports_enforcement_and_feeds_usage` drives the real daemon: a fresh `sway-adapter.json` heartbeat makes the snapshot report `active`/`sway` and attributes foreground time. The daemon supervises `stayproductive-sway` when `SWAYSOCK`/`I3SOCK` is set. **Not measured**: no live sway/i3 session, so the full-screen card is only a best-effort overlay on native Wayland, and the row stays `wip` |
| Lock mode (`F-STR-07`, `F-STR-10`) | `password.rs` unit tests check Argon2id PHC output, rejection of wrong/short/long values and distinct salts; `a_str_10_lock_mode_needs_the_password_to_leave_normal_mode` checks lock mode needs a password, wrong exits fail, correct exits succeed, and changing the password needs the old one. `a_str_07_password_gates_lock_mode_and_rule_edits` drives the real daemon: password verification, lock engagement, a rule edit refused without the password and accepted with it, wrong/correct exit, and persistence across restart; snapshots never expose the hash. The GTK app prompts for the password before building the window while locked. `F-STR-07` stays `wip` because the in-app prompt is not a process-launcher gate; `F-STR-08` is a `gap` because Linux has no phone-settings app to block |
| Break screen (`F-UX-04`) | `a_ux_04_break_countdown_and_allowlist_behave_as_chosen` in `crates/core` checks that a 15-minute break with an allowlist allows only the listed app, blocks the other with `R-BREAK-BLOCKED` until the break end, resumes normal rules at expiry, and that ending early restores them. `a_ux_04_a_break_is_durable_and_a_commitment_refuses_one` drives the real daemon: `start_break` is visible in the snapshot and survives a restart, `app_decision` returns `R-BREAK`, `end_break` clears it, and a strict commitment refuses a break. The focus page renders the countdown, end time, allowlist and an "End break early" button that is hidden during a commitment; client and accessibility tests check the command wiring |
| Goal unlock (`F-RULE-06`) | `a_rule_06_goal_credit_is_earned_granted_consumed_and_expired` in `crates/core/tests/acceptance.rs` proves 30 minutes in Study while Social is blocked grants 10 minutes of Social with `R-GOAL`/`AllowWithNotice`, using Social consumes the grant, the target re-blocks at zero, re-earning grants again, and credit expires at the next start-of-day. `a_rule_06_goal_credit_survives_restart_and_opens_the_target` drives the real daemon with a focus heartbeat: credit is earned from reported study time, `app_decision` returns `allow_notice`, two seconds of Social use consume the grant, and the remaining credit survives a daemon restart through SQLite `meta`. The dashboard shows an earned-access notice while credit remains |
| Packaging (`F-PLAT-12`) | `packaging/tests/test_packaging.py` checks the desktop entry, AppStream ID/launchable/version/date, self-contained SVG, unit quoting, launcher substitution, version agreement across Cargo/RPM/Arch, and the Flatpak manifest's runtime and narrow filesystem access; it also runs `make install` into a temporary `DESTDIR` and asserts every installed path, the substituted launcher, the unit `ExecStart`, and the absence of `__pycache__`. `desktop-file-validate` and `appstreamcli validate --no-net` pass; `dpkg-deb` built `stayproductive_0.1.0_amd64.deb` (1.8 MB, 6.5 MB installed) and its control/file list were inspected. RPM, Arch, and Flatpak builds are **not measured** because those toolchains are absent |

Manual UI inspection is not a substitute for the acceptance suite. Rows that
depend on the UI remain `wip` until their `A-UX-*` scenarios are automated.

| Milestone | Contents | Exit criterion |
| --- | --- | --- |
| **M0 — engine** | core model, scheduler, counters, decision function, SQLite, fake clock | all `block`/`sched` unit scenarios green |
| **M1 — usable** | daemon, X11 adapter, lock overlay, GTK profiles/limits, tray | P0 rows done; blocks a real app on X11 |
| **M2 — parity** | strict/lock, keywords, extension, DNS helper, stats, onboarding | P1 rows done or `gap` |
| **M3 — desktop breadth** | sway/Hyprland, GNOME/KDE adapters, packaging | adapter conformance suite green |
| **M4 — extras** | widgets/tray stats, Pomodoro, sounds, location, reports | P2 rows done or `gap` |

## Parity definition

Parity is **not** "looks similar". A row is `done` only when:

1. its acceptance scenarios pass, including the listed edge cases;
2. the block explanation is visible to the user;
3. the behaviour survives daemon restart and screen lock;
4. the matrix links to a passing test by ID.

## Open decisions

| ID | Question | Blocking | Owner decision needed |
| --- | --- | --- | --- |
| D-1 | Is system-wide DNS filtering in the default package, or a separate opt-in helper? | F-PLAT-07 | packaging/security |
| D-2 | Which compositors are tier-1 for the first release? | F-PLAT-02..06 | product |
| D-3 | Is friend approval self-hosted only, or also peer-to-peer? | F-STR-06 | product/privacy |
| D-4 | QR challenge camera stack (portal vs pipewire vs phone companion) | F-STR-05 | platform |
