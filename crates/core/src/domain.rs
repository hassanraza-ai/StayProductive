//! Domain entities: profiles, rules, schedules, pauses and commitments.
//!
//! The model follows `docs/spec/domain-model.md`. Runtime state (manual
//! activation, quick blocks, usage) lives in [`crate::engine::State`]; this
//! module holds the durable, serializable shape.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use chrono::NaiveTime;
use serde::{Deserialize, Serialize};

use crate::app::{AppKey, Host, HostPattern, Keyword, KeywordScope};
use crate::error::{Error, Result};
use crate::ids::{CommitmentId, ProfileId, RuleId, Ulid};
use crate::reason::ReasonCode;
use crate::schedule::Schedule;
use crate::time::Timestamp;

/// A profile colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

/// A reference to an icon theme name or bundled icon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IconRef(pub String);

/// A bundled template identifier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TemplateId(pub String);

/// How a profile becomes active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activation {
    /// Only while manually activated. At most one manual profile is active.
    #[default]
    Manual,
    /// Whenever its schedule says so.
    Scheduled,
    /// Until manually disabled.
    Always,
}

/// A time-boxed break from all rules, with an optional allowlist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Break {
    /// When the break started.
    pub started_at: Timestamp,
    /// When it ends.
    pub until: Timestamp,
    /// Apps allowed during the break. `None` means everything is allowed.
    pub allowed: Option<Vec<AppKey>>,
}

impl Break {
    /// Whether this break is still in force at `now`.
    pub fn is_active(&self, now: Timestamp) -> bool {
        now < self.until
    }

    /// Whether `app` is covered during this break.
    pub fn allows_app(&self, app: &AppKey) -> bool {
        self.allowed.as_ref().is_none_or(|list| list.contains(app))
    }
}

/// Why a profile is paused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PauseReason {
    /// The user paused it.
    #[default]
    User,
    /// A break applies.
    Break,
    /// A strict cool-down is running.
    StrictCooldown,
    /// The system suspended tracking.
    System,
}

/// Persisted pause state.
///
/// Wall-clock anchors are used here; the daemon additionally records monotonic
/// anchors for breaks and cool-downs so suspend cannot consume them
/// (`docs/spec/domain-model.md` §9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseState {
    /// Whether pause was requested.
    pub paused: bool,
    /// When the pause ends; `None` while paused means indefinite.
    pub paused_until: Option<Timestamp>,
    /// Why the profile is paused.
    pub reason: PauseReason,
}

impl PauseState {
    /// A running pause.
    pub fn until(at: Timestamp, reason: PauseReason) -> Self {
        Self {
            paused: true,
            paused_until: Some(at),
            reason,
        }
    }

    /// An indefinite pause.
    pub fn indefinite(reason: PauseReason) -> Self {
        Self {
            paused: true,
            paused_until: None,
            reason,
        }
    }

    /// Whether the pause suppresses rules at `now`.
    pub fn is_paused(&self, now: Timestamp) -> bool {
        self.paused && self.paused_until.is_none_or(|until| now < until)
    }

    /// Clear the pause.
    pub fn resume(&mut self) {
        self.paused = false;
        self.paused_until = None;
        self.reason = PauseReason::User;
    }

    /// End an expired pause, returning whether it was cleared.
    pub fn expire(&mut self, now: Timestamp) -> bool {
        if self.paused && self.paused_until.is_some_and(|until| now >= until) {
            self.resume();
            true
        } else {
            false
        }
    }
}

/// Daily or hourly (used by count limits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LimitPeriod {
    /// The logical day, honouring start-of-day.
    Daily,
    /// The local wall-clock hour.
    Hourly,
}

/// A count limit such as launches or pickups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountLimit {
    /// Maximum count inside the period. The enum is exhausted at the limit.
    pub count: u32,
    /// Period the count resets in.
    pub per: LimitPeriod,
}

impl CountLimit {
    /// Create a count limit. Zero is invalid.
    pub fn new(count: u32, per: LimitPeriod) -> Result<Self> {
        if count == 0 {
            return Err(Error::InvalidRule("count limit must be positive".into()));
        }
        Ok(Self { count, per })
    }

    /// The reason used when the limit is exhausted.
    pub const fn reason(self) -> ReasonCode {
        match self.per {
            LimitPeriod::Daily | LimitPeriod::Hourly => ReasonCode::Launch,
        }
    }
}

/// What a profile does to an application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppRule {
    /// Always block while the profile is active.
    Block,
    /// Daily foreground allowance.
    DailyLimit {
        /// Maximum foreground time in the logical day.
        limit: Duration,
    },
    /// Hourly foreground allowance.
    HourlyLimit {
        /// Maximum foreground time in the local hour.
        limit: Duration,
    },
    /// Maximum number of launches per period.
    LaunchLimit {
        /// Maximum launches.
        count: u32,
        /// Reset period.
        per: LimitPeriod,
    },
    /// Deny access for a waiting period after sustained use.
    WaitTimer {
        /// Usage that triggers the wait.
        use_for: Duration,
        /// How long access is denied.
        wait: Duration,
        /// Halve the remaining wait once if the app was not used in the first
        /// half of the wait.
        adaptive: bool,
    },
    /// Earn access to this app by using another app.
    Goal {
        /// App whose usage earns credit.
        earn_for: AppKey,
        /// Credit required per grant.
        required: Duration,
        /// Access granted when `required` is earned.
        grant: Duration,
        /// Credit already earned, consumed while this app is used.
        earned: Duration,
    },
}

impl AppRule {
    /// Whether the rule can ever block.
    pub const fn is_blocking(&self) -> bool {
        true
    }

    /// Validation-independent priority when merging duplicate rules.
    fn rank(&self) -> u8 {
        match self {
            Self::Block => 0,
            Self::DailyLimit { .. } => 1,
            Self::HourlyLimit { .. } => 2,
            Self::LaunchLimit { .. } => 3,
            Self::WaitTimer { .. } => 4,
            Self::Goal { .. } => 5,
        }
    }
}

fn merge_duration_min(a: Duration, b: Duration) -> Duration {
    a.min(b)
}

fn merge_app_rule(current: &AppRule, incoming: &AppRule) -> AppRule {
    use AppRule::*;
    if current.rank() != incoming.rank() {
        return if incoming.rank() < current.rank() {
            incoming.clone()
        } else {
            current.clone()
        };
    }
    match (current, incoming) {
        (Block, Block) => Block,
        (DailyLimit { limit: a }, DailyLimit { limit: b }) => DailyLimit {
            limit: merge_duration_min(*a, *b),
        },
        (HourlyLimit { limit: a }, HourlyLimit { limit: b }) => HourlyLimit {
            limit: merge_duration_min(*a, *b),
        },
        (LaunchLimit { count: a, per: pa }, LaunchLimit { count: b, per: pb }) => LaunchLimit {
            count: (*a).min(*b),
            per: match (pa, pb) {
                (LimitPeriod::Hourly, _) | (_, LimitPeriod::Hourly) => LimitPeriod::Hourly,
                _ => LimitPeriod::Daily,
            },
        },
        (
            WaitTimer {
                use_for: ua,
                wait: wa,
                adaptive: aa,
            },
            WaitTimer {
                use_for: ub,
                wait: wb,
                adaptive: ab,
            },
        ) => WaitTimer {
            use_for: merge_duration_min(*ua, *ub),
            wait: (*wa).max(*wb),
            adaptive: *aa || *ab,
        },
        _ => current.clone(),
    }
}

/// An app rule with stable identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRuleEntry {
    /// Stable rule identifier.
    pub id: RuleId,
    /// The rule itself.
    pub rule: AppRule,
}

/// What a site rule does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteAction {
    /// Block navigation.
    Block,
    /// Apply a daily time allowance to the site.
    Limit(Duration),
    /// Include the domain in adult filtering.
    Adult,
}

/// A site rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteRule {
    /// Stable rule identifier.
    pub id: RuleId,
    /// Host pattern.
    pub pattern: HostPattern,
    /// Action while the profile is active.
    pub action: SiteAction,
}

/// A keyword rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeywordRule {
    /// Stable rule identifier.
    pub id: RuleId,
    /// Normalized keyword.
    pub text: Keyword,
    /// Where the keyword is matched.
    pub scope: KeywordScope,
}

/// A web surface that can be replaced without blocking the whole site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Surface {
    /// YouTube `/shorts/…` and the shorts player.
    Shorts,
    /// Instagram/Facebook reels viewers.
    Reels,
    /// Instagram story viewer.
    Stories,
    /// Snapchat Spotlight web route.
    Spotlight,
    /// TikTok-style full-screen "For you" feed (off by default).
    Foryou,
}

impl Surface {
    /// Stable name used in the IPC policy and UI.
    pub fn as_str(self) -> &'static str {
        match self {
            Surface::Shorts => "shorts",
            Surface::Reels => "reels",
            Surface::Stories => "stories",
            Surface::Spotlight => "spotlight",
            Surface::Foryou => "foryou",
        }
    }

    /// Parse a name from the IPC policy; unknown names are refused.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "shorts" => Some(Surface::Shorts),
            "reels" => Some(Surface::Reels),
            "stories" => Some(Surface::Stories),
            "spotlight" => Some(Surface::Spotlight),
            "foryou" => Some(Surface::Foryou),
            _ => None,
        }
    }
}

/// A profile's complete rule set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSet {
    /// App rules by stable key.
    pub apps: BTreeMap<AppKey, AppRuleEntry>,
    /// Site rules, evaluated in order.
    pub sites: Vec<SiteRule>,
    /// Keyword rules.
    pub keywords: Vec<KeywordRule>,
    /// Apps that override non-strict app rules.
    pub allow_apps: BTreeSet<AppKey>,
    /// Hosts that override non-strict site rules.
    pub allow_sites: Vec<HostPattern>,
    /// Global pickup (unlock) count limit.
    pub pickup_limit: Option<CountLimit>,
    /// Per-surface web blockers; only enabled entries are enforced.
    #[serde(default)]
    pub surfaces: BTreeMap<Surface, bool>,
}

impl RuleSet {
    /// Whether the set contains no rules.
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
            && self.sites.is_empty()
            && self.keywords.is_empty()
            && self.allow_apps.is_empty()
            && self.allow_sites.is_empty()
            && self.pickup_limit.is_none()
            && self.surfaces.values().all(|enabled| !enabled)
    }

    /// Add or merge an app rule. Duplicate rules keep the stricter outcome and
    /// the original identity.
    pub fn set_app_rule(&mut self, app: AppKey, rule: AppRule) -> RuleId {
        if let Some(entry) = self.apps.get_mut(&app) {
            entry.rule = merge_app_rule(&entry.rule, &rule);
            entry.id
        } else {
            let id = Ulid::new();
            self.apps.insert(app, AppRuleEntry { id, rule });
            id
        }
    }

    /// Remove an app rule.
    pub fn remove_app_rule(&mut self, app: &AppKey) -> Option<AppRuleEntry> {
        self.apps.remove(app)
    }

    /// Add a site rule, merging an equal pattern with the stricter action.
    pub fn set_site_rule(&mut self, pattern: HostPattern, action: SiteAction) -> RuleId {
        if let Some(existing) = self.sites.iter_mut().find(|r| r.pattern == pattern) {
            existing.action = merge_site_action(existing.action, action);
            existing.id
        } else {
            let id = Ulid::new();
            self.sites.push(SiteRule {
                id,
                pattern,
                action,
            });
            id
        }
    }

    /// Add a keyword rule. Duplicates merge their scope.
    pub fn add_keyword(&mut self, text: Keyword, scope: KeywordScope) -> RuleId {
        if let Some(existing) = self
            .keywords
            .iter_mut()
            .find(|r| r.text.as_str() == text.as_str())
        {
            existing.scope = match (existing.scope, scope) {
                (KeywordScope::Both, _) | (_, KeywordScope::Both) => KeywordScope::Both,
                (KeywordScope::Search, KeywordScope::Search) => KeywordScope::Search,
                (KeywordScope::Url, KeywordScope::Url) => KeywordScope::Url,
                _ => KeywordScope::Both,
            };
            existing.id
        } else {
            let id = Ulid::new();
            self.keywords.push(KeywordRule { id, text, scope });
            id
        }
    }

    /// Allow an app.
    pub fn allow_app(&mut self, app: AppKey) {
        self.allow_apps.insert(app);
    }

    /// Allow a host pattern.
    pub fn allow_site(&mut self, pattern: HostPattern) {
        if !self.allow_sites.contains(&pattern) {
            self.allow_sites.push(pattern);
        }
    }

    /// Merge another rule set into this one without removing existing items.
    ///
    /// Duplicate rules keep the stricter outcome; allowlist entries are unioned.
    pub fn merge_from(&mut self, other: &RuleSet) {
        for (app, entry) in &other.apps {
            self.set_app_rule(app.clone(), entry.rule.clone());
        }
        for site in &other.sites {
            self.set_site_rule(site.pattern.clone(), site.action);
        }
        for keyword in &other.keywords {
            self.add_keyword(keyword.text.clone(), keyword.scope);
        }
        for app in &other.allow_apps {
            self.allow_app(app.clone());
        }
        for site in &other.allow_sites {
            self.allow_site(site.clone());
        }
        if let Some(incoming) = other.pickup_limit {
            self.pickup_limit = Some(match self.pickup_limit {
                Some(existing) if existing.count <= incoming.count => existing,
                _ => incoming,
            });
        }
    }

    /// Whether the app is explicitly allowed.
    pub fn allows_app(&self, app: &AppKey) -> bool {
        self.allow_apps.contains(app)
    }

    /// Whether the host is explicitly allowed.
    pub fn allows_site(&self, host: &Host) -> bool {
        self.allow_sites.iter().any(|pattern| pattern.matches(host))
    }
}

fn merge_site_action(current: SiteAction, incoming: SiteAction) -> SiteAction {
    use SiteAction::*;
    match (current, incoming) {
        (Block, _) | (_, Block) => Block,
        (Adult, Adult) => Adult,
        (Adult, Limit(_)) | (Limit(_), Adult) => Adult,
        (Limit(a), Limit(b)) => Limit(a.min(b)),
    }
}

/// An if-then plan the person wrote for this profile.
///
/// The cue is the situation; the response is what they intend to do then.
/// It is a reminder, not a rule the engine enforces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImplementationIntention {
    /// Situation, in the person's words.
    pub cue: String,
    /// Response, in the person's words.
    pub response: String,
}

impl ImplementationIntention {
    /// Build a plan from the two sentences the person wrote.
    ///
    /// Both sides are required. Each is capped at 120 characters so a reminder
    /// stays a sentence.
    pub fn new(cue: impl Into<String>, response: impl Into<String>) -> Result<Self> {
        let cue = cue.into().trim().to_owned();
        let response = response.into().trim().to_owned();
        if cue.is_empty() || response.is_empty() {
            return Err(Error::InvalidRule(
                "an if-then plan needs both a situation and a response".into(),
            ));
        }
        if cue.chars().count() > 120 || response.chars().count() > 120 {
            return Err(Error::InvalidRule(
                "an if-then plan must be 120 characters or fewer".into(),
            ));
        }
        Ok(Self { cue, response })
    }
}

/// A named bundle of rules and an optional schedule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Stable identity.
    pub id: ProfileId,
    /// Unique, case-insensitively compared name.
    pub name: String,
    /// Optional colour.
    pub color: Option<Rgb>,
    /// Optional icon.
    pub icon: Option<IconRef>,
    /// Whether the profile participates in decisions at all.
    pub enabled: bool,
    /// 0..=9; higher wins when explaining overlapping blocks.
    pub priority: u8,
    /// Rules.
    pub rules: RuleSet,
    /// Schedule for `Scheduled` profiles.
    pub schedule: Option<Schedule>,
    /// Activation kind.
    pub activation: Activation,
    /// Pause state.
    pub pause: PauseState,
    /// Included in strict-mode profile selection.
    pub strict_eligible: bool,
    /// Template the profile was created from.
    pub template: Option<TemplateId>,
    /// Creation time.
    pub created_at: Timestamp,
    /// Last edit time.
    pub updated_at: Timestamp,
    /// Optional if-then plan. Absent on profiles saved before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intention: Option<ImplementationIntention>,
}

impl Profile {
    /// Create a manual profile with no rules.
    pub fn new(name: impl Into<String>, created_at: Timestamp) -> Result<Self> {
        let name = name.into().trim().to_owned();
        if name.is_empty() {
            return Err(Error::EmptyProfileName);
        }
        if name.chars().count() > 64 {
            return Err(Error::ProfileNameTooLong);
        }
        Ok(Self {
            id: Ulid::new(),
            name,
            color: None,
            icon: None,
            enabled: true,
            priority: 5,
            rules: RuleSet::default(),
            schedule: None,
            activation: Activation::Manual,
            pause: PauseState::default(),
            strict_eligible: false,
            template: None,
            created_at,
            updated_at: created_at,
            intention: None,
        })
    }

    /// Use an explicit identifier (tests and imports).
    pub fn with_id(mut self, id: ProfileId) -> Self {
        self.id = id;
        self
    }

    /// Set the activation kind.
    pub fn with_activation(mut self, activation: Activation) -> Self {
        self.activation = activation;
        self
    }

    /// Attach a schedule.
    pub fn with_schedule(mut self, schedule: Schedule) -> Self {
        self.schedule = Some(schedule);
        self
    }

    /// Mark strict-mode eligibility.
    pub fn with_strict_eligible(mut self, eligible: bool) -> Self {
        self.strict_eligible = eligible;
        self
    }

    /// Set priority.
    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority.min(9);
        self
    }

    /// Replace the rule set.
    pub fn with_rules(mut self, rules: RuleSet) -> Self {
        self.rules = rules;
        self
    }

    /// Set the start-of-day override used by this profile's schedules.
    pub fn start_of_day_override(&self) -> Option<NaiveTime> {
        self.schedule
            .as_ref()
            .and_then(|schedule| schedule.start_of_day)
    }

    /// Block an app.
    pub fn block_app(mut self, app: impl AsRef<str>) -> Result<Self> {
        let app = AppKey::new(app)?;
        self.rules.set_app_rule(app, AppRule::Block);
        Ok(self)
    }

    /// Allow an app.
    pub fn allow_app(mut self, app: impl AsRef<str>) -> Result<Self> {
        self.rules.allow_app(AppKey::new(app)?);
        Ok(self)
    }

    /// Apply a daily limit to an app.
    pub fn daily_limit(mut self, app: impl AsRef<str>, limit: Duration) -> Result<Self> {
        if limit.is_zero() {
            return Err(Error::InvalidRule("daily limit must be positive".into()));
        }
        let app = AppKey::new(app)?;
        self.rules.set_app_rule(app, AppRule::DailyLimit { limit });
        Ok(self)
    }

    /// Apply an hourly limit to an app.
    pub fn hourly_limit(mut self, app: impl AsRef<str>, limit: Duration) -> Result<Self> {
        if limit.is_zero() {
            return Err(Error::InvalidRule("hourly limit must be positive".into()));
        }
        let app = AppKey::new(app)?;
        self.rules.set_app_rule(app, AppRule::HourlyLimit { limit });
        Ok(self)
    }

    /// Apply a launch-count limit to an app.
    pub fn launch_limit(
        mut self,
        app: impl AsRef<str>,
        count: u32,
        per: LimitPeriod,
    ) -> Result<Self> {
        let limit = CountLimit::new(count, per)?;
        let app = AppKey::new(app)?;
        self.rules.set_app_rule(
            app,
            AppRule::LaunchLimit {
                count: limit.count,
                per: limit.per,
            },
        );
        Ok(self)
    }

    /// Apply a wait timer to an app.
    pub fn wait_timer(
        mut self,
        app: impl AsRef<str>,
        use_for: Duration,
        wait: Duration,
        adaptive: bool,
    ) -> Result<Self> {
        if use_for.is_zero() || wait.is_zero() {
            return Err(Error::InvalidRule(
                "wait timer durations must be positive".into(),
            ));
        }
        let app = AppKey::new(app)?;
        self.rules.set_app_rule(
            app,
            AppRule::WaitTimer {
                use_for,
                wait,
                adaptive,
            },
        );
        Ok(self)
    }

    /// Set a global pickup limit for this profile.
    pub fn with_pickup_limit(mut self, count: u32, per: LimitPeriod) -> Result<Self> {
        self.rules.pickup_limit = Some(CountLimit::new(count, per)?);
        Ok(self)
    }

    /// Block a site pattern.
    pub fn block_site(mut self, pattern: impl AsRef<str>) -> Result<Self> {
        self.rules
            .set_site_rule(HostPattern::new(pattern)?, SiteAction::Block);
        Ok(self)
    }

    /// Allow a site pattern.
    pub fn allow_site(mut self, pattern: impl AsRef<str>) -> Result<Self> {
        self.rules.allow_site(HostPattern::new(pattern)?);
        Ok(self)
    }

    /// Block a keyword.
    pub fn block_keyword(mut self, text: impl AsRef<str>) -> Result<Self> {
        self.rules
            .add_keyword(Keyword::new(text)?, KeywordScope::default());
        Ok(self)
    }

    /// Validate invariants that do not depend on other profiles.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::EmptyProfileName);
        }
        if self.name.chars().count() > 64 {
            return Err(Error::ProfileNameTooLong);
        }
        if self.priority > 9 {
            return Err(Error::InvalidRule("profile priority must be 0..=9".into()));
        }
        if self.activation == Activation::Scheduled && self.schedule.is_none() {
            return Err(Error::MissingSchedule);
        }
        if let Some(schedule) = &self.schedule {
            schedule.validate()?;
        }
        Ok(())
    }
}

/// A quick block target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// A desktop application.
    App(AppKey),
    /// A website host.
    Site(Host),
}

impl Target {
    /// The stable key used in logs.
    pub fn key(&self) -> &str {
        match self {
            Self::App(app) => app.as_str(),
            Self::Site(host) => host.as_str(),
        }
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.key())
    }
}

/// An ad-hoc block with a mandatory end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickBlock {
    /// What is blocked.
    pub target: Target,
    /// When the block ends.
    pub until: Timestamp,
    /// When it was created.
    pub created_at: Timestamp,
}

/// Strict or lock commitment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitmentKind {
    /// Time-boxed commitment with a deactivation method.
    Strict,
    /// Lock mode; exit normally requires the password.
    Lock,
}

/// Commitment state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitmentState {
    /// Configured but not yet enforcing.
    Armed,
    /// Enforcing.
    Active,
    /// Deactivation requested; waiting out the cool-down.
    CoolingDown,
    /// A text or QR challenge was shown and is waiting for an answer.
    AwaitingChallenge,
    /// Method satisfied; may end.
    ReadyToEnd,
    /// No longer enforcing.
    Ended,
}

/// The challenge shown when a commitment is asked to end early.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    /// `text` or `qr`.
    pub kind: String,
    /// The exact phrase to type, or the saved QR payload to scan/enter.
    pub prompt: String,
    /// Attempts left before a 30-second lockout.
    pub attempts_remaining: u8,
}

/// How a commitment may be ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeactivationMethod {
    /// Wait out a cool-down.
    Cooldown(Duration),
    /// Type an exact phrase.
    Text(String),
    /// Scan a saved QR code.
    Qr(String),
    /// A trusted friend approves.
    Approval(String),
}

/// Restrictions that a commitment can add.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Restriction {
    /// Cover the desktop settings window.
    BlockSettings,
    /// Reject profile, rule and allowlist edits.
    BlockEdits,
    /// Require a password to open the UI.
    PasswordGate,
    /// Disable pause and break actions.
    BlockPause,
}

/// A durable commitment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commitment {
    /// Stable identity.
    pub id: CommitmentId,
    /// Strict or lock.
    pub kind: CommitmentKind,
    /// Current state.
    pub state: CommitmentState,
    /// When it was created.
    pub starts_at: Timestamp,
    /// Wall-clock expiry; `None` means until the method is satisfied.
    pub ends_at: Option<Timestamp>,
    /// Deactivation method.
    pub method: DeactivationMethod,
    /// Extra restrictions.
    pub restrictions: BTreeSet<Restriction>,
    /// Apps allowed even while committed.
    pub allow_apps: BTreeSet<AppKey>,
    /// Sites allowed even while committed.
    pub allow_sites: Vec<HostPattern>,
    /// When it entered its current state.
    pub updated_at: Timestamp,
    /// When a requested cool-down finishes; `None` unless cooling down.
    #[serde(default)]
    pub cooldown_ends_at: Option<Timestamp>,
    /// The expected answer for a challenge that is being shown.
    #[serde(default)]
    pub challenge_answer: Option<String>,
    /// Wrong answers since the challenge was shown.
    #[serde(default)]
    pub failed_attempts: u32,
    /// A 30-second lockout after three wrong answers.
    #[serde(default)]
    pub lockout_until: Option<Timestamp>,
    /// When a suspend began while this commitment is cooling down. The
    /// cool-down timer pauses for the suspended time (`strict-and-lock.md` §5).
    #[serde(default)]
    pub suspend_started_at: Option<Timestamp>,
}

impl Commitment {
    /// Create an active commitment.
    pub fn new(
        kind: CommitmentKind,
        starts_at: Timestamp,
        ends_at: Option<Timestamp>,
        method: DeactivationMethod,
    ) -> Self {
        Self {
            id: Ulid::new(),
            kind,
            state: CommitmentState::Active,
            starts_at,
            ends_at,
            method,
            restrictions: BTreeSet::new(),
            allow_apps: BTreeSet::new(),
            allow_sites: Vec::new(),
            updated_at: starts_at,
            cooldown_ends_at: None,
            challenge_answer: None,
            failed_attempts: 0,
            lockout_until: None,
            suspend_started_at: None,
        }
    }

    /// Create a future, armed commitment. It becomes enforcing when the daemon
    /// observes its start time (`strict-and-lock.md` §4).
    pub fn armed(
        kind: CommitmentKind,
        starts_at: Timestamp,
        ends_at: Timestamp,
        method: DeactivationMethod,
    ) -> Result<Self> {
        if ends_at <= starts_at {
            return Err(Error::InvalidDuration(
                "commitment must end after it starts".into(),
            ));
        }
        let mut commitment = Self::new(kind, starts_at, Some(ends_at), method);
        commitment.state = CommitmentState::Armed;
        Ok(commitment)
    }

    /// Activate this commitment once its start time has arrived.
    pub fn activate_if_due(&mut self, now: Timestamp) -> bool {
        if self.state == CommitmentState::Armed && now >= self.starts_at {
            self.state = CommitmentState::Active;
            self.updated_at = now;
            return true;
        }
        false
    }

    /// Add restrictions. Only allowed before the commitment becomes active
    /// through the persisted state machine; this constructor starts active.
    pub fn with_restrictions(
        mut self,
        restrictions: impl IntoIterator<Item = Restriction>,
    ) -> Self {
        self.restrictions.extend(restrictions);
        self
    }

    /// Allow an app during the commitment.
    pub fn allowing_app(mut self, app: impl AsRef<str>) -> Result<Self> {
        self.allow_apps.insert(AppKey::new(app)?);
        Ok(self)
    }

    /// Whether the commitment is enforcing at `now`.
    ///
    /// Expiry is wall-clock: time spent powered off counts. An expired
    /// commitment is inert even if the daemon has not yet written `Ended`.
    pub fn is_enforcing(&self, now: Timestamp) -> bool {
        match self.state {
            CommitmentState::Active
            | CommitmentState::CoolingDown
            | CommitmentState::AwaitingChallenge
            | CommitmentState::ReadyToEnd => self.ends_at.is_none_or(|end| now < end),
            CommitmentState::Armed | CommitmentState::Ended => false,
        }
    }

    /// Request deactivation. Returns the instant the cool-down ends.
    ///
    /// Text/QR/approval challenges are not implemented yet; those methods
    /// return [`Error::UnsupportedCommitmentMethod`] rather than silently
    /// ending the commitment.
    pub fn request_end(&mut self, now: Timestamp) -> Result<Timestamp> {
        // Repeating the request must not extend an existing cool-down.
        if self.state == CommitmentState::CoolingDown {
            return self.cooldown_ends_at.ok_or(Error::CommitmentNotReady);
        }
        if self.state != CommitmentState::Active || !self.is_enforcing(now) {
            return Err(Error::CommitmentNotReady);
        }
        match self.method {
            DeactivationMethod::Cooldown(duration) => {
                let delta = chrono::TimeDelta::from_std(duration)
                    .map_err(|_| Error::InvalidDuration("cooldown is too large".into()))?;
                let end = now + delta;
                self.state = CommitmentState::CoolingDown;
                self.cooldown_ends_at = Some(end);
                self.updated_at = now;
                Ok(end)
            }
            _ => Err(Error::UnsupportedCommitmentMethod),
        }
    }

    /// Show the configured text or QR challenge and enter `AwaitingChallenge`.
    ///
    /// The phrase is generated locally by the caller and stored on the
    /// commitment so a UI restart does not change the expected answer.
    pub fn request_challenge(&mut self, now: Timestamp, phrase: String) -> Result<Challenge> {
        if self.state != CommitmentState::Active || !self.is_enforcing(now) {
            return Err(Error::CommitmentNotReady);
        }
        let kind = match &self.method {
            DeactivationMethod::Text(_) => "text",
            DeactivationMethod::Qr(_) => "qr",
            _ => return Err(Error::UnsupportedCommitmentMethod),
        };
        let kind = kind.to_owned();
        let prompt = match &self.method {
            DeactivationMethod::Qr(payload) => payload.clone(),
            _ => phrase,
        };
        self.state = CommitmentState::AwaitingChallenge;
        self.challenge_answer = Some(prompt.clone());
        self.failed_attempts = 0;
        self.lockout_until = None;
        self.updated_at = now;
        Ok(Challenge {
            kind,
            prompt,
            attempts_remaining: 3,
        })
    }

    /// Answer a pending challenge. Three wrong answers cause a 30-second
    /// lockout; the commitment keeps enforcing throughout.
    pub fn submit_challenge(&mut self, now: Timestamp, answer: &str) -> Result<()> {
        if self.state != CommitmentState::AwaitingChallenge {
            return Err(Error::CommitmentNotReady);
        }
        if let Some(until) = self.lockout_until
            && now < until
        {
            return Err(Error::ChallengeFailed(format!(
                "locked until {until}; try again later"
            )));
        }
        let expected = self
            .challenge_answer
            .as_deref()
            .ok_or(Error::CommitmentNotReady)?;
        if answer == expected {
            self.state = CommitmentState::ReadyToEnd;
            self.challenge_answer = None;
            self.failed_attempts = 0;
            self.lockout_until = None;
            self.updated_at = now;
            return Ok(());
        }
        self.failed_attempts += 1;
        let left = 3u32.saturating_sub(self.failed_attempts) as u8;
        if self.failed_attempts >= 3 {
            self.failed_attempts = 0;
            self.lockout_until = Some(now + chrono::TimeDelta::seconds(30));
            return Err(Error::ChallengeFailed(
                "three wrong answers; wait 30 seconds".into(),
            ));
        }
        Err(Error::ChallengeFailed(format!("{left} attempts remaining")))
    }

    /// Cancel a pending deactivation and return to `Active`.
    pub fn cancel_deactivation(&mut self, now: Timestamp) -> Result<()> {
        match self.state {
            CommitmentState::CoolingDown
            | CommitmentState::AwaitingChallenge
            | CommitmentState::ReadyToEnd => {
                self.state = CommitmentState::Active;
                self.cooldown_ends_at = None;
                self.challenge_answer = None;
                self.failed_attempts = 0;
                self.lockout_until = None;
                self.updated_at = now;
                Ok(())
            }
            _ => Err(Error::CommitmentNotReady),
        }
    }

    /// Finish deactivation once the cool-down (or the commitment itself) has
    /// expired, or after a challenge has been satisfied.
    pub fn finish_end(&mut self, now: Timestamp) -> Result<()> {
        let commitment_expired = self.ends_at.is_some_and(|end| now >= end);
        let cooldown_finished = self.cooldown_ends_at.is_some_and(|end| now >= end);
        let challenge_satisfied = self.state == CommitmentState::ReadyToEnd;
        if (self.state == CommitmentState::CoolingDown && (commitment_expired || cooldown_finished))
            || challenge_satisfied
        {
            self.state = CommitmentState::Ended;
            self.updated_at = now;
            Ok(())
        } else {
            Err(Error::CommitmentNotReady)
        }
    }

    /// Pause a running cool-down for the duration of a suspend (`§5`).
    ///
    /// Only a commitment that is cooling down right now is affected; a
    /// suspend while `Active` or while a challenge is awaited changes
    /// nothing, because only the cool-down timer is wall-clock sensitive.
    pub fn suspend(&mut self, now: Timestamp) {
        if self.state == CommitmentState::CoolingDown && self.suspend_started_at.is_none() {
            self.suspend_started_at = Some(now);
            self.updated_at = now;
        }
    }

    /// Resume from suspend, shifting the cool-down deadline by the time the
    /// machine was suspended. Returns whether the deadline moved.
    ///
    /// The paused time is never subtracted from anything else: the user owes
    /// the same *awake* cool-down regardless of how long the machine slept.
    pub fn resume(&mut self, now: Timestamp) -> bool {
        let Some(started) = self.suspend_started_at.take() else {
            return false;
        };
        if self.state != CommitmentState::CoolingDown {
            return false;
        }
        if let Some(ends) = self.cooldown_ends_at {
            let away = now - started;
            if away > chrono::TimeDelta::zero() {
                self.cooldown_ends_at = Some(ends + away);
                self.updated_at = now;
                return true;
            }
        }
        false
    }

    /// Whether editing rules is forbidden.
    pub fn blocks_edits(&self, now: Timestamp) -> bool {
        self.is_enforcing(now) && self.restrictions.contains(&Restriction::BlockEdits)
    }

    /// Whether pause/break is forbidden.
    pub fn blocks_pause(&self, now: Timestamp) -> bool {
        self.is_enforcing(now) && self.restrictions.contains(&Restriction::BlockPause)
    }

    /// Whether the target is explicitly allowed by this commitment.
    pub fn allows(&self, target: &Target) -> bool {
        match target {
            Target::App(app) => self.allow_apps.contains(app),
            Target::Site(host) => self.allow_sites.iter().any(|pattern| pattern.matches(host)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use chrono::Utc;

    fn now() -> Timestamp {
        Utc.with_ymd_and_hms(2026, 10, 22, 9, 0, 0).unwrap()
    }

    #[test]
    fn duplicate_app_rules_merge_to_the_stricter_outcome() {
        let mut rules = RuleSet::default();
        let app = AppKey::new("firefox").unwrap();
        let id = rules.set_app_rule(
            app.clone(),
            AppRule::DailyLimit {
                limit: Duration::from_secs(3600),
            },
        );
        let id2 = rules.set_app_rule(
            app.clone(),
            AppRule::DailyLimit {
                limit: Duration::from_secs(1800),
            },
        );
        assert_eq!(id, id2);
        assert_eq!(
            rules.apps[&app].rule,
            AppRule::DailyLimit {
                limit: Duration::from_secs(1800)
            }
        );
        rules.set_app_rule(app.clone(), AppRule::Block);
        assert_eq!(rules.apps[&app].rule, AppRule::Block);
    }

    #[test]
    fn profile_names_are_validated() {
        assert!(Profile::new("", now()).is_err());
        assert!(Profile::new("  ", now()).is_err());
        assert!(Profile::new("x".repeat(65), now()).is_err());
        assert!(Profile::new("Focus", now()).is_ok());
    }

    #[test]
    fn scheduled_profile_requires_a_schedule() {
        let profile = Profile::new("Focus", now())
            .unwrap()
            .with_activation(Activation::Scheduled);
        assert_eq!(profile.validate(), Err(Error::MissingSchedule));
    }

    #[test]
    fn pause_expires_at_its_deadline() {
        let start = now();
        let mut pause =
            PauseState::until(start + chrono::TimeDelta::minutes(15), PauseReason::User);
        assert!(pause.is_paused(start));
        assert!(pause.is_paused(start + chrono::TimeDelta::minutes(14)));
        assert!(!pause.is_paused(start + chrono::TimeDelta::minutes(15)));
        assert!(pause.expire(start + chrono::TimeDelta::minutes(15)));
        assert!(!pause.paused);
    }

    #[test]
    fn a_profile_saved_before_if_then_plans_still_loads() {
        let created = Profile::new("Focus", now()).unwrap();
        let mut value = serde_json::to_value(&created).unwrap();
        value.as_object_mut().unwrap().remove("intention");
        let loaded: Profile = serde_json::from_value(value).unwrap();
        assert!(loaded.intention.is_none());
        let plan = ImplementationIntention::new("I open a chat app", "I leave it closed").unwrap();
        assert!(ImplementationIntention::new("", "leave").is_err());
        assert_eq!(plan.cue, "I open a chat app");
    }

    #[test]
    fn commitment_is_wall_clock_and_cannot_be_shortened_by_restart() {
        let start = now();
        let commitment = Commitment::new(
            CommitmentKind::Strict,
            start,
            Some(start + chrono::TimeDelta::hours(1)),
            DeactivationMethod::Cooldown(Duration::from_secs(600)),
        );
        assert!(commitment.is_enforcing(start));
        assert!(commitment.is_enforcing(start + chrono::TimeDelta::minutes(59)));
        assert!(!commitment.is_enforcing(start + chrono::TimeDelta::hours(1)));
    }

    #[test]
    fn armed_commitment_activates_at_its_start_time() {
        let start = now() + chrono::TimeDelta::minutes(30);
        let mut commitment = Commitment::armed(
            CommitmentKind::Strict,
            start,
            start + chrono::TimeDelta::hours(1),
            DeactivationMethod::Cooldown(Duration::from_secs(600)),
        )
        .unwrap();
        assert_eq!(commitment.state, CommitmentState::Armed);
        assert!(
            !commitment.is_enforcing(start - chrono::TimeDelta::minutes(1)),
            "an armed commitment does not enforce before it starts"
        );
        assert!(!commitment.blocks_edits(start - chrono::TimeDelta::minutes(1)));
        assert!(!commitment.activate_if_due(start - chrono::TimeDelta::minutes(1)));
        assert_eq!(commitment.state, CommitmentState::Armed);
        assert!(commitment.activate_if_due(start));
        assert_eq!(commitment.state, CommitmentState::Active);
        assert!(commitment.is_enforcing(start + chrono::TimeDelta::minutes(1)));
    }

    #[test]
    fn armed_commitment_requires_an_end_after_its_start() {
        let start = now();
        let early = Commitment::armed(
            CommitmentKind::Strict,
            start + chrono::TimeDelta::hours(1),
            start,
            DeactivationMethod::Cooldown(Duration::from_secs(600)),
        );
        assert!(matches!(early, Err(Error::InvalidDuration(_))));
    }

    #[test]
    fn cool_down_pauses_for_suspend_and_shifts_its_deadline() {
        let start = now();
        let mut commitment = Commitment::new(
            CommitmentKind::Strict,
            start,
            Some(start + chrono::TimeDelta::hours(2)),
            DeactivationMethod::Cooldown(Duration::from_secs(600)),
        );
        let first_end = commitment.request_end(start).unwrap();
        assert_eq!(first_end, start + chrono::TimeDelta::minutes(10));

        // Two minutes awake, seven minutes suspended: the user still owes
        // eight awake minutes, so the deadline lands at start + 17 min.
        commitment.suspend(start + chrono::TimeDelta::minutes(2));
        assert_eq!(
            commitment.suspend_started_at,
            Some(start + chrono::TimeDelta::minutes(2))
        );
        assert!(commitment.resume(start + chrono::TimeDelta::minutes(9)));
        assert_eq!(commitment.suspend_started_at, None);
        assert_eq!(
            commitment.cooldown_ends_at,
            Some(start + chrono::TimeDelta::minutes(17))
        );

        // Without the pause, start + 16 min would have finished the wait.
        assert!(matches!(
            commitment.finish_end(start + chrono::TimeDelta::minutes(16)),
            Err(Error::CommitmentNotReady)
        ));
        commitment
            .finish_end(start + chrono::TimeDelta::minutes(17))
            .unwrap();
        assert_eq!(commitment.state, CommitmentState::Ended);
    }

    #[test]
    fn suspend_outside_a_cool_down_changes_nothing() {
        let start = now();
        let mut commitment = Commitment::new(
            CommitmentKind::Strict,
            start,
            Some(start + chrono::TimeDelta::hours(2)),
            DeactivationMethod::Cooldown(Duration::from_secs(600)),
        );
        // Active, not cooling: no pause bookkeeping.
        commitment.suspend(start + chrono::TimeDelta::minutes(1));
        assert_eq!(commitment.suspend_started_at, None);
        assert!(!commitment.resume(start + chrono::TimeDelta::minutes(9)));

        // A suspend that spans a cancelled cool-down also shifts nothing.
        commitment.request_end(start).unwrap();
        commitment.suspend(start + chrono::TimeDelta::minutes(2));
        commitment
            .cancel_deactivation(start + chrono::TimeDelta::minutes(3))
            .unwrap();
        assert_eq!(commitment.state, CommitmentState::Active);
        assert!(!commitment.resume(start + chrono::TimeDelta::minutes(9)));
        assert_eq!(commitment.suspend_started_at, None);
    }

    #[test]
    fn text_challenge_exact_match_and_lockout() {
        let start = now();
        let mut commitment = Commitment::new(
            CommitmentKind::Strict,
            start,
            Some(start + chrono::TimeDelta::hours(2)),
            DeactivationMethod::Text(String::new()),
        );
        let challenge = commitment
            .request_challenge(start, "Ab3xY9".to_owned())
            .expect("challenge");
        assert_eq!(challenge.kind, "text");
        assert_eq!(challenge.prompt, "Ab3xY9");
        assert_eq!(challenge.attempts_remaining, 3);
        assert_eq!(commitment.state, CommitmentState::AwaitingChallenge);
        assert!(commitment.is_enforcing(start));

        assert!(commitment.submit_challenge(start, "ab3xy9").is_err());
        assert_eq!(commitment.state, CommitmentState::AwaitingChallenge);
        assert!(commitment.submit_challenge(start, "wrong").is_err());
        let locked = commitment.submit_challenge(start, "still wrong");
        assert!(locked.is_err());
        assert!(matches!(locked, Err(Error::ChallengeFailed(_))));
        assert_eq!(
            commitment.lockout_until,
            Some(start + chrono::TimeDelta::seconds(30))
        );
        // Still enforcing throughout the lockout.
        assert!(commitment.is_enforcing(start + chrono::TimeDelta::seconds(10)));

        commitment
            .submit_challenge(start + chrono::TimeDelta::seconds(31), "Ab3xY9")
            .expect("correct answer after lockout");
        assert_eq!(commitment.state, CommitmentState::ReadyToEnd);
        commitment
            .finish_end(start + chrono::TimeDelta::seconds(32))
            .expect("finish");
        assert_eq!(commitment.state, CommitmentState::Ended);
    }

    #[test]
    fn qr_challenge_uses_the_saved_payload_and_can_be_cancelled() {
        let start = now();
        let mut commitment = Commitment::new(
            CommitmentKind::Strict,
            start,
            Some(start + chrono::TimeDelta::hours(2)),
            DeactivationMethod::Qr("saved-payload".to_owned()),
        );
        let challenge = commitment
            .request_challenge(start, "ignored".to_owned())
            .expect("challenge");
        assert_eq!(challenge.kind, "qr");
        assert_eq!(challenge.prompt, "saved-payload");
        commitment
            .cancel_deactivation(start + chrono::TimeDelta::seconds(1))
            .expect("cancel");
        assert_eq!(commitment.state, CommitmentState::Active);
        assert!(commitment.challenge_answer.is_none());
    }
}
