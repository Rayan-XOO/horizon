//! What a Blaze Burner shows and sounds: `BlazeBurnerBlockEntity.spawnParticles` and `spawnParticleBurst`,
//! `BlazeBurnerBlock.animateTick`, `LitBlazeBurnerBlock.animateTick`, the head's rise (`tickAnimation`'s `headAnimation`)
//! and the flame's scrolling sprite (`BlazeBurnerRenderer.renderShared`), with no game types.
//!
//! Randomness is passed in as `next`, a source of numbers in `[0, 1)`: each Java `nextFloat`, `nextDouble`, `nextInt(n)` and
//! `nextBoolean` takes one number, in the order Java draws them, so a test can script a run.

use super::basin::HeatLevel;
use crate::belt::SpriteShift;

/// The particles the burners make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
    LargeSmoke,
    Flame,
    SoulFireFlame,
    Soul,
    Lava,
}

/// One particle to add: where, and its velocity in blocks a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub fx: Fx,
    pub at: [f64; 3],
    pub motion: [f64; 3],
}

/// A sound to play: `CAMPFIRE_CRACKLE` on the blocks' group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crackle {
    pub volume: f32,
    pub pitch: f32,
}

/// `SoundEvents.CAMPFIRE_CRACKLE`.
pub const CRACKLE: &str = "minecraft:block.campfire.crackle";

fn int(roll: f64, bound: i32) -> i32 {
    ((roll * f64::from(bound)) as i32).min(bound - 1)
}

fn boolean(roll: f64) -> bool {
    roll < 0.5
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `VecHelper.offsetRandomly(Vec3.ZERO, random, radius)`: up to `radius` either way on each axis, three floats drawn x, y, z.
fn offset_randomly(radius: f32, next: &mut impl FnMut() -> f64) -> [f64; 3] {
    let mut axis = || f64::from((next() as f32 - 0.5) * 2.0 * radius);
    let x = axis();
    let y = axis();
    let z = axis();
    [x, y, z]
}

/// `Vec3.normalize`: zero when shorter than `1.0E-5`.
fn normalize(v: [f64; 3]) -> [f64; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1.0e-5 { [0.0; 3] } else { v.map(|c| c / length) }
}

fn scale(v: [f64; 3], by: f64) -> [f64; 3] {
    v.map(|c| c * by)
}

/// `Vec3.getCenterOf(pos)`.
pub fn centre_of(pos: [i32; 3]) -> [f64; 3] {
    pos.map(|c| f64::from(c) + 0.5)
}

/// `BlazeBurnerBlockEntity.spawnParticles`, once a client tick for a burner with a blaze: a puff of large smoke (always over
/// an open top, one tick in eight over a basin) and, from the fading heat up, a flame (a soul flame when seething) round the
/// head. `above_empty` asks whether the block above has no collision shape; it is only asked when the tick gets that far
/// (one in four).
pub fn burner_particles(
    heat: HeatLevel,
    centre: [f64; 3],
    above_empty: impl FnOnce() -> bool,
    next: &mut impl FnMut() -> f64,
) -> Vec<Puff> {
    let mut out = Vec::new();
    if heat == HeatLevel::None {
        return out;
    }
    let across = offset_randomly(0.125, next);
    let v = add(centre, [across[0], 0.0, across[2]]);
    if int(next(), 4) != 0 {
        return out;
    }
    let empty = above_empty();
    if empty || int(next(), 8) == 0 {
        out.push(Puff { fx: Fx::LargeSmoke, at: v, motion: [0.0; 3] });
    }
    let y_motion = if empty { f64::from(0.0625_f32) } else { next() * f64::from(0.0125_f32) };
    let spread = offset_randomly(0.5, next);
    let flat = normalize([spread[0], spread[1] * f64::from(0.25_f32), spread[2]]);
    let reach = (if empty { f64::from(0.25_f32) } else { 0.5 }) + next() * f64::from(0.125_f32);
    let v2 = add(add(centre, scale(flat, reach)), [0.0, 0.5, 0.0]);
    if heat.is_at_least(HeatLevel::Seething) {
        out.push(Puff { fx: Fx::SoulFireFlame, at: v2, motion: [0.0, y_motion, 0.0] });
    } else if heat.is_at_least(HeatLevel::Fading) {
        out.push(Puff { fx: Fx::Flame, at: v2, motion: [0.0, y_motion, 0.0] });
    }
    out
}

/// How many particles one burst is (`spawnParticleBurst`).
pub const BURST: usize = 20;

/// `BlazeBurnerBlockEntity.spawnParticleBurst`: twenty flames (soul flames for `soul_flame`) thrown outwards from the head,
/// each moving a thirty-second of its offset a tick.
pub fn burst(soul_flame: bool, centre: [f64; 3], next: &mut impl FnMut() -> f64) -> Vec<Puff> {
    (0..BURST)
        .map(|_| {
            let spread = offset_randomly(0.5, next);
            let offset = normalize([spread[0], spread[1] * f64::from(0.25_f32), spread[2]]);
            let reach = 0.5 + next() * f64::from(0.125_f32);
            let at = add(add(centre, scale(offset, reach)), [0.0, 0.125, 0.0]);
            Puff {
                fx: if soul_flame { Fx::SoulFireFlame } else { Fx::Flame },
                at,
                motion: scale(offset, f64::from(1.0_f32 / 32.0)),
            }
        })
        .collect()
}

// --- animateTick -----------------------------------------------------------------------------------------------------

/// How many positions `ClientLevel.animateTick` tries for each of its two ranges (16 and 32) every client tick.
pub const ANIMATE_TRIES: f64 = 667.0;

/// The chance of one try landing at `d` along an axis: `nextInt(r) - nextInt(r)` is `d` with chance `(r - |d|) / r^2`.
fn along(d: i32, range: i32) -> f64 {
    let d = d.abs();
    if d >= range { 0.0 } else { f64::from(range - d) / f64::from(range * range) }
}

/// How many times `ClientLevel.animateTick` asks the block `offset` blocks from the player (the block the player is in is
/// `[0, 0, 0]`) to animate in one client tick, on average: `667` tries of each range, each landing at
/// `player + nextInt(r) - nextInt(r)` on every axis.
pub fn animate_chance(offset: [i32; 3]) -> f64 {
    [16, 32].into_iter().map(|range| ANIMATE_TRIES * offset.iter().map(|d| along(*d, range)).product::<f64>()).sum()
}

/// How many animate calls a block gets this tick, from the expected count and one roll (the count is below one for every
/// block: a Bernoulli stands in for the binomial).
pub fn animate_calls(chance: f64, roll: f64) -> u32 {
    let whole = chance.floor();
    whole as u32 + u32::from(roll < chance - whole)
}

/// `BlazeBurnerBlock.animateTick`: one in ten calls of a burner with a blaze crackles, `0.5 + nextFloat` loud, at a pitch of
/// `nextFloat * .7 + .6`.
pub fn burner_crackle(heat: HeatLevel, next: &mut impl FnMut() -> f64) -> Option<Crackle> {
    if int(next(), 10) != 0 || !heat.is_at_least(HeatLevel::Smouldering) {
        return None;
    }
    let volume = 0.5 + next() as f32;
    let pitch = next() as f32 * 0.7 + 0.6;
    Some(Crackle { volume, pitch })
}

/// What one `LitBlazeBurnerBlock.animateTick` makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    pub puffs: Vec<Puff>,
    pub crackle: Option<Crackle>,
}

/// `LitBlazeBurnerBlock.animateTick` at the burner `pos`: a column of large smoke, a crackle one call in ten, and either a
/// soul now and then (soul fire) or a spark of lava one call in five.
pub fn lit_animate(soul: bool, pos: [i32; 3], next: &mut impl FnMut() -> f64) -> Lit {
    let [x, y, z] = pos;
    let sign = |roll: f64| if boolean(roll) { 1.0 } else { -1.0 };
    let mut puffs = Vec::new();
    // `addAlwaysVisibleParticle(LARGE_SMOKE, true, x + .5 + nextDouble() / 3 * sign, y + nextDouble() + nextDouble(), ..)`.
    let sx = next() / 3.0;
    let sx = sx * sign(next());
    let y1 = next();
    let y2 = next();
    let sz = next() / 3.0;
    let sz = sz * sign(next());
    puffs.push(Puff {
        fx: Fx::LargeSmoke,
        at: [f64::from(x) + 0.5 + sx, f64::from(y) + y1 + y2, f64::from(z) + 0.5 + sz],
        motion: [0.0, 0.07, 0.0],
    });
    let mut crackle = None;
    if int(next(), 10) == 0 {
        let volume = 0.25 + next() as f32 * 0.25;
        let pitch = next() as f32 * 0.7 + 0.6;
        crackle = Some(Crackle { volume, pitch });
    }
    // `pos.getX() + 0.5F` is a float sum.
    let fx = f64::from(x as f32 + 0.5);
    let fy = f64::from(y as f32 + 0.3);
    let fz = f64::from(z as f32 + 0.5);
    if soul {
        if int(next(), 8) == 0 {
            let dx = next() / 4.0;
            let dx = dx * sign(next());
            let dy = next() / 2.0;
            let dz = next() / 4.0;
            let dz = dz * sign(next());
            let rise = next() * 0.04 + 0.04;
            puffs.push(Puff { fx: Fx::Soul, at: [fx + dx, fy + dy, fz + dz], motion: [0.0, rise, 0.0] });
        }
        return Lit { puffs, crackle };
    }
    if int(next(), 5) == 0 {
        // `for (int i = 0; i < random.nextInt(1) + 1; ++i)`: the bound is asked each time round and is always 1.
        let mut i = 0;
        while i < int(next(), 1) + 1 {
            let mx = f64::from(next() as f32 / 2.0);
            let mz = f64::from(next() as f32 / 2.0);
            puffs.push(Puff {
                fx: Fx::Lava,
                at: [f64::from(x as f32 + 0.5), f64::from(y as f32 + 0.5), f64::from(z as f32 + 0.5)],
                motion: [mx, 5.0e-5, mz],
            });
            i += 1;
        }
    }
    Lit { puffs, crackle }
}

// --- the head's rise ---------------------------------------------------------------------------------------------------

/// `headAnimation * .175`: how far the head rises, in blocks, at full.
pub const HEAD_RISE: f32 = 0.175;

/// `tickAnimation`'s `active`: the heat is at least fading and a basin or a fluid tank is above.
pub fn heads_up(heat: HeatLevel, valid_block_above: bool) -> bool {
    heat.is_at_least(HeatLevel::Fading) && valid_block_above
}

/// `headAnimation.chase(active ? 1 : 0, .25f, Chaser.exp(.25f))` for `ticks` client ticks: each closes a quarter of the gap
/// (a step is never above `.25`, which the gap never is). `value` is `headAnimation`, 0 to 1.
pub fn chase_head(value: f32, active: bool, ticks: f32) -> f32 {
    let target = if active { 1.0 } else { 0.0 };
    let fraction = 1.0 - 0.75_f32.powf(ticks.max(0.0));
    value + (target - value) * fraction
}

/// `BlazeBurnerRenderer.renderShared`'s `blockAbove`: the head has risen past `.125` of a block.
pub fn block_above(animation: f32) -> bool {
    animation > 0.125
}

// --- the flame ---------------------------------------------------------------------------------------------------------

/// `AllSpriteShifts.BURNER_FLAME` and `SUPER_BURNER_FLAME`: the flame model's own sprite, and the scrolling ones.
pub const FLAME_SPRITE: &str = "create:block/blaze_burner_flame";
pub const FLAME_SCROLL: &str = "create:block/blaze_burner_flame_scroll";
pub const SUPER_FLAME_SCROLL: &str = "create:block/blaze_burner_flame_superheated_scroll";

/// How much of a scroll sprite one flame frame is along each axis: Create scrolls half the sprite's width and height, so the
/// sprites are twice the flame's (assumed 32 by 32 over a 16 by 16 flame; read from the code, not the art).
pub const FLAME_SCALE: [f32; 2] = [0.5, 0.5];

/// `speed = 1 / 32f + 1 / 64f * heatLevel.ordinal()`.
pub fn flame_speed(heat: HeatLevel) -> f32 {
    1.0 / 32.0 + 1.0 / 64.0 * (heat as i32) as f32
}

/// The scroll `renderShared` shifts the flame's UVs by, as fractions of the scroll sprite: `[u, v]`, each the fraction part of
/// `speed * time` (`u` at half the pace) over two.
pub fn flame_scroll(heat: HeatLevel, time: f64) -> [f32; 2] {
    let speed = f64::from(flame_speed(heat));
    let frac = |x: f64| x - x.floor();
    let v = frac(speed * time) * 0.5;
    let u = frac(speed * time / 2.0) * 0.5;
    [u as f32, v as f32]
}

/// The sprite shift to draw the flame with at render time `time` (game time plus the partial tick).
pub fn flame_shift(heat: HeatLevel, time: f64) -> SpriteShift {
    SpriteShift {
        source: FLAME_SPRITE.to_owned(),
        target: if heat == HeatLevel::Seething { SUPER_FLAME_SCROLL } else { FLAME_SCROLL }.to_owned(),
        scale: FLAME_SCALE,
        offset: flame_scroll(heat, time),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers in the order they are asked for; the rest of the run is zeros.
    fn script(values: &[f64]) -> impl FnMut() -> f64 {
        let mut values = values.to_vec().into_iter();
        move || values.next().unwrap_or(0.0)
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1.0e-6
    }

    #[test]
    fn a_burner_without_a_blaze_makes_nothing() {
        assert!(burner_particles(HeatLevel::None, [0.5; 3], || true, &mut script(&[])).is_empty());
    }

    #[test]
    fn three_ticks_in_four_make_no_particles() {
        // The offset draws three, then `nextInt(4)` is 1.
        let mut next = script(&[0.5, 0.5, 0.5, 0.3]);
        let out = burner_particles(HeatLevel::Kindled, [0.5; 3], || panic!("not asked"), &mut next);
        assert!(out.is_empty());
    }

    #[test]
    fn an_open_top_puffs_smoke_and_a_flame_rises_quickly() {
        // Offset (0, 0, 0), `nextInt(4)` is 0, open top (no `nextInt(8)`), spread of (1, 0, 0) normalised, reach +0.
        let mut next = script(&[0.5, 0.5, 0.5, 0.0, 1.0, 0.5, 0.5, 0.0]);
        let out = burner_particles(HeatLevel::Kindled, [10.5, 20.5, 30.5], || true, &mut next);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].fx, Fx::LargeSmoke);
        assert_eq!(out[0].at, [10.5, 20.5, 30.5]);
        assert_eq!(out[1].fx, Fx::Flame);
        assert!(near(out[1].at[0], 10.5 + 0.25));
        assert!(near(out[1].at[1], 20.5 + 0.5));
        assert!(near(out[1].at[2], 30.5));
        assert_eq!(out[1].motion, [0.0, 0.0625, 0.0]);
    }

    #[test]
    fn under_a_basin_the_smoke_is_rare_and_the_flame_hugs_the_head() {
        // Closed top: `nextInt(8)` is 3 (no smoke); the flame's rise is `nextDouble() * .0125`, its spread and reach follow.
        let mut next = script(&[0.5, 0.5, 0.5, 0.0, 0.4, 0.5, 0.5, 0.5, 0.5, 0.5]);
        let out = burner_particles(HeatLevel::Fading, [0.5; 3], || false, &mut next);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].fx, Fx::Flame);
        assert!(near(out[0].motion[1], 0.5 * f64::from(0.0125_f32)));
        // No spread, so the flame sits half a block over the middle.
        assert_eq!(out[0].at, [0.5, 1.0, 0.5]);
    }

    #[test]
    fn a_seething_burner_throws_soul_flames_and_a_smouldering_one_only_smoke() {
        let run = |heat| burner_particles(heat, [0.5; 3], || true, &mut script(&[0.5, 0.5, 0.5, 0.0, 1.0]));
        assert_eq!(run(HeatLevel::Seething).last().map(|p| p.fx), Some(Fx::SoulFireFlame));
        assert_eq!(run(HeatLevel::Smouldering).iter().map(|p| p.fx).collect::<Vec<_>>(), vec![Fx::LargeSmoke]);
    }

    #[test]
    fn a_burst_is_twenty_flames_moving_a_thirty_second_of_their_offset() {
        let mut next = script(&[]);
        let all = burst(false, [0.5; 3], &mut next);
        assert_eq!(all.len(), BURST);
        // Every number is 0: the spread is (-0.5, -0.125.., -0.5) normalised.
        let first = all[0];
        assert_eq!(first.fx, Fx::Flame);
        let length = first.motion.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(near(length, 1.0 / 32.0));
        assert!(burst(true, [0.5; 3], &mut script(&[])).iter().all(|p| p.fx == Fx::SoulFireFlame));
    }

    #[test]
    fn the_burst_sits_half_a_block_out_and_an_eighth_up() {
        let all = burst(false, [0.0; 3], &mut script(&[0.5, 0.5, 0.5, 0.0, 0.5, 0.5, 0.5, 0.0]));
        // A zero spread has no direction: the offset is zero and the particle sits on the lift alone.
        assert_eq!(all[0].at, [0.0, 0.125, 0.0]);
        assert_eq!(all[0].motion, [0.0; 3]);
    }

    #[test]
    fn near_blocks_are_animated_more_often_than_far_ones() {
        let here = animate_chance([0, 0, 0]);
        // 667 / 16^3 + 667 / 32^3.
        assert!(near(here, 667.0 / 4096.0 + 667.0 / 32768.0));
        assert!(animate_chance([5, 0, 0]) < here);
        assert!(animate_chance([40, 0, 0]) == 0.0);
        // Within 16 the chance is the two ranges' sum; between 16 and 32 only the wide one.
        assert!(animate_chance([20, 0, 0]) > 0.0);
        assert!(animate_chance([-3, 2, 1]) > animate_chance([3, 2, 2]));
    }

    #[test]
    fn the_chance_of_all_offsets_adds_up_to_the_tries() {
        // Every try lands somewhere: the chances over the whole box are 667 for each range.
        let mut total = 0.0;
        for x in -31..=31 {
            for y in -31..=31 {
                for z in -31..=31 {
                    total += animate_chance([x, y, z]);
                }
            }
        }
        assert!((total - 2.0 * ANIMATE_TRIES).abs() < 1.0e-3, "{total}");
    }

    #[test]
    fn an_animate_call_comes_with_its_chance() {
        assert_eq!(animate_calls(0.2, 0.1), 1);
        assert_eq!(animate_calls(0.2, 0.2), 0);
        assert_eq!(animate_calls(0.0, 0.0), 0);
        assert_eq!(animate_calls(1.5, 0.4), 2);
    }

    #[test]
    fn a_burner_crackles_one_call_in_ten_while_it_has_a_blaze() {
        assert_eq!(burner_crackle(HeatLevel::Kindled, &mut script(&[0.5])), None);
        assert_eq!(burner_crackle(HeatLevel::None, &mut script(&[0.0])), None);
        let crackle = burner_crackle(HeatLevel::Smouldering, &mut script(&[0.05, 0.25, 0.5])).unwrap();
        assert!(near(f64::from(crackle.volume), 0.75));
        assert!(near(f64::from(crackle.pitch), 0.95));
    }

    #[test]
    fn a_lit_burner_always_smokes_and_sometimes_crackles() {
        // x: 0.3 / 3 with a plus sign; y: 0.2 + 0.4; z: 0.6 / 3 with a minus sign; `nextInt(10)` is 5: no crackle.
        let lit = lit_animate(false, [4, 70, -2], &mut script(&[0.3, 0.1, 0.2, 0.4, 0.6, 0.9, 0.5, 0.9]));
        assert_eq!(lit.crackle, None);
        let smoke = lit.puffs[0];
        assert_eq!(smoke.fx, Fx::LargeSmoke);
        assert!(near(smoke.at[0], 4.5 + 0.1));
        assert!(near(smoke.at[1], 70.0 + 0.6));
        assert!(near(smoke.at[2], -2.0 + 0.5 - 0.2));
        assert_eq!(smoke.motion, [0.0, 0.07, 0.0]);
        let loud = lit_animate(true, [0, 0, 0], &mut script(&[0.5; 6].iter().chain(&[0.05, 0.5, 0.5]).copied().collect::<Vec<_>>()));
        assert!(loud.crackle.is_some());
    }

    #[test]
    fn regular_fire_sparks_lava_and_soul_fire_sends_souls() {
        // Smoke takes six numbers, the crackle's roll one more (5: none), then `nextInt(5)` is 0.
        let regular = lit_animate(false, [0, 0, 0], &mut script(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.5]));
        let lava: Vec<_> = regular.puffs.iter().filter(|p| p.fx == Fx::Lava).collect();
        assert_eq!(lava.len(), 1);
        assert_eq!(lava[0].at, [0.5, 0.5, 0.5]);
        assert_eq!(lava[0].motion[1], 5.0e-5);
        let soul = lit_animate(true, [0, 0, 0], &mut script(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5]));
        assert!(soul.puffs.iter().any(|p| p.fx == Fx::Soul));
        assert!(soul.puffs.iter().all(|p| p.fx != Fx::Lava));
    }

    #[test]
    fn the_head_rises_by_a_quarter_of_the_gap_a_tick() {
        assert!(near(f64::from(chase_head(0.0, true, 1.0)), 0.25));
        assert!(near(f64::from(chase_head(0.25, true, 1.0)), 0.4375));
        assert!(near(f64::from(chase_head(1.0, false, 1.0)), 0.75));
        // Two ticks at once are two single ticks.
        assert!(near(f64::from(chase_head(0.0, true, 2.0)), f64::from(chase_head(chase_head(0.0, true, 1.0), true, 1.0))));
        assert_eq!(chase_head(0.6, true, 0.0), 0.6);
    }

    #[test]
    fn the_head_rises_over_a_basin_only_when_it_heats() {
        assert!(heads_up(HeatLevel::Fading, true));
        assert!(!heads_up(HeatLevel::Smouldering, true));
        assert!(!heads_up(HeatLevel::Seething, false));
    }

    #[test]
    fn the_flame_shows_once_the_head_has_risen_enough() {
        // `animation = headAnimation * .175`, over `.125` when headAnimation is past 5/7.
        assert!(!block_above(HEAD_RISE * 0.7));
        assert!(block_above(HEAD_RISE * 0.72));
    }

    #[test]
    fn the_flame_scrolls_faster_with_the_heat() {
        assert!(near(f64::from(flame_speed(HeatLevel::Fading)), 1.0 / 32.0 + 2.0 / 64.0));
        assert!(near(f64::from(flame_speed(HeatLevel::Seething)), 1.0 / 32.0 + 4.0 / 64.0));
        assert!(flame_speed(HeatLevel::Seething) > flame_speed(HeatLevel::Kindled));
    }

    #[test]
    fn the_scroll_wraps_each_period_and_u_goes_half_as_fast() {
        let heat = HeatLevel::Kindled;
        let period = 1.0 / f64::from(flame_speed(heat));
        let [u0, v0] = flame_scroll(heat, 0.0);
        assert_eq!([u0, v0], [0.0, 0.0]);
        let [u, v] = flame_scroll(heat, period / 2.0);
        assert!(near(f64::from(v), 0.25));
        assert!(near(f64::from(u), 0.125));
        let [_, wrapped] = flame_scroll(heat, period * 3.0 + 1.0e-6);
        assert!(wrapped < 0.01);
        let [u, v] = flame_scroll(heat, period * 0.999);
        assert!(v < 0.5 && u < 0.5);
    }

    #[test]
    fn the_superheated_flame_scrolls_over_its_own_sprite() {
        assert_eq!(flame_shift(HeatLevel::Seething, 3.0).target, SUPER_FLAME_SCROLL);
        assert_eq!(flame_shift(HeatLevel::Fading, 3.0).target, FLAME_SCROLL);
        assert_eq!(flame_shift(HeatLevel::Kindled, 3.0).source, FLAME_SPRITE);
        assert_eq!(flame_shift(HeatLevel::Kindled, 3.0).scale, FLAME_SCALE);
    }
}
