//! `TrackPaver` for the one block Create's off hand makes special on a track: a Metal Girder (`TrackPlacement.paveTracks`,
//! `TrackBlockItem.useOn`: `hasGirder = METAL_GIRDER.isIn(offhandItem)`). With a girder in the off hand the curve is built with its
//! girders (`BezierConnection.hasGirder`, drawn by `GirderAngles`), the girders the curve needs are paid for from the stacks
//! of the item (`paveCurve`: `((segments + 1) / 2) * 2` for a wall-like block, no block placed), and each straight run gets girder
//! blocks on both sides of its rails (`paveStraight`). Other pavement blocks (stone, slabs, walls) are not ported.
//!
//! No game types: the glue asks which spots are free and places the blocks.

use super::vec::{Vec3, add, cross, scale};
use crate::{Axis, Pos};

/// One straight run to pave: `TrackPaver.paveStraight(level, startPos, direction, extent, ..)`.
#[derive(Clone, Copy, Debug)]
pub struct Straight {
    /// The block below the run's first track block (`pavePos.below()`).
    pub start: Pos,
    pub direction: Vec3,
    pub extent: i32,
}

/// A girder to place: where, and the beam's axis when the run is along X or Z (a diagonal run gets the plain default girder).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub pos: Pos,
    pub beam: Option<Axis>,
}

/// What a paving takes and does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pavement {
    /// The girder blocks to place beside the straight runs.
    pub spots: Vec<Spot>,
    /// `info.requiredPavement`: the girders to pay (the blocks beside the runs, and the curve's own).
    pub required: usize,
}

/// `BlockPos.containing(vec)`.
fn containing(v: Vec3) -> Pos {
    [v[0].floor() as i32, v[1].floor() as i32, v[2].floor() as i32]
}

/// `if (Vec3.atLowerCornerOf(d.getNormal()).equals(direction))` over the horizontal directions: the axis of a run that points
/// along exactly one of them.
pub fn beam_axis(direction: Vec3) -> Option<Axis> {
    let [x, y, z] = direction;
    if y != 0.0 {
        return None;
    }
    if x.abs() == 1.0 && z == 0.0 {
        Some(Axis::X)
    } else if z.abs() == 1.0 && x == 0.0 {
        Some(Axis::Z)
    } else {
        None
    }
}

/// The blocks `paveStraight` puts a wall-like block (a girder) on: both sides of the run, at each step.
pub fn straight_spots(run: &Straight) -> Vec<Pos> {
    let start = [f64::from(run.start[0]) + 0.5, f64::from(run.start[1]) + 0.5, f64::from(run.start[2]) + 0.5];
    // `direction.cross(new Vec3(0, 1, 0))`, not normalised.
    let main_normal = cross(run.direction, [0.0, 1.0, 0.0]);
    let mut out: Vec<Pos> = Vec::new();
    for i in 0..run.extent.max(0) {
        let main = add(start, scale(run.direction, f64::from(i)));
        for side in [1.0, -1.0] {
            let pos = containing(add(main, scale(main_normal, side)));
            if !out.contains(&pos) {
                out.push(pos);
            }
        }
    }
    out
}

/// `paveCurve` for a wall-like block that is a girder: nothing is placed, the cost is the curve's own girders.
pub fn curve_cost(segment_count: usize) -> usize {
    segment_count.div_ceil(2) * 2
}

/// `paveTracks` for a girder: the runs (end 1's then end 2's, each `extent` long, plus one when a curve joins them) and the curve
/// (`curve_segments`). `free` is `placeBlockIfFree`'s test (not a girder already and replaceable). A spot a run reached is
/// visited once, free or not, as the shared `visited` set does.
pub fn pave(runs: &[Straight], curve_segments: Option<usize>, free: impl Fn(Pos) -> bool) -> Pavement {
    let mut visited: Vec<Pos> = Vec::new();
    let mut out = Pavement::default();
    for run in runs {
        let beam = beam_axis(run.direction);
        for pos in straight_spots(run) {
            if visited.contains(&pos) {
                continue;
            }
            visited.push(pos);
            if free(pos) {
                out.spots.push(Spot { pos, beam });
                out.required += 1;
            }
        }
    }
    if let Some(segments) = curve_segments {
        out.required += curve_cost(segments);
    }
    out
}

/// What `TrackPlacement.tryConnect` takes of the off-hand item's stacks: first from the inventory's slots, then (`j == size + 1`)
/// the off hand: how many come out of the off hand, given `required`, the girders in the inventory and the girders in the off hand.
/// `None` when there are too few (`not_enough_pavement`).
pub fn off_hand_share(required: usize, in_inventory: usize, in_off_hand: usize) -> Option<usize> {
    if in_inventory + in_off_hand < required {
        return None;
    }
    Some(required.saturating_sub(in_inventory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_costs_two_girders_for_every_track_it_costs() {
        // `getGirderItemCost`: `getTrackItemCost() * 2`, `(segments + 1) / 2` tracks.
        assert_eq!(curve_cost(10), 10);
        assert_eq!(curve_cost(11), 12);
        assert_eq!(curve_cost(1), 2);
        assert_eq!(curve_cost(0), 0);
    }

    #[test]
    fn a_run_along_x_has_girders_at_both_sides() {
        let run = Straight { start: [10, 63, 10], direction: [1.0, 0.0, 0.0], extent: 3 };
        let spots = straight_spots(&run);
        // cross((1,0,0), up) = (0,0,1): one block either side of each of the three.
        assert_eq!(spots.len(), 6);
        for x in 10..13 {
            assert!(spots.contains(&[x, 63, 9]) && spots.contains(&[x, 63, 11]), "{spots:?}");
        }
        assert_eq!(beam_axis(run.direction), Some(Axis::X));
        assert_eq!(beam_axis([0.0, 0.0, -1.0]), Some(Axis::Z));
        assert_eq!(beam_axis([1.0, 0.0, 1.0]), None);
    }

    #[test]
    fn the_two_ends_share_what_they_have_visited_and_a_taken_spot_costs_nothing() {
        // Two runs side by side touch the same blocks between them.
        let a = Straight { start: [0, 5, 0], direction: [1.0, 0.0, 0.0], extent: 2 };
        let b = Straight { start: [0, 5, 2], direction: [1.0, 0.0, 0.0], extent: 2 };
        let all = pave(&[a, b], None, |_| true);
        // a: z -1 and 1; b: z 1 and 3: z = 1 only once (2 x 2 + 2 x 2 - 2).
        assert_eq!(all.spots.len(), 6);
        assert_eq!(all.required, 6);
        // A block already there costs nothing and places nothing.
        let some = pave(&[a], None, |p| p != [0, 5, 1]);
        assert_eq!(some.required, 3);
        // The curve adds its own.
        assert_eq!(pave(&[a], Some(7), |_| true).required, 4 + 8);
    }

    #[test]
    fn what_the_inventory_lacks_comes_from_the_off_hand() {
        assert_eq!(off_hand_share(10, 4, 20), Some(6));
        assert_eq!(off_hand_share(10, 40, 20), Some(0));
        assert_eq!(off_hand_share(10, 4, 5), None);
    }
}
