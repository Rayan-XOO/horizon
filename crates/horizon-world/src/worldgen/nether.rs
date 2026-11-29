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

/// Resolve a state from the prepared registry, overriding `properties` on the
/// block's default state the way vanilla's `BlockState.setValue` does.
fn resolve_state(
    registry: &crate::registry::BlockRegistry,
    name: &str,
    properties: &[(&str, &str)],
) -> Result<BlockStateId, DecodeError> {
    let default = registry
        .default_state(name)
        .ok_or_else(|| DecodeError::Registry(format!("unknown nether feature block {name}")))?;
    let mut state = registry
        .state(default)
        .ok_or_else(|| DecodeError::Registry(format!("no state for {name}")))?
        .clone();
    for (key, value) in properties {
        state.properties.insert((*key).into(), (*value).into());
    }
    registry
        .resolve(&state)
        .map_err(|e| DecodeError::Registry(format!("nether feature state {name}: {e}")))
}

/// Every state id of the named blocks, for `BlockState.getBlock()` membership
/// tests such as `BasaltColumnsFeature.CANNOT_PLACE_ON`.
fn states_of_blocks(
    registry: &crate::registry::BlockRegistry,
    names: &[&str],
) -> BTreeSet<BlockStateId> {
    let wanted: BTreeSet<&str> = names.iter().copied().collect();
    let mut out = BTreeSet::new();
    for index in 0..registry.len() {
        let id = BlockStateId(index as u32);
        if let Some(state) = registry.state(id)
            && wanted.contains(state.name.as_str())
        {
            out.insert(id);
        }
    }
    out
}

/// `GrowingPlantHeadBlock.AGE` bounds of the two nether vine heads.
const VINE_MIN_AGE: i32 = 17;
const VINE_MAX_AGE: i32 = 25;

/// The nine `AGE` states of a vine head, indexed `age - VINE_MIN_AGE`.
fn vine_ages(
    registry: &crate::registry::BlockRegistry,
    name: &str,
) -> Result<[BlockStateId; 9], DecodeError> {
    let mut ages = [BlockStateId(0); 9];
    for (i, slot) in ages.iter_mut().enumerate() {
        *slot = resolve_state(
            registry,
            name,
            &[("age", &(VINE_MIN_AGE + i as i32).to_string())],
        )?;
    }
    Ok(ages)
}

/// The states `WeepingVinesFeature`/`TwistingVinesFeature` write, resolved once
/// at decode: the plants, their heads per age, nether wart/nylium surfaces.
#[derive(Clone, Debug)]
struct VineStates {
    head: [BlockStateId; 9],
    plant: BlockStateId,
    wart_block: BlockStateId,
    nylium: BTreeSet<BlockStateId>,
}

impl VineStates {
    fn weeping(registry: &crate::registry::BlockRegistry) -> Result<Self, DecodeError> {
        Ok(Self {
            head: vine_ages(registry, "minecraft:weeping_vines")?,
            plant: resolve_state(registry, "minecraft:weeping_vines_plant", &[])?,
            wart_block: resolve_state(registry, "minecraft:nether_wart_block", &[])?,
            nylium: states_of_blocks(registry, &["minecraft:netherrack"]),
        })
    }
    fn twisting(registry: &crate::registry::BlockRegistry) -> Result<Self, DecodeError> {
        Ok(Self {
            head: vine_ages(registry, "minecraft:twisting_vines")?,
            plant: resolve_state(registry, "minecraft:twisting_vines_plant", &[])?,
            wart_block: resolve_state(registry, "minecraft:warped_wart_block", &[])?,
            nylium: states_of_blocks(
                registry,
                &[
                    "minecraft:netherrack",
                    "minecraft:warped_nylium",
                    "minecraft:warped_wart_block",
                ],
            ),
        })
    }
}

/// The age state of a vine head (`Mth.nextInt(random, 17, 25)`).
fn vine_head_age(
    head: &[BlockStateId; 9],
    random: &mut impl RandomSource,
) -> Result<BlockStateId, horizon_core::random::InvalidBound> {
    let age = random.next_int_between_inclusive(VINE_MIN_AGE, VINE_MAX_AGE)?;
    Ok(head[(age - VINE_MIN_AGE) as usize])
}

/// `WeepingVinesFeature`: a nether wart patch and hanging weeping vines under a
/// netherrack or wart ceiling (crimson forest).
#[derive(Clone, Debug)]
pub struct WeepingVinesFeature {
    states: VineStates,
}

impl WeepingVinesFeature {
    pub(crate) fn decode(json: &str, bindings: &FeatureBlockBindings<'_>) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let kind = serde_json::from_str::<String>(required(&object, "type")?.get())?;
        if super::density::identifier(&kind)?.as_str() != "minecraft:weeping_vines" {
            return Err(DecodeError::Field("weeping vines type"));
        }
        Ok(Self {
            states: VineStates::weeping(bindings.registry())?,
        })
    }

    pub fn place<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        if !blocks.is_empty(read(world, origin)?) {
            return Ok(false);
        }
        let above = read(world, offset(origin, Direction::Up))?;
        if above != self.states.wart_block && !self.states.nylium.contains(&above) {
            return Ok(false);
        }
        self.place_roof_nether_wart(world, random, origin, blocks)?;
        self.place_roof_weeping_vines(world, random, origin, blocks)?;
        Ok(true)
    }

    fn place_roof_nether_wart<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<(), FeatureExecutionError<W::Error>> {
        write(world, origin, self.states.wart_block)?;
        for _ in 0..200 {
            let position = [
                origin[0].wrapping_add(
                    random.next_int_bound(6)? - random.next_int_bound(6)?,
                ),
                origin[1].wrapping_add(
                    random.next_int_bound(2)? - random.next_int_bound(5)?,
                ),
                origin[2].wrapping_add(
                    random.next_int_bound(6)? - random.next_int_bound(6)?,
                ),
            ];
            if !blocks.is_empty(read(world, position)?) {
                continue;
            }
            let mut count = 0;
            for direction in Direction::ALL {
                let neighbor = read(world, offset(position, direction))?;
                if neighbor == self.states.wart_block
                    || self.states.nylium.contains(&neighbor)
                {
                    count += 1;
                }
                if count > 1 {
                    break;
                }
            }
            if count == 1 {
                write(world, position, self.states.wart_block)?;
            }
        }
        Ok(())
    }

    fn place_roof_weeping_vines<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<(), FeatureExecutionError<W::Error>> {
        for _ in 0..100 {
            let position = [
                origin[0].wrapping_add(
                    random.next_int_bound(8)? - random.next_int_bound(8)?,
                ),
                origin[1].wrapping_add(
                    random.next_int_bound(2)? - random.next_int_bound(7)?,
                ),
                origin[2].wrapping_add(
                    random.next_int_bound(8)? - random.next_int_bound(8)?,
                ),
            ];
            if !blocks.is_empty(read(world, position)?) {
                continue;
            }
            let above = read(world, offset(position, Direction::Up))?;
            if above != self.states.wart_block && !self.states.nylium.contains(&above) {
                continue;
            }
            let mut height = random.next_int_between_inclusive(1, 8)?;
            if random.next_int_bound(6)? == 0 {
                height *= 2;
            }
            if random.next_int_bound(5)? == 0 {
                height = 1;
            }
            place_vine_column_down(world, random, position, height, &self.states, blocks)?;
        }
        Ok(())
    }
}

/// `WeepingVinesFeature.placeWeepingVinesColumn`: a plant per step, the head
/// (with a random age) where the column ends or the next block is not empty.
fn place_vine_column_down<W: FeatureWorld + PlacementContext>(
    world: &mut W,
    random: &mut impl RandomSource,
    start: [i32; 3],
    height: i32,
    states: &VineStates,
    blocks: FeatureBlocks,
) -> Result<(), FeatureExecutionError<W::Error>> {
    let mut position = start;
    for step in 0..=height {
        if !blocks.is_empty(read(world, position)?) {
            break;
        }
        if step == height || !blocks.is_empty(read(world, offset(position, Direction::Down))?) {
            write(world, position, vine_head_age(&states.head, random)?)?;
            break;
        }
        write(world, position, states.plant)?;
        position = offset(position, Direction::Down);
    }
    Ok(())
}

/// `WeepingVinesFeature.placeWeepingVinesColumn` going up: the plant per step,
/// the aged head where the column ends or the block above is not empty.
fn place_vine_column_up<W: FeatureWorld + PlacementContext>(
    world: &mut W,
    random: &mut impl RandomSource,
    start: [i32; 3],
    height: i32,
    states: &VineStates,
    blocks: FeatureBlocks,
) -> Result<(), FeatureExecutionError<W::Error>> {
    let mut position = start;
    for step in 1..=height {
        if !blocks.is_empty(read(world, position)?) {
            break;
        }
        if step == height || !blocks.is_empty(read(world, offset(position, Direction::Up))?) {
            write(world, position, vine_head_age(&states.head, random)?)?;
            break;
        }
        write(world, position, states.plant)?;
        position = offset(position, Direction::Up);
    }
    Ok(())
}

/// `TwistingVinesFeature`: twisted vines growing up from netherrack or warped
/// surfaces (warped forest), scattered over a spread box.
#[derive(Clone, Debug)]
pub struct TwistingVinesFeature {
    states: VineStates,
    spread_width: i32,
    spread_height: i32,
    max_height: i32,
}

impl TwistingVinesFeature {
    pub(crate) fn decode(json: &str, bindings: &FeatureBlockBindings<'_>) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let kind = serde_json::from_str::<String>(required(&object, "type")?.get())?;
        if super::density::identifier(&kind)?.as_str() != "minecraft:twisting_vines" {
            return Err(DecodeError::Field("twisting vines type"));
        }
        // TwistingVinesConfig: spread width/height positive, max height positive.
        let spread_width = int_range(required(&object, "spread_width")?, "spread_width", 1, i32::MAX)?;
        let spread_height =
            int_range(required(&object, "spread_height")?, "spread_height", 1, i32::MAX)?;
        let max_height = int_range(required(&object, "max_height")?, "max_height", 1, i32::MAX)?;
        Ok(Self {
            states: VineStates::twisting(bindings.registry())?,
            spread_width,
            spread_height,
            max_height,
        })
    }

    pub fn place<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        if self.is_invalid_placement_location(world, origin, blocks)? {
            return Ok(false);
        }
        let width = self.spread_width;
        let height = self.spread_height;
        for _ in 0..width.wrapping_mul(width) {
            let mut position = [
                origin[0].wrapping_add(random.next_int_between_inclusive(-width, width)?),
                origin[1].wrapping_add(random.next_int_between_inclusive(-height, height)?),
                origin[2].wrapping_add(random.next_int_between_inclusive(-width, width)?),
            ];
            if !self.find_first_air_block_above_ground(world, &mut position, blocks)?
                || self.is_invalid_placement_location(world, position, blocks)?
            {
                continue;
            }
            // Mth.nextInt returns the lower bound without drawing when the bounds match.
            let mut column_height = if self.max_height == 1 {
                1
            } else {
                random.next_int_between_inclusive(1, self.max_height)?
            };
            if random.next_int_bound(6)? == 0 {
                column_height = column_height.wrapping_mul(2);
            }
            if random.next_int_bound(5)? == 0 {
                column_height = 1;
            }
            place_vine_column_up(world, random, position, column_height, &self.states, blocks)?;
        }
        Ok(true)
    }

    /// `findFirstAirBlockAboveGround`: drops through air until a non-air block,
    /// then rises one to the first air cell. `false` when the drop leaves the
    /// build height.
    fn find_first_air_block_above_ground<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        position: &mut [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        loop {
            position[1] = position[1].wrapping_sub(1);
            if world
                .outside_build_height(position[1])
                .map_err(FeatureExecutionError::Query)?
            {
                return Ok(false);
            }
            if !blocks.is_empty(read(world, *position)?) {
                break;
            }
        }
        position[1] = position[1].wrapping_add(1);
        Ok(true)
    }

    fn is_invalid_placement_location<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        position: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        if !blocks.is_empty(read(world, position)?) {
            return Ok(true);
        }
        let below = read(world, offset(position, Direction::Down))?;
        Ok(!self.states.nylium.contains(&below))
    }
}

/// The blocks `BasaltColumnsFeature` refuses to grow a column out of.
const CANNOT_PLACE_ON: [&str; 10] = [
    "minecraft:lava",
    "minecraft:bedrock",
    "minecraft:magma_block",
    "minecraft:soul_sand",
    "minecraft:nether_bricks",
    "minecraft:nether_brick_fence",
    "minecraft:nether_brick_stairs",
    "minecraft:nether_wart",
    "minecraft:chest",
    "minecraft:spawner",
];

/// `BasaltColumnsFeature`: basalt columns rising from the nether floor in
/// clusters of varying size around the origin.
#[derive(Clone, Debug)]
pub struct BasaltColumnsFeature {
    height: super::value_provider::IntProvider,
    reach: super::value_provider::IntProvider,
    basalt: BlockStateId,
    basalt_states: BTreeSet<BlockStateId>,
    lava: BTreeSet<BlockStateId>,
    cannot_place_on: BTreeSet<BlockStateId>,
}

impl BasaltColumnsFeature {
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
        remaining: &mut usize,
    ) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let kind = serde_json::from_str::<String>(required(&object, "type")?.get())?;
        if super::density::identifier(&kind)?.as_str() != "minecraft:basalt_columns" {
            return Err(DecodeError::Field("basalt columns type"));
        }
        let registry = bindings.registry();
        let height =
            super::value_provider::IntProvider::decode(required(&object, "height")?, 0, remaining)?;
        let reach =
            super::value_provider::IntProvider::decode(required(&object, "reach")?, 0, remaining)?;
        Ok(Self {
            height,
            reach,
            basalt: resolve_state(registry, "minecraft:basalt", &[])?,
            basalt_states: states_of_blocks(registry, &["minecraft:basalt"]),
            lava: states_of_blocks(registry, &["minecraft:lava"]),
            cannot_place_on: states_of_blocks(registry, &CANNOT_PLACE_ON),
        })
    }

    pub fn place<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        let sea_level = world.sea_level().map_err(FeatureExecutionError::Query)?;
        if !self.can_place_at(world, sea_level, origin, blocks)? {
            return Ok(false);
        }
        let max_column = self.height.sample(random)?;
        let clustered = random.next_float() < 0.9;
        let reach = max_column.min(if clustered { 5 } else { 8 });
        let count = if clustered { 50 } else { 15 };
        let mut placed = false;
        // BlockPos.randomBetweenClosed: `count` positions, x/y/z each drawn from
        // the closed box around the origin (y fixed at the origin's y).
        let x_width = (origin[0] + reach) - (origin[0] - reach) + 1;
        // `randomBetweenClosed` fixes y to the origin's y (`y1 - y0 + 1 == 1`),
        // but still draws one bound for it, so the RNG order matches vanilla.
        let y_width = 1;
        let z_width = (origin[2] + reach) - (origin[2] - reach) + 1;
        for _ in 0..count {
            let x = (origin[0] - reach) + random.next_int_bound(x_width)?;
            let y = origin[1] + random.next_int_bound(y_width)?;
            let z = (origin[2] - reach) + random.next_int_bound(z_width)?;
            let column_height = max_column - manhattan([x, y, z], origin);
            if column_height >= 0 {
                let column_reach = self.reach.sample(random)?;
                placed |= self.place_column(
                    world,
                    sea_level,
                    [x, y, z],
                    column_height,
                    column_reach,
                    blocks,
                )?;
            }
        }
        Ok(placed)
    }

    /// `placeColumn`: searches a square around `at` for a surface and
    /// tapers column height by Manhattan distance from `at`.
    fn place_column<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        sea_level: i32,
        at: [i32; 3],
        height: i32,
        reach: i32,
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        let mut placed = false;
        let x0 = at[0] - reach;
        let x1 = at[0] + reach;
        let z0 = at[2] - reach;
        let z1 = at[2] + reach;
        // BlockPos.betweenClosed: x fastest, then z.
        for z in z0..=z1 {
            for x in x0..=x1 {
                let cell = [x, at[1], z];
                let distance = manhattan(cell, at);
                let surface = if self.is_air_or_lava_ocean(world, sea_level, cell, blocks)? {
                    self.find_surface(world, sea_level, cell, distance, blocks)?
                } else {
                    self.find_air(world, cell, distance, blocks)?
                };
                let Some(mut position) = surface else {
                    continue;
                };
                let mut remaining = height - distance / 2;
                while remaining >= 0 {
                    if self.is_air_or_lava_ocean(world, sea_level, position, blocks)? {
                        // Feature.setBlock uses UPDATE_NEIGHBORS | UPDATE_CLIENTS.
                        world
                            .set_block(position, self.basalt, 3)
                            .map_err(|e| FeatureExecutionError::Basic(FeatureError::World(e)))?;
                        position = offset(position, Direction::Up);
                        placed = true;
                    } else if !self.basalt_states.contains(&read(world, position)?) {
                        break;
                    } else {
                        position = offset(position, Direction::Up);
                    }
                    remaining -= 1;
                }
            }
        }
        Ok(placed)
    }

    fn find_surface<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        sea_level: i32,
        mut position: [i32; 3],
        mut distance: i32,
        blocks: FeatureBlocks,
    ) -> Result<Option<[i32; 3]>, FeatureExecutionError<W::Error>> {
        let min_y = world.min_y().map_err(FeatureExecutionError::Query)?;
        while position[1] > min_y.wrapping_add(1) && distance > 0 {
            distance -= 1;
            if self.can_place_at(world, sea_level, position, blocks)? {
                return Ok(Some(position));
            }
            position = offset(position, Direction::Down);
        }
        Ok(None)
    }

    fn can_place_at<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        sea_level: i32,
        position: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        if !self.is_air_or_lava_ocean(world, sea_level, position, blocks)? {
            return Ok(false);
        }
        let below = read(world, offset(position, Direction::Down))?;
        Ok(!blocks.is_empty(below) && !self.cannot_place_on.contains(&below))
    }

    fn find_air<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        mut position: [i32; 3],
        mut distance: i32,
        blocks: FeatureBlocks,
    ) -> Result<Option<[i32; 3]>, FeatureExecutionError<W::Error>> {
        let max_y = world.max_y().map_err(FeatureExecutionError::Query)?;
        while position[1] <= max_y && distance > 0 {
            distance -= 1;
            let state = read(world, position)?;
            if self.cannot_place_on.contains(&state) {
                return Ok(None);
            }
            if blocks.is_empty(state) {
                return Ok(Some(position));
            }
            position = offset(position, Direction::Up);
        }
        Ok(None)
    }

    /// `isAirOrLavaOcean`: air, or lava at or below sea level.
    fn is_air_or_lava_ocean<W: FeatureWorld + PlacementContext>(
        &self,
        world: &mut W,
        sea_level: i32,
        position: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureExecutionError<W::Error>> {
        let state = read(world, position)?;
        Ok(blocks.is_empty(state) || (position[1] <= sea_level && self.lava.contains(&state)))
    }
}

/// `BlockPos.distManhattan`.
fn manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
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
        writes: Vec<([i32; 3], BlockStateId, i32)>,
        min_y: i32,
        max_y: i32,
        sea_level: i32,
    }
    impl World {
        fn new(min_y: i32, max_y: i32) -> Self {
            Self {
                blocks: BTreeMap::new(),
                writes: Vec::new(),
                min_y,
                max_y,
                sea_level: 63,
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
            flags: i32,
        ) -> Result<bool, Self::Error> {
            self.blocks.insert(position, state);
            self.writes.push((position, state, flags));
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
        fn sea_level(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.sea_level)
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

    fn vine_states(head_base: u32) -> VineStates {
        let mut head = [BlockStateId(0); 9];
        for (i, slot) in head.iter_mut().enumerate() {
            *slot = BlockStateId(head_base + i as u32);
        }
        VineStates {
            head,
            plant: BlockStateId(50),
            wart_block: BlockStateId(51),
            nylium: BTreeSet::new(),
        }
    }

    #[test]
    fn a_weeping_vine_column_ends_in_an_aged_head_on_air_below() {
        let b = feature_blocks();
        let states = vine_states(100);
        let mut world = World::new(-64, 319);
        // Empty column from y=99 down; the floor at 95 stops a 4-long column.
        world.blocks.insert([0, 95, 0], b.netherrack);
        let mut random = LegacyRandom::new(3);
        place_vine_column_down(&mut world, &mut random, [0, 99, 0], 4, &states, b).unwrap();
        // 99..=96 are plants; 95 is taken by the floor so 96 gets the head.
        assert_eq!(world.blocks.get(&[0, 99, 0]), Some(&states.plant));
        assert_eq!(world.blocks.get(&[0, 98, 0]), Some(&states.plant));
        assert_eq!(world.blocks.get(&[0, 97, 0]), Some(&states.plant));
        let head = world.blocks.get(&[0, 96, 0]).copied().unwrap();
        assert!(
            states.head.contains(&head),
            "the column ends in one of the aged heads"
        );
    }

    #[test]
    fn a_twisting_vine_column_grows_up_from_the_floor_to_an_aged_head() {
        let b = feature_blocks();
        let states = vine_states(200);
        let mut world = World::new(-64, 319);
        // Ceiling at y=102 caps a tall column; it ends just below it.
        world.blocks.insert([0, 102, 0], b.netherrack);
        let mut random = LegacyRandom::new(9);
        place_vine_column_up(&mut world, &mut random, [0, 99, 0], 8, &states, b).unwrap();
        assert_eq!(world.blocks.get(&[0, 99, 0]), Some(&states.plant));
        assert_eq!(world.blocks.get(&[0, 100, 0]), Some(&states.plant));
        let head = world.blocks.get(&[0, 101, 0]).copied().unwrap();
        assert!(
            states.head.contains(&head),
            "the column tops out in one of the aged heads"
        );
        assert_eq!(world.blocks.get(&[0, 102, 0]), Some(&b.netherrack));
    }

    #[test]
    fn nether_vines_match_vanilla_1_21_11_placement() {
        // Java 1.21.11, using the regular twisting and bonemeal configs,
        // a single-height config, and weeping vines. The CRC32 covers the
        // ordered writes as x, y, z, state code and flags in little endian.
        let cases = [
            (
                (8, 4, 8),
                0,
                32,
                true,
                114,
                0x5ad9_dc66,
                2100752566876840588,
            ),
            (
                (8, 4, 8),
                -1,
                32,
                true,
                128,
                0x50a6_4dbe,
                7265049361079801101,
            ),
            ((3, 1, 2), 7, 32, true, 6, 0x484b_5f15, -5290258581761709420),
            ((8, 4, 8), 0, 31, false, 0, 0, -4962768465676381896),
            (
                (0, 0, 0),
                0,
                32,
                true,
                54,
                0xf9c9_1909,
                -4217358927821220337,
            ),
            (
                (0, 0, 0),
                -1,
                32,
                true,
                85,
                0xf417_209a,
                -7097535253729907808,
            ),
            ((0, 0, 0), 5, 33, false, 0, 0, -4971030886054769832),
            ((4, 3, 1), 9, 32, true, 10, 0x8160_ea70, 6068654605194823765),
        ];
        let blocks = feature_blocks();
        let warped_nylium = BlockStateId(60);
        let warped_wart = BlockStateId(61);
        for ((width, spread_height, max_height), seed, y, placed, count, crc, next) in cases {
            let mut states = vine_states(100);
            let weeping = width == 0;
            states.nylium.insert(blocks.netherrack);
            if !weeping {
                states.nylium.extend([warped_nylium, warped_wart]);
            }

            let mut world = World::new(0, 127);
            for x in -9i32..=9 {
                for z in -9i32..=9 {
                    for y in 0..=127 {
                        let state = if weeping {
                            let ceiling = 33 + (x + z).rem_euclid(3);
                            if y >= ceiling || y <= 24 {
                                if x < 0 {
                                    states.wart_block
                                } else {
                                    blocks.netherrack
                                }
                            } else {
                                blocks.airs[1]
                            }
                        } else if y <= 31 + (x - z).rem_euclid(3) {
                            match (x, z) {
                                (1, _) => blocks.stone,
                                (x, _) if x < 0 => warped_nylium,
                                (_, z) if z < 0 => warped_wart,
                                _ => blocks.netherrack,
                            }
                        } else {
                            blocks.airs[1]
                        };
                        world.blocks.insert([x, y, z], state);
                    }
                }
            }

            let mut random = LegacyRandom::new(seed);
            let origin = [0, y, 0];
            let actual = if weeping {
                WeepingVinesFeature {
                    states: states.clone(),
                }
                .place(&mut world, &mut random, origin, blocks)
            } else {
                TwistingVinesFeature {
                    states: states.clone(),
                    spread_width: width,
                    spread_height,
                    max_height,
                }
                .place(&mut world, &mut random, origin, blocks)
            }
            .unwrap();
            let mut writes = flate2::Crc::new();
            for ([x, y, z], state, flags) in &world.writes {
                let code = if *state == states.plant {
                    -1
                } else if weeping && *state == states.wart_block {
                    -2
                } else {
                    let index = states.head.iter().position(|head| head == state).unwrap();
                    17 + index as i32
                };
                for value in [*x, *y, *z, code, *flags] {
                    writes.update(&value.to_le_bytes());
                }
            }
            assert_eq!(
                (actual, world.writes.len(), writes.sum(), random.next_long()),
                (placed, count, crc, next),
                "config ({width}, {spread_height}, {max_height}), seed {seed}, y {y}",
            );
        }
    }

    #[test]
    fn basalt_columns_match_vanilla_1_21_11_placement() {
        use super::super::value_provider::IntProvider;

        // Java 1.21.11 BasaltColumnsFeature, using the small and large vanilla
        // configs. CRC32 covers x, y, z and write flags in little-endian order.
        let cases = [
            (false, "terraces", 0, 29, 0x2335_b880, -200753079219431109),
            (false, "terraces", -1, 10, 0x41b8_af9b, -7713520685847431581),
            (false, "lava", 1, 61, 0xd37f_7b82, -3622597253628401501),
            (false, "lava", 4, 37, 0xbd66_892b, 7075605069292891201),
            (false, "blocked", 0, 0, 0, -4962768465676381896),
            (true, "terraces", 1, 637, 0x9f0b_a12a, -8747604696548387510),
            (
                true,
                "terraces",
                -1,
                1088,
                0x7d17_90f6,
                -2181705388410072586,
            ),
            (true, "lava", 0, 263, 0x97b9_209f, -3034374697888188410),
            (true, "lava", 4, 250, 0xba15_46d8, 2291576195070775707),
        ];
        let blocks = feature_blocks();
        let horizontal_basalt = BlockStateId(33);
        let flowing_lava = BlockStateId(34);
        let magma = BlockStateId(35);
        for (large, terrain, seed, count, expected_crc, next_long) in cases {
            let mut world = World::new(0, 127);
            world.sea_level = 32;
            for x in -12i32..=12 {
                for z in -12i32..=12 {
                    let floor = match terrain {
                        "terraces" => 30 + (x - z).rem_euclid(4),
                        _ => 30,
                    };
                    for y in 29..=floor.max(world.sea_level) + 2 {
                        let state = match terrain {
                            "blocked" if [x, y, z] == [0, floor, 0] => magma,
                            "terraces" if x == 1 && (32..=34).contains(&y) => horizontal_basalt,
                            _ if y <= floor => blocks.netherrack,
                            "lava" if y <= world.sea_level => flowing_lava,
                            _ => continue,
                        };
                        world.blocks.insert([x, y, z], state);
                    }
                }
            }
            let (height, reach) = if large {
                (
                    IntProvider::Uniform { min: 5, max: 10 },
                    IntProvider::Uniform { min: 2, max: 3 },
                )
            } else {
                (
                    IntProvider::Uniform { min: 1, max: 4 },
                    IntProvider::Constant(1),
                )
            };
            let feature = BasaltColumnsFeature {
                height,
                reach,
                basalt: blocks.basalt,
                basalt_states: BTreeSet::from([blocks.basalt, horizontal_basalt]),
                lava: BTreeSet::from([flowing_lava]),
                cannot_place_on: BTreeSet::from([flowing_lava, magma]),
            };
            let mut random = LegacyRandom::new(seed);
            let placed = feature
                .place(&mut world, &mut random, [0, 31, 0], blocks)
                .unwrap();
            let mut crc = flate2::Crc::new();
            for ([x, y, z], state, flags) in &world.writes {
                assert_eq!(*state, blocks.basalt);
                for value in [x, y, z, flags] {
                    crc.update(&value.to_le_bytes());
                }
            }
            assert_eq!(
                (placed, world.writes.len(), crc.sum(), random.next_long()),
                (count != 0, count, expected_crc, next_long),
                "large={large}, terrain={terrain}, seed={seed}",
            );
        }
    }
}
