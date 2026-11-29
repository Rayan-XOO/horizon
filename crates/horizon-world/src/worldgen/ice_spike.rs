//! `IceSpikeFeature` (`minecraft:ice_spike`): a packed-ice spike on snow, its
//! tapered body mirrored below the surface, and the short tapered roots under
//! it. Written from `IceSpikeFeature.place` in the 1.21.11 server.
use super::feature_graph::FeatureExecutionError;
use super::{
    DecodeError, Object,
    block_feature::FeatureBlockBindings,
    feature::{FeatureError, FeatureWorld},
};
use crate::registry::BlockStateId;
use horizon_core::random::RandomSource;
use std::collections::BTreeSet;
#[derive(Clone, Debug)]
pub struct IceSpikeFeature {
    /// `IceSpikeFeature.place` writes `Blocks.PACKED_ICE` for every cell.
    packed_ice: BlockStateId,
    /// `Blocks.SNOW_BLOCK`: the surface the spike needs under its origin.
    snow_block: BlockStateId,
    /// `Blocks.ICE`: one of the blocks the spike body and roots may replace.
    ice: BlockStateId,
    /// `Feature.isDirt(state)`'s tag `minecraft:dirt`: another replaceable kind
    /// for the body and roots.
    dirt: BTreeSet<BlockStateId>,
    air: [BlockStateId; 3],
}
impl IceSpikeFeature {
    pub fn from_json(json: &str, bindings: &FeatureBlockBindings<'_>) -> Result<Self, DecodeError> {
        Self::decode(json, bindings)
    }
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Self, DecodeError> {
        // `NoneFeatureConfiguration`: the config carries no field, but the
        // whole `{"type","config"}` object still has to parse, and its type has
        // to be this feature's.
        let object: Object = serde_json::from_str(json)?;
        if super::tree::kind(&object)? != "minecraft:ice_spike" {
            return Err(DecodeError::Field("ice spike type"));
        }
        let registry = bindings.registry();
        let get = |name: &str| {
            registry
                .default_state(name)
                .ok_or_else(|| DecodeError::Registry(format!("unknown ice spike block {name}")))
        };
        let dirt = bindings
            .tags
            .get("minecraft:dirt")
            .ok_or_else(|| DecodeError::Registry("ice spike dirt tag unavailable".into()))?
            .iter()
            .copied()
            .collect();
        Ok(Self {
            packed_ice: get("minecraft:packed_ice")?,
            snow_block: get("minecraft:snow_block")?,
            ice: get("minecraft:ice")?,
            dirt,
            air: bindings.air,
        })
    }
    fn replaceable(&self, state: BlockStateId) -> bool {
        self.air.contains(&state)
            || self.dirt.contains(&state)
            || state == self.snow_block
            || state == self.ice
    }
    pub fn place<W: FeatureWorld + super::placement::PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        mut origin: [i32; 3],
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        let min_y = world.min_y().map_err(FeatureExecutionError::Query)?;
        let floor = min_y.wrapping_add(2);
        // `while (level.isEmptyBlock(origin) && origin.getY() > minY + 2) below`.
        while self.air.contains(&world.block(origin).map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?)
            && origin[1] > floor
        {
            origin[1] = origin[1].wrapping_sub(1);
        }
        if world.block(origin).map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))? != self.snow_block {
            return Ok(false);
        }
        origin[1] = origin[1].wrapping_add(random.next_int_bound(4).map_err(FeatureExecutionError::Random)?);
        let height = random.next_int_bound(4).map_err(FeatureExecutionError::Random)?.wrapping_add(7);
        let radius = height / 4 + random.next_int_bound(2).map_err(FeatureExecutionError::Random)?;
        if radius > 1
            && random.next_int_bound(60).map_err(FeatureExecutionError::Random)? == 0
        {
            let lift = random.next_int_bound(30).map_err(FeatureExecutionError::Random)?;
            origin[1] = origin[1].wrapping_add(10).wrapping_add(lift);
        }
        let mut budget = 1_048_576;
        for i in 0..height {
            let layer = (1.0 - i as f32 / height as f32) * radius as f32;
            let span = layer.ceil() as i32;
            for dx in -span..=span {
                let ax = (dx as f32).abs() - 0.25;
                for dz in -span..=span {
                    let az = (dz as f32).abs() - 0.25;
                    let corner = (dx == 0 && dz == 0 || ax * ax + az * az <= layer * layer)
                        && (dx != -span && dx != span && dz != -span && dz != span
                            || random.next_float() <= 0.75);
                    if !corner {
                        continue;
                    }
                    let up = [
                        origin[0].wrapping_add(dx),
                        origin[1].wrapping_add(i),
                        origin[2].wrapping_add(dz),
                    ];
                    let state = world.block(up).map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                    if self.replaceable(state) {
                        spend(&mut budget)?;
                        world
                            .set_block(up, self.packed_ice, 3)
                            .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                    }
                    if i != 0 && span > 1 {
                        let down = [
                            origin[0].wrapping_add(dx),
                            origin[1].wrapping_sub(i),
                            origin[2].wrapping_add(dz),
                        ];
                        let state = world.block(down).map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                        if self.replaceable(state) {
                            spend(&mut budget)?;
                            world
                                .set_block(down, self.packed_ice, 3)
                                .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                        }
                    }
                }
            }
        }
        // The short roots: `rootRadius = clamp(radius - 1, 0, 1)`.
        let root_radius = (radius - 1).clamp(0, 1);
        for dx in -root_radius..=root_radius {
            for dz in -root_radius..=root_radius {
                let mut p = [
                    origin[0].wrapping_add(dx),
                    origin[1].wrapping_sub(1),
                    origin[2].wrapping_add(dz),
                ];
                let mut attempts = 50;
                if dx.abs() == 1 && dz.abs() == 1 {
                    attempts = random.next_int_bound(5).map_err(FeatureExecutionError::Random)?;
                }
                while p[1] > 50 {
                    let state = world.block(p).map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                    if !self.air.contains(&state)
                        && !self.dirt.contains(&state)
                        && state != self.snow_block
                        && state != self.ice
                        && state != self.packed_ice
                    {
                        break;
                    }
                    spend(&mut budget)?;
                    world
                        .set_block(p, self.packed_ice, 3)
                        .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                    p[1] = p[1].wrapping_sub(1);
                    attempts -= 1;
                    if attempts <= 0 {
                        let skip = random.next_int_bound(5).map_err(FeatureExecutionError::Random)?;
                        p[1] = p[1].wrapping_sub(skip).wrapping_sub(1);
                        attempts = random.next_int_bound(5).map_err(FeatureExecutionError::Random)?;
                    }
                }
            }
        }
        Ok(true)
    }
}
fn spend<E>(remaining: &mut usize) -> Result<(), FeatureExecutionError<E>> {
    if *remaining == 0 {
        return Err(FeatureExecutionError::WorkLimit);
    }
    *remaining -= 1;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heightmap::HeightmapType;
    use crate::worldgen::anchor::WorldGenerationContext;
    use crate::worldgen::placement::{PlacementContext, PlacementQueryError};
    use horizon_core::random::LegacyRandom;
    use std::collections::BTreeMap;

    const PACKED_ICE: BlockStateId = BlockStateId(40);
    const SNOW_BLOCK: BlockStateId = BlockStateId(41);
    const ICE: BlockStateId = BlockStateId(42);
    const DIRT: BlockStateId = BlockStateId(43);
    const AIR: [BlockStateId; 3] = [BlockStateId(0), BlockStateId(1), BlockStateId(2)];

    fn feature() -> IceSpikeFeature {
        IceSpikeFeature {
            packed_ice: PACKED_ICE,
            snow_block: SNOW_BLOCK,
            ice: ICE,
            dirt: [DIRT].into_iter().collect(),
            air: AIR,
        }
    }

    #[derive(Default)]
    struct World {
        blocks: BTreeMap<[i32; 3], BlockStateId>,
        writes: Vec<[i32; 3]>,
        min_y: i32,
    }
    impl World {
        fn new(min_y: i32) -> Self {
            Self {
                min_y,
                ..Default::default()
            }
        }
        fn put(&mut self, p: [i32; 3], state: BlockStateId) {
            self.blocks.insert(p, state);
        }
    }
    impl FeatureWorld for World {
        type Error = std::convert::Infallible;
        fn block(&mut self, position: [i32; 3]) -> Result<BlockStateId, Self::Error> {
            Ok(self.blocks.get(&position).copied().unwrap_or(BlockStateId(0)))
        }
        fn set_block(
            &mut self,
            position: [i32; 3],
            state: BlockStateId,
            _flags: i32,
        ) -> Result<bool, Self::Error> {
            self.blocks.insert(position, state);
            self.writes.push(position);
            Ok(true)
        }
    }
    impl PlacementContext for World {
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(self.min_y, 384, 63)
        }
        fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.min_y)
        }
        fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(319)
        }
        fn height(
            &mut self,
            _kind: HeightmapType,
            _x: i32,
            _z: i32,
        ) -> Result<i32, PlacementQueryError> {
            Ok(319)
        }
        fn block_survives(
            &mut self,
            _state: BlockStateId,
            _position: [i32; 3],
        ) -> Result<bool, PlacementQueryError> {
            Ok(true)
        }
        fn sea_level(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(63)
        }
    }

    #[test]
    fn a_spike_needs_snow_block_under_its_origin() {
        let mut world = World::new(0);
        // Dirt under the origin is not snow_block: no spike.
        world.put([0, 99, 0], DIRT);
        let mut random = LegacyRandom::new(7);
        assert!(!feature().place(&mut world, &mut random, [0, 100, 0]).unwrap());
        assert!(world.writes.is_empty());
    }

    #[test]
    fn a_spike_on_snow_writes_packed_ice_above_and_below_and_stops_roots_at_fifty() {
        let mut world = World::new(0);
        // A flat snow surface at y=99, air above. Every written cell is air or
        // snow, so the body and roots can replace the whole sampled volume.
        for x in -6..=6 {
            for z in -6..=6 {
                world.put([x, 99, z], SNOW_BLOCK);
            }
        }
        let mut random = LegacyRandom::new(12345);
        assert!(feature().place(&mut world, &mut random, [0, 100, 0]).unwrap());
        assert!(!world.writes.is_empty());
        // The roots walk stops at y > 50, so nothing is written at or below 50.
        assert!(world.writes.iter().all(|p| p[1] > 50), "root below y=50");
        // Every write is packed ice.
        for p in &world.writes {
            assert_eq!(world.blocks.get(p), Some(&PACKED_ICE), "cell {p:?}");
        }
        // The column above the origin is filled from the surface upward.
        assert!(world.writes.iter().any(|p| p[0] == 0 && p[2] == 0 && p[1] >= 100));
    }

    #[test]
    fn the_spike_disk_measures_abs_offsets_like_vanilla() {
        let mut world = World::new(0);
        for x in -2..=2 {
            for z in -2..=2 {
                world.put([x, 99, z], SNOW_BLOCK);
            }
        }
        // Seed 1: above(2), height 7, radius 1. At the first layer the radius is
        // 1, so (-1, 0) is inside `Mth.abs(dx) - 0.25` (0.625 <= 1) and the
        // corner draw is 0.208. `dx - 0.25` puts that cell outside and skips it.
        let mut random = LegacyRandom::new(1);
        assert!(feature().place(&mut world, &mut random, [0, 100, 0]).unwrap());
        assert_eq!(world.blocks.get(&[-1, 101, 0]), Some(&PACKED_ICE));
    }
}
