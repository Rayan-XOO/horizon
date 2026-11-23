//! 1.21.11 nether features: `minecraft:basalt_pillar` and
//! `minecraft:nether_forest_vegetation` (nether sprouts, crimson and warped
//! forest vegetation).
use super::{
    DecodeError, Object,
    block_feature::FeatureBlockBindings,
    feature::{FeatureBlocks, FeatureError, FeatureWorld},
    feature_graph::FeatureExecutionError,
    int_range,
    placement::PlacementContext,
    required,
    state_provider::BlockStateProvider,
};
use crate::registry::BlockStateId;
use horizon_core::geometry::Direction;
use horizon_core::random::RandomSource;
use std::collections::BTreeSet;
use std::sync::Arc;

fn offset(position: [i32; 3], direction: Direction) -> [i32; 3] {
    let [dx, dy, dz] = direction.normal();
    [
        position[0].wrapping_add(dx),
        position[1].wrapping_add(dy),
        position[2].wrapping_add(dz),
    ]
}

fn read<W: FeatureWorld>(
    world: &mut W,
    position: [i32; 3],
) -> Result<BlockStateId, FeatureExecutionError<W::Error>> {
    world
        .block(position)
        .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))
}

fn write<W: FeatureWorld>(
    world: &mut W,
    position: [i32; 3],
    state: BlockStateId,
) -> Result<(), FeatureExecutionError<W::Error>> {
    world
        .set_block(position, state, 2)
        .map(|_| ())
        .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))
}

/// `BasaltPillarFeature`: a hanging pillar under a nether ceiling, its sides
/// and foot spreading basalt into the air around it.
#[derive(Clone, Debug)]
pub struct BasaltPillarFeature;

impl BasaltPillarFeature {
    pub(crate) fn decode(json: &str) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let kind = serde_json::from_str::<String>(required(&object, "type")?.get())?;
        if super::density::identifier(&kind)?.as_str() != "minecraft:basalt_pillar" {
            return Err(DecodeError::Field("basalt pillar type"));
        }
        Ok(Self)
    }

    pub fn place<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        let empty = |world: &mut W, position| {
            read(world, position).map(|state| blocks.is_empty(state))
        };
        if !empty(world, origin)? || empty(world, offset(origin, Direction::Up))? {
            return Ok(false);
        }
        let mut position = origin;
        // Java's `&&` short-circuits, so a side that failed its roll stops
        // drawing from the RNG for the rest of the column.
        let mut north = true;
        let mut south = true;
        let mut west = true;
        let mut east = true;
        while empty(world, position)? {
            if world
                .outside_build_height(position[1])
                .map_err(FeatureExecutionError::Query)?
            {
                return Ok(true);
            }
            write(world, position, blocks.basalt)?;
            if north {
                north = place_hang_off(world, random, offset(position, Direction::North), blocks)?;
            }
            if south {
                south = place_hang_off(world, random, offset(position, Direction::South), blocks)?;
            }
            if west {
                west = place_hang_off(world, random, offset(position, Direction::West), blocks)?;
            }
            if east {
                east = place_hang_off(world, random, offset(position, Direction::East), blocks)?;
            }
            position = offset(position, Direction::Down);
        }
        position = offset(position, Direction::Up);
        place_base_hang_off(world, random, offset(position, Direction::North), blocks)?;
        place_base_hang_off(world, random, offset(position, Direction::South), blocks)?;
        place_base_hang_off(world, random, offset(position, Direction::West), blocks)?;
        place_base_hang_off(world, random, offset(position, Direction::East), blocks)?;
        position = offset(position, Direction::Down);
        for dx in -3i32..4 {
            for dz in -3i32..4 {
                let roll = random.next_int_bound(10)?;
                if roll < 10 - (dx.abs() * dz.abs()) {
                    let mut base = [
                        position[0].wrapping_add(dx),
                        position[1],
                        position[2].wrapping_add(dz),
                    ];
                    let mut steps = 3;
                    while empty(world, offset(base, Direction::Down))? {
                        base = offset(base, Direction::Down);
                        steps -= 1;
                        if steps <= 0 {
                            break;
                        }
                    }
                    if !empty(world, offset(base, Direction::Down))? {
                        write(world, base, blocks.basalt)?;
                    }
                }
            }
        }
        Ok(true)
    }
}

fn place_hang_off<W: FeatureWorld + PlacementContext>(
    world: &mut W,
    random: &mut impl RandomSource,
    position: [i32; 3],
    blocks: FeatureBlocks,
) -> Result<bool, FeatureExecutionError<W::Error>> {
    if random.next_int_bound(10)? != 0 {
        write(world, position, blocks.basalt)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn place_base_hang_off<W: FeatureWorld + PlacementContext>(
    world: &mut W,
    random: &mut impl RandomSource,
    position: [i32; 3],
    blocks: FeatureBlocks,
) -> Result<(), FeatureExecutionError<W::Error>> {
    if random.next_boolean() {
        write(world, position, blocks.basalt)?;
    }
    Ok(())
}

/// `NetherForestVegetationFeature`: scatters a state provider over a spread
/// box above nylium, keeping the states that survive where they land.
#[derive(Clone, Debug)]
pub struct NetherForestVegetationFeature {
    provider: BlockStateProvider,
    spread_width: i32,
    spread_height: i32,
    nylium: Arc<BTreeSet<BlockStateId>>,
}

impl NetherForestVegetationFeature {
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let kind = serde_json::from_str::<String>(required(&object, "type")?.get())?;
        if super::density::identifier(&kind)?.as_str() != "minecraft:nether_forest_vegetation" {
            return Err(DecodeError::Field("nether forest vegetation type"));
        }
        let (providers, catalog, _) = bindings
            .simple_blocks
            .as_ref()
            .ok_or(DecodeError::Field("nether vegetation provider bindings"))?;
        let provider = catalog.provider_with_budget(
            required(&object, "state_provider")?.get(),
            providers,
            depth + 1,
            remaining,
        )?;
        // NetherForestVegetationConfig uses ExtraCodecs.POSITIVE_INT.
        let spread_width = int_range(
            required(&object, "spread_width")?,
            "spread_width",
            1,
            i32::MAX,
        )?;
        let spread_height = int_range(
            required(&object, "spread_height")?,
            "spread_height",
            1,
            i32::MAX,
        )?;
        let nylium = bindings
            .tags
            .get("minecraft:nylium")
            .cloned()
            .ok_or_else(|| DecodeError::Registry("missing nylium tag".into()))?;
        Ok(Self {
            provider,
            spread_width,
            spread_height,
            nylium,
        })
    }

    pub fn place<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        place_vegetation(
            world,
            random,
            origin,
            blocks,
            self.spread_width,
            self.spread_height,
            &self.nylium,
            |world, random, position| {
                self.provider
                    .get_state(world, random, position)
                    .map_err(FeatureExecutionError::Provider)
            },
        )
    }
}

/// The scatter loop of `NetherForestVegetationFeature.place`, with the state
/// draw passed in so it can be exercised without a resource-bound provider.
#[allow(clippy::too_many_arguments)]
fn place_vegetation<W, R, S>(
    world: &mut W,
    random: &mut R,
    origin: [i32; 3],
    blocks: FeatureBlocks,
    spread_width: i32,
    spread_height: i32,
    nylium: &BTreeSet<BlockStateId>,
    mut sample: S,
) -> Result<bool, FeatureExecutionError<W::Error>>
where
    W: FeatureWorld + PlacementContext,
    R: RandomSource,
    S: FnMut(&mut W, &mut R, [i32; 3]) -> Result<BlockStateId, FeatureExecutionError<W::Error>>,
{
    let below = read(world, offset(origin, Direction::Down))?;
    if !nylium.contains(&below) {
        return Ok(false);
    }
    let y = origin[1];
    let min_y = world.min_y().map_err(FeatureExecutionError::Query)?;
    let max_y = world.max_y().map_err(FeatureExecutionError::Query)?;
    if y < min_y.wrapping_add(1) || y.wrapping_add(1) > max_y {
        return Ok(false);
    }
    let mut placed = 0;
    let bound = spread_width.wrapping_mul(spread_width);
    for _ in 0..bound {
        let dx = random.next_int_bound(spread_width)? - random.next_int_bound(spread_width)?;
        let dy = random.next_int_bound(spread_height)? - random.next_int_bound(spread_height)?;
        let dz = random.next_int_bound(spread_width)? - random.next_int_bound(spread_width)?;
        let position = [
            origin[0].wrapping_add(dx),
            origin[1].wrapping_add(dy),
            origin[2].wrapping_add(dz),
        ];
        // The provider draws before the survival checks, as in Java.
        let state = sample(world, random, position)?;
        if blocks.is_empty(read(world, position)?)
            && position[1] > min_y
            && world
                .block_survives(state, position)
                .map_err(FeatureExecutionError::Query)?
        {
            write(world, position, state)?;
            placed += 1;
        }
    }
    Ok(placed > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heightmap::HeightmapType;
    use crate::worldgen::anchor::WorldGenerationContext;
    use crate::worldgen::placement::PlacementQueryError;
    use horizon_core::random::LegacyRandom;
    use std::collections::BTreeMap;

    fn feature_blocks() -> FeatureBlocks {
        FeatureBlocks {
            air: BlockStateId(0),
            stone: BlockStateId(9),
            cobblestone: BlockStateId(10),
            end_stone: BlockStateId(11),
            obsidian: BlockStateId(12),
            glowstone: BlockStateId(20),
            netherrack: BlockStateId(30),
            basalt: BlockStateId(31),
            blackstone: BlockStateId(32),
            airs: [BlockStateId(0), BlockStateId(1), BlockStateId(2)],
        }
    }

    struct World {
        blocks: BTreeMap<[i32; 3], BlockStateId>,
        min_y: i32,
        max_y: i32,
    }
    impl World {
        fn new(min_y: i32, max_y: i32) -> Self {
            Self {
                blocks: BTreeMap::new(),
                min_y,
                max_y,
            }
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
            Ok(true)
        }
    }
    impl PlacementContext for World {
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(self.min_y, self.max_y - self.min_y + 1, 63)
        }
        fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.min_y)
        }
        fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.max_y)
        }
        fn height(
            &mut self,
            _kind: HeightmapType,
            _x: i32,
            _z: i32,
        ) -> Result<i32, PlacementQueryError> {
            Ok(self.max_y - self.min_y + 1)
        }
        fn block_survives(
            &mut self,
            _state: BlockStateId,
            _position: [i32; 3],
        ) -> Result<bool, PlacementQueryError> {
            Ok(true)
        }
    }

    #[test]
    fn a_basalt_pillar_grows_down_from_its_ceiling_to_the_floor() {
        let b = feature_blocks();
        let mut world = World::new(-64, 319);
        // Netherrack ceiling above an empty origin, a netherrack floor below.
        world.blocks.insert([0, 101, 0], b.netherrack);
        world.blocks.insert([0, 96, 0], b.netherrack);
        let mut random = LegacyRandom::new(7);
        assert!(BasaltPillarFeature
            .place(&mut world, &mut random, [0, 100, 0], b)
            .unwrap());
        // The empty column 100..=97 fills; the floor is left as netherrack.
        for y in 97..=100 {
            assert_eq!(
                world.blocks.get(&[0, y, 0]),
                Some(&b.basalt),
                "column y={y}"
            );
        }
        assert_eq!(world.blocks.get(&[0, 96, 0]), Some(&b.netherrack));
    }

    #[test]
    fn a_basalt_pillar_needs_an_empty_origin_under_a_ceiling() {
        let b = feature_blocks();
        // Empty origin, but the block above is air: refused, nothing written.
        let mut world = World::new(-64, 319);
        let mut random = LegacyRandom::new(1);
        assert!(!BasaltPillarFeature
            .place(&mut world, &mut random, [0, 100, 0], b)
            .unwrap());
        assert!(world.blocks.is_empty());
        // Filled origin under a netherrack ceiling: refused.
        world.blocks.insert([0, 100, 0], b.basalt);
        world.blocks.insert([0, 101, 0], b.netherrack);
        let mut random = LegacyRandom::new(1);
        assert!(!BasaltPillarFeature
            .place(&mut world, &mut random, [0, 100, 0], b)
            .unwrap());
        assert_eq!(world.blocks.get(&[0, 100, 0]), Some(&b.basalt));
    }

    #[test]
    fn nether_vegetation_scatters_only_above_nylium() {
        let b = feature_blocks();
        let plant = BlockStateId(40);
        // Netherrack stands in for the nylium tag's blocks.
        let nylium: BTreeSet<BlockStateId> = [b.netherrack].into_iter().collect();
        // With nylium below the origin, the spread plants at least one state.
        let mut world = World::new(-64, 319);
        world.blocks.insert([0, 99, 0], b.netherrack);
        let mut random = LegacyRandom::new(5);
        assert!(place_vegetation(
            &mut world,
            &mut random,
            [0, 100, 0],
            b,
            2,
            2,
            &nylium,
            |_, _, _| Ok(plant),
        )
        .unwrap());
        assert!(world.blocks.values().any(|state| *state == plant));
        // Without nylium below, the feature refuses before drawing a state.
        let mut world = World::new(-64, 319);
        let mut random = LegacyRandom::new(5);
        assert!(!place_vegetation(
            &mut world,
            &mut random,
            [0, 100, 0],
            b,
            2,
            2,
            &nylium,
            |_, _, _| Ok(plant),
        )
        .unwrap());
        assert!(world.blocks.is_empty());
    }
}
