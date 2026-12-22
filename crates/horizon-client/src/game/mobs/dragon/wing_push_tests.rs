//! Wing contacts exercise the real Game damage/equipment and velocity continuation.
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::{items::ItemStack, motion::PlayerMotion};
use horizon_core::geometry::Vec3;

#[test]
#[ignore = "daily"]
fn wing_contacts_restore_motion_and_sync_only_when_hurt_is_refused() {
    with_game(|g| {
        g.creative = false;
        let initial = Vec3::new(0.25, -0.125, 0.75);
        let push = Vec3::new(0.5, f64::from(0.2_f32), -0.25);
        g.player = Some(PlayerMotion::new(g.motion, Vec3::new(30.0, 64.0, 0.5)).unwrap());
        g.player.as_mut().unwrap().velocity = initial;
        g.armor[1] = Some(ItemStack::new("minecraft:leather_chestplate", 1));
        g.dragon_wing_knock_back(push, false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 15.0);
        assert_eq!(p.velocity, initial.add_vector(push));
        assert!(p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 1);

        // A same-strength hit in the cooldown cannot push or wear armor again.
        g.player.as_mut().unwrap().health.sync_velocity = false;
        g.dragon_wing_knock_back(push, false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 15.0);
        assert_eq!(p.velocity, initial.add_vector(push));
        assert!(!p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 1);

        // Sitting contacts must restore even a pre-existing sync marker.
        g.player.as_mut().unwrap().health.sync_velocity = true;
        g.dragon_wing_knock_back(push, true, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 15.0);
        assert_eq!(p.velocity, initial.add_vector(push));
        assert!(p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 1);

        // Outside the cooldown an accepted contact carries another push.
        for _ in 0..10 {
            g.player.as_mut().unwrap().health.advance_clock();
            g.world.game_time += 1;
        }
        g.player.as_mut().unwrap().health.sync_velocity = false;
        g.dragon_wing_knock_back(push, false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 10.0);
        assert_eq!(p.velocity, initial.add_vector(push).add_vector(push));
        assert!(p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 2);

        // Creative refusal must stand alone, not be masked by hit cooldown.
        for _ in 0..10 {
            g.player.as_mut().unwrap().health.advance_clock();
            g.world.game_time += 1;
        }
        g.creative = true;
        g.player.as_mut().unwrap().health.sync_velocity = false;
        g.dragon_wing_knock_back(push, false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 10.0);
        assert_eq!(p.velocity, initial.add_vector(push).add_vector(push));
        assert!(!p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 2);
    });
}

#[test]
#[ignore = "daily"]
fn a_shield_faces_the_dragons_origin_not_the_wing_push() {
    with_game(|g| {
        g.creative = false;
        g.player = Some(PlayerMotion::new(g.motion, Vec3::ZERO).unwrap());
        g.armor[1] = Some(ItemStack::new("minecraft:leather_chestplate", 1));
        g.inventory[0] = Some(ItemStack::new("minecraft:shield", 1));
        g.selected = 0;
        g.using = Some((0, 20));
        g.yaw = 0.0;
        let mut dragon = super::Dragon::new(Vec3::new(0.0, 0.0, 4.0), 0.0, 1);
        dragon.id = 900;
        g.dragon.replace(dragon);
        assert!(
            g.player_blocking(Some([0.0, 0.0, 4.0]), "minecraft:mob_attack", false)
                .is_some()
        );
        // The source is ahead, although the deliberately independent push points sideways.
        g.dragon_wing_knock_back(Vec3::new(0.5, 0.2, 0.0), false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 20.0);
        assert_eq!(p.velocity, Vec3::ZERO);
        assert!(!p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 0);
        // Items.SHIELD uses ItemDamageFunction(3, 1, 1): floor(1 + 5).
        assert_eq!(g.inventory[0].as_ref().unwrap().damage, 6);
    });
}

/// `EnderDragon.knockBack`: a team that forbids friendly fire keeps the
/// player whole (no 5 damage, no armor wear) but the wing push still
/// lands, with no hurt marking its velocity; lifting the gate lets the
/// same contact hurt and carry another push.
#[test]
#[ignore = "daily"]
fn a_team_protected_player_is_pushed_but_not_hurt_by_a_wing() {
    with_game(|g| {
        g.creative = false;
        let initial = Vec3::new(0.25, -0.125, 0.75);
        let push = Vec3::new(0.5, f64::from(0.2_f32), -0.25);
        g.player = Some(PlayerMotion::new(g.motion, Vec3::new(30.0, 64.0, 0.5)).unwrap());
        g.player.as_mut().unwrap().velocity = initial;
        g.armor[1] = Some(ItemStack::new("minecraft:leather_chestplate", 1));
        g.dragon_wing_knock_back(push, false, false);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 20.0);
        assert_eq!(p.velocity, initial.add_vector(push));
        assert!(!p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 0);

        g.dragon_wing_knock_back(push, false, true);
        let p = g.player.as_ref().unwrap();
        assert_eq!(p.health.health(), 15.0);
        assert_eq!(p.velocity, initial.add_vector(push).add_vector(push));
        assert!(p.health.sync_velocity);
        assert_eq!(g.armor[1].as_ref().unwrap().damage, 1);
    });
}

/// `EnderDragon.hurt` (head and neck): the dragon and the player on one
/// friendly-fire-off team take no head damage; turning friendly fire on
/// lets the same contact land its 10.
#[test]
#[ignore = "daily"]
fn a_team_protected_player_takes_no_head_damage_from_the_dragon() {
    with_game(|g| {
        g.creative = false;
        let at = Vec3::new(100.0, 70.0, -20.0);
        g.player = Some(PlayerMotion::new(g.motion, at).unwrap());
        let mut dragon = super::Dragon::new(at, 0.0, 1);
        dragon.id = 900;
        for part in dragon.parts.iter_mut() {
            part.0 = Vec3::new(300.0, 70.0, -20.0);
        }
        dragon.parts[0].0 = at;
        g.dragon.replace(dragon);
        g.persist.uuids.insert(900, [1, 2, 3, 4]);
        let board = &mut g.score.board;
        board.add_team("red").allow_friendly_fire = false;
        board.add_to_team(&crate::save::uuid_text([1, 2, 3, 4]), "red");
        // The host player's scoreboard name (`acting_player_name`).
        board.add_to_team("Player", "red");

        g.dragon_contacts();
        assert_eq!(g.player.as_ref().unwrap().health.health(), 20.0);

        g.score.board.team_mut("red").unwrap().allow_friendly_fire = true;
        g.dragon_contacts();
        assert_eq!(g.player.as_ref().unwrap().health.health(), 10.0);
    });
}
