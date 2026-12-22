use super::*;
use horizon_client::mobs::leash::Holder;
use horizon_core::geometry::Vec3;
use std::sync::Arc;

/// `CopperGolem.turnToStatue`: a leashed golem's lead falls as an item only
/// under `entity_drops`; without it the leash is removed and nothing drops.
/// Returns the lead items on the ground and whether the leash went.
fn statue_lead_fall(entity_drops: bool) -> (usize, bool) {
    let mut seen = None;
    super::super::native_entity_refs::tests::with_game(|game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.ui.rules.set(
            "entity_drops",
            horizon_client::gamerules::Value::Bool(entity_drops),
        );
        let kind = game
            .res
            .mob_types()
            .get("minecraft:copper_golem")
            .unwrap()
            .clone();
        game.mobs
            .push(Mob::new(71, kind, Vec3::new(0.5, 70.0, 0.5), 0.0));
        game.mobs[0].extra.leash = Some(Holder::Player);
        game.golem_become_statue(71);
        assert!(game.mobs[0].removed, "the golem became a statue");
        let leads = game
            .dropped
            .iter()
            .filter(|d| &*d.stack.item == "minecraft:lead")
            .count();
        seen = Some((leads, game.mobs[0].extra.leash.is_none()));
    });
    seen.unwrap()
}

#[test]
#[ignore = "daily"]
fn a_leashed_golem_turning_to_statue_drops_its_lead_only_with_entity_drops() {
    assert_eq!(statue_lead_fall(true), (1, true), "the lead falls");
    assert_eq!(statue_lead_fall(false), (0, true), "the leash just goes");
}
