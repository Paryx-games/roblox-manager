//! Deciding whether a Roblox client that disappeared should be started again.
//!
//! Only launches registered here can ever be relaunched. Anything RM closes or
//! replaces itself is forgotten first, so it cannot come back on its own.

use std::collections::HashMap;
use std::time::Duration;

use crate::models::AppConfig;

/// A client that stayed up this long was healthy, so its attempts start over.
pub const STABLE_AFTER: Duration = Duration::from_secs(600);

/// How a client left, as far as Windows can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
    Crashed,
    Closed,
    Unknown,
}

impl ExitKind {
    pub fn from_code(code: Option<u32>) -> Self {
        match code {
            Some(0) => Self::Closed,
            Some(_) => Self::Crashed,
            None => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub on_crash: bool,
    pub on_close: bool,
    pub delay: Duration,
    pub max_attempts: u32,
}

impl Policy {
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            on_crash: config.auto_relaunch_on_crash,
            on_close: config.auto_relaunch_on_close,
            delay: Duration::from_secs(u64::from(config.auto_relaunch_delay_secs.clamp(5, 300))),
            max_attempts: config.auto_relaunch_max_attempts.clamp(1, 10),
        }
    }

    pub fn enabled(&self) -> bool {
        self.on_crash || self.on_close
    }

    /// An exit of unknown kind could be either, so it needs both toggles.
    pub fn covers(&self, kind: ExitKind) -> bool {
        match kind {
            ExitKind::Crashed => self.on_crash,
            ExitKind::Closed => self.on_close,
            ExitKind::Unknown => self.on_crash && self.on_close,
        }
    }
}

/// Proof that nothing has superseded a planned relaunch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    everyone: u64,
    account: u64,
}

/// What a launch needs to carry out a relaunch plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permit {
    pub ticket: Ticket,
    /// How the client left, so only the trigger that scheduled this plan can run it.
    pub kind: ExitKind,
    pub attempt: u32,
}

#[derive(Debug)]
pub struct Plan<T> {
    pub user_id: u64,
    pub request: T,
    pub ticket: Ticket,
    /// How the client left, so only the trigger that scheduled this plan can run it.
    pub kind: ExitKind,
    /// Reserved, not yet used: it counts only once the client really starts.
    pub attempt: u32,
}

impl<T> Plan<T> {
    pub fn permit(&self) -> Permit {
        Permit {
            ticket: self.ticket,
            kind: self.kind,
            attempt: self.attempt,
        }
    }
}

#[derive(Debug)]
pub enum Decision<T> {
    Ignore,
    /// The attempt limit is used up.
    GiveUp,
    Relaunch(Plan<T>),
}

pub struct Relauncher<T> {
    /// Launches by launch token.
    launches: HashMap<i64, (u64, T)>,
    attempts: HashMap<u64, u32>,
    account_tickets: HashMap<u64, u64>,
    everyone: u64,
}

impl<T> Default for Relauncher<T> {
    fn default() -> Self {
        Self {
            launches: HashMap::new(),
            attempts: HashMap::new(),
            account_tickets: HashMap::new(),
            everyone: 0,
        }
    }
}

impl<T> Relauncher<T> {
    fn ticket(&self, user_id: u64) -> Ticket {
        Ticket {
            everyone: self.everyone,
            account: *self.account_tickets.get(&user_id).unwrap_or(&0),
        }
    }

    pub fn is_current(&self, user_id: u64, ticket: Ticket) -> bool {
        self.ticket(user_id) == ticket
    }

    /// Whether this launch is still waiting to be relaunched. Closing clients
    /// on purpose removes it.
    pub fn is_registered(&self, launchtime: i64) -> bool {
        self.launches.contains_key(&launchtime)
    }

    /// A new launch of this account supersedes any relaunch still waiting.
    pub fn supersede(&mut self, user_id: u64) {
        *self.account_tickets.entry(user_id).or_default() += 1;
    }

    pub fn expect(&mut self, launchtime: i64, user_id: u64, request: T) {
        self.supersede(user_id);
        self.launches.insert(launchtime, (user_id, request));
    }

    /// Without multi-instance a new launch closes whatever is running. Called
    /// when that launch really starts, and the new client keeps its own
    /// registration.
    pub fn replace_others(&mut self, keep: i64) {
        self.launches.retain(|launchtime, _| *launchtime == keep);
        self.everyone += 1;
    }

    /// A relaunch's client is about to start, so its attempt now counts. A plan
    /// that something cancelled first never reaches here and costs nothing.
    pub fn started(&mut self, user_id: u64, attempt: u32) {
        self.attempts.insert(user_id, attempt);
    }

    /// RM is closing this client on purpose.
    pub fn forget(&mut self, launchtime: i64) {
        if let Some((user_id, _)) = self.launches.remove(&launchtime) {
            self.supersede(user_id);
            self.attempts.remove(&user_id);
        }
    }

    /// The account is no longer allowed to launch.
    pub fn forget_account(&mut self, user_id: u64) {
        self.launches.retain(|_, (owner, _)| *owner != user_id);
        self.supersede(user_id);
        self.attempts.remove(&user_id);
    }

    /// RM is closing every client on purpose.
    pub fn forget_all(&mut self) {
        self.launches.clear();
        self.everyone += 1;
        self.attempts.clear();
    }

    pub fn exited(
        &mut self,
        launchtime: i64,
        kind: ExitKind,
        uptime: Duration,
        policy: &Policy,
    ) -> Decision<T> {
        let Some((user_id, request)) = self.launches.remove(&launchtime) else {
            return Decision::Ignore;
        };
        if uptime >= STABLE_AFTER || !policy.covers(kind) {
            self.attempts.remove(&user_id);
        }
        if !policy.covers(kind) {
            return Decision::Ignore;
        }
        let used = *self.attempts.get(&user_id).unwrap_or(&0);
        if used >= policy.max_attempts {
            // the next exit can only come from a launch someone made by hand
            self.attempts.remove(&user_id);
            return Decision::GiveUp;
        }
        Decision::Relaunch(Plan {
            user_id,
            request,
            ticket: self.ticket(user_id),
            kind,
            attempt: used + 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(on_crash: bool, on_close: bool) -> Policy {
        Policy {
            on_crash,
            on_close,
            delay: Duration::from_secs(5),
            max_attempts: 2,
        }
    }

    /// A client crashes, and if a relaunch is planned its client starts.
    fn crash(relauncher: &mut Relauncher<()>, launchtime: i64, uptime: u64) -> Decision<()> {
        relauncher.expect(launchtime, 7, ());
        let decision = relauncher.exited(
            launchtime,
            ExitKind::Crashed,
            Duration::from_secs(uptime),
            &policy(true, false),
        );
        if let Decision::Relaunch(plan) = &decision {
            relauncher.started(plan.user_id, plan.attempt);
        }
        decision
    }

    #[test]
    fn a_forgotten_account_is_not_relaunched_and_others_are() {
        let mut relauncher = Relauncher::default();
        relauncher.expect(1, 7, ());
        relauncher.expect(2, 8, ());
        let planned = relauncher.ticket(7);
        relauncher.forget_account(7);
        assert!(!relauncher.is_current(7, planned));
        let exit = |relauncher: &mut Relauncher<()>, launchtime| {
            relauncher.exited(
                launchtime,
                ExitKind::Crashed,
                Duration::from_secs(1),
                &policy(true, false),
            )
        };
        assert!(matches!(exit(&mut relauncher, 1), Decision::Ignore));
        assert!(matches!(exit(&mut relauncher, 2), Decision::Relaunch(_)));
    }

    #[test]
    fn a_plan_keeps_the_kind_of_exit_that_scheduled_it() {
        let mut relauncher = Relauncher::default();
        relauncher.expect(1, 7, ());
        let Decision::Relaunch(plan) = relauncher.exited(
            1,
            ExitKind::Crashed,
            Duration::from_secs(1),
            &policy(true, true),
        ) else {
            panic!("a covered crash is relaunched");
        };
        assert_eq!(plan.kind, ExitKind::Crashed);
        // once crash relaunch is switched off, that plan is no longer covered
        assert!(!policy(false, true).covers(plan.kind));
    }

    #[test]
    fn a_launch_is_registered_until_it_is_forgotten() {
        let mut relauncher = Relauncher::default();
        relauncher.expect(1, 7, ());
        assert!(relauncher.is_registered(1));
        relauncher.forget_all();
        assert!(!relauncher.is_registered(1));
    }

    #[test]
    fn exit_codes_separate_crashes_from_closes() {
        assert_eq!(ExitKind::from_code(Some(0)), ExitKind::Closed);
        assert_eq!(ExitKind::from_code(Some(0xC000_0005)), ExitKind::Crashed);
        assert_eq!(ExitKind::from_code(None), ExitKind::Unknown);
    }

    #[test]
    fn each_toggle_covers_only_its_own_kind_of_exit() {
        assert!(policy(true, false).covers(ExitKind::Crashed));
        assert!(!policy(true, false).covers(ExitKind::Closed));
        assert!(!policy(false, true).covers(ExitKind::Crashed));
        assert!(!policy(true, false).covers(ExitKind::Unknown));
        assert!(policy(true, true).covers(ExitKind::Unknown));
    }

    #[test]
    fn repeated_crashes_stop_at_the_limit_unless_a_client_stayed_up() {
        let mut relauncher = Relauncher::default();
        assert!(
            matches!(crash(&mut relauncher, 1, 3), Decision::Relaunch(ref plan) if plan.attempt == 1)
        );
        assert!(
            matches!(crash(&mut relauncher, 2, 3), Decision::Relaunch(ref plan) if plan.attempt == 2)
        );
        assert!(matches!(crash(&mut relauncher, 3, 3), Decision::GiveUp));
        assert!(
            matches!(crash(&mut relauncher, 4, 3), Decision::Relaunch(ref plan) if plan.attempt == 1)
        );
        assert!(
            matches!(crash(&mut relauncher, 5, 900), Decision::Relaunch(ref plan) if plan.attempt == 1)
        );
    }

    #[test]
    fn a_plan_cancelled_by_a_manual_launch_costs_no_attempt() {
        let mut relauncher = Relauncher::default();
        relauncher.expect(1, 7, ());
        let Decision::Relaunch(plan) = relauncher.exited(
            1,
            ExitKind::Crashed,
            Duration::from_secs(3),
            &policy(true, false),
        ) else {
            panic!("expected a relaunch");
        };
        assert_eq!(plan.attempt, 1);
        // the user launches by hand during the delay, so the plan never runs
        relauncher.expect(2, 7, ());
        assert!(!relauncher.is_current(7, plan.ticket));
        // that client crashing early is still the first attempt and not the limit
        let again = relauncher.exited(
            2,
            ExitKind::Crashed,
            Duration::from_secs(3),
            &Policy {
                max_attempts: 1,
                ..policy(true, false)
            },
        );
        assert!(matches!(again, Decision::Relaunch(ref next) if next.attempt == 1));
    }

    #[test]
    fn replacing_others_keeps_the_new_client_registered() {
        let mut relauncher = Relauncher::default();
        relauncher.expect(1, 7, ());
        relauncher.expect(2, 8, ());
        relauncher.replace_others(2);
        assert!(!relauncher.is_registered(1));
        assert!(relauncher.is_registered(2));
    }

    #[test]
    fn a_client_rm_closed_or_replaced_never_comes_back() {
        for close in [
            (|r: &mut Relauncher<()>| r.forget(1)) as fn(&mut Relauncher<()>),
            |r| r.forget_all(),
            |r| r.replace_others(99),
        ] {
            let mut relauncher = Relauncher::default();
            relauncher.expect(1, 7, ());
            close(&mut relauncher);
            assert!(matches!(
                relauncher.exited(1, ExitKind::Crashed, Duration::ZERO, &policy(true, true)),
                Decision::Ignore
            ));
        }
    }

    #[test]
    fn a_waiting_relaunch_is_cancelled_by_a_newer_launch_or_a_close_all() {
        for supersede in [
            (|r: &mut Relauncher<()>| r.expect(2, 7, ())) as fn(&mut Relauncher<()>),
            |r| r.forget_all(),
        ] {
            let mut relauncher = Relauncher::default();
            let Decision::Relaunch(plan) = crash(&mut relauncher, 1, 3) else {
                panic!("expected a relaunch");
            };
            assert!(relauncher.is_current(7, plan.ticket));
            supersede(&mut relauncher);
            assert!(!relauncher.is_current(7, plan.ticket));
        }
    }

    #[test]
    fn stored_values_outside_the_allowed_range_are_clamped() {
        let config = AppConfig {
            auto_relaunch_delay_secs: 0,
            auto_relaunch_max_attempts: 500,
            ..AppConfig::default()
        };
        let policy = Policy::from_config(&config);
        assert_eq!(policy.delay, Duration::from_secs(5));
        assert_eq!(policy.max_attempts, 10);
        assert!(!policy.enabled());
    }
}
