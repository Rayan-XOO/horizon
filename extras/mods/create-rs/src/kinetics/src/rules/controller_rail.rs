//! The Controller Rail's rules (`ControllerRailBlock`): a powered rail whose signal strength sets the
//! speed (`power / 15` of the cart's rail speed) and whose `backwards` flag sets the direction. Plain
//! values, no game types; the glue is `machines/controller_rail.rs`.
//!
//! Known differences from Create (also in the README):
//! - `onMinecartPass` is polled: the rail's block entity looks for carts in its cell each tick.
//! - The block copies `minecraft:powered_rail` as its template, so vanilla's `powered` flag and boost
//!   also run on it (Create's rail copies only the properties).
//! - Create's furnace cart push (`xPush`, `zPush`) is not set; a furnace cart on a controller rail
//!   is driven by its velocity alone.

use crate::{Dir, Pos};

/// `ControllerRailBlock.getAnalogOutputSignal`: a comparator reads the rail's own power (0 to 15). `has` asks
/// whether the state has the property `power` at that value; the first value it has is the power. None for a
/// state that isn't a Controller Rail (`is_rail`: it has `backwards`).
pub fn analog_output(is_rail: bool, has: &dyn Fn(i32) -> bool) -> Option<i32> {
    if !is_rail {
        return None;
    }
    (0..=15).find(|p| has(*p))
}

pub const ID: &str = "create:controller_rail";

/// `BlockStateProperties.RAIL_SHAPE_STRAIGHT`: the shapes a Controller Rail has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    NorthSouth,
    EastWest,
    AscendingEast,
    AscendingWest,
    AscendingNorth,
    AscendingSouth,
}

impl Shape {
    pub const ALL: [Shape; 6] = [
        Shape::NorthSouth,
        Shape::EastWest,
        Shape::AscendingEast,
        Shape::AscendingWest,
        Shape::AscendingNorth,
        Shape::AscendingSouth,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Shape::NorthSouth => "north_south",
            Shape::EastWest => "east_west",
            Shape::AscendingEast => "ascending_east",
            Shape::AscendingWest => "ascending_west",
            Shape::AscendingNorth => "ascending_north",
            Shape::AscendingSouth => "ascending_south",
        }
    }

    pub fn from_name(name: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| s.name() == name)
    }

    pub const fn is_ascending(self) -> bool {
        !matches!(self, Shape::NorthSouth | Shape::EastWest)
    }
}

/// `getPointingTowards`: the way the shape points before `backwards` is applied.
pub const fn pointing_towards(shape: Shape) -> Dir {
    match shape {
        Shape::AscendingWest | Shape::EastWest => Dir::West,
        Shape::AscendingEast => Dir::East,
        Shape::AscendingSouth => Dir::South,
        Shape::NorthSouth | Shape::AscendingNorth => Dir::North,
    }
}

/// `isReversedSlope`.
pub const fn is_reversed_slope(shape: Shape) -> bool {
    matches!(shape, Shape::AscendingSouth | Shape::AscendingEast)
}

/// `isStateBackwards`.
pub const fn is_backwards(shape: Shape, backwards: bool) -> bool {
    backwards ^ is_reversed_slope(shape)
}

/// `getAccelerationVector`: the horizontal direction the rail pushes carts.
pub fn acceleration_direction(shape: Shape, backwards: bool) -> Dir {
    let pointing = pointing_towards(shape);
    if is_backwards(shape, backwards) { pointing.opposite() } else { pointing }
}

pub fn acceleration_vector(shape: Shape, backwards: bool) -> Pos {
    acceleration_direction(shape, backwards).normal()
}

/// `getStateForPlacement`: `backwards` when the player faces a positive direction (south or east).
pub fn backwards_for_placement(player_facing: Dir) -> bool {
    matches!(player_facing, Dir::South | Dir::East)
}

/// `AbstractMinecart.getMaxSpeedWithRail` of a vanilla cart on land, blocks a tick.
pub const MAX_CART_SPEED: f64 = 0.4;

/// `onMinecartPass`: the speed the rail asks of a cart at `power`.
pub fn target_speed(max_speed: f64, power: i32) -> f64 {
    max_speed * f64::from(power.clamp(0, 15)) / 15.0
}

/// What `onMinecartPass` does to a cart's velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pass {
    /// `setDeltaMovement(accelerationVec.scale(targetSpeed))`.
    Accelerate([f64; 3]),
    /// `decelerateCart`: the cart eases to the rail's middle.
    Decelerate,
}

/// `onMinecartPass`: with the cart's `motion`, the rail's acceleration vector and the target speed.
pub fn on_pass(motion: [f64; 3], acceleration: Pos, target: f64) -> Pass {
    let a = [f64::from(acceleration[0]), f64::from(acceleration[1]), f64::from(acceleration[2])];
    let dot = motion[0] * a[0] + motion[1] * a[1] + motion[2] * a[2];
    let length_sq = motion[0] * motion[0] + motion[1] * motion[1] + motion[2] * motion[2];
    if (dot >= 0.0 || length_sq < 0.0001) && target > 0.0 {
        Pass::Accelerate([a[0] * target, a[1] * target, a[2] * target])
    } else {
        Pass::Decelerate
    }
}

/// `decelerateCart`: the new motion, `diff` being the rail's centre minus the cart's position.
pub fn decelerate(diff: [f64; 3]) -> [f64; 3] {
    [diff[0] / 16.0, 0.0, diff[2] / 16.0]
}

/// What the power search reads of the level.
pub trait World {
    /// `getBestNeighborSignal`.
    fn signal(&self, pos: Pos) -> i32;
    /// The shape and `backwards` of a Controller Rail at `pos`, none for another block.
    fn rail(&self, pos: Pos) -> Option<(Shape, bool)>;
}

/// `findNextRail`: the rail that continues the line from `from`, here, one below or one above the
/// cell ahead (behind when `reversed`), pointing the same way.
pub fn find_next_rail(world: &dyn World, from: Pos, reversed: bool) -> Option<Pos> {
    let (shape, backwards) = world.rail(from)?;
    let vector = acceleration_vector(shape, backwards);
    let base = if reversed {
        [from[0] - vector[0], from[1] - vector[1], from[2] - vector[2]]
    } else {
        [from[0] + vector[0], from[1] + vector[1], from[2] + vector[2]]
    };
    // `Iterate.hereBelowAndAbove`.
    for dy in [0, -1, 1] {
        let test = [base[0], base[1] + dy, base[2]];
        if test[1] > from[1] && !shape.is_ascending() {
            continue;
        }
        if let Some((s, b)) = world.rail(test) {
            if acceleration_vector(s, b) == vector {
                return Some(test);
            }
        }
    }
    None
}

/// `calculatePower`: the signal a rail without one of its own gets from the nearest powered rail ahead
/// and behind in its line (up to 15 away, used within 8), blended by distance.
pub fn calculate_power(world: &dyn World, pos: Pos) -> i32 {
    let own = world.signal(pos);
    if own != 0 {
        return own;
    }
    let search = |reversed: bool| -> (i32, i32) {
        let (mut distance, mut power, mut last) = (0, 0, pos);
        for _ in 0..15 {
            let Some(next) = find_next_rail(world, last, reversed) else { break };
            distance += 1;
            last = next;
            power = world.signal(next);
            if power != 0 {
                break;
            }
        }
        (distance, power)
    };
    let (forward_distance, forward_power) = search(false);
    let (backwards_distance, backwards_power) = search(true);
    if forward_distance > 8 && backwards_distance > 8 {
        return 0;
    }
    if backwards_power == 0 && forward_distance <= 8 {
        return forward_power;
    }
    if forward_power == 0 && backwards_distance <= 8 {
        return backwards_power;
    }
    if backwards_power != 0 && forward_power != 0 {
        let sum = f64::from(backwards_power * forward_distance + forward_power * backwards_distance);
        return (sum / f64::from(forward_distance + backwards_distance)).ceil() as i32;
    }
    0
}

/// A rotation as `Rotation` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    Clockwise90,
    Clockwise180,
    CounterClockwise90,
}

/// `Blocks.POWERED_RAIL.rotate` of a straight shape.
fn rotated_shape(shape: Shape, rotation: Rotation) -> Shape {
    use Shape::*;
    match rotation {
        Rotation::Clockwise180 => match shape {
            AscendingEast => AscendingWest,
            AscendingWest => AscendingEast,
            AscendingNorth => AscendingSouth,
            AscendingSouth => AscendingNorth,
            other => other,
        },
        Rotation::Clockwise90 => match shape {
            NorthSouth => EastWest,
            EastWest => NorthSouth,
            AscendingEast => AscendingSouth,
            AscendingSouth => AscendingWest,
            AscendingWest => AscendingNorth,
            AscendingNorth => AscendingEast,
        },
        Rotation::CounterClockwise90 => match shape {
            NorthSouth => EastWest,
            EastWest => NorthSouth,
            AscendingEast => AscendingNorth,
            AscendingNorth => AscendingWest,
            AscendingWest => AscendingSouth,
            AscendingSouth => AscendingEast,
        },
    }
}

/// `ControllerRailBlock.rotate`: the shape turns, and `backwards` flips when the direction would
/// otherwise reverse.
pub fn rotate(shape: Shape, backwards: bool, rotation: Rotation) -> (Shape, bool) {
    let turned = rotated_shape(shape, rotation);
    let flip = rotation == Rotation::Clockwise180
        || (pointing_towards(turned).axis() == crate::Axis::Z) == (rotation == Rotation::CounterClockwise90);
    (turned, backwards ^ flip)
}

/// `onWrenched`: the first of the three turns, then the flip, for which `stable` holds
/// (`isStableWith`); none when nothing is stable.
pub fn wrench(shape: Shape, backwards: bool, stable: &dyn Fn(Shape) -> bool) -> Option<(Shape, bool)> {
    for rotation in [Rotation::Clockwise90, Rotation::Clockwise180, Rotation::CounterClockwise90] {
        let (s, b) = rotate(shape, backwards, rotation);
        if stable(s) {
            return Some((s, b));
        }
    }
    stable(shape).then_some((shape, !backwards))
}

/// `isStableWith`: the cell below holds the rail, and an ascending rail also needs support where it climbs to.
pub fn is_stable(shape: Shape, below_supports: bool, uphill_supports: bool) -> bool {
    below_supports && (!shape.is_ascending() || uphill_supports)
}

/// `updateDir`'s fix for rails snapping at 90 degrees: the neighbours a changed rail copies its
/// direction from lie along the new shape's axis, ahead and behind.
pub fn snap_neighbours(new_pointing: Dir) -> [Dir; 2] {
    [new_pointing, new_pointing.opposite()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Line {
        rails: HashMap<Pos, (Shape, bool)>,
        signals: HashMap<Pos, i32>,
    }

    impl World for Line {
        fn signal(&self, pos: Pos) -> i32 {
            self.signals.get(&pos).copied().unwrap_or(0)
        }
        fn rail(&self, pos: Pos) -> Option<(Shape, bool)> {
            self.rails.get(&pos).copied()
        }
    }

    fn line(length: i32, signals: &[(i32, i32)]) -> Line {
        Line {
            rails: (0..length).map(|x| ([x, 0, 0], (Shape::EastWest, true))).collect(),
            signals: signals.iter().map(|&(x, p)| ([x, 0, 0], p)).collect(),
        }
    }

    #[test]
    fn a_rail_points_west_or_north_unless_backwards() {
        assert_eq!(acceleration_direction(Shape::EastWest, false), Dir::West);
        assert_eq!(acceleration_direction(Shape::EastWest, true), Dir::East);
        assert_eq!(acceleration_direction(Shape::NorthSouth, false), Dir::North);
        assert_eq!(acceleration_direction(Shape::NorthSouth, true), Dir::South);
        // A slope that climbs east or south is reversed on its own.
        assert_eq!(acceleration_direction(Shape::AscendingEast, false), Dir::West);
        assert_eq!(acceleration_direction(Shape::AscendingEast, true), Dir::East);
        assert_eq!(acceleration_direction(Shape::AscendingSouth, false), Dir::North);
        assert_eq!(acceleration_direction(Shape::AscendingWest, false), Dir::West);
        assert_eq!(acceleration_vector(Shape::NorthSouth, true), [0, 0, 1]);
    }

    #[test]
    fn placement_faces_the_players_way() {
        assert!(backwards_for_placement(Dir::South));
        assert!(backwards_for_placement(Dir::East));
        assert!(!backwards_for_placement(Dir::North));
        assert!(!backwards_for_placement(Dir::West));
    }

    #[test]
    fn power_sets_a_share_of_the_cart_speed() {
        assert_eq!(target_speed(0.4, 15), 0.4);
        assert!((target_speed(0.4, 3) - 0.08).abs() < 1e-12);
        assert_eq!(target_speed(0.4, 0), 0.0);
    }

    #[test]
    fn a_cart_going_with_the_rail_is_set_to_speed_and_one_against_it_is_stopped() {
        let a = [1, 0, 0];
        assert_eq!(on_pass([0.1, 0.0, 0.0], a, 0.2), Pass::Accelerate([0.2, 0.0, 0.0]));
        // Standing still takes off.
        assert_eq!(on_pass([0.0; 3], a, 0.2), Pass::Accelerate([0.2, 0.0, 0.0]));
        // Against the rail's direction it brakes, as does an unpowered rail.
        assert_eq!(on_pass([-0.3, 0.0, 0.0], a, 0.2), Pass::Decelerate);
        assert_eq!(on_pass([0.3, 0.0, 0.0], a, 0.0), Pass::Decelerate);
        assert_eq!(decelerate([0.8, 0.3, -1.6]), [0.05, 0.0, -0.1]);
    }

    #[test]
    fn a_powered_rail_keeps_its_own_signal() {
        let world = line(5, &[(2, 7), (4, 15)]);
        assert_eq!(calculate_power(&world, [2, 0, 0]), 7);
    }

    #[test]
    fn power_spreads_from_the_nearest_source_along_the_line() {
        // Rails point east (backwards): "forward" is +x. A source two ahead.
        let world = line(10, &[(5, 12)]);
        assert_eq!(calculate_power(&world, [3, 0, 0]), 12);
        // The same source seen from behind it.
        assert_eq!(calculate_power(&world, [7, 0, 0]), 12);
    }

    #[test]
    fn power_is_blended_between_two_sources_by_distance() {
        // Sources 15 at x=0 and 3 at x=4; the rail at x=1 is 1 from the first and 3 from the second.
        let world = line(6, &[(0, 15), (4, 3)]);
        // backwards 1 (15), forwards 3 (3): ceil((15*3 + 3*1) / 4) = 12.
        assert_eq!(calculate_power(&world, [1, 0, 0]), 12);
    }

    #[test]
    fn a_source_too_far_gives_nothing() {
        let world = line(30, &[(0, 15)]);
        assert_eq!(calculate_power(&world, [12, 0, 0]), 0);
        assert_eq!(calculate_power(&world, [8, 0, 0]), 15);
    }

    #[test]
    fn the_search_follows_a_slope() {
        let mut world = line(3, &[(2, 9)]);
        // The line climbs: the rail ahead of x=1 stands one block higher.
        world.rails.remove(&[2, 0, 0]);
        world.rails.insert([2, 1, 0], (Shape::EastWest, true));
        world.signals.clear();
        world.signals.insert([2, 1, 0], 9);
        // Level rails don't search upward.
        assert_eq!(find_next_rail(&world, [1, 0, 0], false), None);
        world.rails.insert([1, 0, 0], (Shape::AscendingEast, true));
        assert_eq!(find_next_rail(&world, [1, 0, 0], false), Some([2, 1, 0]));
        assert_eq!(calculate_power(&world, [1, 0, 0]), 9);
    }

    #[test]
    fn turning_keeps_the_direction_when_it_would_reverse() {
        // East-west pointing west turned a quarter becomes north-south pointing north: no flip needed.
        assert_eq!(rotate(Shape::EastWest, false, Rotation::Clockwise90), (Shape::NorthSouth, false));
        assert_eq!(rotate(Shape::NorthSouth, false, Rotation::Clockwise90), (Shape::EastWest, true));
        assert_eq!(rotate(Shape::NorthSouth, false, Rotation::Clockwise180), (Shape::NorthSouth, true));
        assert_eq!(rotate(Shape::AscendingEast, false, Rotation::Clockwise180), (Shape::AscendingWest, true));
    }

    #[test]
    fn the_wrench_takes_the_first_stable_turn_and_else_flips() {
        let all = |_: Shape| true;
        assert_eq!(wrench(Shape::EastWest, false, &all), Some((Shape::NorthSouth, false)));
        // Only the flat shapes stand: a rail that would climb is skipped.
        let flat = |s: Shape| !s.is_ascending();
        assert_eq!(wrench(Shape::AscendingEast, false, &flat), None);
        // Nothing stable at all.
        assert_eq!(wrench(Shape::EastWest, false, &|_| false), None);
        // Only the original shape is stable: the flip.
        let same = |s: Shape| s == Shape::EastWest;
        assert_eq!(wrench(Shape::EastWest, false, &same), Some((Shape::EastWest, true)));
        // A half turn of an east-west rail is stable too, flipping the direction.
        let half = |s: Shape| s == Shape::EastWest;
        assert_eq!(rotate(Shape::EastWest, false, Rotation::Clockwise180), (Shape::EastWest, true));
        assert!(half(Shape::EastWest));
    }

    #[test]
    fn a_slope_needs_support_where_it_climbs() {
        assert!(is_stable(Shape::EastWest, true, false));
        assert!(!is_stable(Shape::AscendingEast, true, false));
        assert!(is_stable(Shape::AscendingEast, true, true));
        assert!(!is_stable(Shape::EastWest, false, true));
    }

    #[test]
    fn a_comparator_reads_the_rails_power() {
        assert_eq!(analog_output(true, &|p| p == 9), Some(9));
        assert_eq!(analog_output(true, &|p| p == 0), Some(0));
        assert_eq!(analog_output(true, &|p| p == 15), Some(15));
        assert_eq!(analog_output(false, &|p| p == 9), None);
        assert_eq!(analog_output(true, &|_| false), None);
    }
}
