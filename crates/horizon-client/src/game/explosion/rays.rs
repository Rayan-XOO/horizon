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
    scene: SceneCollisions<'a, 'r>,
    context: CollisionContext<'static>,
    cells: [Option<(BlockPos, RayCell<'a>)>; 64],
}

#[derive(Clone, Copy)]
pub(super) struct RayCell<'a> {
    state: BlockStateId,
    shape: Option<&'a VoxelShape>,
}

impl<'a, 'r> ColliderRays<'a, 'r> {
    pub(super) fn new(scene: SceneCollisions<'a, 'r>, context: CollisionContext<'static>) -> Self {
        Self {
            scene,
            context,
            cells: [None; 64],
        }
    }
}
impl<'a> RayWorld for ColliderRays<'a, '_> {
    type Error = io::Error;
    type Block = RayCell<'a>;
    type Fluid = ();
    fn block_state(&mut self, p: BlockPos) -> io::Result<Self::Block> {
        // One entity's exposure sends several nearby rays through the same
        // blocks. The level is borrowed immutably for all of those rays.
        let index = ((p.x & 3) | ((p.y & 3) << 2) | ((p.z & 3) << 4)) as usize;
        if let Some((position, cell)) = self.cells[index]
            && position == p
        {
            return Ok(cell);
        }
        let state = self.scene.world.block(p.x, p.y, p.z);
        let binding = self.scene.binding;
        let shape = if binding.has_context_rule(state) {
            None
        } else {
            binding.cached_shapes().cached_shape(state).ok().flatten()
        };
        let cell = RayCell { state, shape };
        self.cells[index] = Some((p, cell));
        Ok(cell)
    }
    fn fluid_state(&mut self, _: BlockPos) -> io::Result<()> {
        Ok(())
    }
    fn block_shape(
        &mut self,
        cell: Self::Block,
        p: BlockPos,
        _: RayBlockMode,
    ) -> io::Result<VoxelShape> {
        let binding = self.scene.binding;
        binding
            .collision_shape_with_context(&mut self.scene, cell.state, p, &self.context)
            .map_err(|e| io::Error::other(format!("{e:?}")))
    }
    fn clip_block(
        &mut self,
        cell: Self::Block,
        p: BlockPos,
        mode: RayBlockMode,
        start: Vec3,
        end: Vec3,
    ) -> io::Result<Option<BlockHit>> {
        if let Some(shape) = cell.shape {
            return Ok(shape.clip(start, end, p));
        }
        // Contextual and dynamic shapes still query the entity and the world.
        // Exposure has no interaction shape to override the collision face.
        Ok(self.block_shape(cell, p, mode)?.clip(start, end, p))
    }
    fn interaction_shape(&mut self, _: Self::Block, _: BlockPos) -> io::Result<VoxelShape> {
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
