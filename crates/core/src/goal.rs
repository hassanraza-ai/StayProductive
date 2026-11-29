//! Goal-based unlock credit (`F-RULE-06`).
//!
//! Time spent in an earning app while the target is blocked accumulates credit;
//! every `required` minutes of earning grants `grant` minutes of access to the
//! target. Credit is consumed while the target is used and expires at the next
//! start-of-day boundary. All of it is a pure function of `(state, now)` so the
//! daemon can advance it on every command and on its own pulse.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::domain::AppRule;
use crate::engine::State;
use crate::time::Timestamp;

/// One rule's credit inside one logical day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalCredit {
    /// Unconverted earning seconds still toward the next grant.
    pub earned_secs: u64,
    /// Unused granted access seconds.
    pub remaining_secs: u64,
    /// Start of the logical day this credit belongs to.
    pub period_start: Timestamp,
    /// When this credit expires.
    pub period_end: Timestamp,
    /// Last instant at which elapsed time was accounted.
    pub last_update: Timestamp,
}

/// Stable key for one goal rule in one logical day.
pub fn credit_key(profile: &str, rule: &str, period_start: Timestamp) -> String {
    format!("{profile}:{rule}:{period_start}")
}

fn seconds(value: Duration) -> u64 {
    value.as_secs()
}

/// Advance every goal credit to `now`.
///
/// Returns whether anything changed so the caller knows to persist. A backwards
/// clock jump never grants credit: it only re-anchors the ledger at `now`.
pub fn update_goal_credits(state: &mut State, now: Timestamp) -> bool {
    let foreground = state.usage.current_app().cloned();
    let mut changed = false;

    for profile in &state.profiles {
        if !state.profile_is_active(profile, now) || profile.pause.is_paused(now) {
            continue;
        }
        // A commitment locks the rules as they are; it does not mint credit.
        let committed = state
            .commitments
            .iter()
            .any(|commitment| commitment.is_enforcing(now));
        let period = state.day_period_for(profile, now);
        for (app, entry) in &profile.rules.apps {
            let AppRule::Goal {
                earn_for,
                required,
                grant,
                ..
            } = &entry.rule
            else {
                continue;
            };
            // Ask about the target before mutably borrowing the ledger, and
            // with credit as it stood at the start of this tick: an instant
            // grant must not make the earning app see an unlocked target.
            let target_blocked = crate::engine::decide(
                state,
                &crate::engine::Event::ForegroundChanged {
                    app: app.clone(),
                    window: None,
                },
                now,
            )
            .is_block();
            let key = credit_key(&profile.id.to_string(), &entry.id.to_string(), period.start);
            // Anchor at the start of the current foreground interval, not at
            // `now`: the first observation after a long study session must
            // credit the whole interval.
            let anchor = state
                .usage
                .current_since()
                .unwrap_or(period.start)
                .max(period.start)
                .min(now);
            let fresh = GoalCredit {
                earned_secs: 0,
                remaining_secs: 0,
                period_start: period.start,
                period_end: period.end,
                last_update: anchor,
            };
            let credit = state.goal_credits.entry(key.clone()).or_insert_with(|| {
                changed = true;
                fresh.clone()
            });
            if now >= credit.period_end || credit.period_start != period.start {
                *credit = fresh.clone();
                changed = true;
            }
            // If the ledger says the current foreground interval started
            // before our last tick, the app was not attributable then; count
            // only the time it has actually been in the foreground.
            if let Some(anchor) = state.usage.current_since() {
                let anchor = anchor.max(credit.period_start);
                if anchor < credit.last_update && anchor <= now {
                    credit.last_update = anchor;
                }
            }
            let elapsed = if now > credit.last_update {
                (now - credit.last_update).num_seconds().max(0) as u64
            } else {
                0
            };
            if elapsed == 0 {
                credit.last_update = now;
                continue;
            }

            // Earning requires the earning app in the foreground while the
            // target is genuinely blocked, and no commitment is locking rules.
            if !committed && foreground.as_ref() == Some(earn_for) && target_blocked {
                credit.earned_secs += elapsed;
                let required_secs = seconds(*required).max(1);
                let grant_secs = seconds(*grant);
                while credit.earned_secs >= required_secs {
                    credit.earned_secs -= required_secs;
                    credit.remaining_secs = credit.remaining_secs.saturating_add(grant_secs);
                }
                changed = true;
            }

            if foreground.as_ref() == Some(app) && credit.remaining_secs > 0 {
                let used = elapsed.min(credit.remaining_secs);
                credit.remaining_secs -= used;
                changed = true;
            }
            credit.last_update = now;
        }
    }

    // Expire credits from earlier periods so the ledger stays bounded.
    state
        .goal_credits
        .retain(|_, credit| credit.period_end > now);
    changed
}

impl State {
    /// Remaining granted seconds for one goal rule, if it has credit.
    pub fn goal_remaining(&self, profile: &str, rule: &str, period_start: Timestamp) -> u64 {
        self.goal_credits
            .get(&credit_key(profile, rule, period_start))
            .map(|credit| credit.remaining_secs)
            .unwrap_or(0)
    }

    /// Record a credit update, keeping the ledger's public surface small.
    pub fn advance_goal_credits(&mut self, now: Timestamp) -> bool {
        update_goal_credits(self, now)
    }
}
