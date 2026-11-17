//! Collision rays used for explosion exposure.
use horizon_client::collisions::SceneCollisions;
use horizon_core::{
    geometry::{BlockHit, Vec3, VoxelShape},
    position::BlockPos,
};
use horizon_world::{
    collision_context::CollisionContext,
    registry::BlockStateId,
    world_ray::{RayBlockMode, RayWorld},
};
use std::io;

/// `Level.clip` with the collision context of the entity whose exposure is measured.
pub(super) struct ColliderRays<'a, 'r> {
    pub(super) scene: SceneCollisions<'a, 'r>,
    pub(super) context: CollisionContext<'static>,
}
impl RayWorld for ColliderRays<'_, '_> {
    type Error = io::Error;
    type Block = BlockStateId;
    type Fluid = ();
    fn block_state(&mut self, p: BlockPos) -> io::Result<BlockStateId> {
        Ok(self.scene.world.block(p.x, p.y, p.z))
    }
    fn fluid_state(&mut self, _: BlockPos) -> io::Result<()> {
        Ok(())
    }
    fn block_shape(
        &mut self,
        state: BlockStateId,
        p: BlockPos,
        _: RayBlockMode,
    ) -> io::Result<VoxelShape> {
        let binding = self.scene.binding;
        binding
            .collision_shape_with_context(&mut self.scene, state, p, &self.context)
            .map_err(|e| io::Error::other(format!("{e:?}")))
    }
    fn clip_block(
        &mut self,
        state: BlockStateId,
        p: BlockPos,
        mode: RayBlockMode,
        start: Vec3,
        end: Vec3,
    ) -> io::Result<Option<BlockHit>> {
        let binding = self.scene.binding;
        if !binding.has_context_rule(state)
            && let Ok(Some(shape)) = binding.cached_shapes().cached_shape(state)
        {
            return Ok(shape.clip(start, end, p));
        }
        // Contextual and dynamic shapes still query the entity and the world.
        // Exposure has no interaction shape to override the collision face.
        Ok(self.block_shape(state, p, mode)?.clip(start, end, p))
    }
    fn interaction_shape(&mut self, _: BlockStateId, _: BlockPos) -> io::Result<VoxelShape> {
        Ok(VoxelShape::empty())
    }
    fn fluid_is_source(&mut self, _: ()) -> io::Result<bool> {
        Ok(false)
    }
    fn fluid_is_empty(&mut self, _: ()) -> io::Result<bool> {
        Ok(true)
    }
    fn fluid_is_water(&mut self, _: ()) -> io::Result<bool> {
        Ok(false)
    }
    fn fluid_shape(&mut self, _: (), _: BlockPos) -> io::Result<VoxelShape> {
        Ok(VoxelShape::empty())
    }
}
