//! `CraftingMenu.finishPlacingRecipe`'s `recipeHint`: a recipe-book placement
//! makes the placed recipe's result where an earlier recipe matches the grid
//! too (`RecipeManager.getRecipeFor(type, input, level, recipeHint)`).

use super::*;
use crate::crafting::{Ingredient, Recipe, Template};

/// Two recipes from one log: `a` first (4 planks), then `b` (8 sticks).
fn overlapping() -> Recipes {
    let mut recipes = Recipes::empty();
    for (id, item, count) in [("a", "test:planks", 4), ("b", "test:sticks", 8)] {
        recipes.crafting.push((
            id.into(),
            Recipe::Shapeless {
                ingredients: vec![Ingredient::of(vec!["test:log".into()])],
                result: Template {
                    item: Some(item.into()),
                    count,
                    damage: 0,
                    extra: None,
                    components: None,
                },
            },
        ));
    }
    recipes
}

/// Placing `b` shows `b`'s result and its take awards `b`; a later change to
/// the grid asks with no hint again, so the first match (`a`) is back.
#[test]
fn a_placed_recipe_makes_the_result_over_an_earlier_match() {
    bare_env(|base| {
        let recipes = overlapping();
        let env = Env {
            recipes: &recipes,
            ..*base
        };
        let result = |menu: &Menu| menu.slot(0).map(|s| (s.item.to_string(), s.count));
        for (kind, cell) in [(Kind::Inventory, 1), (Kind::Crafting, 1)] {
            let mut menu = Menu::new(kind);
            menu.set_player_item(0, Some(ItemStack::new("test:log", 3)));
            menu.place_recipe(&env, "minecraft:b", false, false, None);
            assert_eq!(result(&menu), Some(("test:sticks".into(), 8)), "{kind:?}");

            menu.click(&env, 0, 0, Input::Pickup).unwrap();
            let awarded: Vec<_> = menu.crafted.iter().map(|(id, _)| id.as_str()).collect();
            assert_eq!(awarded, ["minecraft:b"], "{kind:?}: awardUsedRecipes");
            assert_eq!(
                menu.carried.as_ref().map(|s| (&*s.item, s.count)),
                Some(("test:sticks", 8))
            );

            menu.carried = None;
            menu.place_recipe(&env, "minecraft:b", false, false, None);
            assert_eq!(result(&menu), Some(("test:sticks".into(), 8)), "{kind:?}");
            menu.set_slot(&env, cell, Some(ItemStack::new("test:log", 2)));
            assert_eq!(
                result(&menu),
                Some(("test:planks".into(), 4)),
                "{kind:?}: a grid change goes back to the first match"
            );
        }
    });
}
