//! `InventoryMenu.finishPlacingRecipe` on the server path: a guest's recipe-book
//! placement makes the placed recipe's result where an earlier recipe matches the
//! grid too, and a click on that result takes it.

use super::*;
use horizon_protocol::packets::recipes::PlaceRecipe;

/// Two data-pack recipes from one stone: whichever the table tries second,
/// once placed from the book, is the result the guest sees and takes.
#[test]
#[ignore = "daily"]
fn a_guest_takes_the_placed_recipe_where_another_matches_too() {
    crate::game::native_entity_refs::tests::with_game(|game| {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let pack = dir.join("datapacks/hint");
        std::fs::create_dir_all(pack.join("data/hint_fixture/recipe")).unwrap();
        std::fs::write(
            pack.join("pack.mcmeta"),
            r#"{"pack":{"description":"fixture"}}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("datapacks.json"),
            r#"{"enabled":["file/hint"],"disabled":[]}"#,
        )
        .unwrap();
        for (id, result) in [("a", "minecraft:stick"), ("b", "minecraft:cobblestone")] {
            std::fs::write(
                pack.join(format!("data/hint_fixture/recipe/{id}.json")),
                serde_json::json!({"type":"minecraft:crafting_shapeless",
                    "ingredients":["minecraft:stone"],"result":{"id":result}})
                .to_string(),
            )
            .unwrap();
        }
        game.world_root = dir.clone();
        let resources = game.options.resources.clone();
        let stack = crate::game::functions::pack_stack(
            &dir,
            &resources,
            &horizon_assets::resource_source::ResourceSource::directory(resources.clone()),
            &Default::default(),
            false,
            &[],
            &[],
        );
        game.world_tables = game
            .stage_world_tables(&stack, false, &resources)
            .unwrap()
            .0;
        game.build_registries();
        let _rx = crate::game::lan::world_spawn_sync_tests::host_for(game);
        let conn = game.lan.as_ref().unwrap().hub.guests[0].conn;

        let grid = [Some(ItemStack::new("minecraft:stone", 1)), None, None, None];
        let first = world_recipes!(game)
            .find(&game.loop_context, &grid, 2)
            .map(|(id, stack)| (horizon_client::crafting::qualified(id), stack))
            .expect("a fixture recipe makes something from one stone");
        let (placed, made) = [
            ("hint_fixture:a", "minecraft:stick"),
            ("hint_fixture:b", "minecraft:cobblestone"),
        ]
        .into_iter()
        .find(|(id, _)| *id != first.0)
        .expect("the other fixture recipe");
        assert_ne!(
            &*first.1.item, made,
            "the two recipes make different things"
        );
        let index = &world_stations!(game).recipe_index;
        let display = index.first_display(placed).expect("a display for it");
        game.lan.as_mut().unwrap().hub.guests.update(0, |g| {
            g.inventory[0] = Some(ItemStack::new("minecraft:stone", 16));
            g.recipe_book.add_recipes(index, &[placed.to_owned()]);
        });

        game.lan_guest_packet(
            conn,
            play::Serverbound::PlaceRecipe(PlaceRecipe {
                container: 0,
                recipe: display,
                use_max: false,
            }),
        );
        let guest = game.lan.as_ref().unwrap().hub.guest(conn).unwrap();
        assert_eq!(
            guest.craft_grid[0],
            Some(ItemStack::new("minecraft:stone", 1))
        );
        assert_eq!(
            guest.craft_result.as_ref().map(|s| &*s.item),
            Some(made),
            "the placed recipe's result, not the first match's"
        );

        game.lan_guest_packet(
            conn,
            play::Serverbound::ContainerClick(play::ContainerClick {
                container: 0,
                state: 0,
                slot: 0,
                button: 0,
                input: 0,
                changed: vec![],
                carried: None,
            }),
        );
        let guest = game.lan.as_ref().unwrap().hub.guest(conn).unwrap();
        assert_eq!(
            guest.carried.as_ref().map(|s| &*s.item),
            Some(made),
            "the click takes what the slot showed"
        );
        assert!(guest.craft_grid.iter().all(Option::is_none));
    });
}
