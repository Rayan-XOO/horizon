//! Clicks and recipe placement in a content mod's crafting grid, against the
//! crafting table's.

use super::*;

/// Clicking the result quickly, over and over: every click after the
/// first is a double click (the same slot within 250 ms, a stack in
/// hand), and `AbstractContainerScreen.mouseReleased` sends PICKUP_ALL
/// only where `canTakeItemForPickAll` allows it, else the PICKUP that
/// crafts again. Ten clicks on planks are ten crafts of sticks, on the
/// crafting table and on a mod menu type's grid alike.
#[test]
fn rapid_clicks_on_a_crafting_result_each_craft() {
    const CLICKS: u32 = 10;
    with_menu(Kind::Crafting, |env, table| {
        let station = &mut Menu::new(mod_crafting_table());
        for menu in [&mut *table, &mut *station] {
            menu.set_slot(env, 1, stack("oak_planks", 32));
            menu.set_slot(env, 4, stack("oak_planks", 32));
            for k in 0..CLICKS {
                let double = k > 0 && menu.carried.is_some();
                let input = if double && menu.can_take_for_pick_all(0) {
                    Input::PickupAll
                } else {
                    Input::Pickup
                };
                menu.click(env, 0, 0, input).unwrap();
            }
            assert!(!menu.can_take_for_pick_all(0));
            let sticks = menu.carried.as_ref().map(|c| (&*c.item, c.count));
            assert_eq!(sticks, Some(("minecraft:stick", 4 * CLICKS)));
            assert_eq!(menu.slot(1).map(|s| s.count), Some(32 - CLICKS));
        }
        assert_eq!(seen(station), seen(table));
    });
}

/// The recipe book's placement (`ServerPlaceRecipe`) and the viewers'
/// transfer fill a mod crafting grid as the crafting table's, and a
/// placement without the items leaves the grid empty for a ghost.
#[test]
fn recipes_place_in_a_mod_crafting_grid_as_in_the_table() {
    with_menu(Kind::Crafting, |env, table| {
        let station = &mut Menu::new(mod_crafting_table());
        for menu in [&mut *table, &mut *station] {
            menu.set_player_item(0, stack("oak_planks", 10));
            menu.set_player_item(5, stack("cobblestone", 3));
            menu.set_slot(env, 5, stack("dirt", 1));
        }
        let mut places = Vec::new();
        for menu in [&mut *table, &mut *station] {
            let first = menu.place_recipe(env, "minecraft:crafting_table", false, false, None);
            let again = menu.place_recipe(env, "minecraft:crafting_table", true, false, None);
            let ghost = menu.place_recipe(env, "minecraft:furnace", false, false, None);
            let transfer = menu.transfer_recipe(env, "minecraft:stick", false);
            places.push((first, again, ghost, transfer, seen(menu)));
        }
        assert_eq!(places[1], places[0]);
        let (.., transfer, (slots, ..)) = &places[1];
        assert_eq!(*transfer, Ok(()));
        assert_eq!(slots[0], stack("stick", 4));
    });
}

/// The recipe book places a one-row recipe into the crafting table's 3x3
/// grid from the inventory and leaves the result there, and a recipe the
/// items do not cover places nothing but asks for a ghost. A furnace's book
/// (`AbstractFurnaceMenu.handlePlacement`) puts the cooking ingredient in
/// slot 0, adds one when the recipe already matches, fills to the stack size
/// with `use_max`, and never touches the fuel slot.
#[test]
fn the_recipe_book_places_into_the_table_and_the_furnace() {
    with_menu(Kind::Crafting, |env, menu| {
        menu.creative = false;
        menu.set_player_item(0, stack("oak_planks", 5));
        // Three planks cover the slab; one row of the 3x3 grid takes them.
        let placed = menu.place_recipe(env, "minecraft:oak_slab", false, false, None);
        assert!(matches!(placed, crate::menu::place::PostPlace::Nothing));
        assert_eq!(menu.player_item(0).map(|s| s.count), Some(2));
        assert_eq!(menu.slot(0), stack("oak_slab", 6).as_ref());
        // A chest needs eight planks and two are left: the grid empties and a
        // ghost is asked for instead.
        let post = menu.place_recipe(env, "minecraft:chest", false, false, None);
        assert!(matches!(post, crate::menu::place::PostPlace::Ghost));
        assert!((1..10).all(|s| menu.slot(s).is_none()));
    });
    with_menu(Kind::Furnace("smelting"), |env, menu| {
        menu.creative = false;
        let fuel = stack("coal", 2);
        menu.set_slot(env, 1, fuel.clone());
        menu.set_player_item(0, stack("oak_log", 64));
        menu.set_player_item(1, stack("oak_log", 10));
        let post = menu.place_recipe(env, "minecraft:charcoal", false, false, None);
        assert!(matches!(post, crate::menu::place::PostPlace::Nothing));
        assert_eq!(menu.slot(0), stack("oak_log", 1).as_ref());
        assert_eq!(menu.slot(1), fuel.as_ref());
        assert!(menu.slot(2).is_none(), "cooking does not fill the result");
        assert_eq!(menu.player_item(0).map(|s| s.count), Some(63));
        // The input already matches: another click adds one.
        let again = menu.place_recipe(env, "minecraft:charcoal", false, false, None);
        assert!(matches!(again, crate::menu::place::PostPlace::Nothing));
        assert_eq!(menu.slot(0).map(|s| s.count), Some(2));
        assert_eq!(menu.player_item(0).map(|s| s.count), Some(62));
        // use_max fills the input to the item's stack size and leaves the rest.
        let filled = menu.place_recipe(env, "minecraft:charcoal", true, false, None);
        assert!(matches!(filled, crate::menu::place::PostPlace::Nothing));
        assert_eq!(menu.slot(0), stack("oak_log", 64).as_ref());
        assert_eq!(menu.slot(1), fuel.as_ref());
        assert_eq!(menu.player_item(0), None);
        assert_eq!(menu.player_item(1), stack("oak_log", 10).as_ref());
        // Nothing left that the book can move: a ghost, and the fuel stays.
        menu.set_player_item(1, None);
        menu.set_slot(env, 0, None);
        let ghost = menu.place_recipe(env, "minecraft:charcoal", false, false, None);
        assert!(matches!(ghost, crate::menu::place::PostPlace::Ghost));
        assert!(menu.slot(0).is_none());
        assert_eq!(menu.slot(1), fuel.as_ref());
    });
    with_menu(Kind::Furnace("blasting"), |env, menu| {
        menu.creative = false;
        let raw = stack("raw_iron", 1).unwrap();
        let id = env
            .recipes
            .cooking
            .iter()
            .find(|c| c.kind == "minecraft:blasting" && c.ingredient.test(&raw))
            .map(|c| format!("minecraft:{}", c.id))
            .expect("a blasting recipe for raw iron");
        menu.set_slot(env, 1, stack("coal", 1));
        menu.set_player_item(0, stack("raw_iron", 3));
        let post = menu.place_recipe(env, &id, false, false, None);
        assert!(matches!(post, crate::menu::place::PostPlace::Nothing), "{id}");
        assert_eq!(menu.slot(0), stack("raw_iron", 1).as_ref());
        assert_eq!(menu.slot(1), stack("coal", 1).as_ref());
        assert_eq!(menu.player_item(0).map(|s| s.count), Some(2));
    });
}
