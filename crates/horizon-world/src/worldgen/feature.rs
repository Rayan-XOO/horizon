//! Initial block-writing features. Full feature registries and block behavior
//! remain separate work; world access supplies mutation and update semantics.
use super::{DecodeError, Object, density::identifier, required};
use crate::registry::{BlockRegistry, BlockStateId};
use horizon_core::random::{InvalidBound, RandomSource};
#[derive(Clone, Copy, Debug)]
pub struct FeatureBlocks {
    pub air: BlockStateId,
    pub stone: BlockStateId,
    pub cobblestone: BlockStateId,
    pub end_stone: BlockStateId,
    pub obsidian: BlockStateId,
    pub glowstone: BlockStateId,
    pub netherrack: BlockStateId,
    pub basalt: BlockStateId,
    pub blackstone: BlockStateId,
    /// `BlockState.isAir()` in the pinned registry: air, cave air, void air.
    pub airs: [BlockStateId; 3],
}
impl FeatureBlocks {
    /// `LevelReader.isEmptyBlock`: the block there is one of the air kinds.
    pub fn is_empty(&self, state: BlockStateId) -> bool {
        self.airs.contains(&state)
    }
}
impl FeatureBlocks {
    pub fn from_registry(registry: &BlockRegistry) -> Result<Self, DecodeError> {
        let get = |name| {
            registry
                .default_state(name)
                .ok_or_else(|| DecodeError::Registry(format!("unknown feature block {name}")))
        };
        Ok(Self {
            air: get("minecraft:air")?,
            stone: get("minecraft:stone")?,
            cobblestone: get("minecraft:cobblestone")?,
            end_stone: get("minecraft:end_stone")?,
            obsidian: get("minecraft:obsidian")?,
            glowstone: get("minecraft:glowstone")?,
            netherrack: get("minecraft:netherrack")?,
            basalt: get("minecraft:basalt")?,
            blackstone: get("minecraft:blackstone")?,
            airs: [
                get("minecraft:air")?,
                get("minecraft:cave_air")?,
                get("minecraft:void_air")?,
            ],
        })
    }
}
pub trait FeatureWorld {
    type Error;
    fn block(&mut self, position: [i32; 3]) -> Result<BlockStateId, Self::Error>;
    /// Walk the column from `position` by `step` (1 or -1) while `keep`
    /// holds for the block there, reading at most `limit` blocks. Returns the
    /// y it stopped at: the first refused block, or the one after the last
    /// read. `keep` must depend only on the state (it may be skipped for a
    /// run of blocks known to be identical).
    fn scan_column(
        &mut self,
        position: [i32; 3],
        step: i32,
        limit: i32,
        mut keep: impl FnMut(BlockStateId) -> bool,
    ) -> Result<i32, Self::Error>
    where
        Self: Sized,
    {
        let mut p = position;
        for _ in 0..limit {
            if !keep(self.block(p)?) {
                break;
            }
            p[1] = p[1].wrapping_add(step);
        }
        Ok(p[1])
    }
    fn set_block(
        &mut self,
        position: [i32; 3],
        state: BlockStateId,
        flags: i32,
    ) -> Result<bool, Self::Error>;
}
#[derive(Debug)]
pub enum FeatureError<E> {
    Random(InvalidBound),
    World(E),
}
impl<E: std::fmt::Display> std::fmt::Display for FeatureError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Random(e) => e.fmt(f),
            Self::World(e) => e.fmt(f),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for FeatureError<E> {}
impl<E> From<InvalidBound> for FeatureError<E> {
    fn from(e: InvalidBound) -> Self {
        Self::Random(e)
    }
}
#[derive(Clone, Copy, Debug)]
pub enum BasicFeature {
    VoidStartPlatform,
    EndIsland,
    EndPlatform,
    /// `GlowstoneFeature` (`minecraft:glowstone_blob`): a glowstone in a
    /// ceiling of netherrack and, chance-per-try, blobs beside glowstone.
    GlowstoneBlob,
}
impl BasicFeature {
    pub fn from_json(json: &str) -> Result<Self, DecodeError> {
        let object: Object = serde_json::from_str(json)?;
        match identifier(&serde_json::from_str::<String>(
            required(&object, "type")?.get(),
        )?)?
        .as_str()
        {
            "minecraft:void_start_platform" => Ok(Self::VoidStartPlatform),
            "minecraft:end_island" => Ok(Self::EndIsland),
            "minecraft:end_platform" => Ok(Self::EndPlatform),
            "minecraft:glowstone_blob" => Ok(Self::GlowstoneBlob),
            _ => Err(DecodeError::Field("basic feature type")),
        }
    }
    pub fn place<W: FeatureWorld>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
        blocks: FeatureBlocks,
    ) -> Result<bool, FeatureError<W::Error>> {
        let [x, y, z] = origin;
        match self {
            Self::VoidStartPlatform => {
                let (cx, cz) = (x >> 4, z >> 4);
                if cx.wrapping_abs().max(cz.wrapping_abs()) > 1 {
                    return Ok(true);
                }
                let y = y.wrapping_add(3);
                for z in cz.wrapping_shl(4)..=cz.wrapping_shl(4).wrapping_add(15) {
                    for x in cx.wrapping_shl(4)..=cx.wrapping_shl(4).wrapping_add(15) {
                        if 8_i32
                            .wrapping_sub(x)
                            .wrapping_abs()
                            .max(8_i32.wrapping_sub(z).wrapping_abs())
                            <= 16
                        {
                            let state = if x == 8 && z == 8 {
                                blocks.cobblestone
                            } else {
                                blocks.stone
                            };
                            world
                                .set_block([x, y, z], state, 2)
                                .map_err(FeatureError::World)?;
                        }
                    }
                }
            }
            Self::EndIsland => {
                let mut radius = random.next_int_bound(3)? as f32 + 4.;
                let mut dy = 0_i32;
                while radius > 0.5 {
                    let low = (-radius).floor() as i32;
                    let high = radius.ceil() as i32;
                    for dx in low..=high {
                        for dz in low..=high {
                            if (dx * dx + dz * dz) as f32 <= (radius + 1.) * (radius + 1.) {
                                world
                                    .set_block(
                                        [
                                            x.wrapping_add(dx),
                                            y.wrapping_add(dy),
                                            z.wrapping_add(dz),
                                        ],
                                        blocks.end_stone,
                                        3,
                                    )
                                    .map_err(FeatureError::World)?;
                            }
                        }
                    }
                    radius -= random.next_int_bound(2)? as f32 + 0.5;
                    dy -= 1;
                }
            }
            Self::EndPlatform => {
                for dz in -2..=2 {
                    for dx in -2..=2 {
                        for dy in -1..3 {
                            let p = [x.wrapping_add(dx), y.wrapping_add(dy), z.wrapping_add(dz)];
                            let state = if dy == -1 {
                                blocks.obsidian
                            } else {
                                blocks.air
                            };
                            // Both target blocks have one state in the pinned registry.
                            if world.block(p).map_err(FeatureError::World)? != state {
                                world.set_block(p, state, 3).map_err(FeatureError::World)?;
                            }
                        }
                    }
                }
            }
            Self::GlowstoneBlob => {
                // GlowstoneFeature.place: only into an empty block under a
                // ceiling of netherrack, basalt or blackstone.
                if !blocks.is_empty(world.block([x, y, z]).map_err(FeatureError::World)?) {
                    return Ok(false);
                }
                let above = world.block([x, y.wrapping_add(1), z]).map_err(FeatureError::World)?;
                if above != blocks.netherrack && above != blocks.basalt && above != blocks.blackstone {
                    return Ok(false);
                }
                world
                    .set_block([x, y, z], blocks.glowstone, 2)
                    .map_err(FeatureError::World)?;
                // Java draws in argument order: x = nextInt(8) - nextInt(8),
                // then y = -nextInt(12), then z = nextInt(8) - nextInt(8).
                for _ in 0..1500 {
                    let dx = random.next_int_bound(8)? - random.next_int_bound(8)?;
                    let dy = -random.next_int_bound(12)?;
                    let dz = random.next_int_bound(8)? - random.next_int_bound(8)?;
                    let p = [
                        x.wrapping_add(dx),
                        y.wrapping_add(dy),
                        z.wrapping_add(dz),
                    ];
                    if !blocks.is_empty(world.block(p).map_err(FeatureError::World)?) {
                        continue;
                    }
                    let mut touching = 0;
                    for direction in horizon_core::geometry::Direction::ALL {
                        let n = direction.normal();
                        let side = [
                            p[0].wrapping_add(n[0]),
                            p[1].wrapping_add(n[1]),
                            p[2].wrapping_add(n[2]),
                        ];
                        if world.block(side).map_err(FeatureError::World)? == blocks.glowstone {
                            touching += 1;
                        }
                        if touching > 1 {
                            break;
                        }
                    }
                    if touching == 1 {
                        world.set_block(p, blocks.glowstone, 2).map_err(FeatureError::World)?;
                    }
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Minimal id table: air kinds, the ceiling kinds and glowstone.
    fn blocks() -> FeatureBlocks {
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

    #[derive(Default)]
    struct World {
        blocks: BTreeMap<[i32; 3], BlockStateId>,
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

    #[test]
    fn a_glowstone_blob_hangs_under_a_netherrack_ceiling_and_spreads_to_touching_air() {
        // Ceiling at y=51 over an empty block at (0,50,0); neighbours are air
        // so the 1500 tries can spread glowstone beside the seed block.
        let b = blocks();
        let mut world = World::default();
        world.blocks.insert([0, 51, 0], b.netherrack);
        let mut random = horizon_core::random::LegacyRandom::new(42);
        let placed = BasicFeature::GlowstoneBlob
            .place(&mut world, &mut random, [0, 50, 0], b)
            .unwrap();
        assert!(placed);
        assert_eq!(world.blocks.get(&[0, 50, 0]), Some(&b.glowstone));
        // More than the seed block exists once a neighbour draws next to it.
        let glow = world.blocks.values().filter(|s| **s == b.glowstone).count();
        assert!(glow > 1, "only {glow} glowstone");
    }

    #[test]
    fn a_glowstone_blob_refuses_air_with_no_stone_above_and_a_filled_origin() {
        let b = blocks();
        // Origin empty but ceiling is air: refused, nothing written.
        let mut world = World::default();
        let mut random = horizon_core::random::LegacyRandom::new(7);
        assert!(!BasicFeature::GlowstoneBlob
            .place(&mut world, &mut random, [0, 50, 0], b)
            .unwrap());
        assert!(world.blocks.is_empty());
        // Origin not empty (netherrack): refused even under a netherrack ceiling.
        let mut world = World::default();
        world.blocks.insert([0, 50, 0], b.netherrack);
        world.blocks.insert([0, 51, 0], b.netherrack);
        let mut random = horizon_core::random::LegacyRandom::new(7);
        assert!(!BasicFeature::GlowstoneBlob
            .place(&mut world, &mut random, [0, 50, 0], b)
            .unwrap());
        assert_eq!(world.blocks.get(&[0, 50, 0]), Some(&b.netherrack));
    }

    #[test]
    fn a_glowstone_blob_draws_x_then_y_then_z_per_try() {
        // The Java argument order is x=nextInt(8)-nextInt(8),
        // y=-nextInt(12), z=nextInt(8)-nextInt(8). A twin draws the same way
        // and must reach the same first spread block.
        let b = blocks();
        let mut world = World::default();
        world.blocks.insert([0, 51, 0], b.netherrack);
        let mut random = horizon_core::random::LegacyRandom::new(1234);
        BasicFeature::GlowstoneBlob
            .place(&mut world, &mut random, [0, 50, 0], b)
            .unwrap();

        let mut twin = horizon_core::random::LegacyRandom::new(1234);
        // First try whose block is empty and touches exactly one glowstone
        // wins; the seed block is the only glowstone at first, at (0,50,0).
        let mut expected = None;
        for _ in 0..1500 {
            let dx = twin.next_int_bound(8).unwrap() - twin.next_int_bound(8).unwrap();
            let dy = -twin.next_int_bound(12).unwrap();
            let dz = twin.next_int_bound(8).unwrap() - twin.next_int_bound(8).unwrap();
            let p = [dx, 50 + dy, dz];
            if p == [0, 50, 0] {
                continue;
            }
            let touching = horizon_core::geometry::Direction::ALL
                .iter()
                .filter(|d| {
                    let n = d.normal();
                    [p[0] + n[0], p[1] + n[1], p[2] + n[2]] == [0, 50, 0]
                })
                .count();
            if touching == 1 {
                expected = Some(p);
                break;
            }
        }
        let expected = expected.expect("a touching neighbour within 1500 tries");
        assert_eq!(world.blocks.get(&expected), Some(&b.glowstone), "{expected:?} should be glowstone");
    }
}
