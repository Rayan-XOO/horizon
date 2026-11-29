//! The 1.21.11 native features 26.3 expresses as compositions: seagrass, kelp,
//! sea pickles and the desert well. Their configs are the small `fac` records
//! the 1.21.11 feature classes carry, not the nested placed features 26.3 uses.
use super::{
    DecodeError, Object,
    block_feature::FeatureBlockBindings,
    feature::FeatureWorld,
    feature_graph::FeatureExecutionError,
    placement::{PlacementContext, PlacementQueryError},
    required,
    tree::{TreeResult, read, write},
    tree_blocks::{self as tb, TreeBlocks},
};
use crate::{
    heightmap::HeightmapType,
    registry::{BlockRegistry, BlockStateId},
};
use horizon_core::{
    geometry::Direction,
    random::{InvalidBound, RandomSource},
};
use std::{collections::BTreeSet, sync::Arc};

fn query<E>(error: PlacementQueryError) -> FeatureExecutionError<E> {
    FeatureExecutionError::Query(error)
}

fn rng<E>(error: InvalidBound) -> FeatureExecutionError<E> {
    FeatureExecutionError::Random(error)
}

/// The surfaces the marine features read: water for the plants, plus the
/// desert well's sand, sandstone and its block entity.
#[derive(Clone, Debug)]
pub struct MarineBlocks {
    pub(crate) water: BlockStateId,
    water_states: Arc<BTreeSet<BlockStateId>>,
    pub(crate) seagrass: BlockStateId,
    pub(crate) tall_seagrass_lower: BlockStateId,
    pub(crate) tall_seagrass_upper: BlockStateId,
    /// KELP's AGE 0..=25 states, indexed by age.
    pub(crate) kelp_ages: [BlockStateId; 26],
    pub(crate) kelp_plant: BlockStateId,
    pub(crate) sea_pickle: [BlockStateId; 4],
    pub(crate) sand: BlockStateId,
    pub(crate) sandstone: BlockStateId,
    pub(crate) sandstone_slab: BlockStateId,
    pub(crate) suspicious_sand: BlockStateId,
}

fn state<E>(registry: &BlockRegistry, name: &str) -> TreeResult<BlockStateId, E> {
    registry
        .default_state(name)
        .ok_or(FeatureExecutionError::InvalidState)
}

fn with_property<E>(
    registry: &BlockRegistry,
    name: &str,
    property: &str,
    values: &[&str],
) -> TreeResult<Vec<BlockStateId>, E> {
    let base = registry
        .default_state(name)
        .ok_or(FeatureExecutionError::InvalidState)?;
    values
        .iter()
        .map(|value| {
            let mut state = registry.state(base).unwrap().clone();
            state
                .properties
                .insert(property.to_owned(), (*value).to_owned());
            registry
                .id(&state)
                .ok_or(FeatureExecutionError::InvalidState)
        })
        .collect()
}

impl MarineBlocks {
    fn from_bindings<E>(bindings: &FeatureBlockBindings<'_>) -> TreeResult<Self, E> {
        let registry = bindings.registry();
        // TALL_SEAGRASS has `half` lower/upper; decode each half directly.
        let halves = with_property::<E>(
            registry,
            "minecraft:tall_seagrass",
            "half",
            &["lower", "upper"],
        )?;
        // SEA_PICKLE pickles 1..=4, waterlogged true.
        let pickles = with_property::<E>(
            registry,
            "minecraft:sea_pickle",
            "pickles",
            &["1", "2", "3", "4"],
        )?;
        // KELP AGE 0..=25.
        let ages = with_property::<E>(
            registry,
            "minecraft:kelp",
            "age",
            &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
            ],
        )?;
        let mut kelp_ages = [halves[0]; 26];
        kelp_ages.copy_from_slice(&ages);
        Ok(Self {
            water: state::<E>(registry, "minecraft:water")?,
            water_states: bindings
                .blocks
                .get("minecraft:water")
                .cloned()
                .ok_or(FeatureExecutionError::InvalidState)?,
            seagrass: state::<E>(registry, "minecraft:seagrass")?,
            tall_seagrass_lower: halves[0],
            tall_seagrass_upper: halves[1],
            kelp_ages,
            kelp_plant: state::<E>(registry, "minecraft:kelp_plant")?,
            sea_pickle: [pickles[0], pickles[1], pickles[2], pickles[3]],
            sand: state::<E>(registry, "minecraft:sand")?,
            sandstone: state::<E>(registry, "minecraft:sandstone")?,
            sandstone_slab: state::<E>(registry, "minecraft:sandstone_slab")?,
            suspicious_sand: state::<E>(registry, "minecraft:suspicious_sand")?,
        })
    }

    fn kelp_with_age(&self, age: i32) -> BlockStateId {
        self.kelp_ages[age.clamp(0, 25) as usize]
    }

    fn sea_pickle_count(&self, count: i32) -> BlockStateId {
        // pickles 1..=4 map to the four decoded states, clamped like the block's codec.
        self.sea_pickle[(count.clamp(1, 4) - 1) as usize]
    }

    fn is_water(&self, state: BlockStateId) -> bool {
        self.water_states.contains(&state)
    }

    /// `Blocks.KELP` matches any of its AGE states, like vanilla's `.is(KELP)`.
    fn is_kelp(&self, state: BlockStateId) -> bool {
        self.kelp_ages.contains(&state)
    }
}

/// `SeagrassFeature` (`fac` probability record).
#[derive(Clone, Debug)]
pub struct SeagrassFeature {
    probability: f32,
    blocks: Arc<MarineBlocks>,
}

impl SeagrassFeature {
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let probability = super::number_text(required(&object, "probability")?)?
            .parse::<f32>()
            .map_err(|_| DecodeError::Field("seagrass probability"))?;
        if !(0.0..=1.0).contains(&probability) {
            return Err(DecodeError::Field("seagrass probability"));
        }
        let blocks = Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(bindings)
                .map_err(|_| DecodeError::Field("seagrass blocks"))?,
        );
        Ok(Self {
            probability,
            blocks,
        })
    }

    pub(crate) fn place<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
    ) -> TreeResult<bool, W::Error> {
        let dx = random.next_int_bound(8).map_err(rng)? - random.next_int_bound(8).map_err(rng)?;
        let dz = random.next_int_bound(8).map_err(rng)? - random.next_int_bound(8).map_err(rng)?;
        let floor = world
            .height(HeightmapType::OceanFloor, origin[0] + dx, origin[2] + dz)
            .map_err(query)?;
        let pos = [origin[0] + dx, floor, origin[2] + dz];
        if !self.blocks.is_water(read(world, pos)?) {
            return Ok(false);
        }
        let mut placed = false;
        let tall = random.next_double() < f64::from(self.probability);
        let base = if tall {
            // The lower half; the upper only if the cell above is water too.
            self.blocks.tall_seagrass_lower
        } else {
            self.blocks.seagrass
        };
        let survives = world.block_survives(base, pos).map_err(query)?;
        if survives {
            if tall {
                let above = [pos[0], pos[1] + 1, pos[2]];
                if self.blocks.is_water(read(world, above)?) {
                    write(world, pos, self.blocks.tall_seagrass_lower, 2)?;
                    write(world, above, self.blocks.tall_seagrass_upper, 2)?;
                }
            } else {
                write(world, pos, self.blocks.seagrass, 2)?;
            }
            placed = true;
        }
        Ok(placed)
    }
}

/// `KelpFeature`.
#[derive(Clone, Debug)]
pub struct KelpFeature {
    blocks: Arc<MarineBlocks>,
}

impl KelpFeature {
    pub(crate) fn decode(
        _json: &str,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Self, DecodeError> {
        let blocks = Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(bindings)
                .map_err(|_| DecodeError::Field("kelp blocks"))?,
        );
        Ok(Self { blocks })
    }

    pub(crate) fn place<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
    ) -> TreeResult<bool, W::Error> {
        let y = world
            .height(HeightmapType::OceanFloor, origin[0], origin[2])
            .map_err(query)?;
        let mut pos = [origin[0], y, origin[2]];
        if !self.blocks.is_water(read(world, pos)?) {
            return Ok(false);
        }
        let mut placed = 0;
        let height = 1 + random.next_int_bound(10).map_err(rng)?;
        let mut i = 0;
        while i <= height {
            let here = read(world, pos)?;
            let above = read(world, [pos[0], pos[1] + 1, pos[2]])?;
            if self.blocks.is_water(here)
                && self.blocks.is_water(above)
                && world
                    .block_survives(self.blocks.kelp_plant, pos)
                    .map_err(query)?
            {
                if i == height {
                    let age = random.next_int_bound(4).map_err(rng)? + 20;
                    let kelp = self.blocks.kelp_with_age(age);
                    write(world, pos, kelp, 2)?;
                    placed += 1;
                } else {
                    write(world, pos, self.blocks.kelp_plant, 2)?;
                }
            } else if i > 0 {
                // Vanilla checks `canSurvive(KELP)` at `pos - 1` and that the
                // block two below (`pos - 2`) is not a KELP block.
                let below = [pos[0], pos[1] - 1, pos[2]];
                let two_below = read(world, [below[0], below[1] - 1, below[2]])?;
                if world
                    .block_survives(self.blocks.kelp_ages[0], below)
                    .map_err(query)?
                    && !self.blocks.is_kelp(two_below)
                {
                    let age = random.next_int_bound(4).map_err(rng)? + 20;
                    let kelp = self.blocks.kelp_with_age(age);
                    write(world, below, kelp, 2)?;
                    placed += 1;
                }
                break;
            }
            pos = [pos[0], pos[1] + 1, pos[2]];
            i += 1;
        }
        Ok(placed > 0)
    }
}

/// `SeaPickleFeature` (`count` uniform int 0..=256).
#[derive(Clone, Debug)]
pub struct SeaPickleFeature {
    count: super::value_provider::IntProvider,
    blocks: Arc<MarineBlocks>,
}

impl SeaPickleFeature {
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        let count =
            super::value_provider::IntProvider::from_json(required(&object, "count")?.get())?;
        let bounds = count.bounds();
        if bounds[0] < 0 || bounds[1] > 256 {
            return Err(DecodeError::Field("sea pickle count"));
        }
        let blocks = Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(bindings)
                .map_err(|_| DecodeError::Field("sea pickle blocks"))?,
        );
        Ok(Self { count, blocks })
    }

    pub(crate) fn place<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
    ) -> TreeResult<bool, W::Error> {
        let mut placed = 0;
        let draws = self.count.sample(random).map_err(rng)?;
        for _ in 0..draws {
            let dx =
                random.next_int_bound(8).map_err(rng)? - random.next_int_bound(8).map_err(rng)?;
            let dz =
                random.next_int_bound(8).map_err(rng)? - random.next_int_bound(8).map_err(rng)?;
            let floor = world
                .height(HeightmapType::OceanFloor, origin[0] + dx, origin[2] + dz)
                .map_err(query)?;
            let pos = [origin[0] + dx, floor, origin[2] + dz];
            let count = random.next_int_bound(4).map_err(rng)? + 1;
            let state = self.blocks.sea_pickle_count(count);
            if self.blocks.is_water(read(world, pos)?)
                && world.block_survives(state, pos).map_err(query)?
            {
                write(world, pos, state, 2)?;
                placed += 1;
            }
        }
        Ok(placed > 0)
    }
}
/// `DesertWellFeature`: a five-by-five sandstone well over a sand floor, its
/// four corner pillars topped with sandstone slabs, and two suspicious-sand
/// spots with the desert well's archaeology loot.
#[derive(Clone, Debug)]
pub struct DesertWellFeature {
    blocks: Arc<MarineBlocks>,
    tree: Arc<TreeBlocks>,
}

impl DesertWellFeature {
    pub(crate) fn decode(
        _json: &str,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Self, DecodeError> {
        let blocks = Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(bindings)
                .map_err(|_| DecodeError::Field("desert well blocks"))?,
        );
        Ok(Self {
            blocks,
            tree: bindings.tree_blocks()?,
        })
    }

    pub(crate) fn place<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
    ) -> TreeResult<bool, W::Error> {
        // Vanilla starts one above the origin and walks down through air.
        let mut p = [origin[0], origin[1] + 1, origin[2]];
        let min_y = world.min_y().map_err(query)?;
        while self.tree.is_air(read(world, p)?) && p[1] > min_y + 2 {
            p = [p[0], p[1] - 1, p[2]];
        }
        if read(world, p)? != self.blocks.sand {
            return Ok(false);
        }
        // No space when the four cells two below the 5x5 are not all air.
        for dx in -2..=2 {
            for dz in -2..=2 {
                let a = self
                    .tree
                    .is_air(read(world, [p[0] + dx, p[1] - 1, p[2] + dz])?);
                let b = self
                    .tree
                    .is_air(read(world, [p[0] + dx, p[1] - 2, p[2] + dz])?);
                if a && b {
                    return Ok(false);
                }
            }
        }
        // Two sandstone layers under the walls.
        for dy in -2..=0 {
            for dx in -2..=2 {
                for dz in -2..=2 {
                    write(
                        world,
                        [p[0] + dx, p[1] + dy, p[2] + dz],
                        self.blocks.sandstone,
                        2,
                    )?;
                }
            }
        }
        // The water basin at the top of the sand layers and its neighbours.
        write(world, p, self.blocks.water, 2)?;
        for dir in tb::HORIZONTAL {
            write(world, tb::relative(p, dir, 1), self.blocks.water, 2)?;
        }
        // One sand block ring under the water.
        let below = [p[0], p[1] - 1, p[2]];
        write(world, below, self.blocks.sand, 2)?;
        for dir in tb::HORIZONTAL {
            write(world, tb::relative(below, dir, 1), self.blocks.sand, 2)?;
        }
        // The rim of sandstone one up.
        for dx in -2..=2 {
            for dz in -2..=2 {
                if dx == -2 || dx == 2 || dz == -2 || dz == 2 {
                    write(
                        world,
                        [p[0] + dx, p[1] + 1, p[2] + dz],
                        self.blocks.sandstone,
                        2,
                    )?;
                }
            }
        }
        // Slab corners of the rim.
        for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
            write(
                world,
                [p[0] + dx, p[1] + 1, p[2] + dz],
                self.blocks.sandstone_slab,
                2,
            )?;
        }
        // The roof: sandstone centre, slab ring around it at one above the rim.
        for dx in -1..=1 {
            for dz in -1..=1 {
                let state = if dx == 0 && dz == 0 {
                    self.blocks.sandstone
                } else {
                    self.blocks.sandstone_slab
                };
                write(world, [p[0] + dx, p[1] + 4, p[2] + dz], state, 2)?;
            }
        }
        // Corner pillars up to the roof.
        for dy in 1..=3 {
            for (dx, dz) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                write(
                    world,
                    [p[0] + dx, p[1] + dy, p[2] + dz],
                    self.blocks.sandstone,
                    2,
                )?;
            }
        }
        // Two suspicious-sand spots: vanilla picks a random one of the five
        // spots around the origin twice, the first below one, the second
        // below two (`Util.getRandom` = `nextInt(len)`).
        let spots = [
            p,
            tb::relative(p, Direction::East, 1),
            tb::relative(p, Direction::South, 1),
            tb::relative(p, Direction::West, 1),
            tb::relative(p, Direction::North, 1),
        ];
        let first = random.next_int_bound(spots.len() as i32).map_err(rng)? as usize;
        let second = random.next_int_bound(spots.len() as i32).map_err(rng)? as usize;
        self.loot_spot(
            world,
            random,
            [spots[first][0], spots[first][1] - 1, spots[first][2]],
        )?;
        self.loot_spot(
            world,
            random,
            [spots[second][0], spots[second][1] - 2, spots[second][2]],
        )?;
        Ok(true)
    }

    fn loot_spot<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        pos: [i32; 3],
    ) -> TreeResult<(), W::Error> {
        write(world, pos, self.blocks.suspicious_sand, 3)?;
        world
            .set_block_entity_loot_table(pos, "minecraft:archaeology/desert_well", random)
            .map_err(query)?;
        Ok(())
    }
}

/// Every distinct block in `tag`, as its default state, in registry order: the
/// order `getRandomElementOf` (a uniform pick over the tag's holders) sees.
fn tag_default_states<E>(
    bindings: &FeatureBlockBindings<'_>,
    tag: &str,
) -> TreeResult<Vec<BlockStateId>, E> {
    let registry = bindings.registry();
    let states = bindings
        .tags
        .get(tag)
        .ok_or(FeatureExecutionError::InvalidState)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for &state in states.iter() {
        let Some(name) = registry.state(state).map(|s| s.name.clone()) else {
            continue;
        };
        if !seen.insert(name.clone()) {
            continue;
        }
        let default = registry
            .default_state(&name)
            .ok_or(FeatureExecutionError::InvalidState)?;
        out.push(default);
    }
    Ok(out)
}

/// `CoralTreeFeature`, `CoralClawFeature` and `CoralMushroomFeature` with the
/// 1.21.11 empty config: they pick a random `coral_blocks` block, then decorate
/// with `corals`, `wall_corals` and sea pickles (`CoralFeature.placeCoralBlock`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum CoralShape {
    Tree,
    Claw,
    Mushroom,
}

#[derive(Clone, Debug)]
pub struct Coral1211Feature {
    shape: CoralShape,
    coral_blocks: Vec<BlockStateId>,
    corals: Vec<BlockStateId>,
    wall_corals: Vec<BlockStateId>,
    sea_pickle: BlockStateId,
    water_states: Arc<BTreeSet<BlockStateId>>,
    tree: Arc<TreeBlocks>,
}

impl Coral1211Feature {
    pub(crate) fn decode(
        json: &str,
        bindings: &FeatureBlockBindings<'_>,
        kind: CoralShape,
    ) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        // The 1.21.11 config is empty (NoneFeatureConfiguration); the 26.3 nested
        // form is handled by `vegetation::CoralFeature`.
        if object.contains_key("feature") {
            return Err(DecodeError::Field("coral feature"));
        }
        let blocks = MarineBlocks::from_bindings::<std::convert::Infallible>(bindings)
            .map_err(|_| DecodeError::Field("coral blocks"))?;
        let coral_blocks =
            tag_default_states::<std::convert::Infallible>(bindings, "minecraft:coral_blocks")
                .map_err(|_| DecodeError::Field("coral blocks tag"))?;
        let corals = tag_default_states::<std::convert::Infallible>(bindings, "minecraft:corals")
            .map_err(|_| DecodeError::Field("corals tag"))?;
        let wall_corals =
            tag_default_states::<std::convert::Infallible>(bindings, "minecraft:wall_corals")
                .map_err(|_| DecodeError::Field("wall corals tag"))?;
        Ok(Self {
            shape: kind,
            coral_blocks,
            corals,
            wall_corals,
            sea_pickle: blocks.sea_pickle[0],
            water_states: blocks.water_states,
            tree: bindings.tree_blocks()?,
        })
    }

    pub(crate) fn place<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
    ) -> TreeResult<bool, W::Error> {
        if self.coral_blocks.is_empty() {
            return Ok(false);
        }
        let pick = random
            .next_int_bound(self.coral_blocks.len() as i32)
            .map_err(rng)? as usize;
        let coral = self.coral_blocks[pick];
        match self.shape {
            CoralShape::Tree => self.tree_shape(world, random, origin, coral),
            CoralShape::Claw => self.claw_shape(world, random, origin, coral),
            CoralShape::Mushroom => self.mushroom_shape(world, random, origin, coral),
        }
    }

    /// `CoralFeature.placeCoralBlock`: place `state` when the cell is water or
    /// coral and the cell above is water, then decorate.
    fn place_coral_block<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        p: [i32; 3],
        state: BlockStateId,
    ) -> TreeResult<bool, W::Error> {
        let here = read(world, p)?;
        let above = read(world, [p[0], p[1] + 1, p[2]])?;
        if !(self.water_states.contains(&here) || self.is_corals(here))
            || !self.water_states.contains(&above)
        {
            return Ok(false);
        }
        write(world, p, state, 3)?;
        if random.next_float() < 0.25 {
            if !self.corals.is_empty() {
                let pick = random
                    .next_int_bound(self.corals.len() as i32)
                    .map_err(rng)? as usize;
                write(world, [p[0], p[1] + 1, p[2]], self.corals[pick], 2)?;
            }
        } else if random.next_float() < 0.05 {
            write(world, [p[0], p[1] + 1, p[2]], self.sea_pickle, 2)?;
        }
        for dir in tb::HORIZONTAL {
            if random.next_float() < 0.2 {
                let at = tb::relative(p, dir, 1);
                if self.water_states.contains(&read(world, at)?) && !self.wall_corals.is_empty() {
                    let pick = random
                        .next_int_bound(self.wall_corals.len() as i32)
                        .map_err(rng)? as usize;
                    let base = self.wall_corals[pick];
                    let state = self
                        .tree
                        .with(base, "facing", tb::direction_name(dir))
                        .unwrap_or(base);
                    write(world, at, state, 2)?;
                }
            }
        }
        Ok(true)
    }

    fn is_corals(&self, state: BlockStateId) -> bool {
        self.corals.contains(&state)
    }

    fn tree_shape<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
        coral: BlockStateId,
    ) -> TreeResult<bool, W::Error> {
        let mut p = origin;
        let trunk = random.next_int_bound(3).map_err(rng)? + 1;
        for _ in 0..trunk {
            if !self.place_coral_block(world, random, p, coral)? {
                return Ok(true);
            }
            p = tb::offset(p, 0, 1, 0);
        }
        let top = p;
        let branches = random.next_int_bound(3).map_err(rng)? + 2;
        let mut directions = tb::HORIZONTAL;
        tb::shuffle(&mut directions, random).map_err(rng)?;
        for &direction in directions.iter().take(branches as usize) {
            let mut q = tb::relative(top, direction, 1);
            let height = random.next_int_bound(5).map_err(rng)? + 2;
            let mut segment = 0;
            let mut j = 0;
            while j < height && self.place_coral_block(world, random, q, coral)? {
                segment += 1;
                q = tb::offset(q, 0, 1, 0);
                if j == 0 || (segment >= 2 && random.next_float() < 0.25) {
                    q = tb::relative(q, direction, 1);
                    segment = 0;
                }
                j += 1;
            }
        }
        Ok(true)
    }

    fn claw_shape<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
        coral: BlockStateId,
    ) -> TreeResult<bool, W::Error> {
        if !self.place_coral_block(world, random, origin, coral)? {
            return Ok(false);
        }
        let claw = tb::HORIZONTAL[random.next_int_bound(4).map_err(rng)? as usize];
        let branches = random.next_int_bound(2).map_err(rng)? + 2;
        let mut possible = [
            claw,
            tb::clockwise(claw),
            super::vegetation::counter_clockwise(claw),
        ];
        tb::shuffle(&mut possible, random).map_err(rng)?;
        for &branch in possible.iter().take(branches as usize) {
            let mut q = origin;
            let sideways = random.next_int_bound(2).map_err(rng)? + 1;
            q = tb::relative(q, branch, 1);
            let (segment, inway) = if branch == claw {
                (claw, random.next_int_bound(3).map_err(rng)? + 2)
            } else {
                q = tb::offset(q, 0, 1, 0);
                let options = [branch, Direction::Up];
                let segment = options[random.next_int_bound(2).map_err(rng)? as usize];
                (segment, random.next_int_bound(3).map_err(rng)? + 3)
            };
            let mut i = 0;
            while i < sideways && self.place_coral_block(world, random, q, coral)? {
                q = tb::relative(q, segment, 1);
                i += 1;
            }
            q = tb::relative(q, segment.opposite(), 1);
            q = tb::offset(q, 0, 1, 0);
            for _ in 0..inway {
                q = tb::relative(q, claw, 1);
                if !self.place_coral_block(world, random, q, coral)? {
                    break;
                }
                if random.next_float() < 0.25 {
                    q = tb::offset(q, 0, 1, 0);
                }
            }
        }
        Ok(true)
    }

    fn mushroom_shape<W: FeatureWorld + PlacementContext, R: RandomSource>(
        &self,
        world: &mut W,
        random: &mut R,
        origin: [i32; 3],
        coral: BlockStateId,
    ) -> TreeResult<bool, W::Error> {
        let dx = random.next_int_bound(3).map_err(rng)? + 3;
        let dy = random.next_int_bound(3).map_err(rng)? + 3;
        let dz = random.next_int_bound(3).map_err(rng)? + 3;
        let down = random.next_int_bound(3).map_err(rng)? + 1;
        for i in 0..=dy {
            for j in 0..=dx {
                for k in 0..=dz {
                    let p = [origin[0] + j, origin[1] + i - down, origin[2] + k];
                    if ((j != 0 && j != dx) || (i != 0 && i != dy))
                        && ((k != 0 && k != dz) || (i != 0 && i != dy))
                        && ((j != 0 && j != dx) || (k != 0 && k != dz))
                        && (j == 0 || j == dx || i == 0 || i == dy || k == 0 || k == dz)
                        && random.next_float() >= 0.1
                    {
                        let _ = self.place_coral_block(world, random, p, coral)?;
                    }
                }
            }
        }
        Ok(true)
    }
}

/// `CoralFeature.placeCoralBlock` `is(CORALS)` covers coral plants and fans
/// through the tag sets above.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DATA_VERSION,
        nbt::Tag,
        registry::BlockRegistry,
        worldgen::{anchor::WorldGenerationContext, placement::PlacementQueryError},
    };
    use horizon_core::random::LegacyRandom;

    fn registry() -> BlockRegistry {
        let mut states = Vec::new();
        for name in ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"] {
            states.push(Tag::compound([("id", Tag::String(name.into()))]));
        }
        for level in ["0", "3"] {
            states.push(Tag::compound([
                ("id", Tag::String("minecraft:water".into())),
                (
                    "properties",
                    Tag::compound([("level", Tag::String(level.into()))]),
                ),
            ]));
        }
        for name in [
            "minecraft:seagrass",
            "minecraft:kelp_plant",
            "minecraft:sand",
            "minecraft:sandstone",
            "minecraft:sandstone_slab",
            "minecraft:suspicious_sand",
        ] {
            states.push(Tag::compound([("id", Tag::String(name.into()))]));
        }
        for half in ["lower", "upper"] {
            states.push(Tag::compound([
                ("id", Tag::String("minecraft:tall_seagrass".into())),
                (
                    "properties",
                    Tag::compound([("half", Tag::String(half.into()))]),
                ),
            ]));
        }
        for pickles in ["1", "2", "3", "4"] {
            states.push(Tag::compound([
                ("id", Tag::String("minecraft:sea_pickle".into())),
                (
                    "properties",
                    Tag::compound([
                        ("pickles", Tag::String(pickles.into())),
                        ("waterlogged", Tag::String("true".into())),
                    ]),
                ),
            ]));
        }
        for age in 0..=25 {
            let age = age.to_string();
            states.push(Tag::compound([
                ("id", Tag::String("minecraft:kelp".into())),
                (
                    "properties",
                    Tag::compound([("age", Tag::String(age.as_str().into()))]),
                ),
            ]));
        }
        let defaults = [
            ("minecraft:air", 0),
            ("minecraft:cave_air", 1),
            ("minecraft:void_air", 2),
            ("minecraft:water", 3),
            ("minecraft:seagrass", 5),
            ("minecraft:kelp_plant", 6),
            ("minecraft:sand", 7),
            ("minecraft:sandstone", 8),
            ("minecraft:sandstone_slab", 9),
            ("minecraft:suspicious_sand", 10),
            ("minecraft:tall_seagrass", 11),
            ("minecraft:sea_pickle", 13),
            ("minecraft:kelp", 17),
        ];
        BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(DATA_VERSION)),
            ("states", Tag::List(states)),
            (
                "defaults",
                Tag::compound(
                    defaults
                        .into_iter()
                        .map(|(name, id)| (name, Tag::Int(id)))
                        .collect::<Vec<_>>(),
                ),
            ),
        ]))
        .unwrap()
    }

    fn bindings(registry: &BlockRegistry) -> FeatureBlockBindings<'_> {
        FeatureBlockBindings::new(
            registry,
            [("minecraft:water".to_owned(), "level".to_owned())].into(),
        )
        .unwrap()
    }

    struct World {
        blocks: std::collections::BTreeMap<[i32; 3], BlockStateId>,
        floor: i32,
        water: BlockStateId,
        writes: Vec<[i32; 3]>,
    }

    impl World {
        fn all_water(floor: i32, water: BlockStateId) -> Self {
            Self {
                blocks: std::collections::BTreeMap::new(),
                floor,
                water,
                writes: Vec::new(),
            }
        }
    }

    impl PlacementContext for World {
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(-64, 384, 63)
        }
        fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(-64)
        }
        fn height(
            &mut self,
            kind: HeightmapType,
            _: i32,
            _: i32,
        ) -> Result<i32, PlacementQueryError> {
            Ok(match kind {
                HeightmapType::OceanFloor => self.floor,
                HeightmapType::OceanFloorWg => self.floor - 1,
                _ => unreachable!("marine feature queried {kind:?}"),
            })
        }
        // Survive over water: the target column is water down to the sea floor.
        fn block_survives(
            &mut self,
            _state: BlockStateId,
            position: [i32; 3],
        ) -> Result<bool, PlacementQueryError> {
            // Full water column down to the sea floor: any cell at or above the
            // floor can carry the plant.
            Ok(position[1] >= self.floor)
        }
    }

    impl FeatureWorld for World {
        type Error = std::convert::Infallible;
        fn block(&mut self, position: [i32; 3]) -> Result<BlockStateId, Self::Error> {
            Ok(self.blocks.get(&position).copied().unwrap_or(self.water))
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

    #[test]
    fn sea_pickle_places_one_pickle_per_draw_at_vanilla_offsets() {
        let registry = registry();
        let blocks = std::sync::Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(&bindings(&registry)).unwrap(),
        );
        let feature = SeaPickleFeature {
            count: super::super::value_provider::IntProvider::Constant(3),
            blocks: blocks.clone(),
        };
        let mut world = World::all_water(60, blocks.water);
        let mut random = LegacyRandom::new(5);
        // Vanilla's order per pickle: dx, dz, then `nextInt(4) + 1` pickles.
        let mut twin = LegacyRandom::new(5);
        let mut expected = Vec::new();
        for _ in 0..3 {
            let dx = twin.next_int_bound(8).unwrap() - twin.next_int_bound(8).unwrap();
            let dz = twin.next_int_bound(8).unwrap() - twin.next_int_bound(8).unwrap();
            let count = twin.next_int_bound(4).unwrap() + 1;
            expected.push(([dx, 60, dz], blocks.sea_pickle_count(count)));
        }
        assert!(feature.place(&mut world, &mut random, [0, 60, 0]).unwrap());
        assert_eq!(world.writes.len(), 3);
        for (pos, state) in expected {
            assert_eq!(world.blocks.get(&pos), Some(&state));
        }
    }

    #[test]
    fn seagrass_uses_the_updated_ocean_floor_for_both_halves() {
        let registry = registry();
        let blocks = std::sync::Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(&bindings(&registry)).unwrap(),
        );
        let feature = SeagrassFeature {
            probability: 1.0,
            blocks: blocks.clone(),
        };
        let mut world = World::all_water(60, blocks.water);
        let mut random = LegacyRandom::new(7);
        // Java 1.21.11 with OCEAN_FLOOR at 60 and OCEAN_FLOOR_WG at 59.
        assert!(feature.place(&mut world, &mut random, [0, 64, 0]).unwrap());
        let lower = [0, 60, 5];
        let upper = [0, 61, 5];
        assert_eq!(world.blocks.get(&lower), Some(&blocks.tall_seagrass_lower));
        assert_eq!(world.blocks.get(&upper), Some(&blocks.tall_seagrass_upper));
        assert_eq!(world.writes, vec![lower, upper]);
        assert_eq!(random.next_long(), -1_894_902_459_288_369_262);
    }

    #[test]
    fn kelp_grows_a_plant_column_and_tops_it_with_an_aged_kelp() {
        let registry = registry();
        let blocks = std::sync::Arc::new(
            MarineBlocks::from_bindings::<std::convert::Infallible>(&bindings(&registry)).unwrap(),
        );
        let feature = KelpFeature {
            blocks: blocks.clone(),
        };
        let mut world = World::all_water(60, blocks.water);
        let mut random = LegacyRandom::new(11);
        // Vanilla draws the column height once, then the top kelp's age.
        let mut twin = LegacyRandom::new(11);
        let height = 1 + twin.next_int_bound(10).unwrap();
        let age = twin.next_int_bound(4).unwrap() + 20;
        assert!(feature.place(&mut world, &mut random, [0, 60, 0]).unwrap());
        // `i == height` writes the aged top; earlier steps write kelp_plant.
        for i in 0..height {
            assert_eq!(world.blocks.get(&[0, 60 + i, 0]), Some(&blocks.kelp_plant));
        }
        assert_eq!(
            world.blocks.get(&[0, 60 + height, 0]),
            Some(&blocks.kelp_ages[age as usize])
        );
    }

    #[test]
    fn kelp_accepts_flowing_water_but_cannot_replace_a_waterlogged_block() {
        let registry = registry();
        let feature = KelpFeature::decode("{}", &bindings(&registry)).unwrap();
        let flowing_water = registry
            .resolve(&crate::chunk::BlockState {
                name: "minecraft:water".to_owned(),
                properties: [("level".to_owned(), "3".to_owned())].into(),
            })
            .unwrap();
        let origin = [0, 60, 0];
        let mut world = World::all_water(60, flowing_water);
        let mut random = LegacyRandom::new(11);
        assert!(feature.place(&mut world, &mut random, origin).unwrap());
        // Java 1.21.11 places nine stems and an age-22 tip with this seed.
        assert_eq!(
            world.writes,
            (60..=69).map(|y| [0, y, 0]).collect::<Vec<_>>()
        );
        assert!((60..69).all(|y| world.blocks[&[0, y, 0]] == feature.blocks.kelp_plant));
        assert_eq!(world.blocks[&[0, 69, 0]], feature.blocks.kelp_ages[22]);
        assert_eq!(random.next_long(), 7_883_164_322_401_693_319);

        let mut world = World::all_water(60, flowing_water);
        world.blocks.insert(origin, feature.blocks.sea_pickle[0]);
        let mut random = LegacyRandom::new(11);
        assert!(!feature.place(&mut world, &mut random, origin).unwrap());
        assert!(world.writes.is_empty());
        assert_eq!(random.next_long(), -4_974_335_856_783_105_384);
    }
}
