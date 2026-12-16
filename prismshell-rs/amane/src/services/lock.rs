use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use super::pam::{self, Session};
use crate::changes;
use crate::{PamConfig, PamError, PamResult, Service};

// set by Lock::start, taken by the event loop when it wakes
static REQUESTED: AtomicBool = AtomicBool::new(false);

// prismshell (patch 46): how long the lock screens stay up after a good password, so the shell can play a way out
static EXIT_MS: AtomicU32 = AtomicU32::new(0);
// prismshell (patch 46): the shell holds the lock up after a good password until its own cover is ready
static HOLD: AtomicBool = AtomicBool::new(false);

// the pam service file in /etc/pam.d that checks the password
const PAM_SERVICE: &str = "login";

// what the lock screen shows while App::lock holds the session
#[derive(Default)]
pub struct Lock {
    checking: bool,

    // the last authentication attempt was rejected or failed
    failed: bool,

    // the backend ends the lock once this is set, only pam sets it
    unlocked: bool,
    attempt: Option<Arc<Session>>,

    // prismshell (patch 46): when the password was accepted
    unlocked_at: Option<Instant>,
}

// changes through authentication attempts rather than polling
impl Service for Lock {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

impl Lock {
    // an authentication attempt is in progress
    pub fn checking(&self) -> bool {
        self.checking
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    // prismshell: public, so the shell knows the session was unlocked
    pub fn unlocked(&self) -> bool {
        self.unlocked
    }

    // prismshell (patch 46): the lock screens stay this long after a good password (the shell's way-out animation); 0 ends at once
    pub fn set_exit_ms(ms: u32) {
        EXIT_MS.store(ms, Ordering::Relaxed);
    }

    // prismshell (patch 46): hold the lock screens up after a good password (true) until the shell lets go (false)
    pub fn set_hold(hold: bool) {
        HOLD.store(hold, Ordering::Relaxed);
        changes::mark_all();
    }

    pub(crate) fn held() -> bool {
        HOLD.load(Ordering::Relaxed)
    }

    pub(crate) fn exit_ms() -> u32 {
        EXIT_MS.load(Ordering::Relaxed)
    }

    // prismshell (patch 46): milliseconds since the password was accepted, while the lock screens are still up
    pub fn leaving_ms(&self) -> Option<f32> {
        self.unlocked_at.map(|t| t.elapsed().as_secs_f32() * 1000.0)
    }

    // prismshell (patch 46): redraw every window from any thread (the shell's own state changed under the lock)
    pub fn refresh() {
        changes::mark_all();
    }

    /*
     * locks the session with the view given to App::lock, from a button,
     * an ipc call or a thread; does nothing while already locked
     */
    pub fn start() {
        REQUESTED.store(true, Ordering::Relaxed);

        changes::mark_all();
    }

    pub(crate) fn take_request() -> bool {
        REQUESTED.swap(false, Ordering::Relaxed)
    }

    // a new lock starts clean, not with the last one's unlocked or failed state
    pub(crate) fn reset() {
        let attempt = {
            let mut lock = Self::write();
            let attempt = lock.attempt.take();
            if let Some(attempt) = &attempt {
                attempt.abort();
            }
            *lock = Self::default();
            attempt
        };
        if let Some(attempt) = attempt {
            pam::abort_session(&attempt);
        }
    }

    /*
     * pam can take seconds to answer, so it runs on its own thread
     * and the screen unlocks only if it accepts the password
     */
    pub fn unlock(password: &str) {
        let _ = Self::begin(PamConfig::new(PAM_SERVICE), Some(String::from(password)));
    }

    // prismshell: like unlock, with the shell's own pam policy (no faillock)
    pub fn unlock_with(config: PamConfig, password: &str) -> Result<(), PamError> {
        Self::begin(config, Some(String::from(password)))
    }

    /// Starts interactive unlocking for the current user. Use `Pam` to read and answer prompts.
    pub fn authenticate(config: PamConfig) -> Result<(), PamError> {
        Self::begin(config, None)
    }

    /// Cancels this lock's authentication attempt and keeps the session locked.
    pub fn abort() {
        let attempt = {
            let mut lock = Self::write();
            let attempt = lock.attempt.take();
            if let Some(attempt) = &attempt {
                attempt.abort();
            }
            lock.checking = false;
            lock.failed = false;
            lock.unlocked = false;
            attempt
        };
        if let Some(attempt) = attempt {
            pam::abort_session(&attempt);
        }
    }

    fn begin(config: PamConfig, password: Option<String>) -> Result<(), PamError> {
        let config = config.for_lock()?;
        let attempt = Arc::new(Session::default());
        {
            let mut lock = Self::write();
            if lock.checking {
                lock.quiet();
                return Err(PamError::Busy);
            }
            lock.checking = true;
            lock.failed = false;
            lock.unlocked = false;
            lock.attempt = Some(attempt.clone());
        }
        // Views can read both services in either order, so their write guards must never overlap.
        let result = pam::start(config, password, attempt.clone(), Some(Self::finished));
        if result.is_err() {
            let mut lock = Self::write();
            if attempt.is_current(&lock.attempt) {
                lock.attempt = None;
                lock.checking = false;
                lock.failed = true;
            } else {
                lock.quiet();
            }
        }
        result
    }

    fn finished(attempt: &Arc<Session>, result: &PamResult) {
        let mut lock = Self::write();
        if !attempt.is_current(&lock.attempt) {
            lock.quiet();
            return;
        }
        lock.attempt = None;
        lock.checking = false;
        lock.failed = matches!(result, PamResult::Rejected(_) | PamResult::Error(_));
        lock.unlocked = !attempt.aborted() && *result == PamResult::Success;
        if lock.unlocked {
            lock.unlocked_at = Some(Instant::now());
        }
    }
}
