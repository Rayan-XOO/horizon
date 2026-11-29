//! The result and take rules of the workstation menus that were only
//! slot-rules-tested before: the anvil's combine, the smithing table's
//! transform, the cartography table's copies and a merchant's trade.

use super::*;

/// A level with one saved map, so the cartography table's copies and scales
/// have a map to read (`ContainerLevelAccess`).
struct OneMap;
impl Maps for OneMap {
    fn state(&self, id: i32) -> Option<(bool, u8)> {
        (id == 7).then_some((false, 1))
    }
    fn derive(&self, id: i32, _scale: bool) -> Option<i32> {
        (id == 7).then_some(8)
    }
}

/// A level whose one map (`id == 7`) reports the given locked flag and scale.
struct MapState(bool, u8);
impl Maps for MapState {
    fn state(&self, id: i32) -> Option<(bool, u8)> {
        (id == 7).then_some((self.0, self.1))
    }
    fn derive(&self, id: i32, _scale: bool) -> Option<i32> {
        (id == 7).then_some(8)
    }
}

/// `CartographyTableMenu.slotsChanged`'s other recipes: paper scales an
/// extendable, unlocked map below its last scale (leaving a scale directive),
/// a second map copies it two at a time, and a locked map refuses the paper
/// and the pane while still allowing a plain copy.
#[test]
fn a_cartography_table_scales_with_paper_and_copies_with_a_map() {
    let mut map = stack("filled_map", 1).unwrap();
    map.data_mut().map_id = Some(7);
    with_menu(Kind::Cartography, |env, menu| {
        menu.creative = false;
        menu.set_slot(env, 0, Some(map.clone()));
        // Paper on an extendable map below scale 4 gives a scaled copy with
        // the scale directive set.
        let maps = MapState(false, 1);
        let scaled_env = Env {
            maps: Some(&maps),
            ..*env
        };
        menu.set_slot(&scaled_env, 1, stack("paper", 1));
        let scaled = menu.slot(2).cloned().expect("a scaled map");
        assert_eq!(scaled.data().and_then(|d| d.map_post_processing), Some(1));
        // A second map copies it two at a time, with no directive.
        menu.set_slot(&scaled_env, 1, stack("map", 1));
        let copied = menu.slot(2).cloned().expect("a copied pair");
        assert_eq!(copied.count, 2);
        assert_eq!(copied.data().and_then(|d| d.map_post_processing), None);
        // A map already at the last scale is not scaled by paper.
        let top = MapState(false, 4);
        let top_env = Env {
            maps: Some(&top),
            ..*env
        };
        menu.set_slot(&top_env, 1, stack("paper", 1));
        assert!(menu.slot(2).is_none(), "scale 4 cannot grow");
    });
    with_menu(Kind::Cartography, |env, menu| {
        menu.creative = false;
        menu.set_slot(env, 0, Some(map));
        let maps = MapState(true, 1);
        let locked_env = Env {
            maps: Some(&maps),
            ..*env
        };
        // A locked map takes neither paper nor a pane.
        menu.set_slot(&locked_env, 1, stack("paper", 1));
        assert!(menu.slot(2).is_none(), "locked: no paper scale");
        menu.set_slot(&locked_env, 1, stack("glass_pane", 1));
        assert!(menu.slot(2).is_none(), "locked: no pane copy");
        // A second map still copies a locked one.
        menu.set_slot(&locked_env, 1, stack("map", 1));
        assert_eq!(menu.slot(2).map(|s| s.count), Some(2));
    });
}

#[test]
fn paper_scales_a_saved_1211_map_without_an_extendable_maps_tag() {
    let items = Items::for_tests(Default::default());
    let recipes = Recipes::empty();
    let brewing = Brewing::load(std::path::Path::new(""), &items, &PackOverlay::NONE);
    let banners = Banners::default();
    let station_recipes = crate::stations::StationRecipes::default();
    let enchantments = crate::enchant::Enchantments::default();
    let names = crate::creative::Names::default();
    let maps = MapState(false, 1);
    let env = Env {
        items: &items,
        recipes: &recipes,
        brewing: &brewing,
        banners: &banners,
        station_recipes: &station_recipes,
        enchantments: &enchantments,
        names: &names,
        trade: None,
        maps: Some(&maps),
        limited_crafting: false,
        known_recipes: None,
    };
    let mut map = ItemStack::new("minecraft:filled_map", 1);
    map.data_mut().map_id = Some(7);
    let mut menu = Menu::new(Kind::Cartography);
    menu.set_slot(&env, 0, Some(map));
    menu.set_slot(&env, 1, Some(ItemStack::new("minecraft:paper", 1)));

    menu.carto_changed(&env, GameProfile::Pinned);
    assert!(menu.slot(2).is_none());
    menu.carto_changed(&env, GameProfile::V1_21_11);
    let result = menu.slot(2).and_then(ItemStack::data).unwrap();
    assert_eq!(
        (result.map_id, result.map_post_processing),
        (Some(7), Some(1))
    );
}

/// `AnvilMenu.createResult`: a damageable item and its repair material
/// combine into a repaired copy for a price; a take (the server's
/// `anvil_take`) uses one material and clears the inputs.
#[test]
fn an_anvil_repairs_with_its_material_and_a_take_uses_one() {
    with_menu(Kind::Anvil, |env, menu| {
        menu.creative = false;
        let mut sword = stack("diamond_sword", 1).unwrap();
        sword.damage = 500;
        menu.set_slot(env, 0, Some(sword));
        assert!(menu.slot(2).is_none(), "one sword alone gives no result");
        menu.set_slot(env, 1, stack("diamond", 1));
        // A diamond repairs the sword; the result is a less-damaged sword and
        // the cost is the number of materials one diamond can take.
        let repaired = menu.slot(2).cloned().expect("a repaired sword");
        assert_eq!(&*repaired.item, "minecraft:diamond_sword");
        assert!(
            repaired.damage < 500,
            "repaired, damage {}",
            repaired.damage
        );
        assert!(menu.data[0] >= 1, "cost {}", menu.data[0]);
        menu.anvil_take(env);
        // The take consumed the diamond and emptied the input slot.
        assert!(menu.slot(1).is_none());
        assert!(menu.slot(0).is_none());
        assert!(menu.combined);
    });
}

/// `SmithingMenu.createResult`: the netherite upgrade needs its template, a
/// diamond sword and a netherite ingot, and a take uses one of each.
#[test]
fn a_smithing_table_upgrades_and_spends_one_of_each() {
    with_menu(Kind::Smithing, |env, menu| {
        menu.creative = false;
        menu.set_slot(env, 0, stack("netherite_upgrade_smithing_template", 1));
        menu.set_slot(env, 1, stack("diamond_sword", 1));
        assert!(menu.slot(3).is_none(), "no addition, no result");
        menu.set_slot(env, 2, stack("netherite_ingot", 2));
        assert_eq!(
            menu.slot(3).map(|s| &*s.item),
            Some("minecraft:netherite_sword")
        );
        menu.click(env, 3, 0, Input::QuickMove).unwrap();
        // One of each input was spent; the second ingot stays.
        assert!(menu.slot(0).is_none());
        assert!(menu.slot(1).is_none());
        assert_eq!(menu.slot(2).map(|s| s.count), Some(1));
        assert!(menu.slot(3).is_none());
    });
}

/// `CartographyTableMenu.setupResultSlot`: an unlocked map and a glass pane
/// make a copy under the level's new id, and a take uses one of each input.
#[test]
fn a_cartography_table_copies_a_map_and_a_take_uses_one() {
    with_menu(Kind::Cartography, |env, menu| {
        menu.creative = false;
        let mut map = stack("filled_map", 1).unwrap();
        map.data_mut().map_id = Some(7);
        menu.set_slot(env, 0, Some(map));
        assert!(menu.slot(2).is_none(), "a map alone gives no result");
        // The copy needs the level's maps (`access.execute`), which the plain
        // test env does not have: a pane makes no result without them.
        menu.set_slot(env, 1, stack("glass_pane", 1));
        assert!(menu.slot(2).is_none(), "no level maps, no copy");
        let maps = OneMap;
        let env = Env {
            maps: Some(&maps),
            ..*env
        };
        menu.set_slot(&env, 1, stack("glass_pane", 1));
        // The unlocked map is copied under the level's new id.
        let copy = menu.slot(2).cloned().expect("a copied map");
        assert_eq!(&*copy.item, "minecraft:filled_map");
        // The copy points at the map it copies; the level names a new copy id
        // only when the take runs `map_crafted`.
        assert_eq!(copy.data().and_then(|d| d.map_id), Some(7));
        // A pinned copy goes into the hand, and a take uses up one map and
        // one pane.
        menu.click(&env, 2, 0, Input::Pickup).unwrap();
        assert_eq!(
            menu.carried.as_ref().map(|s| &*s.item),
            Some("minecraft:filled_map")
        );
        assert!(menu.slot(0).is_none());
        assert!(menu.slot(1).is_none());
    });
}

/// `MerchantMenu`'s result on take: the payment is spent and the result
/// handed over, and the offer's uses go up once.
#[test]
fn a_merchant_trade_spends_the_payment_once() {
    with_menu(Kind::Merchant, |env, menu| {
        menu.creative = false;
        let offer = crate::merchant::MerchantOffer {
            base_cost_a: crate::merchant::ItemCost {
                stack: ItemStack::new("minecraft:emerald", 2),
            },
            cost_b: None,
            result: ItemStack::new("minecraft:glass", 3),
            uses: 0,
            max_uses: 100,
            reward_exp: false,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 0.0,
            xp: 1,
        };
        menu.merchant = Some(Box::new(crate::merchant::Session::new(vec![offer], true)));
        menu.set_slot(env, 0, stack("emerald", 5));
        assert_eq!(
            menu.slot(2).map(|s| (&*s.item, s.count)),
            Some(("minecraft:glass", 3))
        );
        // One click on the result takes a trade: two emeralds paid and the
        // uses went up once.
        menu.click(env, 2, 0, Input::Pickup).unwrap();
        assert_eq!(menu.slot(0).map(|s| s.count), Some(3));
        assert_eq!(menu.merchant.as_ref().unwrap().offers[0].uses, 1);
    });
}

/// The same trade taken with a shift-click (`QuickMove`) on the result, which
/// is what the merchant screen sends: it moves the result into the inventory,
/// pays the cost and raises the offer's uses. Once uses reach max_uses the
/// offer is out of stock and its result empties, as `MerchantOffer.outOfStock`
/// makes it in vanilla.
#[test]
fn a_shift_clicked_merchant_trade_moves_the_result_and_marks_the_offer_used() {
    with_menu(Kind::Merchant, |env, menu| {
        menu.creative = false;
        let offer = crate::merchant::MerchantOffer {
            base_cost_a: crate::merchant::ItemCost {
                stack: ItemStack::new("minecraft:emerald", 2),
            },
            cost_b: None,
            result: ItemStack::new("minecraft:glass", 3),
            uses: 0,
            max_uses: 1,
            reward_exp: false,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 0.0,
            xp: 1,
        };
        menu.merchant = Some(Box::new(crate::merchant::Session::new(vec![offer], true)));
        menu.set_slot(env, 0, stack("emerald", 5));
        assert_eq!(
            menu.slot(2).map(|s| (&*s.item, s.count)),
            Some(("minecraft:glass", 3))
        );
        menu.click(env, 2, 0, Input::QuickMove).unwrap();
        // Three glass in the inventory, two emeralds paid, one use recorded.
        assert_eq!(menu.slot(0).map(|s| s.count), Some(3));
        let glass: u32 = (0..menu.slot_count())
            .filter_map(|i| menu.slot(i))
            .filter(|s| s.item.as_ref() == "minecraft:glass")
            .map(|s| s.count)
            .sum();
        assert_eq!(glass, 3, "the result went into the inventory");
        let session = menu.merchant.as_ref().unwrap();
        assert_eq!(session.offers[0].uses, 1);
        assert!(session.offers[0].out_of_stock(), "uses reached max_uses");
        // The next take finds no result for an out-of-stock offer.
        assert_eq!(menu.slot(2).map(|s| s.count), None);
    });
}

/// `HorseInventoryMenu` on a llama: the body slot takes a carpet, not horse
/// armour, a saddle does not fit, and the chest is three rows of the llama's
/// strength (`Llama.getInventoryColumns`).
#[test]
fn a_llama_wears_a_carpet_and_not_a_saddle() {
    with_menu(Kind::Mount(3), |env, menu| {
        menu.creative = false;
        menu.mount = Some("minecraft:llama".into());
        assert_eq!(menu.slot_count(), 2 + 9 + 36);
        let hotbar = 11 + 27;
        menu.set_slot(env, hotbar, stack("diamond_horse_armor", 1));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert!(menu.slot(1).is_none(), "a llama wears no horse armour");
        assert_eq!(
            menu.slot(2).map(|s| &*s.item),
            Some("minecraft:diamond_horse_armor")
        );
        menu.set_slot(env, hotbar, stack("white_carpet", 1));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert_eq!(
            menu.slot(1).map(|s| &*s.item),
            Some("minecraft:white_carpet")
        );
        menu.carried = stack("saddle", 1);
        menu.click(env, 0, 0, Input::Pickup).unwrap();
        assert!(menu.slot(0).is_none(), "a llama has no saddle slot");
        assert_eq!(
            menu.carried.as_ref().map(|s| &*s.item),
            Some("minecraft:saddle")
        );
    });
}

/// A hopper and a dispenser are plain containers: every slot takes any item
/// and a shift-click moves between them as a chest's would.
#[test]
fn a_hopper_and_a_dispenser_take_and_move_any_item() {
    with_menu(Kind::Hopper, |env, menu| {
        assert_eq!(menu.slot_count(), 5 + 36);
        menu.set_slot(env, 0, stack("stone", 1));
        menu.set_slot(env, 1, stack("dirt", 1));
        // Both container slots take anything; a shift-click from the hotbar
        // lands in the first free container slot.
        let hotbar = 5 + 27;
        menu.set_slot(env, hotbar, stack("diamond", 3));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert_eq!(menu.slot(2).map(|s| &*s.item), Some("minecraft:diamond"));
        assert!(menu.slot(hotbar).is_none());
    });
    with_menu(Kind::Dispenser, |env, menu| {
        assert_eq!(menu.slot_count(), 9 + 36);
        for i in 0..9 {
            assert!(menu.may_place(env, i, &stack("arrow", 1).unwrap()));
            assert!(menu.may_place(env, i, &stack("stone", 1).unwrap()));
        }
    });
}

/// `BeaconMenu.updateEffects` (`ServerboundSetBeaconPacket`): with a payment
/// the sent powers are stored and one payment is spent, whatever their pyramid
/// level; 1.21.11 validates only the payment here (the screen keeps an
/// unaffordable power out, and `BeaconBlockEntity.applyEffects` gives a
/// secondary only at four levels), so a power a server would not offer is
/// still applied, never refused or a disconnect. Without a payment nothing
/// changes.
#[test]
fn a_beacon_update_spends_a_payment_and_keeps_any_sent_power() {
    with_menu(Kind::Beacon, |env, menu| {
        menu.creative = false;
        // One level of pyramid, but a tier-four power: the screen would keep
        // it out, the server applies it anyway.
        menu.data[0] = 1;
        menu.containers[MAIN][0] = stack("emerald", 1);
        let applied = menu.beacon_update(
            env,
            Some((9, "minecraft:regeneration")),
            Some((9, "minecraft:regeneration")),
        );
        assert!(applied, "a payment with any power is applied");
        assert_eq!(menu.data[1], 10, "primary stored as its id + 1");
        assert_eq!(menu.data[2], 10, "secondary stored as its id + 1");
        assert!(menu.containers[MAIN][0].is_none(), "the payment is spent");

        // No payment: `updateEffects` does nothing.
        menu.data[1] = 0;
        menu.data[2] = 0;
        let refused = menu.beacon_update(env, Some((1, "minecraft:speed")), None);
        assert!(!refused, "no payment, no update");
        assert_eq!(menu.data[1], 0, "the powers stay as they were");
    });
}

/// `GrindstoneMenu.createResult` and its result slot's `onTake`: an enchanted
/// sword shows a stripped copy once it is in, and picking that copy up pays
/// the experience the inputs were worth and clears both inputs.
#[test]
fn a_grindstone_strips_an_enchantment_and_a_take_clears_the_inputs() {
    with_menu(Kind::Grindstone, |env, menu| {
        menu.creative = false;
        let mut sword = stack("diamond_sword", 1).unwrap();
        sword.enchant("minecraft:sharpness", 3);
        menu.set_slot(env, 0, Some(sword));
        // One enchanted item alone already shows a stripped result
        // (`grindstone_result`'s single-input branch).
        let result = menu.slot(2).cloned().expect("a stripped result");
        assert_eq!(&*result.item, "minecraft:diamond_sword");
        assert!(
            result.enchantments().is_empty(),
            "the grindstone strips the sharpness"
        );
        // A plain item with nothing to combine with gives no result.
        menu.set_slot(env, 0, stack("diamond_sword", 1));
        assert!(menu.slot(2).is_none(), "a plain item alone gives no result");
        // Both inputs to combine: an enchanted sword and a plain one.
        let mut enchanted = stack("diamond_sword", 1).unwrap();
        enchanted.enchant("minecraft:sharpness", 3);
        menu.set_slot(env, 0, Some(enchanted));
        menu.set_slot(env, 1, stack("diamond_sword", 1));
        let result = menu.slot(2).cloned().expect("a combined result");
        assert_eq!(&*result.item, "minecraft:diamond_sword");
        assert!(
            result.enchantments().is_empty(),
            "the grindstone strips the sharpness when combining too"
        );
        // Picking the result up records the inputs' experience and spends both.
        menu.click(env, 2, 0, Input::Pickup).unwrap();
        assert_eq!(
            menu.carried.as_ref().map(|s| &*s.item),
            Some("minecraft:diamond_sword")
        );
        assert!(
            menu.carried
                .as_ref()
                .is_some_and(|s| s.enchantments().is_empty())
        );
        assert!(menu.slot(0).is_none(), "the first input is spent");
        assert!(menu.slot(1).is_none(), "the second input is spent");
        assert!(menu.slot(2).is_none(), "the result slot is empty");
        assert!(
            menu.ground.is_some_and(|xp| xp > 0),
            "the take pays the inputs' experience, got {:?}",
            menu.ground
        );
    });
}

/// `BrewingStandMenu`: a shift-click from the inventory routes bottles into
/// the three potion slots (0..3), a reagent into the ingredient slot (3) and a
/// fuel into the fuel slot (4), then plain items between inventory ranges. A
/// potion taken from a potion slot reaches `PotionSlot.onTake`, which records
/// it in `brewed`.
#[test]
fn a_brewing_stand_routes_shift_clicks_and_records_a_taken_potion() {
    with_menu(Kind::Brewing, |env, menu| {
        menu.creative = false;
        assert_eq!(menu.slot_count(), 5 + 36);
        let hotbar = 5 + 27;
        // A potion from the hotbar goes to the first free potion slot.
        menu.set_slot(env, hotbar, stack("potion", 1));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert_eq!(
            menu.slot(0).map(|s| &*s.item),
            Some("minecraft:potion")
        );
        assert!(menu.slot(hotbar).is_none());
        // A reagent (nether wart) goes to the ingredient slot.
        menu.set_slot(env, hotbar, stack("nether_wart", 2));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert_eq!(
            menu.slot(3).map(|s| &*s.item),
            Some("minecraft:nether_wart")
        );
        // A fuel (blaze powder) goes to the fuel slot.
        menu.set_slot(env, hotbar, stack("blaze_powder", 1));
        menu.click(env, hotbar as i32, 0, Input::QuickMove).unwrap();
        assert_eq!(menu.slot(4).map(|s| &*s.item), Some("minecraft:blaze_powder"));
        // Taking the potion out of a potion slot records it as brewed.
        menu.click(env, 0, 0, Input::Pickup).unwrap();
        assert_eq!(
            menu.carried.as_ref().map(|s| &*s.item),
            Some("minecraft:potion")
        );
        assert!(menu.slot(0).is_none(), "the potion slot emptied");
        assert_eq!(
            menu.brewed.iter().map(|s| &*s.item).collect::<Vec<_>>(),
            vec!["minecraft:potion"],
            "the take records the potion"
        );
    });
}
