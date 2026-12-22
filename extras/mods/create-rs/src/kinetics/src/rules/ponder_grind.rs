//! The Millstone's grinding particles in a Ponder scene (`MillstoneBlockEntity.spawnParticles`, Create 6.0.10). No game types.
//!
//! A scene that puts an item in a Millstone (`modifyBlockEntity(.., ms -> ms.inputInv.setStackInSlot(0, stack))`) leaves it grinding
//! until the slot is emptied: while the block turns, each tick `spawnParticles` adds one item particle on a ring of radius a half
//! block about the block's centre, at a random angle, moving along the ring a twelfth of a turn in the direction the millstone
//! turns (25 degrees), with `1/128` of random offset.

use super::ponder_particles::Rng;

/// Half a block: `new Vec3(0, 0, 0.5)`.
pub const RADIUS: f64 = 0.5;
/// `VecHelper.rotate(offset, getSpeed() > 0 ? 25 : -25, Axis.Y)`.
pub const STEP_DEGREES: f64 = 25.0;
/// `VecHelper.offsetRandomly(.., 1 / 128f)`.
pub const JITTER: f64 = 1.0 / 128.0;

/// `VecHelper.rotate(vec, degrees, Axis.Y)`.
fn rotate_y(v: [f64; 3], degrees: f64) -> [f64; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [v[0] * cos + v[2] * sin, v[1], v[2] * cos - v[0] * sin]
}

/// One tick's particle: where it starts, measured from the block's centre, and its motion. `forward` is `getSpeed() > 0`.
pub fn spawn(rng: &mut Rng, forward: bool) -> ([f64; 3], [f64; 3]) {
    let angle = rng.float() as f32 as f64 * 360.0;
    let offset = rotate_y([0.0, 0.0, RADIUS], angle);
    let target = rotate_y(offset, if forward { STEP_DEGREES } else { -STEP_DEGREES });
    let jitter = [0, 1, 2].map(|_| (rng.float() - 0.5) * 2.0 * JITTER);
    let motion = std::array::from_fn(|i| target[i] - offset[i] + jitter[i]);
    (offset, motion)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(v: [f64; 3]) -> f64 {
        v.iter().map(|c| c * c).sum::<f64>().sqrt()
    }

    #[test]
    fn a_particle_starts_on_the_ring_round_the_centre() {
        let mut rng = Rng::seeded(&[1, 2]);
        for _ in 0..50 {
            let (offset, _) = spawn(&mut rng, true);
            assert!((length(offset) - RADIUS).abs() < 1e-9);
            assert_eq!(offset[1], 0.0);
        }
    }

    #[test]
    fn it_moves_along_the_ring_by_a_twelfth_of_a_turn() {
        let mut rng = Rng::seeded(&[3]);
        // The chord of 25 degrees on a ring of 0.5: 2 * 0.5 * sin(12.5 degrees).
        let chord = 2.0 * RADIUS * (STEP_DEGREES / 2.0).to_radians().sin();
        for _ in 0..50 {
            let (_, motion) = spawn(&mut rng, true);
            assert!((length(motion) - chord).abs() < 0.02, "{motion:?}");
            assert!(motion[1].abs() < JITTER + 1e-12);
        }
    }

    #[test]
    fn a_millstone_turning_backwards_throws_them_the_other_way() {
        let (offset, forward) = spawn(&mut Rng::seeded(&[9]), true);
        let (same, backward) = spawn(&mut Rng::seeded(&[9]), false);
        assert_eq!(offset, same);
        // The tangent flips: the dot with the forward motion is negative-ish and the sum is nearly radial.
        let dot: f64 = (0..3).map(|i| forward[i] * backward[i]).sum();
        assert!(dot < 0.03, "{dot}");
    }

    #[test]
    fn the_same_seed_throws_the_same_particle() {
        assert_eq!(spawn(&mut Rng::seeded(&[5]), true), spawn(&mut Rng::seeded(&[5]), true));
    }
}
