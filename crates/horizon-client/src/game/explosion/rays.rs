//! Collision rays used for explosion exposure.
use horizon_client::collisions::SceneCollisions;
use horizon_core::{
    geometry::{Vec3, VoxelShape, traverse_blocks},
    position::BlockPos,
};
use horizon_world::{
    collision_context::{CollisionContext, CollisionEntity, CollisionItem, EntityContextKind},
    entity_obstruction::EntityIdentity,
    registry::BlockStateId,
};

const VISIT_LIMIT: usize = 4096;
const MAX_EXPOSURE_SCAN_CELLS: i32 = 64;

/// Inclusive grid bounds for every exposure sample's traversal.
fn exposure_volume(center: [f64; 3], min: [f64; 3], max: [f64; 3]) -> Option<([i32; 3], [i32; 3])> {
    let mut lo = [0; 3];
    let mut hi = [0; 3];
    for axis in 0..3 {
        if min[axis] > max[axis]
            || ![center[axis], min[axis], max[axis]]
                .iter()
                .all(|value| value.abs() <= 30_000_000.0)
        {
            return None;
        }
        let lower = center[axis].min(min[axis]);
        let upper = center[axis].max(max[axis]);
        if upper - lower > 16.0 {
            return None;
        }
        // Traversal extrapolates both endpoints by 1e-7 of their separation.
        // The maximum expansion is 1.6e-6 here, plus interpolation roundoff.
        lo[axis] = (lower - 2e-6).floor() as i32;
        hi[axis] = (upper + 2e-6).floor() as i32;
    }
    Some((lo, hi))
}

/// Blast exposure against an immutable block view. Cache cells across entities
/// when their explosion reactions cannot change the level.
pub(super) struct ColliderRays<'a, 'r> {
    scene: SceneCollisions<'a, 'r>,
    cells: Option<RayCells<'a>>,
}

type RayCells<'a> = [Option<(BlockPos, RayCell<'a>)>; 64];

#[derive(Clone, Copy)]
enum RayCell<'a> {
    Empty,
    Cached(&'a VoxelShape),
    Dynamic(BlockStateId),
}

impl<'a, 'r> ColliderRays<'a, 'r> {
    pub(super) fn new(scene: SceneCollisions<'a, 'r>) -> Self {
        Self { scene, cells: None }
    }

    /// `ServerExplosion.getSeenPercent` for an entity box.
    pub(super) fn seen_percent(&mut self, center: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f32 {
        let xs = 1.0 / ((max[0] - min[0]) * 2.0 + 1.0);
        let ys = 1.0 / ((max[1] - min[1]) * 2.0 + 1.0);
        let zs = 1.0 / ((max[2] - min[2]) * 2.0 + 1.0);
        let x_offset = (1.0 - (1.0 / xs).floor() * xs) / 2.0;
        let z_offset = (1.0 - (1.0 / zs).floor() * zs) / 2.0;
        if xs < 0.0 || ys < 0.0 || zs < 0.0 {
            return 0.0;
        }
        if let Some((lo, hi)) = exposure_volume(
            center,
            [min[0] + x_offset, min[1], min[2] + z_offset],
            [max[0] + x_offset, max[1], max[2] + z_offset],
        ) && self.volume_is_clear(lo, hi)
        {
            return 1.0;
        }
        let to = Vec3::new(center[0], center[1], center[2]);
        // ClipContext(..., entity): the entity standing at this box's bottom.
        let context = CollisionContext::for_entity(
            CollisionEntity {
                identity: EntityIdentity(0),
                kind: EntityContextKind::None,
                y: min[1],
                descending: false,
                main_hand: Some(CollisionItem::EMPTY),
            },
            false,
        );
        let cells = self.cells.get_or_insert_with(|| [None; 64]);
        let (mut hits, mut count) = (0, 0);
        let mut xx = 0.0;
        while xx <= 1.0 {
            let mut yy = 0.0;
            while yy <= 1.0 {
                let mut zz = 0.0;
                while zz <= 1.0 {
                    let x = min[0] + (max[0] - min[0]) * xx;
                    let y = min[1] + (max[1] - min[1]) * yy;
                    let z = min[2] + (max[2] - min[2]) * zz;
                    let from = Vec3::new(x + x_offset, y, z + z_offset);
                    if Self::is_clear(&mut self.scene, cells, &context, from, to) {
                        hits += 1;
                    }
                    count += 1;
                    zz += zs;
                }
                yy += ys;
            }
            xx += xs;
        }
        hits as f32 / count as f32
    }

    fn volume_is_clear(&mut self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        if !self
            .scene
            .world
            .may_hold(lo, hi, |state| self.scene.binding.may_collide(state))
        {
            return true;
        }
        let volume = (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1) * (hi[2] - lo[2] + 1);
        if volume > MAX_EXPOSURE_SCAN_CELLS {
            return false;
        }
        // A nearby floor can make the palette report a collision even when
        // all the sample rays pass through air. Inspect the small box once.
        let cells = self.cells.get_or_insert_with(|| [None; 64]);
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let cell = Self::cell(&self.scene, cells, BlockPos::new(x, y, z));
                    if !matches!(cell, RayCell::Empty) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Exposure only needs to know whether the ray missed all collision shapes.
    fn is_clear(
        scene: &mut SceneCollisions<'a, 'r>,
        cells: &mut RayCells<'a>,
        context: &CollisionContext<'_>,
        from: Vec3,
        to: Vec3,
    ) -> bool {
        matches!(
            traverse_blocks(from, to, VISIT_LIMIT, |pos| {
                let blocked = match Self::cell(scene, cells, pos) {
                    RayCell::Empty => false,
                    RayCell::Cached(shape) => shape.clip(from, to, pos).is_some(),
                    RayCell::Dynamic(state) => scene
                        .binding
                        .collision_shape_with_context(scene, state, pos, context)
                        .map_or(true, |shape| shape.clip(from, to, pos).is_some()),
                };
                blocked.then_some(())
            }),
            Ok(None)
        )
    }

    fn cell(scene: &SceneCollisions<'a, 'r>, cells: &mut RayCells<'a>, p: BlockPos) -> RayCell<'a> {
        let index = ((p.x & 3) | ((p.y & 3) << 2) | ((p.z & 3) << 4)) as usize;
        if let Some((position, cell)) = cells[index]
            && position == p
        {
            return cell;
        }
        let state = scene.world.block(p.x, p.y, p.z);
        let binding = scene.binding;
        let cell = if !binding.may_collide(state) {
            RayCell::Empty
        } else if binding.has_context_rule(state) {
            RayCell::Dynamic(state)
        } else {
            binding
                .cached_shapes()
                .cached_shape(state)
                .ok()
                .flatten()
                .map_or(RayCell::Dynamic(state), RayCell::Cached)
        };
        cells[index] = Some((p, cell));
        cell
    }
}
