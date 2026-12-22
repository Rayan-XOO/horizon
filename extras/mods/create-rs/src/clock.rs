//! Moments on the game's own clock. A sandboxed (wasm) mod has none: `std::time`'s `Instant::now` and `SystemTime::now` panic there,
//! and a panic in a hook stops the mod for good.

use std::ops::Add;
use std::time::Duration;

use crate::compat::Host;

/// `std::time::Instant` on the game's clock (`Util.getMillis`): only the difference of two of them means anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instant(Duration);

impl Instant {
    pub fn now(host: &dyn Host) -> Self {
        Self(Duration::from_millis(host.millis()))
    }

    /// The game's start, for tests.
    #[cfg(test)]
    pub const fn start() -> Self {
        Self(Duration::ZERO)
    }

    pub fn duration_since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

impl Add<Duration> for Instant {
    type Output = Self;

    fn add(self, by: Duration) -> Self {
        Self(self.0 + by)
    }
}
