//! Logs when part of RM stops responding, so a freeze leaves evidence behind.

use crate::state::AppState;
use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex, TryLockError,
    },
    time::{Duration, Instant},
};
use tauri::Manager;

const CHECK_EVERY: Duration = Duration::from_secs(1);
const STALL_AFTER: Duration = Duration::from_secs(5);

/// Dropping this stops the watchdog thread.
pub struct Watchdog {
    _stop: Sender<()>,
}

#[derive(Debug, PartialEq)]
enum Change {
    Stalled(Duration),
    Recovered(Duration),
}

#[derive(Default)]
struct Stall {
    since: Option<Instant>,
    reported: bool,
}

impl Stall {
    fn observe(&mut self, responding: bool, now: Instant) -> Option<Change> {
        if responding {
            let since = self.since.take()?;
            return std::mem::take(&mut self.reported)
                .then(|| Change::Recovered(now.duration_since(since)));
        }
        let stalled_for = now.duration_since(*self.since.get_or_insert(now));
        if self.reported || stalled_for < STALL_AFTER {
            return None;
        }
        self.reported = true;
        Some(Change::Stalled(stalled_for))
    }
}

/// Keeps one probe outstanding, so a stalled target does not collect more.
#[derive(Default)]
struct Probe {
    pending: Option<Receiver<()>>,
}

impl Probe {
    fn check(&mut self, send: impl FnOnce(Sender<()>)) -> bool {
        let answered = self
            .pending
            .as_ref()
            .is_none_or(|pending| pending.try_recv().is_ok());
        if answered {
            let (reply, pending) = mpsc::channel();
            send(reply);
            self.pending = Some(pending);
        }
        answered
    }
}

fn is_free<T>(lock: &Mutex<T>) -> bool {
    !matches!(lock.try_lock(), Err(TryLockError::WouldBlock))
}

/// Watches from a plain thread, which keeps running when the async runtime,
/// the window thread or a state lock is stuck.
pub fn start(app: &tauri::AppHandle) -> std::io::Result<Watchdog> {
    let app = app.clone();
    let (stop, stopped) = mpsc::channel();
    std::thread::Builder::new()
        .name("rm-watchdog".into())
        .spawn(move || {
            let state = app.state::<AppState>().inner().clone();
            let mut runtime_probe = Probe::default();
            let mut window_probe = Probe::default();
            let mut stalls = [
                ("async runtime", Stall::default()),
                ("window thread", Stall::default()),
                ("account state lock", Stall::default()),
                ("instance lock", Stall::default()),
            ];
            while stopped.recv_timeout(CHECK_EVERY) == Err(RecvTimeoutError::Timeout) {
                let responding = [
                    runtime_probe.check(|reply| {
                        tauri::async_runtime::spawn(async move {
                            let _ = reply.send(());
                        });
                    }),
                    window_probe.check(|reply| {
                        // a refused probe drops the sender and so counts as unanswered
                        let _ = app.run_on_main_thread(move || {
                            let _ = reply.send(());
                        });
                    }),
                    is_free(&state.runtime),
                    is_free(&state.instances),
                ];
                let now = Instant::now();
                for ((part, stall), responding) in stalls.iter_mut().zip(responding) {
                    match stall.observe(responding, now) {
                        Some(Change::Stalled(duration)) => tracing::warn!(
                            event = "app_stalled",
                            part = *part,
                            seconds = duration.as_secs(),
                            "Part of RM stopped responding"
                        ),
                        Some(Change::Recovered(duration)) => tracing::warn!(
                            event = "app_stall_recovered",
                            part = *part,
                            seconds = duration.as_secs(),
                            "Part of RM is responding again"
                        ),
                        None => {}
                    }
                }
            }
        })?;
    Ok(Watchdog { _stop: stop })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_is_reported_once_and_then_its_recovery() {
        let start = Instant::now();
        let mut stall = Stall::default();
        assert_eq!(stall.observe(false, start), None);
        assert_eq!(
            stall.observe(false, start + STALL_AFTER),
            Some(Change::Stalled(STALL_AFTER))
        );
        assert_eq!(stall.observe(false, start + STALL_AFTER * 2), None);
        assert_eq!(
            stall.observe(true, start + STALL_AFTER * 3),
            Some(Change::Recovered(STALL_AFTER * 3))
        );
    }

    #[test]
    fn a_short_pause_is_not_reported() {
        let start = Instant::now();
        let mut stall = Stall::default();
        assert_eq!(stall.observe(false, start), None);
        assert_eq!(stall.observe(true, start + CHECK_EVERY), None);
        assert_eq!(stall.observe(false, start + STALL_AFTER), None);
    }

    #[test]
    fn an_unanswered_probe_is_not_sent_again() {
        let mut probe = Probe::default();
        let mut held = None;
        assert!(probe.check(|reply| held = Some(reply)));
        assert!(!probe.check(|_| panic!("probe sent twice")));
        held.expect("probe sent").send(()).expect("probe pending");
        assert!(probe.check(|_| {}));
    }
}
