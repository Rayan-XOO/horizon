//! A Train Station's flag in a Ponder scene (`world.animateTrainStation(pos, present)`, Create 6.0.10,
//! `CreateSceneBuilder.WorldInstructions.animateTrainStation`). No game types.
//!
//! The instruction is `modifyBlockEntityNBT(.., c -> c.putBoolean("ForceFlag", present))`, and `StationBlockEntity.read` makes
//! `ForceFlag` the virtual station's `trainPresent`. The flag then chases `trainPresent || isAssembling()` as it does in the world
//! (`StationBlockEntity.tick`, [`Flag::follow`]), but a scene can be scrubbed to any tick, so the flag is worked out again from
//! what the scene did to the station: [`wanted_log`] lists when what the flag wants changed (the forced flag, and the block's
//! `assembling` state, which a scene cycles), and [`flag_at`] replays that to a tick.

use super::trains::track_overlay::{Flag, flag_wanted};

/// What a scene changed about a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The block's `assembling` state became this.
    Assembling(bool),
    /// `ForceFlag` was put: `trainPresent`.
    Forced(bool),
}

/// When what the flag wants changed: `(tick, wanted)` in order, `wanted` being `trainPresent || assembling`. `assembling` is
/// the state the structure file gave the station; `changes` are the scene's own, in tick order. Only changes of the answer
/// are kept, and a flag that is wanted from the start is wanted from tick 0.
pub fn wanted_log(assembling: bool, changes: &[(i64, Change)]) -> Vec<(i64, bool)> {
    let (mut assembling, mut present) = (assembling, false);
    let mut log = Vec::new();
    let mut last = flag_wanted(present, assembling);
    if last {
        log.push((0, true));
    }
    for &(at, change) in changes {
        match change {
            Change::Assembling(now) => assembling = now,
            Change::Forced(now) => present = now,
        }
        let wanted = flag_wanted(present, assembling);
        if wanted != last {
            log.push((at, wanted));
            last = wanted;
        }
    }
    log
}

/// The station's flag at `tick`: from lowered, it follows each change of what it wants at the tick that change happened
/// (`StationBlockEntity.tick` asks every tick; a scene's changes are far enough apart for the chase to have settled).
pub fn flag_at(log: &[(i64, bool)], tick: f64) -> Flag {
    log.iter()
        .take_while(|(at, _)| *at as f64 <= tick)
        .fold(Flag::lowered(), |flag, &(at, wanted)| flag.follow(wanted, at as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_nobody_touched_keeps_its_flag_down() {
        let log = wanted_log(false, &[]);
        assert!(log.is_empty());
        assert_eq!(flag_at(&log, 500.0).value_at(500.0), 0.0);
    }

    #[test]
    fn an_assembling_station_has_its_flag_up_from_the_start() {
        let log = wanted_log(true, &[]);
        assert_eq!(log, vec![(0, true)]);
        assert!(flag_at(&log, 100.0).settled_at(100.0));
        assert_eq!(flag_at(&log, 100.0).value_at(100.0), 1.0);
    }

    #[test]
    fn a_train_arriving_raises_the_flag_over_ten_ticks_and_leaving_lowers_it() {
        let log = wanted_log(false, &[(40, Change::Forced(true)), (120, Change::Forced(false))]);
        assert_eq!(log, vec![(40, true), (120, false)]);
        assert_eq!(flag_at(&log, 39.0).value_at(39.0), 0.0);
        let rising = flag_at(&log, 45.0).value_at(45.0);
        assert!(rising > 0.3 && rising < 0.7, "{rising}");
        assert_eq!(flag_at(&log, 100.0).value_at(100.0), 1.0);
        let falling = flag_at(&log, 125.0).value_at(125.0);
        assert!(falling > 0.3 && falling < 0.7, "{falling}");
        assert_eq!(flag_at(&log, 200.0).value_at(200.0), 0.0);
    }

    #[test]
    fn assembling_keeps_the_flag_up_when_the_train_leaves() {
        let changes = [(10, Change::Assembling(true)), (50, Change::Forced(true)), (90, Change::Forced(false)), (150, Change::Assembling(false))];
        let log = wanted_log(false, &changes);
        // The train's coming and going changes nothing while the station assembles.
        assert_eq!(log, vec![(10, true), (150, false)]);
        assert_eq!(flag_at(&log, 120.0).value_at(120.0), 1.0);
        assert_eq!(flag_at(&log, 300.0).value_at(300.0), 0.0);
    }

    #[test]
    fn scrubbing_back_gives_the_earlier_flag() {
        let log = wanted_log(false, &[(40, Change::Forced(true))]);
        assert_eq!(flag_at(&log, 20.0).value_at(20.0), 0.0);
        assert_eq!(flag_at(&log, 80.0).value_at(80.0), 1.0);
        assert_eq!(flag_at(&log, 20.0).value_at(20.0), 0.0);
    }
}
