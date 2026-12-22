//! How many sampling threads may take a tile now: the server's brake (`lan::brake`) applied to the
//! threads. Every sampling thread exists from the start; this says how many of them work. While the
//! ticks run long (the average over `HOT_MS`, a server under 20 TPS) the number is halved each
//! second down to one, so players still get their terrain slowly; past twice that (under 10 TPS)
//! it falls to none until the ticks recover. After `CALM_SECONDS` of calm ticks it grows by one
//! every `GROW_EVERY` seconds back to every thread.
use crate::lan::brake::{Brake, HOT_MS, Pace};

pub struct Throttle {
    brake: Brake,
    /// Every thread there is.
    threads: usize,
    allowed: usize,
}

impl Throttle {
    pub fn new(threads: usize) -> Self {
        Self {
            brake: Brake::default(),
            threads,
            allowed: threads,
        }
    }

    /// One second with the average tick `mspt` (milliseconds): the number of threads allowed after it.
    pub fn step(&mut self, mspt: f64) -> usize {
        self.allowed = match self.brake.step(mspt) {
            // Way over: stop. A thread at 100 ms ticks takes memory bandwidth from a tick that is
            // already twice its budget, and the next calm spell starts the threads again.
            Pace::In if mspt > 2.0 * HOT_MS => 0,
            // Over: half, but one stays (and none stays none).
            Pace::In => (self.allowed / 2).max(1).min(self.allowed),
            Pace::Out => (self.allowed + 1).min(self.threads),
            Pace::Hold => self.allowed,
        };
        self.allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::brake::{CALM_SECONDS, GROW_EVERY};

    #[test]
    fn hot_ticks_halve_the_threads_calm_ones_return_them_one_by_one() {
        let mut t = Throttle::new(10);
        // 60 ms: over budget, under twice it: 10 -> 5 -> 2 -> 1 and one stays.
        assert_eq!(t.step(60.0), 5);
        assert_eq!(t.step(60.0), 2);
        assert_eq!(t.step(60.0), 1);
        assert_eq!(t.step(60.0), 1);
        // Between the marks nothing comes back.
        for _ in 0..100 {
            assert_eq!(t.step(47.0), 1);
        }
        for _ in 0..CALM_SECONDS - 1 {
            assert_eq!(t.step(10.0), 1);
        }
        assert_eq!(t.step(10.0), 2);
        for _ in 0..GROW_EVERY - 1 {
            assert_eq!(t.step(10.0), 2);
        }
        assert_eq!(t.step(10.0), 3);
        // Way over (under 10 TPS): none; it stays none while hot, and the next calm spell starts again.
        assert_eq!(t.step(130.0), 0);
        assert_eq!(t.step(70.0), 0);
        for _ in 0..CALM_SECONDS - 1 {
            assert_eq!(t.step(10.0), 0);
        }
        assert_eq!(t.step(10.0), 1);
        // Never more than there are threads.
        for _ in 0..CALM_SECONDS + 20 * GROW_EVERY {
            t.step(10.0);
        }
        assert_eq!(t.step(10.0), 10);
    }
}
