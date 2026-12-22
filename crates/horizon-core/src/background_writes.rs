//! The cache files a start writes on threads of their own, so a run whose only job is to
//! make them (`--warm-cache`) can wait for them before it exits. An ordinary start never
//! waits: it ends when the player quits and an unfinished write leaves the previous file.

use std::{
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};

static PENDING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// One write in flight: held by the writing thread until it is done (or has failed).
pub struct Pending(());

/// Count a write as in flight. Call before spawning its thread and move the result into it.
pub fn begin() -> Pending {
    *PENDING.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    Pending(())
}

impl Drop for Pending {
    fn drop(&mut self) {
        let mut pending = PENDING.0.lock().unwrap_or_else(|e| e.into_inner());
        *pending -= 1;
        PENDING.1.notify_all();
    }
}

/// Wait until no write is in flight, at most `limit`. `false` when some still were.
pub fn wait_idle(limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    let mut pending = PENDING.0.lock().unwrap_or_else(|e| e.into_inner());
    while *pending > 0 {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            return false;
        };
        pending = PENDING
            .1
            .wait_timeout(pending, left)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_a_write_to_finish() {
        let write = begin();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(write);
        });
        assert!(wait_idle(Duration::from_secs(10)));
        thread.join().unwrap();
    }

    #[test]
    fn gives_up_at_the_limit() {
        let write = begin();
        assert!(!wait_idle(Duration::from_millis(10)));
        drop(write);
        assert!(wait_idle(Duration::from_secs(10)));
    }
}
