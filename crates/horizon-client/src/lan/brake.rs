//! The server's brake: what the average tick time says to the work that is not a player's own (the far
//! ring, `lan/far.rs`, and the far terrain's sampling threads, `lod_net`). Fed once a second with the
//! average tick: over [`HOT_MS`] (a server under 20 TPS) the work pulls in at once; it lets out again
//! only after [`CALM_SECONDS`] of ticks under [`CALM_MS`], then one step every [`GROW_EVERY`] seconds. Between
//! the two marks it holds. What a step is (chunks of reach, sampling threads) is the work's own.

/// The average tick above which the work pulls in.
pub const HOT_MS: f64 = 50.0;
/// The average tick below which the work may grow.
pub const CALM_MS: f64 = 45.0;
/// Seconds of short ticks before the work first grows, and then the seconds between its steps out.
pub const CALM_SECONDS: u32 = 30;
pub const GROW_EVERY: u32 = 5;

/// What one second's average tick asks of the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Ticks run long: pull in.
    In,
    /// Between the marks, or not calm for long enough yet: stay.
    Hold,
    /// Calm for a while: one step out.
    Out,
}

/// The policy: remembers the seconds of short ticks in a row.
#[derive(Default)]
pub struct Brake {
    calm: u32,
}

impl Brake {
    /// One second with the average tick `mspt`, in milliseconds.
    pub fn step(&mut self, mspt: f64) -> Pace {
        if mspt > HOT_MS {
            self.calm = 0;
            Pace::In
        } else if mspt < CALM_MS {
            self.calm = self.calm.saturating_add(1);
            if self.calm >= CALM_SECONDS && (self.calm - CALM_SECONDS).is_multiple_of(GROW_EVERY) {
                Pace::Out
            } else {
                Pace::Hold
            }
        } else {
            self.calm = 0;
            Pace::Hold
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulls_in_at_once_and_lets_out_after_a_calm_spell_one_step_at_a_time() {
        let mut b = Brake::default();
        assert_eq!(b.step(50.1), Pace::In);
        // Between the marks it holds, however long.
        for _ in 0..100 {
            assert_eq!(b.step(47.0), Pace::Hold);
        }
        for _ in 0..CALM_SECONDS - 1 {
            assert_eq!(b.step(5.0), Pace::Hold);
        }
        assert_eq!(b.step(5.0), Pace::Out);
        for _ in 0..GROW_EVERY - 1 {
            assert_eq!(b.step(5.0), Pace::Hold);
        }
        assert_eq!(b.step(5.0), Pace::Out);
        // One long second starts the wait again.
        assert_eq!(b.step(55.0), Pace::In);
        for _ in 0..CALM_SECONDS - 1 {
            assert_eq!(b.step(5.0), Pace::Hold);
        }
        assert_eq!(b.step(5.0), Pace::Out);
    }
}
