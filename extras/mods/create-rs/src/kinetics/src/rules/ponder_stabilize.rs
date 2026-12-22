//! A stabilized section in a Ponder scene (`world.configureStabilization(link, anchor)`, Create 6.0.10: the Ponder library's
//! `WorldSectionElement.stabilizeRotation(Vec3)`). No game types.
//!
//! `WorldSectionElementImpl.transformMS` turns a section about its centre of rotation, then, when it has a stabilization anchor,
//! turns it back about the anchor by the same angles. For one axis (the bearings' scenes) the two turns cancel in the blocks'
//! orientation and what is left is a slide: every block moves as the anchor does, which went round the centre of rotation.
//! [`displacement`] is that slide (or, with the block's centre as the point, a plain turned block's).

/// How far `point` moves when the section turns by `angles` (radians about x, y and z, applied in that order as the scene
/// player does) about `pivot`, plus `offset`.
pub fn displacement(point: [f32; 3], offset: [f32; 3], angles: [f32; 3], pivot: [f32; 3]) -> [f32; 3] {
    let [mut x, mut y, mut z] = std::array::from_fn(|i| point[i] - pivot[i]);
    (y, z) = turn(y, z, angles[0]);
    (z, x) = turn(z, x, angles[1]);
    (x, y) = turn(x, y, angles[2]);
    let relative = [x, y, z];
    std::array::from_fn(|i| relative[i] + pivot[i] + offset[i] - point[i])
}

fn turn(a: f32, b: f32, angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (a * cos - b * sin, a * sin + b * cos)
}

/// The shift of every block of a section stabilized at `anchor`: its anchor's displacement. The blocks keep their orientation.
pub fn stabilized_shift(anchor: [f32; 3], offset: [f32; 3], angles: [f32; 3], pivot: [f32; 3]) -> [f32; 3] {
    displacement(anchor, offset, angles, pivot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn a_point_on_the_pivot_does_not_move() {
        assert!(near(displacement([2.5, 1.5, 2.5], [0.0; 3], [0.0, 1.0, 0.0], [2.5, 1.5, 2.5]), [0.0; 3]));
    }

    #[test]
    fn a_quarter_turn_about_y_takes_a_point_round_the_pivot() {
        // (x, z) = (1, 0) about the origin: the scene player turns (z, x), so a positive angle takes +x to -z.
        let shift = displacement([1.0, 0.0, 0.0], [0.0; 3], [0.0, std::f32::consts::FRAC_PI_2, 0.0], [0.0; 3]);
        assert!(near([1.0 + shift[0], shift[1], shift[2]], [0.0, 0.0, -1.0]));
    }

    #[test]
    fn a_stabilized_section_moves_as_its_anchor_does_whatever_the_block() {
        let (angles, pivot, anchor) = ([0.0, 0.9, 0.0], [2.5, 1.5, 2.5], [4.5, 2.5, 1.5]);
        let shift = stabilized_shift(anchor, [0.0; 3], angles, pivot);
        assert!(shift.iter().any(|v| v.abs() > 0.1));
        // The anchor itself, as a plain block, would be displaced by exactly the same.
        assert!(near(shift, displacement(anchor, [0.0; 3], angles, pivot)));
    }

    #[test]
    fn no_turn_leaves_only_the_offset() {
        assert!(near(stabilized_shift([1.0, 1.0, 1.0], [0.0, 2.0, 0.0], [0.0; 3], [0.0; 3]), [0.0, 2.0, 0.0]));
    }
}
