//! Where a Blaze Burner's head looks: `BlazeBurnerMovementBehaviour.getTargetAngle` (a burner on a moving structure turns to the
//! camera, or along the carriage's motion when it conducts), `BlazeBurnerBlockEntity.tickAnimation` (the burner in the world turns
//! to the player until it heats something) and the `LerpedFloat.angular().chase(..)` that eases the head round, with no game types.

use super::trains::carriage_pose::Op;

/// `AngleHelper.getShortestAngleDiff(current, target)`: the turn from `current` to `target` within -180 to 180.
pub fn shortest_angle_diff(current: f32, target: f32) -> f32 {
    let mut diff = (target - current).rem_euclid(360.0);
    if diff > 180.0 {
        diff -= 360.0;
    }
    diff
}

/// `AngleHelper.deg(-Mth.atan2(dz, dx)) - 90`: the head angle that looks along (dx, dz) from the burner's middle, in the
/// structure's own frame.
pub fn angle_towards(dx: f64, dz: f64) -> f32 {
    ((-dz.atan2(dx)).to_degrees() - 90.0) as f32
}

/// `Mth.equal(relativeMotion.length(), 0)`.
pub fn is_still(relative_motion: [f64; 3]) -> bool {
    let length = relative_motion.iter().map(|c| c * c).sum::<f64>().sqrt();
    length.abs() < 1.0e-5
}

/// `getTargetAngle`'s conducting branch: `deg(-atan2(rel.x, rel.z))`, turned half a turn when the carriage's initial
/// orientation lies along X.
pub fn travel_angle(relative_motion: [f64; 3], initial_along_x: bool) -> f32 {
    let angle = (-relative_motion[0].atan2(relative_motion[2])).to_degrees() as f32;
    if initial_along_x { angle + 180.0 } else { angle }
}

/// Which way the head turns: the carriage's motion when the burner conducts and the carriage moves, else the camera.
pub fn target_angle(
    conducting: bool,
    relative_motion: Option<[f64; 3]>,
    initial_along_x: bool,
    towards_camera: Option<[f64; 2]>,
) -> Option<f32> {
    if conducting
        && let Some(motion) = relative_motion
        && !is_still(motion)
    {
        return Some(travel_angle(motion, initial_along_x));
    }
    towards_camera.map(|[dx, dz]| angle_towards(dx, dz))
}

/// A point in the drawing frame (the block's own corner as the origin) taken back through the pose `ops` (the first is the
/// outermost, as the draw stack applies them; the turns go about `pivot`): where it is in the structure's own frame.
pub fn to_local(point: [f64; 3], ops: &[Op], pivot: [f64; 3]) -> [f64; 3] {
    let mut p = point;
    for op in ops {
        p = match *op {
            Op::Translate(by) => [p[0] - f64::from(by[0]), p[1] - f64::from(by[1]), p[2] - f64::from(by[2])],
            Op::RotateY(a) => about(p, 1, -f64::from(a), pivot),
            Op::RotateX(a) => about(p, 0, -f64::from(a), pivot),
            Op::RotateZ(a) => about(p, 2, -f64::from(a), pivot),
        };
    }
    p
}

/// A direction (no position) taken back through the turns of `ops`: `reverseRotation` of a motion.
pub fn vector_to_local(v: [f64; 3], ops: &[Op]) -> [f64; 3] {
    let mut p = v;
    for op in ops {
        p = match *op {
            Op::Translate(_) => p,
            Op::RotateY(a) => about(p, 1, -f64::from(a), [0.0; 3]),
            Op::RotateX(a) => about(p, 0, -f64::from(a), [0.0; 3]),
            Op::RotateZ(a) => about(p, 2, -f64::from(a), [0.0; 3]),
        };
    }
    p
}

/// A point turned right-handed about the positive end of an axis (0 X, 1 Y, 2 Z) through `pivot`.
fn about(p: [f64; 3], axis: usize, degrees: f64, pivot: [f64; 3]) -> [f64; 3] {
    let (s, c) = degrees.to_radians().sin_cos();
    let [x, y, z] = [p[0] - pivot[0], p[1] - pivot[1], p[2] - pivot[2]];
    let r = match axis {
        0 => [x, y * c - z * s, y * s + z * c],
        1 => [x * c + z * s, y, -x * s + z * c],
        _ => [x * c - y * s, x * s + y * c, z],
    };
    [r[0] + pivot[0], r[1] + pivot[1], r[2] + pivot[2]]
}

/// A head's angle and the time it was last eased (`LerpedFloat`'s value, in render ticks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub angle: f32,
    pub time: f64,
}

/// `headAngle.chase(value + shortestDiff, speed, chaser)` and `tickChaser` for the ticks since `head.time`: each tick closes
/// `speed` of the gap, by at most `max_step` degrees (`Chaser.exp(5)`; `f32::INFINITY` for `Chaser.EXP`). The first sight of a burner
/// starts on the target (`startWithValue`).
pub fn chase(head: Option<Head>, target: f32, now: f64, speed: f32, max_step: f32) -> Head {
    let Some(head) = head else {
        return Head { angle: target, time: now };
    };
    let ticks = (now - head.time).clamp(0.0, 20.0) as f32;
    if ticks <= 0.0 {
        // Time stood still or ran back (a reload): keep the angle, take the new time.
        return Head { angle: head.angle, time: now.max(head.time) };
    }
    let diff = shortest_angle_diff(head.angle, target);
    let fraction = 1.0 - (1.0 - speed).powf(ticks);
    let limit = max_step * ticks;
    let step = (diff * fraction).clamp(-limit, limit);
    Head { angle: head.angle + step, time: now }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.0e-3
    }

    #[test]
    fn the_shortest_turn_goes_the_near_way_round() {
        assert!(near(shortest_angle_diff(350.0, 10.0), 20.0));
        assert!(near(shortest_angle_diff(10.0, 350.0), -20.0));
        assert!(near(shortest_angle_diff(0.0, 90.0), 90.0));
        assert!(near(shortest_angle_diff(0.0, 270.0), -90.0));
    }

    #[test]
    fn the_head_looks_at_the_camera_by_the_facing_convention() {
        // A burner facing south has its head at 180 (`(horizontalAngle + 180) % 360`): a camera due south asks for the same.
        assert!(near(shortest_angle_diff(angle_towards(0.0, 1.0), 180.0), 0.0));
        assert!(near(angle_towards(0.0, -1.0), 0.0));
        assert!(near(angle_towards(1.0, 0.0), -90.0));
        assert!(near(shortest_angle_diff(angle_towards(-1.0, 0.0), 90.0), 0.0));
    }

    #[test]
    fn a_conductor_follows_the_motion_only_while_it_moves() {
        let moving = [0.0, 0.0, 0.25];
        assert_eq!(target_angle(true, Some(moving), false, Some([0.0, 5.0])), Some(travel_angle(moving, false)));
        // Standing still, or not conducting: the camera.
        assert_eq!(target_angle(true, Some([0.0; 3]), false, Some([0.0, 1.0])), Some(angle_towards(0.0, 1.0)));
        assert_eq!(target_angle(false, Some(moving), false, Some([0.0, 1.0])), Some(angle_towards(0.0, 1.0)));
        assert_eq!(target_angle(false, None, false, None), None);
    }

    #[test]
    fn an_initial_orientation_along_x_turns_the_travel_angle_half_a_turn() {
        let m = [1.0, 0.0, 0.0];
        assert!(near(travel_angle(m, true) - travel_angle(m, false), 180.0));
        assert!(near(travel_angle([0.0, 0.0, 1.0], false), 0.0));
        assert!(near(travel_angle([1.0, 0.0, 0.0], false), -90.0));
    }

    #[test]
    fn a_point_comes_back_through_the_pose_it_went_out_by() {
        let pivot = [0.5; 3];
        let ops = [Op::Translate([-0.5, 0.0, -0.5]), Op::RotateY(37.0), Op::RotateZ(-12.0), Op::RotateY(90.0)];
        // Forward: the innermost op acts first.
        let local = [2.25, 1.5, -3.0];
        let mut p = local;
        for op in ops.iter().rev() {
            p = match *op {
                Op::Translate(by) => [p[0] + f64::from(by[0]), p[1] + f64::from(by[1]), p[2] + f64::from(by[2])],
                Op::RotateY(a) => about(p, 1, f64::from(a), pivot),
                Op::RotateX(a) => about(p, 0, f64::from(a), pivot),
                Op::RotateZ(a) => about(p, 2, f64::from(a), pivot),
            };
        }
        let back = to_local(p, &ops, pivot);
        for i in 0..3 {
            assert!((back[i] - local[i]).abs() < 1.0e-9, "{back:?} {local:?}");
        }
    }

    #[test]
    fn a_motion_is_turned_back_by_the_carriage_yaw() {
        // A carriage turned a quarter about Y moves along world +x when its local motion is along z or -z.
        let ops = [Op::RotateY(90.0)];
        let local = vector_to_local([1.0, 0.0, 0.0], &ops);
        assert!(local[0].abs() < 1.0e-9 && (local[2].abs() - 1.0).abs() < 1.0e-9, "{local:?}");
    }

    #[test]
    fn the_head_eases_towards_the_target_and_never_past_the_cap() {
        let start = chase(None, 0.0, 100.0, 0.25, 5.0);
        assert_eq!(start.angle, 0.0);
        // One tick: a quarter of 90, capped at 5.
        let one = chase(Some(start), 90.0, 101.0, 0.25, 5.0);
        assert!(near(one.angle, 5.0));
        // Quick turn: no cap, half the gap.
        let quick = chase(Some(start), 90.0, 101.0, 0.5, f32::INFINITY);
        assert!(near(quick.angle, 45.0));
        // The near way round across the wrap.
        let wrap = chase(Some(Head { angle: 350.0, time: 100.0 }), 10.0, 101.0, 0.5, f32::INFINITY);
        assert!(near(wrap.angle, 360.0));
        // No time, no turn.
        assert_eq!(chase(Some(start), 90.0, 100.0, 0.5, 5.0).angle, 0.0);
    }
}
