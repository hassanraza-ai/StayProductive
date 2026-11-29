//! Acceptance scenarios from `docs/acceptance/parity-tests.md`.
//!
//! Each test names its `A-*` identifier so the parity matrix can point at a real
//! executable test. These tests drive the pure core with a fake clock; no
//! desktop, database, or network is involved.

use std::time::Duration;

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use stayproductive_core::{
    Activation, AppKey, AppRule, Commitment, CommitmentKind, CountLimit, Event, HostPattern,
    LimitPeriod, PauseReason, Profile, Schedule, State, Target, Timestamp, Verdict, Window,
    day_period, decide, logical_date,
};

fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Timestamp {
    Utc.with_ymd_and_hms(year, month, day, hour, minute, second)
        .unwrap()
}

/// Thursday 2026-10-22.
fn thu(hour: u32, minute: u32) -> Timestamp {
    at(2026, 10, 22, hour, minute, 0)
}

fn time(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
}

fn window(start: (u32, u32), end: (u32, u32)) -> Window {
    Window::new(time(start.0, start.1), time(end.0, end.1))
}

fn fg(app: &str) -> Event {
    Event::ForegroundChanged {
        app: AppKey::new(app).unwrap(),
        window: None,
    }
}

fn url(app: &str, url: &str) -> Event {
    Event::UrlChanged {
        app: AppKey::new(app).unwrap(),
        url: url.to_owned(),
        title: None,
    }
}

fn always(state: &mut State, profile: Profile) -> stayproductive_core::ProfileId {
    let profile = profile.with_activation(Activation::Always);
    state.add_profile(profile).unwrap()
}

fn manual(state: &mut State, profile: Profile, now: Timestamp) -> stayproductive_core::ProfileId {
    let id = state.add_profile(profile).unwrap();
    state.activate_manual(id, now).unwrap();
    id
}

// ---------------------------------------------------------------- profiles

#[test]
fn a_prof_01_rename_duplicate_preserves_rules_without_duplicating_history() {
    let mut state = State::fixture();
    let original = manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap()
            .daily_limit("social", Duration::from_secs(30 * 60))
            .unwrap(),
        thu(8, 0),
    );
    state
        .rename_profile(original, "Deep Work", thu(8, 5))
        .unwrap();
    let copy = state
        .duplicate_profile(original, "Deep Work Copy", thu(8, 6))
        .unwrap();

    assert_eq!(state.profile(original).unwrap().name, "Deep Work");
    assert_eq!(state.profile(copy).unwrap().name, "Deep Work Copy");
    assert_eq!(state.profile(copy).unwrap().rules.apps.len(), 2);
    // History is held once, globally, not attached to the duplicated profile.
    assert_eq!(state.usage.intervals().len(), 0);

    assert_eq!(
        state.rename_profile(copy, "Deep Work", thu(8, 7)),
        Err(stayproductive_core::Error::DuplicateProfileName(
            "Deep Work".into()
        ))
    );
    assert_eq!(
        state.duplicate_profile(original, "Deep Work", thu(8, 8)),
        Err(stayproductive_core::Error::DuplicateProfileName(
            "Deep Work".into()
        ))
    );
}

#[test]
fn a_prof_02_manual_activation_is_one_shared_state() {
    let mut state = State::fixture();
    let id = state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    state.activate_manual(id, thu(8, 0)).unwrap();
    assert_eq!(state.manual_active, Some(id));
    assert!(state.profile_is_active(state.profile(id).unwrap(), thu(9, 0)));
    let decision = decide(&state, &fg("firefox"), thu(9, 0));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Profile);
}

#[test]
fn a_prof_03_activating_b_deactivates_a() {
    let mut state = State::fixture();
    let a = state
        .add_profile(Profile::new("A", thu(8, 0)).unwrap())
        .unwrap();
    let b = state
        .add_profile(Profile::new("B", thu(8, 0)).unwrap())
        .unwrap();
    state.activate_manual(a, thu(8, 0)).unwrap();
    state.activate_manual(b, thu(8, 1)).unwrap();
    assert_eq!(state.manual_active, Some(b));
    assert!(!state.profile_is_active(state.profile(a).unwrap(), thu(9, 0)));
}

#[test]
fn a_prof_05_copy_items_adds_without_removing() {
    let mut state = State::fixture();
    let a = state
        .add_profile(
            Profile::new("A", thu(8, 0))
                .unwrap()
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    let b = state
        .add_profile(
            Profile::new("B", thu(8, 0))
                .unwrap()
                .block_app("editor")
                .unwrap(),
        )
        .unwrap();
    state.copy_items(a, b, thu(8, 10)).unwrap();
    let rules = &state.profile(b).unwrap().rules;
    assert!(rules.apps.contains_key(&AppKey::new("firefox").unwrap()));
    assert!(rules.apps.contains_key(&AppKey::new("editor").unwrap()));
}

#[test]
fn a_prof_06_strict_profile_blocks_even_when_another_is_paused() {
    let mut state = State::fixture();
    let other = always(
        &mut state,
        Profile::new("Other", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
    );
    state
        .pause_profile(other, None, PauseReason::User, thu(9, 0))
        .unwrap();
    always(
        &mut state,
        Profile::new("Strict", thu(8, 0))
            .unwrap()
            .with_strict_eligible(true)
            .block_app("firefox")
            .unwrap(),
    );
    let decision = decide(&state, &fg("firefox"), thu(10, 0));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Strict);
}

// ------------------------------------------------------------------- rules

#[test]
fn a_rule_01_blocked_app_reports_r_profile() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    let decision = decide(&state, &fg("firefox"), thu(9, 30));
    assert_eq!(decision.verdict, Verdict::Block);
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Profile);
}

#[test]
fn a_rule_02_blocked_site_reports_r_site() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_site("example.com")
            .unwrap(),
        thu(8, 0),
    );
    let decision = decide(
        &state,
        &url("firefox", "https://example.com/path"),
        thu(9, 30),
    );
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Site);
}

#[test]
fn a_rule_03_keyword_blocks_url_before_paint() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_keyword("game")
            .unwrap(),
        thu(8, 0),
    );
    let decision = decide(
        &state,
        &url("firefox", "https://example.com/a/game/play"),
        thu(9, 30),
    );
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Keyword);
}

#[test]
fn a_rule_04_allowlist_overrides_a_non_strict_rule() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap()
            .allow_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    let decision = decide(&state, &fg("firefox"), thu(9, 30));
    assert_eq!(decision.verdict, Verdict::Allow);
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Allow);
}

#[test]
fn a_rule_05_wildcard_blocks_but_specific_subdomain_is_allowed() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_site("*.example.com")
            .unwrap()
            .allow_site("good.example.com")
            .unwrap(),
        thu(8, 0),
    );
    assert_eq!(
        decide(
            &state,
            &url("firefox", "https://bad.example.com/"),
            thu(9, 0)
        )
        .reason,
        stayproductive_core::ReasonCode::Site
    );
    assert_eq!(
        decide(
            &state,
            &url("firefox", "https://good.example.com/"),
            thu(9, 0)
        )
        .reason,
        stayproductive_core::ReasonCode::Allow
    );
    // The wildcard does not cover the apex.
    assert_eq!(
        decide(&state, &url("firefox", "https://example.com/"), thu(9, 0)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
}

#[test]
fn a_rule_07_wait_timer_denies_access_until_it_ends() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .wait_timer(
                "social",
                Duration::from_secs(25 * 60),
                Duration::from_secs(5 * 60),
                false,
            )
            .unwrap(),
    );
    state.observe(&fg("social"), thu(10, 0));
    state.observe(&fg("social"), thu(10, 25));
    let blocked = decide(&state, &fg("social"), thu(10, 25));
    assert_eq!(blocked.reason, stayproductive_core::ReasonCode::Wait);
    assert_eq!(blocked.until, Some(thu(10, 30)));
    assert_eq!(
        decide(&state, &fg("social"), thu(10, 30)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
}

#[test]
fn a_rule_08_quick_block_expires_without_profile_edits() {
    let mut state = State::fixture();
    state
        .quick_block(
            Target::App(AppKey::new("firefox").unwrap()),
            thu(9, 10),
            thu(9, 0),
        )
        .unwrap();
    assert_eq!(
        decide(&state, &fg("firefox"), thu(9, 5)).reason,
        stayproductive_core::ReasonCode::Quick
    );
    assert_eq!(
        decide(&state, &fg("firefox"), thu(9, 10)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
}

// ------------------------------------------------------------------ limits

#[test]
fn a_lim_01_daily_limit_blocks_at_exactly_the_limit_until_next_day() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .daily_limit("social", Duration::from_secs(30 * 60))
            .unwrap(),
    );
    state.observe(&fg("social"), thu(10, 0));
    state.observe(&fg("social"), thu(10, 30));
    let decision = decide(&state, &fg("social"), thu(10, 30));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::LimitDaily);
    assert_eq!(decision.until, Some(at(2026, 10, 23, 0, 0, 0)));
}

#[test]
fn a_lim_02_hourly_limit_blocks_until_the_next_hour() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .hourly_limit("social", Duration::from_secs(5 * 60))
            .unwrap(),
    );
    state.observe(&fg("social"), thu(10, 54));
    state.observe(&fg("social"), thu(10, 59));
    let decision = decide(&state, &fg("social"), thu(10, 59));
    assert_eq!(
        decision.reason,
        stayproductive_core::ReasonCode::LimitHourly
    );
    assert_eq!(decision.until, Some(thu(11, 0)));
    assert_eq!(
        decide(&state, &fg("social"), thu(11, 0)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
}

#[test]
fn a_lim_03_launch_limit_ignores_quick_switches_and_blocks_the_third_launch() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .launch_limit("social", 2, LimitPeriod::Hourly)
            .unwrap(),
    );
    state.observe(&fg("social"), at(2026, 10, 22, 10, 0, 0));
    state.observe(&fg("editor"), at(2026, 10, 22, 10, 0, 1));
    state.observe(&fg("social"), at(2026, 10, 22, 10, 0, 2)); // within 5 s: not a launch
    assert!(!decide(&state, &fg("social"), at(2026, 10, 22, 10, 0, 2)).is_block());
    state.observe(&fg("editor"), at(2026, 10, 22, 10, 0, 7));
    state.observe(&fg("social"), at(2026, 10, 22, 10, 0, 13)); // > 5 s away: second launch
    assert!(!decide(&state, &fg("social"), at(2026, 10, 22, 10, 0, 13)).is_block());
    state.observe(&fg("editor"), at(2026, 10, 22, 10, 0, 19));
    state.observe(&fg("social"), at(2026, 10, 22, 10, 0, 26)); // third launch, blocked
    assert_eq!(
        decide(&state, &fg("social"), at(2026, 10, 22, 10, 0, 26)).reason,
        stayproductive_core::ReasonCode::Launch
    );
}

#[test]
fn a_lim_04_pickup_limit_reports_r_pickup() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .with_pickup_limit(20, LimitPeriod::Daily)
            .unwrap(),
    );
    for minute in 0..20 {
        state.observe(&Event::ScreenUnlocked, thu(9, minute));
    }
    let decision = decide(&state, &fg("social"), thu(9, 30));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::Pickup);
}

#[test]
fn a_lim_05_restart_resumes_the_counter_without_losing_time() {
    let mut state = State::fixture();
    always(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .daily_limit("social", Duration::from_secs(30 * 60))
            .unwrap(),
    );
    state.observe(&fg("social"), thu(10, 0));
    state.observe(&Event::Tick, at(2026, 10, 22, 10, 29, 59));

    let persisted = serde_json::to_string(&state).unwrap();
    let mut restored: State = serde_json::from_str(&persisted).unwrap();
    restored.recover();
    let app = AppKey::new("social").unwrap();
    let period = day_period(at(2026, 10, 22, 10, 30, 1), &restored.settings);
    assert_eq!(
        restored
            .usage
            .usage(&app, &period, at(2026, 10, 22, 10, 30, 1)),
        Duration::from_secs(29 * 60 + 59)
    );

    restored.observe(&fg("social"), at(2026, 10, 22, 10, 30, 1));
    let decision = decide(&restored, &fg("social"), at(2026, 10, 22, 10, 30, 2));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::LimitDaily);
}

#[test]
fn a_lim_06_start_of_day_counts_after_midnight_against_the_logical_day() {
    let settings =
        stayproductive_core::ClockSettings::with_start_of_day(time(4, 0), chrono_tz::UTC);
    let mut state = State::new(settings);
    always(
        &mut state,
        Profile::new("Focus", at(2026, 10, 19, 20, 0, 0))
            .unwrap()
            .daily_limit("social", Duration::from_secs(30 * 60))
            .unwrap(),
    );
    // Monday 23:00 -> 23:30 usage.
    state.observe(&fg("social"), at(2026, 10, 19, 23, 0, 0));
    state.observe(&fg("editor"), at(2026, 10, 19, 23, 30, 0));
    // Tuesday 02:00 still belongs to Monday.
    let decision = decide(&state, &fg("social"), at(2026, 10, 20, 2, 0, 0));
    assert_eq!(decision.reason, stayproductive_core::ReasonCode::LimitDaily);
    assert_eq!(decision.until, Some(at(2026, 10, 20, 4, 0, 0)));
    // The 04:00 boundary resets the counter.
    assert_eq!(
        decide(&state, &fg("social"), at(2026, 10, 20, 4, 0, 0)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
    assert_eq!(
        logical_date(at(2026, 10, 20, 2, 0, 0), &state.settings),
        NaiveDate::from_ymd_opt(2026, 10, 19).unwrap()
    );
}

// ------------------------------------------------------------- statistics

#[test]
fn a_sta_02_day_week_month_totals_use_the_clock_boundaries() {
    let settings =
        stayproductive_core::ClockSettings::with_start_of_day(time(4, 0), chrono_tz::UTC);
    let mut state = State::new(settings);
    let social = AppKey::new("social").unwrap();
    let editor = AppKey::new("editor").unwrap();
    let usage = &mut state.usage;

    // Now is Wednesday 2026-10-28 12:00. The logical week starts Monday
    // 2026-10-26 04:00 and the logical month starts 2026-10-01 04:00.
    usage.foreground(social.clone(), at(2026, 10, 28, 11, 0, 0));
    usage.close_foreground(at(2026, 10, 28, 12, 0, 0));
    usage.foreground(editor.clone(), at(2026, 10, 26, 9, 0, 0));
    usage.close_foreground(at(2026, 10, 26, 9, 30, 0));
    usage.foreground(social.clone(), at(2026, 10, 20, 9, 0, 0));
    usage.close_foreground(at(2026, 10, 20, 9, 20, 0));
    usage.foreground(editor.clone(), at(2026, 9, 18, 9, 0, 0));
    usage.close_foreground(at(2026, 9, 18, 9, 15, 0));

    let now = at(2026, 10, 28, 12, 0, 0);
    let today = day_period(now, &state.settings);
    let week = stayproductive_core::week_period(now, &state.settings);
    let month = stayproductive_core::month_period(now, &state.settings);

    assert_eq!(
        usage.usage(&social, &today, now),
        Duration::from_secs(60 * 60)
    );
    assert_eq!(
        usage.total_usage(&week, now),
        Duration::from_secs(90 * 60),
        "the week includes Monday and today, not last week"
    );
    assert_eq!(
        usage.total_usage(&month, now),
        Duration::from_secs(110 * 60),
        "the month includes October, not September"
    );
    assert_eq!(
        usage.usage(&editor, &month, now),
        Duration::from_secs(30 * 60)
    );
}

#[test]
fn a_sta_03_ranking_is_by_time_with_stable_ties() {
    let mut state = State::fixture();
    let app = |name: &str| AppKey::new(name).unwrap();
    state.usage.foreground(app("beta"), thu(9, 0));
    state.usage.foreground(app("alpha"), thu(9, 10));
    state.usage.foreground(app("gamma"), thu(9, 20));
    state.usage.close_foreground(thu(9, 50));
    // beta 10 min, alpha 10 min, gamma 30 min.
    let ranking = state
        .usage
        .usage_ranking(&day_period(thu(12, 0), &state.settings), thu(12, 0));
    assert_eq!(
        ranking,
        vec![
            (app("gamma"), Duration::from_secs(30 * 60)),
            (app("alpha"), Duration::from_secs(10 * 60)),
            (app("beta"), Duration::from_secs(10 * 60)),
        ],
        "ties are broken by application key, not insertion order"
    );
}

#[test]
fn a_sta_05_pickups_and_launches_count_once_per_event() {
    let mut state = State::fixture();
    for minute in [0, 1, 2] {
        state.observe(&Event::ScreenUnlocked, thu(9, minute));
    }
    state.observe(&fg("firefox"), thu(9, 10));
    state.observe(&fg("editor"), thu(9, 20));
    state.observe(&fg("firefox"), thu(9, 30)); // > 5 s away: a second launch
    state.observe(&fg("firefox"), thu(9, 31)); // same app: heartbeat, not a launch
    let period = day_period(thu(12, 0), &state.settings);
    assert_eq!(state.usage.pickup_count(&period), 3);
    assert_eq!(state.usage.launch_total(&period), 3);
}

// --------------------------------------------------------------- schedules

#[test]
fn a_sch_01_daily_window_boundaries_are_half_open() {
    let mut state = State::fixture();
    state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(Schedule::daily(vec![window((9, 0), (17, 0))]).unwrap())
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(!decide(&state, &fg("firefox"), at(2026, 10, 22, 8, 59, 59)).is_block());
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 22, 9, 0, 0)).is_block());
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 22, 16, 59, 59)).is_block());
    assert!(!decide(&state, &fg("firefox"), at(2026, 10, 22, 17, 0, 0)).is_block());
}

#[test]
fn a_sch_02_weekday_schedule_is_inactive_on_the_weekend() {
    let mut state = State::fixture();
    state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(
                    Schedule::days(
                        stayproductive_core::DayPattern::weekdays(),
                        vec![window((8, 0), (17, 0))],
                    )
                    .unwrap(),
                )
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 23, 9, 0, 0)).is_block()); // Friday
    assert!(!decide(&state, &fg("firefox"), at(2026, 10, 24, 9, 0, 0)).is_block()); // Saturday
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 26, 9, 0, 0)).is_block()); // Monday
}

#[test]
fn a_sch_03_multiple_intervals_allow_the_gap() {
    let mut state = State::fixture();
    state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(
                    Schedule::intervals(vec![window((9, 0), (12, 0)), window((14, 0), (18, 0))])
                        .unwrap(),
                )
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(!decide(&state, &fg("firefox"), thu(12, 30)).is_block());
    assert!(!decide(&state, &fg("firefox"), thu(13, 59)).is_block());
    assert!(decide(&state, &fg("firefox"), thu(14, 0)).is_block());
}

#[test]
fn a_sch_04_full_day_and_one_time_windows() {
    let mut state = State::fixture();
    state
        .add_profile(
            Profile::new("Sunday", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(
                    Schedule::full_day(stayproductive_core::DayPattern::day(Weekday::Sun)).unwrap(),
                )
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 25, 0, 0, 0)).is_block());
    assert!(decide(&state, &fg("firefox"), at(2026, 10, 25, 23, 59, 59)).is_block());
    assert!(!decide(&state, &fg("firefox"), at(2026, 10, 26, 0, 0, 0)).is_block());

    let range = stayproductive_core::DateRange::new(
        NaiveDate::from_ymd_opt(2026, 11, 3).unwrap(),
        NaiveDate::from_ymd_opt(2026, 11, 3).unwrap(),
    )
    .unwrap();
    state
        .add_profile(
            Profile::new("Exam", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(Schedule::one_time(range, vec![window((9, 0), (17, 0))]).unwrap())
                .block_app("editor")
                .unwrap(),
        )
        .unwrap();
    assert!(!decide(&state, &fg("editor"), at(2026, 11, 2, 10, 0, 0)).is_block());
    assert!(decide(&state, &fg("editor"), at(2026, 11, 3, 10, 0, 0)).is_block());
    assert!(!decide(&state, &fg("editor"), at(2026, 11, 4, 10, 0, 0)).is_block());
}

#[test]
fn a_sch_05_hourly_pattern_uses_the_duty_cycle() {
    let mut state = State::fixture();
    state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(
                    Schedule::hourly(
                        stayproductive_core::DayPattern::EveryDay,
                        stayproductive_core::HourlyPattern::fifty_ten(),
                    )
                    .unwrap(),
                )
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(decide(&state, &fg("firefox"), thu(10, 0)).is_block());
    assert!(decide(&state, &fg("firefox"), thu(10, 49)).is_block());
    assert!(!decide(&state, &fg("firefox"), thu(10, 50)).is_block());
    assert!(decide(&state, &fg("firefox"), thu(11, 0)).is_block());
}

#[test]
fn a_sch_06_daily_reset_happens_at_start_of_day_not_midnight() {
    let settings =
        stayproductive_core::ClockSettings::with_start_of_day(time(4, 0), chrono_tz::UTC);
    let mut state = State::new(settings);
    always(
        &mut state,
        Profile::new("Focus", at(2026, 10, 19, 20, 0, 0))
            .unwrap()
            .daily_limit("social", Duration::from_secs(30 * 60))
            .unwrap(),
    );
    state.observe(&fg("social"), at(2026, 10, 19, 23, 0, 0));
    state.observe(&fg("editor"), at(2026, 10, 19, 23, 30, 0));
    let before = day_period(at(2026, 10, 20, 3, 59, 59), &state.settings);
    let after = day_period(at(2026, 10, 20, 4, 0, 0), &state.settings);
    assert_eq!(before.end, at(2026, 10, 20, 4, 0, 0));
    assert_eq!(after.start, at(2026, 10, 20, 4, 0, 0));
    assert_eq!(
        decide(&state, &fg("social"), at(2026, 10, 20, 3, 59, 59)).reason,
        stayproductive_core::ReasonCode::LimitDaily
    );
    assert_eq!(
        decide(&state, &fg("social"), at(2026, 10, 20, 4, 0, 0)).reason,
        stayproductive_core::ReasonCode::NoRule
    );
}

#[test]
fn a_sch_07_pause_suppresses_then_resumes_at_the_deadline() {
    let mut state = State::fixture();
    let id = manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    state
        .pause_profile(id, Some(thu(9, 15)), PauseReason::User, thu(9, 0))
        .unwrap();
    assert_eq!(
        decide(&state, &fg("firefox"), thu(9, 5)).reason,
        stayproductive_core::ReasonCode::Pause
    );
    assert_eq!(
        decide(&state, &fg("firefox"), thu(9, 15)).reason,
        stayproductive_core::ReasonCode::Profile
    );
}

#[test]
fn a_sch_08_indefinite_pause_survives_restart() {
    let mut state = State::fixture();
    let id = manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    state
        .pause_profile(id, None, PauseReason::User, thu(9, 0))
        .unwrap();
    let persisted = serde_json::to_string(&state).unwrap();
    let restored: State = serde_json::from_str(&persisted).unwrap();
    assert_eq!(
        decide(&restored, &fg("firefox"), thu(23, 0)).reason,
        stayproductive_core::ReasonCode::Pause
    );
    let mut resumed = restored;
    resumed.resume_profile(id, thu(23, 1)).unwrap();
    assert_eq!(
        decide(&resumed, &fg("firefox"), thu(23, 2)).reason,
        stayproductive_core::ReasonCode::Profile
    );
}

#[test]
fn a_sch_09_extend_moves_the_end_forward_only() {
    let mut state = State::fixture();
    let id = state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(Schedule::daily(vec![window((9, 0), (17, 0))]).unwrap())
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    let extended = state
        .extend_block(id, Duration::from_secs(30 * 60), thu(16, 0))
        .unwrap();
    assert_eq!(extended, thu(17, 30));
    let decision = decide(&state, &fg("firefox"), thu(17, 10));
    assert!(decision.is_block());
    assert_eq!(decision.until, Some(thu(17, 30)));
    assert!(!decide(&state, &fg("firefox"), thu(17, 30)).is_block());
}

#[test]
fn a_sch_10_editing_a_schedule_applies_without_restart() {
    let mut state = State::fixture();
    let id = state
        .add_profile(
            Profile::new("Focus", thu(8, 0))
                .unwrap()
                .with_activation(Activation::Scheduled)
                .with_schedule(Schedule::daily(vec![window((9, 0), (17, 0))]).unwrap())
                .block_app("firefox")
                .unwrap(),
        )
        .unwrap();
    assert!(!decide(&state, &fg("firefox"), thu(17, 30)).is_block());
    state.profile_mut(id).unwrap().schedule =
        Some(Schedule::daily(vec![window((10, 0), (18, 0))]).unwrap());
    assert!(decide(&state, &fg("firefox"), thu(17, 30)).is_block());
}

// -------------------------------------------------------------------- data

#[test]
fn a_data_02_backwards_clock_jump_does_not_double_count_or_shorten_a_commitment() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    state
        .add_commitment(Commitment::new(
            CommitmentKind::Strict,
            thu(8, 0),
            Some(thu(18, 0)),
            stayproductive_core::DeactivationMethod::Cooldown(Duration::from_secs(600)),
        ))
        .unwrap();
    state.observe(&fg("social"), thu(10, 0));
    state.observe(&Event::Tick, thu(10, 5));
    state.observe(
        &Event::ClockJumped {
            old: thu(10, 5),
            new: thu(9, 5),
        },
        thu(9, 5),
    );
    state.observe(&fg("social"), thu(9, 5));
    state.observe(&Event::Tick, thu(9, 10));

    let app = AppKey::new("social").unwrap();
    let period = day_period(thu(9, 10), &state.settings);
    assert_eq!(
        state.usage.usage(&app, &period, thu(9, 10)),
        Duration::from_secs(10 * 60)
    );
    // The commitment keeps its absolute wall-clock end.
    assert!(decide(&state, &fg("firefox"), thu(9, 10)).is_block());
}

#[test]
fn a_str_01_a_strict_session_ends_at_expiry_and_lifts_restrictions() {
    let mut state = State::fixture();
    let profile = manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    state
        .add_commitment(
            Commitment::new(
                CommitmentKind::Strict,
                thu(8, 0),
                Some(thu(18, 0)),
                stayproductive_core::DeactivationMethod::Cooldown(Duration::from_secs(600)),
            )
            .with_restrictions([
                stayproductive_core::Restriction::BlockEdits,
                stayproductive_core::Restriction::BlockPause,
            ]),
        )
        .unwrap();

    // Until 18:00 the commitment enforces and its restrictions hold.
    assert!(state.commitments[0].is_enforcing(thu(17, 59)));
    assert!(state.edits_blocked(thu(17, 59)));
    assert!(
        state
            .pause_profile(profile, Some(thu(18, 5)), PauseReason::User, thu(17, 59))
            .is_err(),
        "pausing is blocked while the commitment enforces"
    );

    // At 18:00 it has ended automatically: the commitment is inert, every
    // restriction is lifted, and the state machine cannot bring it back.
    assert!(!state.commitments[0].is_enforcing(thu(18, 0)));
    assert!(!state.edits_blocked(thu(18, 0)));
    assert!(!state.edits_blocked(thu(18, 1)));
    assert!(state.active_commitment(thu(18, 1)).is_none());
    state
        .pause_profile(profile, Some(thu(18, 30)), PauseReason::User, thu(18, 0))
        .unwrap();
    assert!(state.profile(profile).unwrap().pause.is_paused(thu(18, 1)));
}

#[test]
fn a_con_commitment_cooldown_keeps_rules_locked_until_it_finishes() {
    let mut state = State::fixture();
    let profile = manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_app("firefox")
            .unwrap(),
        thu(8, 0),
    );
    let id = state
        .add_commitment(
            Commitment::new(
                CommitmentKind::Strict,
                thu(8, 0),
                Some(thu(12, 0)),
                stayproductive_core::DeactivationMethod::Cooldown(Duration::from_secs(600)),
            )
            .with_restrictions([
                stayproductive_core::Restriction::BlockPause,
                stayproductive_core::Restriction::BlockEdits,
            ]),
        )
        .map(|_| state.commitments[0].id)
        .unwrap();

    let cooldown_end = state.request_commitment_end(id, thu(9, 0)).unwrap();
    assert_eq!(cooldown_end, thu(9, 10));
    assert_eq!(
        state.request_commitment_end(id, thu(9, 2)).unwrap(),
        cooldown_end,
        "repeating the request must not extend the cool-down"
    );
    assert_eq!(
        state.commitments[0].state,
        stayproductive_core::CommitmentState::CoolingDown
    );
    assert!(state.finish_commitment_end(id, thu(9, 5)).is_err());
    assert!(state.edits_blocked(thu(9, 5)));
    assert!(
        state
            .pause_profile(profile, Some(thu(10, 0)), PauseReason::User, thu(9, 5))
            .is_err()
    );

    state.finish_commitment_end(id, thu(9, 10)).unwrap();
    assert!(!state.edits_blocked(thu(9, 10)));
    assert_eq!(
        state.commitments[0].state,
        stayproductive_core::CommitmentState::Ended
    );
}

#[test]
fn a_con_06_keyword_folds_full_width_and_case() {
    let mut state = State::fixture();
    manual(
        &mut state,
        Profile::new("Focus", thu(8, 0))
            .unwrap()
            .block_keyword("GaMe")
            .unwrap(),
        thu(8, 0),
    );
    for candidate in ["game", "GAME", "ｇａｍｅ"] {
        let event = url("firefox", &format!("https://example.com/{candidate}"));
        assert_eq!(
            decide(&state, &event, thu(9, 0)).reason,
            stayproductive_core::ReasonCode::Keyword,
            "{candidate}"
        );
    }
}

#[test]
fn app_rule_launch_limit_can_be_constructed_directly() {
    let mut profile = Profile::new("Focus", thu(8, 0)).unwrap();
    let app = AppKey::new("social").unwrap();
    profile.rules.set_app_rule(
        app,
        AppRule::LaunchLimit {
            count: 2,
            per: LimitPeriod::Hourly,
        },
    );
    let _ = CountLimit::new(2, LimitPeriod::Hourly).unwrap();
    let _ = HostPattern::new("example.com").unwrap();
}

#[test]
fn a_data_01_sqlite_migration_preserves_profiles_rules_and_history() {
    use stayproductive_core::{
        ClockSettings, Commitment, CommitmentKind, DeactivationMethod, QuickBlock, ReasonCode,
        Restriction, Store,
    };
    use std::collections::BTreeSet;
    use std::fs;

    let dir = std::env::temp_dir().join(format!(
        "stayproductive-store-{}",
        stayproductive_core::Ulid::new()
    ));
    fs::create_dir_all(&dir).unwrap();
    let legacy = dir.join("state.json");
    let database = dir.join("state.db");

    let mut state = State::fixture();
    let profile = Profile::new("Focus", thu(8, 0))
        .unwrap()
        .block_app("firefox")
        .unwrap()
        .daily_limit("social", Duration::from_secs(30 * 60))
        .unwrap()
        .allow_app("editor")
        .unwrap()
        .block_site("*.example.com")
        .unwrap()
        .allow_site("good.example.com")
        .unwrap()
        .block_keyword("games")
        .unwrap()
        .with_pickup_limit(20, LimitPeriod::Daily)
        .unwrap()
        .with_schedule(
            Schedule::days(
                stayproductive_core::DayPattern::day(Weekday::Thu),
                vec![Window::new(time(9, 0), time(17, 0))],
            )
            .unwrap(),
        )
        .with_priority(7);
    let profile_id = manual(&mut state, profile, thu(8, 0));

    state
        .usage
        .foreground(AppKey::new("social").unwrap(), thu(10, 0));
    state.usage.close_foreground(thu(10, 12));
    state.usage.screen_unlocked(thu(10, 13));
    state.usage.blocked(
        Target::App(AppKey::new("social").unwrap()),
        ReasonCode::LimitDaily,
        thu(10, 14),
        Some(thu(11, 0)),
        Some(profile_id),
    );
    state.quick_blocks.push(QuickBlock {
        target: Target::Site(stayproductive_core::Host::new("news.example.com").unwrap()),
        until: thu(12, 0),
        created_at: thu(10, 30),
    });
    state.extensions.insert(profile_id, thu(18, 0));
    state.commitments.push(
        Commitment::new(
            CommitmentKind::Strict,
            thu(9, 0),
            Some(thu(11, 0)),
            DeactivationMethod::Cooldown(Duration::from_secs(300)),
        )
        .with_restrictions(BTreeSet::from([Restriction::BlockEdits])),
    );

    fs::write(
        &legacy,
        serde_json::json!({"version": 1, "state": state}).to_string(),
    )
    .unwrap();
    let before = state.clone();

    let (store, opened) = Store::open(
        &database,
        Some(&legacy),
        State::new(ClockSettings::default()),
    )
    .unwrap();
    assert_eq!(opened.schema_version, stayproductive_core::SCHEMA_VERSION);
    let backup = opened.imported_from.expect("json import recorded");
    assert!(backup.exists(), "the old JSON is kept as a backup");
    assert!(!legacy.exists(), "the JSON is not imported twice");
    assert!(database.exists());
    drop(store);
    let conn = rusqlite::Connection::open(&database).unwrap();
    let rules: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM rules WHERE profile_id = ?1",
            [profile_id.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rules, 7, "app, limit, allowlist, site, keyword, pickup");
    let schedules: i64 = conn
        .query_row("SELECT COUNT(*) FROM schedules", [], |row| row.get(0))
        .unwrap();
    assert_eq!(schedules, 1);
    let intervals: i64 = conn
        .query_row("SELECT COUNT(*) FROM usage_events", [], |row| row.get(0))
        .unwrap();
    assert_eq!(intervals, 1);
    drop(conn);

    let (_store, reopened) = Store::open(
        &database,
        Some(&legacy),
        State::new(ClockSettings::default()),
    )
    .unwrap();
    assert!(reopened.imported_from.is_none(), "no second import");
    let restored = reopened.state;
    assert_eq!(restored.profiles, before.profiles, "every profile and rule");
    assert_eq!(restored.settings, before.settings);
    assert_eq!(restored.manual_active, before.manual_active);
    assert_eq!(restored.commitments, before.commitments);
    assert_eq!(restored.quick_blocks, before.quick_blocks);
    assert_eq!(restored.extensions, before.extensions);
    assert_eq!(restored.usage.intervals(), before.usage.intervals());
    assert_eq!(restored.usage.launches(), before.usage.launches());
    assert_eq!(restored.usage.pickups(), before.usage.pickups());
    assert_eq!(restored.usage.blocks(), before.usage.blocks());
    assert_eq!(
        restored.usage.last_heartbeat(),
        before.usage.last_heartbeat()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_data_01_a_failed_write_leaves_the_database_unchanged() {
    use stayproductive_core::{ClockSettings, QuickBlock, Store};
    use std::fs;

    let dir = std::env::temp_dir().join(format!(
        "stayproductive-store-{}",
        stayproductive_core::Ulid::new()
    ));
    fs::create_dir_all(&dir).unwrap();
    let database = dir.join("state.db");

    let (mut store, opened) =
        Store::open(&database, None, State::new(ClockSettings::default())).unwrap();
    let mut state = opened.state;
    state
        .add_profile(Profile::new("Focus", thu(8, 0)).unwrap())
        .unwrap();
    store.save(&state).unwrap();

    // The same target twice violates the primary key inside the transaction.
    state.quick_blocks.push(QuickBlock {
        target: Target::App(AppKey::new("firefox").unwrap()),
        until: thu(9, 0),
        created_at: thu(8, 0),
    });
    state.quick_blocks.push(state.quick_blocks[0].clone());
    assert!(store.save(&state).is_err(), "the transaction must fail");
    drop(store);

    let (_store, reopened) =
        Store::open(&database, None, State::new(ClockSettings::default())).unwrap();
    assert_eq!(reopened.state.profiles.len(), 1, "the profile survives");
    assert!(reopened.state.quick_blocks.is_empty(), "no partial write");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_data_01_a_newer_schema_is_refused_instead_of_guessed() {
    use stayproductive_core::{ClockSettings, Store};
    use std::fs;

    let dir = std::env::temp_dir().join(format!(
        "stayproductive-store-{}",
        stayproductive_core::Ulid::new()
    ));
    fs::create_dir_all(&dir).unwrap();
    let database = dir.join("state.db");
    let (store, _opened) =
        Store::open(&database, None, State::new(ClockSettings::default())).unwrap();
    drop(store);

    let conn = rusqlite::Connection::open(&database).unwrap();
    conn.execute(
        "INSERT INTO schema_version(version, applied_at, note) VALUES (99, 'now', 'future')",
        [],
    )
    .unwrap();
    drop(conn);

    let result = Store::open(&database, None, State::new(ClockSettings::default()));
    assert!(result.is_err(), "a newer schema must not be opened");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_rule_06_goal_credit_is_earned_granted_consumed_and_expired() {
    let study = AppKey::new("study").unwrap();
    let social = AppKey::new("social").unwrap();
    let mut profile = Profile::new("Focus", thu(8, 0)).unwrap();
    profile.rules.set_app_rule(
        social.clone(),
        AppRule::Goal {
            earn_for: study.clone(),
            required: Duration::from_secs(30 * 60),
            grant: Duration::from_secs(10 * 60),
            earned: Duration::ZERO,
        },
    );
    let mut state = State::fixture();
    let id = state.add_profile(profile).unwrap();
    state.activate_manual(id, thu(8, 0)).unwrap();

    // Before any earning, the target is blocked.
    assert_eq!(
        decide(&state, &fg("social"), thu(9, 0)).verdict,
        Verdict::Block
    );

    // Thirty minutes in Study while Social is blocked grants ten minutes.
    state.usage.foreground(study.clone(), thu(9, 0));
    state.usage.heartbeat(thu(9, 30));
    assert!(state.advance_goal_credits(thu(9, 30)));
    let opened = decide(&state, &fg("social"), thu(9, 30));
    assert_eq!(opened.verdict, Verdict::AllowWithNotice, "{opened:?}");
    assert_eq!(opened.reason.as_str(), "R-GOAL");

    // Using the target consumes the grant.
    state.usage.foreground(social.clone(), thu(9, 30));
    state.usage.heartbeat(thu(9, 35));
    state.advance_goal_credits(thu(9, 35));
    assert_eq!(
        decide(&state, &fg("social"), thu(9, 35)).verdict,
        Verdict::AllowWithNotice
    );
    state.usage.heartbeat(thu(9, 40));
    state.advance_goal_credits(thu(9, 40));
    assert_eq!(
        decide(&state, &fg("social"), thu(9, 40)).verdict,
        Verdict::Block,
        "the grant is exhausted"
    );

    // Earning again in a later window grants access again.
    state.usage.foreground(study.clone(), thu(10, 0));
    state.usage.heartbeat(thu(10, 30));
    state.advance_goal_credits(thu(10, 30));
    assert_eq!(
        decide(&state, &fg("social"), thu(10, 30)).verdict,
        Verdict::AllowWithNotice
    );

    // At the next start-of-day boundary the credit is gone.
    state.usage.close_foreground(thu(23, 59));
    state.advance_goal_credits(at(2026, 10, 23, 0, 1, 0));
    assert!(
        state
            .goal_credits
            .values()
            .all(|credit| credit.remaining_secs == 0 && credit.earned_secs == 0),
        "unused credit must expire: {:?}",
        state.goal_credits
    );
    assert_eq!(
        decide(&state, &fg("social"), at(2026, 10, 23, 0, 1, 0)).verdict,
        Verdict::Block,
        "the new day starts with no grant"
    );
}

#[test]
fn a_ux_04_break_countdown_and_allowlist_behave_as_chosen() {
    let mut profile = Profile::new("Focus", thu(8, 0)).unwrap();
    profile
        .rules
        .set_app_rule(AppKey::new("social").unwrap(), AppRule::Block);
    profile
        .rules
        .set_app_rule(AppKey::new("study").unwrap(), AppRule::Block);
    let mut state = State::fixture();
    let id = state.add_profile(profile).unwrap();
    state.activate_manual(id, thu(8, 0)).unwrap();

    let break_state = state.start_break(thu(9, 0), 15, Some(vec![AppKey::new("study").unwrap()]));
    assert_eq!(break_state.until, thu(9, 15));

    let blocked = decide(&state, &fg("social"), thu(9, 5));
    assert_eq!(blocked.reason.as_str(), "R-BREAK-BLOCKED");
    assert_eq!(blocked.until, Some(thu(9, 15)));
    let allowed = decide(&state, &fg("study"), thu(9, 5));
    assert_eq!(allowed.reason.as_str(), "R-BREAK");
    assert_eq!(allowed.verdict, Verdict::Allow);

    // After the timer expires the normal rules resume.
    let resumed = decide(&state, &fg("social"), thu(9, 16));
    assert_eq!(resumed.reason.as_str(), "R-PROFILE");

    // Ending early restores the rules immediately.
    state.start_break(thu(10, 0), 15, None);
    assert_eq!(
        decide(&state, &fg("social"), thu(10, 1)).reason.as_str(),
        "R-BREAK"
    );
    assert!(state.end_break());
    assert_eq!(
        decide(&state, &fg("social"), thu(10, 1)).reason.as_str(),
        "R-PROFILE"
    );
}

#[test]
fn a_str_10_lock_mode_needs_the_password_to_leave_normal_mode() {
    let mut state = State::fixture();
    assert!(
        state.enable_lock_mode().is_err(),
        "a password is required first"
    );
    state.set_password("hunter42", None).expect("set password");
    assert!(state.enable_lock_mode().is_ok());
    assert!(state.lock_mode);
    assert!(state.disable_lock_mode("wrong", thu(9, 0)).is_err());
    assert!(state.lock_mode);
    assert!(state.disable_lock_mode("hunter42", thu(9, 0)).is_ok());
    assert!(!state.lock_mode);

    // Changing the password needs the old one.
    assert!(state.set_password("new-pass", Some("wrong")).is_err());
    state
        .set_password("new-pass", Some("hunter42"))
        .expect("change password");
    assert!(
        state
            .password_hash
            .as_deref()
            .is_some_and(|hash| hash.starts_with("$argon2id$"))
    );
}
