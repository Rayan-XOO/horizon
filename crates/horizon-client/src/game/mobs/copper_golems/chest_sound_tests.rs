//! `ContainerOpenersCounter.recheckOpeners` closing a double copper chest
//! a golem left: the close runs per half, and `ChestBlockEntity.playSound`
//! is silent from the left half and shifted half a block toward it from
//! the right half.
use super::*;

#[test]
#[ignore = "daily"]
fn recheck_close_of_a_double_copper_chest_sounds_only_from_its_right_half() {
    super::super::native_entity_refs::tests::with_game(|game| {
        game.world.chunks.insert(
            (0, 0),
            std::sync::Arc::new(horizon_client::chunk::Chunk::empty(0, 0)),
        );
        // A double copper chest facing north: the right half at x=8, its
        // left half west of it at x=7.
        let right = [8, 64, 8];
        let left = [7, 64, 8];
        for (p, kind) in [(right, "right"), (left, "left")] {
            let state = BlockState {
                name: "minecraft:copper_chest".into(),
                properties: [
                    ("facing".to_string(), "north".to_string()),
                    ("type".to_string(), kind.to_string()),
                    ("waterlogged".to_string(), "false".to_string()),
                ]
                .into(),
            };
            let id = game.pack.assets.registry.id(&state).unwrap();
            game.world.set(p[0], p[1], p[2], id).unwrap();
            game.world
                .block_entities
                .insert((p[0], p[1], p[2]), BlockEntity::Chest(vec![None; 27]));
        }
        // The golem opened both halves and is gone: the recheck closes
        // each half key in turn.
        for p in [right, left] {
            game.world
                .chest_openers
                .insert((p[0], p[1], p[2]), (1, 3.0));
        }
        game.audio.capture = Some(Vec::new());
        game.recheck_golem_openers();
        assert!(game.world.chest_openers.is_empty(), "both halves closed");
        let captured = game.audio.capture.take().unwrap();
        assert_eq!(captured.len(), 1, "one close sound: {captured:?}");
        assert_eq!(captured[0].event, "minecraft:block.copper_chest.close");
        // The right half's centre shifted half a block toward the left.
        assert_eq!(captured[0].position, [8.0, 64.5, 8.5]);
        assert_eq!(captured[0].volume, 0.5);
        assert!(
            (0.9..1.0).contains(&captured[0].pitch),
            "pitch {} outside 0.9..1.0",
            captured[0].pitch
        );
    });
}
