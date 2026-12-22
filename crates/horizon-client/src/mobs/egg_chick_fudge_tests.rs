//! `ThrownEgg.onHit` places each chick at the egg's hit point, then runs
//! `Entity.fudgePositionAfterSizeChange(ZERO_SIZED_DIMENSIONS)`: the chick's
//! centre may move anywhere in a chick-sized box around that point to free
//! space (`Level.findFreePosition`). With no free space it returns false and
//! the chick is not added.
use super::*;
use std::sync::Arc;

/// A stone ceiling at y = 2 over the column x, z in 0..4, and a stone cube
/// with its middle block at (8, 8, 8) surrounded on every side.
fn ceiling_and_cube(
    world: &mut crate::world::World,
    registry: &horizon_world::registry::BlockRegistry,
) {
    world
        .chunks
        .insert((0, 0), Arc::new(crate::chunk::Chunk::empty(0, 0)));
    let stone = registry.default_state("minecraft:stone").unwrap();
    for x in 0..4 {
        for z in 0..4 {
            world.set(x, 2, z, stone).unwrap();
        }
    }
    for x in 7..10 {
        for y in 7..10 {
            for z in 7..10 {
                world.set(x, y, z, stone).unwrap();
            }
        }
    }
}

#[test]
fn an_egg_chick_moves_out_of_the_ceiling_or_fails_with_no_room() {
    let ran = crate::mobs::world::with_built_test_world(&[], ceiling_and_cube, |w, types| {
        let kind = Arc::new(types.types["minecraft:chicken"].clone());
        let chick = |at: Vec3| {
            let mut c = Mob::new(1, kind.clone(), at, 0.0);
            c.extra.age = -24000;
            c
        };
        // An egg that struck the ceiling's underside: the chick hangs just
        // below it, its head touching the ceiling.
        let mut c = chick(Vec3::new(1.5, 2.0, 1.5));
        let (_, h, _) = c.dims();
        assert!(h > 0.0 && h < 0.7, "a baby's box: {h}");
        assert!(c.fudge_position_after_size_change(w, 0.0, 0.0));
        assert!(
            (c.position.y - (2.0 - h)).abs() < 1.0e-6,
            "{:?}",
            c.position
        );
        assert!((c.position.x - 1.5).abs() < 1.0e-9);
        assert!((c.position.z - 1.5).abs() < 1.0e-9);
        // Inside solid stone with no free spot within a chick's size.
        let at = Vec3::new(8.5, 8.5, 8.5);
        let mut c = chick(at);
        assert!(!c.fudge_position_after_size_change(w, 0.0, 0.0));
        assert_eq!(c.position, at);
    });
    let _ = ran;
}

/// `CollisionGetter.findFreePosition`: a block shape outside the world
/// border is dropped before it is inflated, so a growing mob whose nearest
/// free spot overlaps only that shape stays put; the same shape inside the
/// border (or with no border at all) still blocks the spot.
#[test]
fn size_change_fudge_ignores_block_shapes_outside_the_world_border() {
    // A border of size 10 around (8, 8): its east edge is x = 13.
    let border =
        horizon_core::geometry::border::BorderGeometry::new([8.0, 8.0], 10.0, 29_999_984).unwrap();
    let build = |world: &mut crate::world::World,
                 registry: &horizon_world::registry::BlockRegistry| {
        world
            .chunks
            .insert((0, 0), Arc::new(crate::chunk::Chunk::empty(0, 0)));
        let stone = registry.default_state("minecraft:stone").unwrap();
        // Wholly outside the border: its shape starts at the east edge x = 13.
        world.set(13, 64, 8, stone).unwrap();
        // Straddling up to the edge from inside: its shape ends at x = 13.
        world.set(12, 64, 10, stone).unwrap();
    };
    let ran = crate::mobs::world::with_built_test_world(&[], build, |w, types| {
        let kind = Arc::new(types.types["minecraft:pig"].clone());
        let bordered = MobWorld {
            border: Some(&border),
            ..w.clone()
        };
        // Growth in width only, so the old-height fallback cannot move it.
        let grow = |w: &MobWorld, at: Vec3| {
            let mut m = Mob::new(1, kind.clone(), at, 0.0);
            let (_, new_h, _) = m.dims();
            let moved = m.fudge_position_after_size_change(w, 0.0, new_h);
            (moved, m.position)
        };
        let at = Vec3::new(13.0, 64.0, 8.5);
        let (moved, pos) = grow(&bordered, at);
        assert!(moved, "the outside-border shape is dropped: {pos:?}");
        assert!(
            (pos.x - at.x).abs() < 1.0e-9
                && (pos.y - at.y).abs() < 1.0e-6
                && (pos.z - at.z).abs() < 1.0e-9,
            "{pos:?} stays at the preferred centre, overlapping the dropped shape"
        );
        let (moved, pos) = grow(w, at);
        assert!(moved, "with no border the same shape is kept: {pos:?}");
        assert!(
            (pos.x - (at.x - 0.45)).abs() < 1.0e-6
                && (pos.y - at.y).abs() < 1.0e-6
                && (pos.z - at.z).abs() < 1.0e-9,
            "no border: pushed to the allowed box's west edge: {pos:?}"
        );
        let at = Vec3::new(13.0, 64.0, 10.5);
        let (moved, pos) = grow(&bordered, at);
        assert!(moved, "a shape inside the border is kept: {pos:?}");
        assert!(
            (pos.x - (at.x + 0.45)).abs() < 1.0e-6
                && (pos.y - at.y).abs() < 1.0e-6
                && (pos.z - at.z).abs() < 1.0e-9,
            "inside shape: pushed to the allowed box's east edge: {pos:?}"
        );
    });
    let _ = ran;
}
