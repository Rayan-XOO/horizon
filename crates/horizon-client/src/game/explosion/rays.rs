//! Collision rays used for explosion exposure.
use horizon_client::collisions::SceneCollisions;
use horizon_core::{
    geometry::{Vec3, VoxelShape, traverse_blocks},
    position::BlockPos,
};
use horizon_world::{collision_context::CollisionContext, registry::BlockStateId};

const VISIT_LIMIT: usize = 4096;

/// Every sample ray stays inside this box. A section palette can prove
/// that none of its cells has a collision shape, even across chunk borders.
pub(super) fn exposure_volume_is_clear(
    scene: &SceneCollisions<'_, '_>,
    center: [f64; 3],
    min: [f64; 3],
    max: [f64; 3],
) -> bool {
    let mut lo = [0; 3];
    let mut hi = [0; 3];
    for axis in 0..3 {
        if min[axis] > max[axis]
            || ![center[axis], min[axis], max[axis]]
                .iter()
                .all(|value| value.abs() <= 30_000_000.0)
        {
            return false;
        }
        let lower = center[axis].min(min[axis]);
        let upper = center[axis].max(max[axis]);
        if upper - lower > 16.0 {
            return false;
        }
        // At this distance, one extra cell covers the traversal's endpoint
        // expansion and rounding when interpolating the sample positions.
        lo[axis] = lower.floor() as i32 - 1;
        hi[axis] = upper.floor() as i32 + 1;
    }
    !scene
        .world
        .may_hold(lo, hi, |state| scene.binding.may_collide(state))
}

/// `Level.clip` with the collision context of the entity whose exposure is measured.
pub(super) struct ColliderRays<'a, 'r> {
    scene: SceneCollisions<'a, 'r>,
    context: CollisionContext<'static>,
    cells: [Option<(BlockPos, RayCell<'a>)>; 64],
}

#[derive(Clone, Copy)]
enum RayCell<'a> {
    Empty,
    Cached(&'a VoxelShape),
    Dynamic(BlockStateId),
}

impl<'a, 'r> ColliderRays<'a, 'r> {
    pub(super) fn new(scene: SceneCollisions<'a, 'r>, context: CollisionContext<'static>) -> Self {
        Self {
            scene,
            context,
            cells: [None; 64],
        }
    }

    /// Exposure only needs to know whether the ray missed all collision shapes.
    pub(super) fn is_clear(&mut self, from: Vec3, to: Vec3) -> bool {
        matches!(
            traverse_blocks(from, to, VISIT_LIMIT, |pos| {
                let blocked = match self.cell(pos) {
                    RayCell::Empty => false,
                    RayCell::Cached(shape) => shape.clip(from, to, pos).is_some(),
                    RayCell::Dynamic(state) => self
                        .scene
                        .binding
                        .collision_shape_with_context(&mut self.scene, state, pos, &self.context)
                        .map_or(true, |shape| shape.clip(from, to, pos).is_some()),
                };
                blocked.then_some(())
            }),
            Ok(None)
        )
    }

    fn cell(&mut self, p: BlockPos) -> RayCell<'a> {
        // One entity's exposure sends several nearby rays through the same
        // blocks. The level is borrowed immutably for all of those rays.
        let index = ((p.x & 3) | ((p.y & 3) << 2) | ((p.z & 3) << 4)) as usize;
        if let Some((position, cell)) = self.cells[index]
            && position == p
        {
            return cell;
        }
        let state = self.scene.world.block(p.x, p.y, p.z);
        let binding = self.scene.binding;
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
        self.cells[index] = Some((p, cell));
        cell
    }
}
