use horizon_core::random::{LegacyRandom, RandomSource};
use horizon_world::{
    registry::BlockStateId,
    worldgen::{
        anchor::WorldGenerationContext,
        feature::{FeatureBlocks, FeatureWorld},
        feature_graph::FeatureDefinition,
        placement::{PlacementContext, PlacementQueryError},
    },
};

#[derive(Default)]
struct World(Vec<[i32; 3]>);

impl PlacementContext for World {
    fn generation(&self) -> WorldGenerationContext {
        WorldGenerationContext::new(-64, 384, 63)
    }

    fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
        Ok(-64)
    }

    fn height(
        &mut self,
        _: horizon_world::heightmap::HeightmapType,
        _: i32,
        _: i32,
    ) -> Result<i32, PlacementQueryError> {
        panic!("patch queried a heightmap")
    }

    fn unobstructed_block(&mut self, position: [i32; 3]) -> Result<bool, PlacementQueryError> {
        self.0.push(position);
        Ok(true)
    }
}

impl FeatureWorld for World {
    type Error = std::convert::Infallible;
    fn block(&mut self, _: [i32; 3]) -> Result<BlockStateId, Self::Error> {
        panic!("patch queried a block")
    }
    fn set_block(&mut self, _: [i32; 3], _: BlockStateId, _: i32) -> Result<bool, Self::Error> {
        panic!("patch wrote a block")
    }
}

#[test]
fn legacy_patch_matches_vanilla_positions_nested_randomness_and_success() {
    // Independent values from Vanilla1211RandomPatchOracle against 1.21.11.
    let cases = [
        (
            0,
            3,
            [
                [12, 62, -19],
                [12, 66, -17],
                [11, 67, -15],
                [14, 65, -19],
                [14, 65, -16],
                [17, 61, -16],
                [15, 63, -13],
                [13, 63, -17],
            ],
            2470753881526567411,
        ),
        (
            -1,
            0,
            [
                [18, 64, -15],
                [18, 64, -16],
                [17, 64, -15],
                [14, 64, -16],
                [16, 64, -16],
                [18, 64, -18],
                [17, 64, -15],
                [14, 64, -16],
            ],
            7281057856451354158,
        ),
    ];
    for (seed, y, positions, next) in cases {
        for reject in [false, true] {
            let mut placement = serde_json::json!([
                {"type":"block_predicate_filter", "predicate":{"type":"unobstructed"}},
                {"type":"count", "count":{"type":"uniform", "min_inclusive":0, "max_inclusive":6}}
            ]);
            if reject {
                placement
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!({"type":"count", "count":0}));
            }
            let definition = serde_json::json!({
                "type":"random_patch", "tries":8, "xz_spread":4, "y_spread":y,
                "feature":{"feature":{"type":"no_op"}, "placement":placement}
            });
            let feature = FeatureDefinition::from_json(&definition.to_string()).unwrap();
            let mut random = LegacyRandom::new(seed);
            let mut world = World::default();
            let blocks = FeatureBlocks {
                air: BlockStateId(0),
                stone: BlockStateId(1),
                cobblestone: BlockStateId(2),
                end_stone: BlockStateId(3),
                obsidian: BlockStateId(4),
                glowstone: BlockStateId(5),
                netherrack: BlockStateId(6),
                basalt: BlockStateId(7),
                blackstone: BlockStateId(8),
                airs: [BlockStateId(0), BlockStateId(9), BlockStateId(10)],
            };
            assert_eq!(
                feature
                    .place(&mut world, &mut random, [15, 64, -16], blocks)
                    .unwrap(),
                !reject
            );
            assert_eq!(world.0, positions);
            assert_eq!(random.next_long(), next);
        }
    }
}
