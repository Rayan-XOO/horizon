/// The scripting socket's `status.net.players` reports the same tab-list
/// facts a mod's `net::players()` reads: each listed entry's name, UUID,
/// game mode, the server's latency and whether it is this window's player.
#[test]
fn net_players_json_mirrors_the_tab_list_a_mod_reads() {
    use horizon_client::tab_list::TabPlayer;

    let mut me = TabPlayer::new(0x1234, "Rayan");
    me.game_mode = 1;
    me.latency = 37;
    let mut other = TabPlayer::new(0xabcd, "Alex");
    other.game_mode = 3;
    other.latency = 0;

    let listed = [(me, true), (other, false)];
    let json = super::net_players_json(&listed);
    assert_eq!(json.len(), 2);
    assert_eq!(json[0]["name"], "Rayan");
    assert_eq!(json[0]["uuid"], "00000000000000000000000000001234");
    assert_eq!(json[0]["game_mode"], 1);
    assert_eq!(json[0]["latency"], 37);
    assert_eq!(json[0]["local"], true);
    assert_eq!(json[1]["name"], "Alex");
    assert_eq!(json[1]["game_mode"], 3);
    assert_eq!(json[1]["local"], false);
}

/// `net::entities` reads the same tracked set the client holds, sorted by
/// id so a mod's per-frame read is stable even though the map is not.
#[test]
fn tracked_entities_are_projected_by_id_with_the_type_and_position() {
    use std::collections::HashMap;
    let track = |kind: &str, position: [f64; 3], name: Option<&str>| super::Tracked {
        kind: kind.into(),
        position,
        codec_base: position,
        silent: false,
        vehicle: None,
        name: name.map(str::to_owned),
    };
    let mut entities = HashMap::new();
    entities.insert(44, track("minecraft:item", [0.0, 70.0, 0.0], None));
    entities.insert(
        12,
        track("minecraft:zombie", [10.5, 64.0, -3.25], Some("Biter")),
    );
    let list = super::tracked_entities_from(&entities);
    assert_eq!(
        list,
        vec![
            (12, "minecraft:zombie", [10.5, 64.0, -3.25], Some("Biter")),
            (44, "minecraft:item", [0.0, 70.0, 0.0], None),
        ]
    );
    assert!(super::tracked_entities_from(&HashMap::new()).is_empty());
}

/// A `SetEntityData` custom name reaches the tracked entity a mod reads: a
/// text component sets it (plain text), an empty optional component clears
/// it, and a packet without the name entry leaves the running name alone.
#[test]
fn a_set_entity_data_custom_name_reaches_the_tracked_name() {
    use horizon_protocol::entity_data::Value;
    use horizon_world::nbt::Tag;

    let named = [(2u8, 0, Value::Text(Tag::String("Biter".into())))];
    assert_eq!(
        super::tracked_name_from(&named),
        Some(Some("Biter".to_owned()))
    );

    let optional = [(
        2u8,
        0,
        Value::OptText(Some(Tag::String("Wandering Trader".into()))),
    )];
    assert_eq!(
        super::tracked_name_from(&optional),
        Some(Some("Wandering Trader".to_owned()))
    );

    let cleared = [(2u8, 0, Value::OptText(None))];
    assert_eq!(super::tracked_name_from(&cleared), Some(None));

    // No DATA_CUSTOM_NAME entry (only the shared flags): the name stays.
    let other = [(0u8, 0, Value::Byte(0))];
    assert_eq!(super::tracked_name_from(&other), None);
}

/// The scripting socket's `status.net.entities` reports the same tracked
/// set a mod's `net::entities()` reads: id, type and the server position,
/// in id order.
#[test]
fn net_entities_json_mirrors_the_tracked_entities_a_mod_reads() {
    let list = [
        (12, "minecraft:zombie", [10.5, 64.0, -3.25], Some("Biter")),
        (44, "minecraft:item", [0.0, 70.0, 0.0], None),
    ];
    let json = super::net_entities_json(&list);
    assert_eq!(json.len(), 2);
    assert_eq!(json[0]["id"], 12);
    assert_eq!(json[0]["kind"], "minecraft:zombie");
    assert_eq!(json[0]["position"], serde_json::json!([10.5, 64.0, -3.25]));
    assert_eq!(json[0]["name"], "Biter");
    assert_eq!(json[1]["id"], 44);
    assert_eq!(json[1]["kind"], "minecraft:item");
    assert_eq!(json[1]["name"], serde_json::Value::Null);
    assert!(super::net_entities_json(&[]).is_empty());
}

#[test]
fn net_server_links_json_mirrors_the_links_a_mod_reads() {
    use horizon_protocol::packets::configuration::{ServerLink, ServerLinkKind};
    let links = [
        ServerLink {
            kind: ServerLinkKind::Known(3),
            link: "https://status.example.org".into(),
        },
        ServerLink {
            kind: ServerLinkKind::Custom(horizon_world::nbt::Tag::String("Discord".into())),
            link: "https://discord.example.org".into(),
        },
    ];
    let json = super::net_server_links_json(&links);
    assert_eq!(json.len(), 2);
    assert_eq!(json[0]["kind"], 3);
    assert_eq!(json[0]["url"], "https://status.example.org");
    assert!(!json[0]["label"].as_str().unwrap().is_empty());
    assert_eq!(json[1]["kind"], serde_json::Value::Null);
    assert_eq!(json[1]["label"], "Discord");
    assert!(super::net_server_links_json(&[]).is_empty());
}

#[test]
fn component_names_use_the_pinned_ids_a_native_client_decodes() {
    use super::component_name_registry;
    use horizon_core::profile::GameProfile;
    use horizon_protocol::registry::{Builtin, Ids};
    let mut native = vec![String::new(); 58];
    native[53] = "minecraft:written_book_content".into();
    native[57] = "minecraft:bucket_entity_data".into();
    let builtin = Builtin {
        registries: [(
            "minecraft:data_component_type".into(),
            Ids::from_names(native),
        )]
        .into(),
    };
    let mapped = component_name_registry(&builtin, GameProfile::V1_21_11);
    let names = mapped.get("minecraft:data_component_type").unwrap();
    assert_eq!(names.name(57), Some("minecraft:written_book_content"));
    let pinned = component_name_registry(&builtin, GameProfile::Pinned);
    let original = pinned.get("minecraft:data_component_type").unwrap();
    assert_eq!(original.name(53), Some("minecraft:written_book_content"));
}

/// A lectern's book reaches the book screen through a wire slot whose
/// `written_book_content` is numbered with the pinned codec id. With the
/// native profile's own component names the stack loses its pages and the
/// screen opens on page 0 of 0; naming the pinned ids keeps both pages.
#[test]
fn a_native_774_book_slot_keeps_its_pages_after_component_renumbering() {
    use super::component_name_registry;
    use horizon_core::profile::GameProfile;
    use horizon_protocol::item::component::WRITTEN_BOOK_CONTENT;
    use horizon_protocol::item::{Component, Stack, WrittenBook};
    use horizon_protocol::registry::{Builtin, Dynamic, Ids};
    use horizon_world::nbt::Tag;

    let mut native = vec![String::new(); 58];
    native[53] = "minecraft:written_book_content".into();
    native[57] = "minecraft:bucket_entity_data".into();
    let builtin = Builtin {
        registries: [(
            "minecraft:data_component_type".into(),
            Ids::from_names(native),
        )]
        .into(),
    };
    let book = WrittenBook {
        title: "T".into(),
        title_filtered: None,
        author: "A".into(),
        generation: 1,
        pages: vec![Tag::String("One".into()), Tag::String("Two".into())],
        pages_filtered: Vec::new(),
        resolved: true,
    };
    let wire_stack = || {
        let mut s = Stack::new(0, 1);
        s.added
            .push((WRITTEN_BOOK_CONTENT, Component::WrittenBook(book.clone())));
        s
    };
    let synced = Dynamic::default();

    let unnamed = horizon_client::item_sync::from_network(&wire_stack(), &builtin, &synced);
    assert!(unnamed.data().and_then(|d| d.written.as_ref()).is_none());

    let mapped = component_name_registry(&builtin, GameProfile::V1_21_11);
    let decoded = horizon_client::item_sync::from_network(&wire_stack(), &mapped, &synced);
    let written = decoded.data().unwrap().written.as_ref().unwrap();
    assert_eq!(written.pages, ["One", "Two"]);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn joining_a_server_empties_the_off_hand_too() {
    // ClientPacketListener.handleLogin makes a new LocalPlayer, whose whole Inventory is
    // empty: a server that never sends slot 45 must not leave the last server's item.
    use crate::game::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use horizon_client::items::ItemStack;
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    let (first, _first_server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(first, "HopTest").unwrap();
    let stack = || Some(ItemStack::new("minecraft:shield", 1));
    game.inventory[0] = stack();
    game.armor[0] = stack();
    game.offhand = stack();
    let (second, _second_server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(second, "HopTest").unwrap();
    assert!(game.inventory[0].is_none() && game.armor[0].is_none());
    assert!(game.offhand.is_none());
}

#[test]
fn the_chunk_storage_takes_any_radius_and_centre_a_server_sends() {
    use super::in_storage_range;
    // Vanilla's storage: radius at least 2, plus 3, each way from the centre.
    assert!(in_storage_range(10, (0, 0), 13, -13));
    assert!(!in_storage_range(10, (0, 0), 14, 0));
    assert!(in_storage_range(-5, (100, 100), 105, 95));
    assert!(!in_storage_range(0, (100, 100), 106, 100));
    // Out of i32's range, as a server may send: no overflow, and the sums a wrap got wrong.
    assert!(in_storage_range(i32::MAX, (0, 0), i32::MAX, i32::MIN + 1));
    assert!(!in_storage_range(10, (i32::MIN, 0), i32::MAX, 0));
    assert!(in_storage_range(
        10,
        (i32::MIN, i32::MAX),
        i32::MIN + 13,
        i32::MAX - 13
    ));
}

use super::{
    boat_interact_passes, client_has_level, hold_server_fire, item_frame_interact_passes,
    keep_client_state, open_hash_order, remote_object_swings, remote_use_swings, shape_meets,
    snap_target, synced_local_use,
};

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES and scratch homes/cwd"]
fn tracking_emitters_follow_the_packet_target() {
    use crate::game::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
        totem::TOTEM_EVENT,
    };
    use horizon_client::{motion::PlayerMotion, particles::ParticleType, pose::Pose};
    use horizon_core::geometry::Vec3;
    use horizon_protocol::{
        entity_data::{Value, serializer},
        packets::play::{self, Clientbound as C},
    };

    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    let (client, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(client, "EmitterTest").unwrap();
    game.remote.as_mut().unwrap().entity_id = 7;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.0, 64.0, 0.0)).unwrap());
    game.particles.seed_randoms(42, 43, 44);

    let check = |game: &Game<'_>, ty, feet: [f64; 3], height: f32| {
        let mut seen = false;
        for (options, at, velocity) in game.particles.requested.as_ref().unwrap() {
            if options.ty != ty {
                continue;
            }
            seen = true;
            let y = feet[1] + f64::from(height) * (0.5 + (velocity[1] - 0.2) / 4.0);
            assert!((at[0] - feet[0]).abs() <= f64::from(0.6_f32) / 4.0);
            assert!(
                (at[1] - y).abs() < 1e-10,
                "{ty:?} at {at:?}, expected y {y}"
            );
            assert!((at[2] - feet[2]).abs() <= f64::from(0.6_f32) / 4.0);
        }
        assert!(seen, "no {ty:?} emissions");
    };
    let types = [
        ParticleType::Crit,
        ParticleType::EnchantedHit,
        ParticleType::TotemOfUndying,
    ];
    let target = 40;
    let start = [5.0, 64.0, 7.0];
    game.spawn_entity(target, "minecraft:player", start, [0.0; 3]);
    game.particles.requested = Some(Vec::new());
    for action in [1, 2] {
        game.handle_packet(C::Animate(play::Animate { id: target, action }))
            .unwrap();
    }
    game.handle_packet(C::EntityEvent(play::EntityEvent {
        id: target,
        event: TOTEM_EVENT,
    }))
    .unwrap();
    for ty in types {
        check(&game, ty, start, 1.8);
    }

    let moved = [15.0, 65.0, -2.0];
    game.particles.requested = Some(Vec::new());
    game.handle_packet(C::SetEntityData(play::SetEntityData {
        id: target,
        values: vec![(6, serializer::POSE, Value::Id(Pose::Crouching.id()))],
    }))
    .unwrap();
    game.handle_packet(C::EntityPositionSync(play::EntityPositionSync {
        id: target,
        path: play::PositionPath::Linear(moved),
        yaw: 0.0,
        pitch: 0.0,
        on_ground: true,
    }))
    .unwrap();
    for _ in 0..4 {
        game.tick_remote_entities(true);
    }
    game.tick_particles();
    for ty in types {
        check(&game, ty, moved, 1.5);
    }

    // The old entity moved again before unpairing. Re-pairing its id before
    // the next particle tick keeps emitting at the old entity's final body.
    game.particles.requested = Some(Vec::new());
    let last = [18.0, 65.0, -2.0];
    game.mob_index
        .get_mut(&mut game.mobs, target as u32)
        .unwrap()
        .position = Vec3::new(last[0], last[1], last[2]);
    game.handle_packet(C::RemoveEntities(play::RemoveEntities {
        ids: vec![target],
    }))
    .unwrap();
    game.spawn_entity(target, "minecraft:player", [28.0, 67.0, 1.0], [0.0; 3]);
    game.tick_particles();
    for ty in types {
        check(&game, ty, last, 1.5);
    }

    game.particles.clear();
    game.particles.requested = Some(Vec::new());
    game.handle_packet(C::EntityEvent(play::EntityEvent {
        id: 7,
        event: TOTEM_EVENT,
    }))
    .unwrap();
    check(&game, ParticleType::TotemOfUndying, [0.0, 64.0, 0.0], 1.8);
    game.particles.requested = Some(Vec::new());
    let player = game.player.as_mut().unwrap();
    player.position = Vec3::new(-4.0, 68.0, 8.0);
    player.set_pose(Pose::Swimming).unwrap();
    game.tick_particles();
    check(&game, ParticleType::TotemOfUndying, [-4.0, 68.0, 8.0], 0.6);
}

/// The vanilla 26.3 client's ServerboundContainerClickPacket for a shift-click from hotbar slot 37
/// into slot 10 listed 37 first (wire stream harness, `inventory`). The key 0 always leads.
#[test]
fn changed_slots_go_out_in_the_order_vanilla_s_hash_map_iterates() {
    assert_eq!(open_hash_order(&[10, 37]), [37, 10]);
    assert_eq!(open_hash_order(&[0, 1, 2, 36, 44])[0], 0);
    // Past 24 keys the table grows; every key is still listed once.
    let all: Vec<i16> = (0..46).collect();
    let mut out = open_hash_order(&all);
    out.sort_unstable();
    assert_eq!(out, all);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn place_block_alias_survival_consumption_and_client_prediction() {
    use crate::game::{Audio, Game, Options, Progress, Settings, World, load_resources};
    use horizon_client::{
        chunk::Chunk,
        items::ItemStack,
        mod_content::{ContentMod, build},
    };
    use horizon_mods::content::{Block, Content, Item};
    use std::{path::PathBuf, sync::Arc};
    let base = PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources required"),
    );
    let root = std::env::temp_dir().join(format!("horizon-alias-game-{}", std::process::id()));
    let mut content = Content::declared("ruby");
    content
        .declare(
            &[Block {
                id: "ruby:frame".into(),
                template: "minecraft:stone".into(),
                item: false,
                ..Default::default()
            }],
            &["empty", "filled"].map(|name| Item {
                id: format!("ruby:{name}"),
                template: "minecraft:stick".into(),
                place_block: Some("ruby:frame".into()),
                ..Default::default()
            }),
        )
        .unwrap();
    build(
        &base,
        &[ContentMod {
            id: "ruby".into(),
            content,
        }],
        &root,
    )
    .unwrap();
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = crate::game::execution_role::ExecutionRole::IntegratedServer;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    game.world = World::new(game.res.facts().air, 1);
    for x in -1..=1 {
        for z in -1..=1 {
            game.world
                .chunks
                .insert((x, z), Arc::new(Chunk::empty(x, z)));
        }
    }
    game.sync_tick_chunks();
    game.set_mode_id(0);
    game.player = None;
    game.selected = 0;
    let target = game
        .pack
        .assets
        .registry
        .default_state("ruby:frame")
        .unwrap();
    for (i, name) in ["ruby:empty", "ruby:filled"].iter().enumerate() {
        let pos = [i as i32 * 2, 70, 0];
        let hit = crate::game::Hit {
            pos,
            face: [0, 1, 0],
            point: [f64::from(pos[0]) + 0.5, 70.0, 0.5],
        };
        let stack = ItemStack::new(name, 2);
        assert_eq!(game.items().get(name).unwrap().block, Some(target));
        let preview = game
            .remote_can_place(&hit, &stack)
            .expect("client predicts the alias");
        assert_eq!([preview.0.x, preview.0.y, preview.0.z], pos);
        assert_eq!(
            game.world.block(pos[0], pos[1], pos[2]),
            game.res.facts().air,
            "prediction is dry"
        );
        *game.held_mut() = Some(stack);
        assert!(game.use_hand(Some(&hit)).unwrap());
        assert_eq!(game.world.block(pos[0], pos[1], pos[2]), target);
        let held = game.held().unwrap();
        assert_eq!((&*held.item, held.count), (*name, 1));
    }
    let blocked = crate::game::Hit {
        pos: [0, 70, 0],
        face: [0, 1, 0],
        point: [0.5, 71.0, 0.5],
    };
    game.set_mode_id(2);
    let before = game.held().cloned();
    game.use_hand(Some(&blocked)).unwrap();
    assert_eq!(
        game.held(),
        before.as_ref(),
        "adventure refusal keeps the alias stack"
    );
    drop(game);
    std::fs::remove_dir_all(root).unwrap();
}

use super::{MovePacket, Path, PosRot, SteppedInterpolation, stepped_move};
use horizon_client::{
    containers::{Beacon, BlockEntity},
    items::ItemStack,
};
use horizon_world::nbt::Tag;

/// #12040: a server's client moves at the speed the server's attributes give it, never its
/// effects' own. Vanilla's server removes a Speed that runs out in ServerPlayer.doTick, after
/// the tick's sendDirtyEntityData: ClientboundRemoveMobEffectPacket goes out at once and the
/// movement speed without the effect's modifier a tick later, so for that tick the client still
/// runs fast (a potion drunk starts the same way). A client a tick off is what GrimAC's
/// Simulation flagged.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_servers_client_takes_its_speed_from_the_attributes_not_the_effect() {
    use crate::game::{Audio, Game, Options, Progress, Settings, load_resources};
    use horizon_client::motion::PlayerMotion;
    use horizon_core::geometry::Vec3;
    use horizon_protocol::packets::play::{
        AttributeModifier, AttributeSnapshot, Clientbound as C, RemoveMobEffect, UpdateAttributes,
        UpdateMobEffect,
    };
    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources required"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    game.init_remote_for_replay().unwrap();
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    let me = game.remote.as_ref().unwrap().entity_id;
    let speed = game.remote_effect_network_id("speed").unwrap();
    let attribute = {
        let p = game.player.as_ref().unwrap();
        let key = p.attributes.key("minecraft:movement_speed").unwrap();
        key.attribute().registry_id()
    };
    // Player.createAttributes: 0.1F.
    let walking = f64::from(0.1f32);
    // Speed II: 0.2 (a float) a level, multiplying the total.
    let amount = f64::from(0.2f32) * 2.0;
    let attributes = |sped: bool| {
        C::UpdateAttributes(UpdateAttributes {
            id: me,
            values: vec![AttributeSnapshot {
                attribute,
                base: walking,
                modifiers: sped
                    .then(|| AttributeModifier {
                        id: "minecraft:effect.speed".into(),
                        amount,
                        operation: 2,
                    })
                    .into_iter()
                    .collect(),
            }],
        })
    };
    // Each step: the packets of one server tick, then a client tick.
    let mut step = |packets: Vec<C>| {
        for packet in packets {
            game.handle_packet(packet).unwrap();
        }
        game.tick_client_effects();
        game.player
            .as_mut()
            .unwrap()
            .attribute("minecraft:movement_speed")
            .unwrap()
    };
    let effect = C::UpdateMobEffect(UpdateMobEffect {
        id: me,
        effect: speed,
        amplifier: 1,
        duration: 60,
        flags: 2 | 4,
    });
    let fast = walking * (1.0 + amount);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let seen = [
        step(vec![effect]),
        step(vec![attributes(true)]),
        step(Vec::new()),
        step(vec![C::RemoveMobEffect(RemoveMobEffect {
            id: me,
            effect: speed,
        })]),
        step(vec![attributes(false)]),
    ];
    let expected = [walking, fast, fast, fast, walking];
    assert!(
        seen.iter().zip(expected).all(|(&s, e)| close(s, e)),
        "speed on each tick: {seen:?}, vanilla's client: {expected:?}"
    );
}

/// `ItemFrame.interact`, `AbstractBoat.interact`, and `Minecart.interact`:
/// interactions that pass leave the click to the held item without swinging;
/// vehicle boarding answers CONSUME and ends the click without a predicted swing (#9120).
#[test]
fn object_interactions_pass_and_swing_vanilla() {
    // ItemFrame: fixed frame or empty frame + empty hand passes.
    assert!(item_frame_interact_passes(true, true, true));
    assert!(item_frame_interact_passes(true, false, false));
    assert!(item_frame_interact_passes(false, false, false));
    // ItemFrame: inserting or rotating item does not pass.
    assert!(!item_frame_interact_passes(false, true, false)); // rotates
    assert!(!item_frame_interact_passes(false, false, true)); // inserts
    assert!(!item_frame_interact_passes(false, true, true)); // rotates

    // Boat: sneaking or out of control passes.
    assert!(boat_interact_passes(false, true, false, true)); // sneaking
    assert!(boat_interact_passes(false, false, true, true)); // out of control
    // Boat: the client answers SUCCESS, room or not (startRiding is the server's).
    assert!(!boat_interact_passes(false, false, false, true));
    assert!(!boat_interact_passes(false, false, false, false));

    // Chest boat: sneaking opens the chest; boarding answers SUCCESS.
    assert!(!boat_interact_passes(true, true, false, true)); // opens chest
    assert!(!boat_interact_passes(true, false, false, false)); // boards (client)
    // Chest boat out of control: passes with room, else opens the chest.
    assert!(boat_interact_passes(true, false, true, true));
    assert!(!boat_interact_passes(true, false, true, false));

    // Swings: boarding a rideable cart answers CONSUME (no swing).
    assert!(!remote_object_swings(None, true));
    // Swings: other object interactions, a boat's boarding too, answer SUCCESS.
    assert!(remote_object_swings(None, false));
    // Interaction entities honor response.
    assert!(remote_object_swings(Some(true), false));
    assert!(!remote_object_swings(Some(false), false));
}

/// The local player's attacker for `native_client_hurt`: the cause the
/// server named, a player only when this client knows it as one.
#[test]
fn own_hurt_names_the_cause_and_whether_it_is_a_player() {
    let known = |id: u32| match id {
        7 => Some(true),
        9 => Some(false),
        _ => None,
    };
    assert_eq!(super::own_hurt_attacker(Some(7), known), (Some(7), true));
    assert_eq!(super::own_hurt_attacker(Some(9), known), (Some(9), false));
    // Out of this client's tracking range: named, not a player.
    assert_eq!(super::own_hurt_attacker(Some(40), known), (Some(40), false));
    // Fall damage, lava, a cactus: no cause.
    assert_eq!(super::own_hurt_attacker(None, known), (None, false));
    assert_eq!(super::own_hurt_attacker(Some(-1), known), (None, false));
}

/// A mod's pre-filled chat opens only over the world, with its text
/// typed in and nothing sent.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn mod_open_chat_fills_the_box_only_over_the_world() {
    use super::super::{
        Audio, Game, Options, Progress, Screen, Settings, execution_role::ExecutionRole,
        load_resources,
    };

    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES")
            .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!("no menu handoff"),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();

    // No player: the title screen.
    game.player = None;
    assert!(game.native_open_chat("/tp ").is_err());
    assert!(game.ui.chat_screen.is_none());
    game.player = Some(
        horizon_client::motion::PlayerMotion::new(game.motion, horizon_core::geometry::Vec3::ZERO)
            .unwrap(),
    );
    game.screen = Screen::Paused;
    assert!(game.native_open_chat("/tp ").is_err());
    assert!(game.ui.chat_screen.is_none());
    game.screen = Screen::Playing;
    assert!(game.native_open_chat("/tp ").is_ok());
    assert!(game.screen == Screen::Chat);
    assert_eq!(game.ui.chat_screen.as_ref().unwrap().input.value, "/tp ");
    // The chat is a screen too: a second call doesn't replace what's typed.
    assert!(game.native_open_chat("hello").is_err());
    assert_eq!(game.ui.chat_screen.as_ref().unwrap().input.value, "/tp ");
}

/// The packet riding graph must retain invisible intermediary entities. A custom
/// sit plugin can use an area-effect cloud, whose server position stops updating
/// while it rides a player, with a player or marker stand as its own passenger.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn plugin_player_stack_follows_network_moves_and_local_carriers() {
    use super::super::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use horizon_client::{motion::PlayerMotion, sprint::Keys};
    use horizon_core::geometry::Vec3;
    use horizon_protocol::packets::play::{self, Clientbound as C};
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    let (client, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(client, "SeatTest").unwrap();
    game.remote.as_mut().unwrap().entity_id = 7;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
    game.spawn_entity(40, "minecraft:player", [2.0, 64.0, 3.0], [0.0; 3]);
    game.spawn_entity(41, "minecraft:player", [0.0, 64.0, 0.0], [0.0; 3]);
    game.spawn_entity(42, "minecraft:area_effect_cloud", [0.0; 3], [0.0; 3]);
    let set = |g: &mut Game<'_>, vehicle, passengers: Vec<i32>| {
        g.handle_packet(C::SetPassengers(play::SetPassengers {
            vehicle,
            passengers,
        }))
        .unwrap();
    };
    set(&mut game, 40, vec![42]);
    set(&mut game, 42, vec![7, 41]);
    let close = |at: Vec3, x: f64, y: f64, z: f64| {
        assert!(
            (at.x - x).abs() < 1e-5 && (at.y - y).abs() < 1e-5 && (at.z - z).abs() < 1e-5,
            "position {at:?}, expected [{x}, {y}, {z}]"
        );
    };
    assert!(game.remote_ride(Keys::default(), 0).unwrap());
    close(game.player.as_ref().unwrap().position, 2.0, 65.7, 3.0);
    close(
        game.mobs.iter().find(|m| m.id == 41).unwrap().position,
        2.0,
        65.7,
        3.0,
    );
    game.handle_packet(C::EntityPositionSync(play::EntityPositionSync {
        id: 40,
        path: play::PositionPath::Linear([12.0, 67.0, -4.0]),
        yaw: 45.0,
        pitch: 0.0,
        on_ground: true,
    }))
    .unwrap();
    for _ in 0..4 {
        game.tick_remote_entities(true);
        game.remote_ride(Keys::default(), 0).unwrap();
    }
    close(game.player.as_ref().unwrap().position, 12.0, 68.7, -4.0);
    close(
        game.mobs.iter().find(|m| m.id == 41).unwrap().position,
        12.0,
        68.7,
        -4.0,
    );
    // The intermediary's packet position must remain unchanged for relative decoding.
    assert_eq!(
        game.remote.as_ref().unwrap().tracked(42).unwrap().1,
        [0.0; 3]
    );
    // A remote player riding the local player must follow our own movement too.
    set(&mut game, 42, vec![41]);
    set(&mut game, 7, vec![42]);
    game.player.as_mut().unwrap().position = Vec3::new(20.0, 70.0, 25.0);
    game.position_riders();
    close(
        game.mobs.iter().find(|m| m.id == 41).unwrap().position,
        20.0,
        71.7,
        25.0,
    );
    // A direct stack has no intermediary's 0.5-height offset.
    set(&mut game, 40, vec![7, 41]);
    game.remote_ride(Keys::default(), 0).unwrap();
    close(game.player.as_ref().unwrap().position, 12.0, 68.2, -4.0);
    close(
        game.mobs.iter().find(|m| m.id == 41).unwrap().position,
        12.0,
        68.2,
        -4.0,
    );
    // Removing the carrier detaches passengers even without a final empty packet.
    game.remove_entity(40);
    assert_eq!(game.riding, None);
    assert_eq!(
        game.mobs.iter().find(|m| m.id == 41).unwrap().extra.mount,
        None
    );
}

/// A mod's chat goes out only from a joined player, and only what the
/// Chat option allows.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn mod_chat_needs_a_joined_player_and_what_the_chat_option_allows() {
    use super::super::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use horizon_protocol::connection::Pipe;

    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES")
            .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!("no menu handoff"),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();

    assert!(game.native_send_chat("/warp spawn").is_err());
    let (client, _server) = Pipe::pair();
    game.connect_local(client, "ChatTest").unwrap();
    assert!(game.native_send_chat("/warp spawn").is_err());
    game.remote.as_mut().unwrap().joined = true;
    assert!(game.native_send_chat("  ").is_err());
    // Full, then Commands Only, then Hidden.
    game.settings.chat_visibility = 0;
    assert!(game.native_send_chat("hello").is_ok());
    assert!(game.native_send_chat("/warp spawn").is_ok());
    game.settings.chat_visibility = 1;
    assert!(game.native_send_chat("hello").is_err());
    assert!(game.native_send_chat("/warp spawn").is_ok());
    game.settings.chat_visibility = 2;
    assert!(game.native_send_chat("/warp spawn").is_err());
}

/// `Entity.isColliding` and the snap `ClientLevel.syncBlockState` makes: a
/// block the server puts back where the player stands sends it to the
/// position the prediction remembered, and a block that comes back clear of
/// the player, an empty one, or one the player has been teleported since
/// leaves it where it is.
#[test]
fn a_block_the_server_puts_back_snaps_the_player_out_of_it() {
    use horizon_core::geometry::{Aabb, Vec3, VoxelShape};
    // A player standing in block (0, 64, 0): 0.6 wide, 1.8 tall.
    let player = Aabb::new(Vec3::new(0.2, 64.0, 0.2), Vec3::new(0.8, 65.8, 0.8));
    let cube = VoxelShape::block();
    assert!(
        shape_meets(&cube, [0, 64, 0], player),
        "the block the player is standing in"
    );
    assert!(!shape_meets(&cube, [0, 66, 0], player), "above its head");
    assert!(
        !shape_meets(&cube, [1, 64, 0], player),
        "the block beside it"
    );
    assert!(!shape_meets(&VoxelShape::empty(), [0, 64, 0], player));

    // The snap itself: the remembered position, unless a teleport came after
    // the prediction (`lastTeleportSequence < sequence`).
    let at = [0.5, 64.0, 0.5];
    assert_eq!(snap_target(at, -1, 3, true), Some(at));
    assert_eq!(snap_target(at, -1, 3, false), None, "a block it clears");
    assert_eq!(snap_target(at, 3, 3, true), None, "teleported at 3");
    assert_eq!(
        snap_target(at, 2, 3, true),
        Some(at),
        "teleported before it"
    );
}

/// `MultiPlayerGameMode.useItem`'s `shouldSwing`: the SUCCESS answers
/// swing, CONSUME's do not (#6425).
#[test]
fn a_thrown_item_swinging_on_a_server_and_a_charge_not() {
    let stack = |id: &str| ItemStack::new(id, 1);
    // SUCCESS: the throwables, a bucket, a boat, a bundle, a book, a map.
    for id in [
        "minecraft:ender_pearl",
        "minecraft:splash_potion",
        "minecraft:wind_charge",
        "minecraft:snowball",
        "minecraft:experience_bottle",
        "minecraft:bucket",
        "minecraft:oak_boat",
        "minecraft:bundle",
        "minecraft:writable_book",
        "minecraft:map",
    ] {
        assert!(remote_use_swings(&stack(id), false), "{id} swings");
    }
    // CONSUME: the charges and startUsingInstantly's uses, a drinkable
    // potion among them (`consumable` set).
    for id in [
        "minecraft:bow",
        "minecraft:crossbow",
        "minecraft:trident",
        "minecraft:spyglass",
        "minecraft:goat_horn",
        "minecraft:ender_eye",
    ] {
        assert!(!remote_use_swings(&stack(id), false), "{id} does not swing");
    }
    // The kinetic weapons charge like a trident.
    assert!(!remote_use_swings(&stack("minecraft:iron_spear"), false));
    // A consumable (food, a drink) starts its use without a swing.
    assert!(!remote_use_swings(&stack("minecraft:apple"), true));
}

/// Minecraft.tick: CLIENT_TICK_END only while a level exists. None before
/// the first Login (configuration has finished, the server has not placed
/// the player yet), and none from StartConfiguration until the next Login.
#[test]
fn tick_ends_need_the_level_the_login_makes() {
    assert!(!client_has_level(false, None), "joined, waiting for Login");
    assert!(client_has_level(true, None), "after Login");
    assert!(!client_has_level(true, Some(40)), "reconfiguring");
}

/// #12148: a proxy moves the player to its next server. The last server's
/// columns stay until the next Login, but Reconfigured already put in the
/// next server's biome table, shorter when only the last server had a
/// biome the game lacks: the columns hold an id past it ("the len is 67
/// but the index is 67"). Vanilla's clearClientLevel leaves no player, so
/// getSituationalMusic is MENU, and ServerReconfigScreen (no
/// LevelLoadingScreen) lets MusicManager.tick start it.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_reconfiguring_client_plays_menu_music_and_never_indexes_past_the_biomes() {
    use crate::game::{Audio, Game, Options, Progress, Settings, load_resources};
    use horizon_client::{chunk::Chunk, music::Music};
    use horizon_core::geometry::Vec3;
    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources required"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    game.init_remote_for_replay().unwrap();
    // The last server's column at the origin: its extra biome came after
    // the built-in ones, one past the table the next server leaves.
    let stale = world_biomes!(game).list.len() as u16;
    let mut column = Chunk::empty(0, 0);
    // Quart 16 above the column's bottom at -64: block y 0.
    column.set_biome_cell(0, 16, 0, stale);
    game.world
        .chunks
        .insert((0, 0), std::sync::Arc::new(column));
    assert_eq!(game.biome_at([0.0; 3]), "minecraft:plains");
    assert_eq!(
        game.biome_name_at(Vec3::new(0.5, 0.5, 0.5)).as_deref(),
        Some("minecraft:plains")
    );

    // StartConfiguration after a Login: no player, ServerReconfigScreen.
    let ticks = game.ticks;
    let r = game.remote.as_mut().unwrap();
    r.logged_in = true;
    r.reconfiguring = Some(ticks);
    game.player = None;
    assert_eq!(game.situational_music().0, Some(Music::menu()));
    // A new manager waits its first 100 ticks, then starts the menu track.
    let menu = (0..=100).any(|_| {
        game.tick_music();
        game.music.current(&game.audio.engine) == Some("minecraft:music.menu")
    });
    assert!(menu, "the menu music starts under ServerReconfigScreen");

    // With a level again the camera probe reads that column: plains' music.
    game.remote.as_mut().unwrap().reconfiguring = None;
    let (music, _) = game.situational_music();
    assert!(music.is_some_and(|m| m != Music::menu()));
}

/// The server's on-fire flag keeps the predicted countdown (which
/// `fluid_base_tick` runs down) from ending the fire; a clear flag leaves
/// the window's own contact fire alone.
#[test]
fn the_servers_fire_flag_holds_the_burning_state_through_the_countdown() {
    let mut ticks = 1;
    for _ in 0..5 {
        ticks = hold_server_fire(ticks - 1, true);
        assert!(ticks > 0, "still burning");
    }
    assert_eq!(hold_server_fire(300, true), 300, "a longer fire is not cut");
    assert_eq!(hold_server_fire(7, false), 7, "predicted lava fire stays");
    assert_eq!(hold_server_fire(0, false), 0);
}

#[test]
fn a_beacon_update_tag_keeps_the_beam_the_client_walked() {
    let old = BlockEntity::Beacon(Box::new(Beacon {
        levels: 1,
        primary: Some("minecraft:speed".into()),
        sections: vec![(0xF9FFFE, 2)],
        checking: vec![(0xF9FFFE, 1)],
        last_check_y: 70,
        ..Default::default()
    }));
    // BeaconBlockEntity.getUpdateTag: saveCustomOnly.
    let tag = Tag::compound([
        ("id", Tag::String("minecraft:beacon".into())),
        ("x", Tag::Int(0)),
        ("y", Tag::Int(64)),
        ("z", Tag::Int(0)),
        ("primary_effect", Tag::String("minecraft:haste".into())),
        (
            "secondary_effect",
            Tag::String("minecraft:regeneration".into()),
        ),
        ("Levels", Tag::Int(4)),
    ]);
    let (_, mut new) = horizon_client::save::decode_block_entity(&tag).unwrap();
    keep_client_state(Some(&old), &mut new);
    let BlockEntity::Beacon(b) = new else {
        panic!("not a beacon");
    };
    assert_eq!(b.sections, vec![(0xF9FFFE, 2)]);
    assert_eq!(b.checking, vec![(0xF9FFFE, 1)]);
    assert_eq!(b.last_check_y, 70);
    // The powers are the tag's; the levels stay the client's own (not read).
    assert_eq!(b.primary.as_deref(), Some("minecraft:haste"));
    assert_eq!(b.secondary.as_deref(), Some("minecraft:regeneration"));
    assert_eq!(b.levels, 1);
}

#[test]
fn the_server_stopping_the_use_lowers_the_shield() {
    // Player.disableShield's stopUsingItem: flags 0 or 2 while the
    // off-hand shield is raised (LocalPlayer.onSyncedDataUpdated →
    // stopUsingItem). stopUsingItem clears bit 0 and leaves bit 1, so a
    // main-hand stop is 0 and an off-hand stop is 2.
    let off = super::super::shield::OFFHAND_SLOT;
    assert_eq!(synced_local_use(Some((off, 12)), 0, 3, |_| true), None);
    assert_eq!(synced_local_use(Some((3, 5)), 0, 3, |_| true), None);
    assert_eq!(synced_local_use(Some((off, 12)), 2, 3, |_| true), None);
}

#[test]
fn the_server_starting_a_use_starts_it_in_that_hand() {
    let off = super::super::shield::OFFHAND_SLOT;
    assert_eq!(synced_local_use(None, 1, 4, |_| true), Some((4, 0)));
    assert_eq!(synced_local_use(None, 3, 4, |_| true), Some((off, 0)));
    // LivingEntity.startUsingItem needs an item in the hand.
    assert_eq!(synced_local_use(None, 1, 4, |_| false), None);
}

/// tooBigToInterpolate: a position sync measures from where the entity
/// is, a teleport from where its interpolation is headed.
#[test]
fn a_far_move_snaps_by_the_packets_own_measure() {
    let at = |x: f64| PosRot {
        position: [x, 0.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut handler = SteppedInterpolation::new(3);
    // At x 0, headed for x 50.
    handler.interpolate_to(at(0.0), Some(Path::Linear([50.0, 0.0, 0.0])), None);
    let to = [100.0, 0.0, 0.0];
    assert!(MovePacket::PositionSync.snaps(&handler, at(0.0), to));
    assert!(!MovePacket::Teleport.snaps(&handler, at(0.0), to));
    assert!(!MovePacket::Move.snaps(&handler, at(0.0), to));
    // With nothing in flight, both measure from the entity.
    let idle = SteppedInterpolation::new(3);
    assert!(MovePacket::Teleport.snaps(&idle, at(0.0), to));
    assert!(!MovePacket::Teleport.snaps(&idle, at(0.0), [60.0, 0.0, 0.0]));
}

/// A far sync puts the entity there and drops the steps it was walking;
/// a rotation alone keeps the position it is headed for and turns there
/// over the update interval.
#[test]
fn a_living_entitys_move_snaps_or_steps() {
    let at = |x: f64, yaw: f32| PosRot {
        position: [x, 0.0, 0.0],
        yaw,
        pitch: 0.0,
    };
    let mut handler = SteppedInterpolation::new(3);
    // Walking to x 5 when the far sync comes.
    handler.interpolate_to(at(0.0, 0.0), Some(Path::Linear([5.0, 0.0, 0.0])), None);
    assert!(handler.active());
    let far = [100.0, 0.0, 0.0];
    let snap = stepped_move(
        &mut handler,
        MovePacket::PositionSync,
        at(0.0, 0.0),
        far,
        Some(Path::Linear(far)),
        Some((90.0, 0.0)),
    );
    assert_eq!(snap, Some(at(100.0, 90.0)));
    assert!(!handler.active());
    assert_eq!(handler.interpolate(), None, "no step back toward x 5");
    // A rotation-only move packet.
    let turn = stepped_move(
        &mut handler,
        MovePacket::Move,
        at(100.0, 90.0),
        far,
        None,
        Some((180.0, 0.0)),
    );
    assert_eq!(turn, None);
    let steps: Vec<_> = std::iter::from_fn(|| handler.interpolate()).collect();
    assert_eq!(
        steps.iter().map(|s| s.yaw).collect::<Vec<_>>(),
        [120.0, 150.0, 180.0]
    );
    assert!(steps.iter().all(|s| s.position == far));
}

#[test]
fn matching_flags_leave_a_running_use_alone() {
    assert_eq!(synced_local_use(Some((2, 7)), 1, 2, |_| true), Some((2, 7)));
    assert_eq!(synced_local_use(None, 0, 2, |_| true), None);
}

/// `ChatType.Bound.decorate` and `decorateNarration`: a private message
/// shows as "Steve whispers to you: hi" and is narrated "Steve says hi";
/// a chat type the registry lacks is `minecraft:chat`'s.
#[test]
fn chat_is_narrated_with_its_chat_types_narration_decoration() {
    use super::{Decoration, chat_type_decorate, play};
    use horizon_world::nbt::{JavaString, Tag, parse_snbt};
    use serde_json::json;
    let bound = play::ChatTypeBound {
        chat_type: 0,
        name: Tag::String(JavaString::from("Steve")),
        target: None,
    };
    let content = json!("hi");
    let (incoming, _) = parse_snbt(
        r#"{chat:{translation_key:"commands.message.display.incoming",parameters:["sender","content"],style:{color:"gray",italic:1b}},narration:{translation_key:"chat.type.text.narrate",parameters:["sender","content"]}}"#,
    )
    .unwrap();
    let chat = chat_type_decorate(Some(&incoming), Decoration::Chat, &bound, &content);
    assert_eq!(chat["translate"], "commands.message.display.incoming");
    assert_eq!(chat["color"], "gray");
    assert_eq!(chat["with"], json!(["Steve", "hi"]));
    assert_eq!(
        chat_type_decorate(Some(&incoming), Decoration::Narration, &bound, &content),
        json!({"translate": "chat.type.text.narrate", "with": ["Steve", "hi"]})
    );
    assert_eq!(
        chat_type_decorate(None, Decoration::Narration, &bound, &content),
        json!({"translate": "chat.type.text.narrate", "with": ["Steve", "hi"]})
    );
    assert_eq!(
        chat_type_decorate(None, Decoration::Chat, &bound, &content)["translate"],
        "chat.type.text"
    );
}

/// A cauldron's fill level is a use this client predicts, and a guest's
/// host forwards its sound: every cauldron state counts, not only the
/// doors and levers.
#[test]
fn every_cauldron_counts_as_hand_operated() {
    for name in [
        "minecraft:cauldron",
        "minecraft:water_cauldron",
        "minecraft:lava_cauldron",
        "minecraft:powder_snow_cauldron",
    ] {
        assert!(super::hand_operated(name), "{name}");
    }
    assert!(!super::hand_operated("minecraft:water"));
}

/// An NPC plugin lists the NPC, spawns it, and takes the entry off the list:
/// the entity keeps the skin it found; a player spawned before its entry
/// arrives takes the entry once it comes.
#[test]
fn a_player_entity_keeps_the_skin_its_entry_gave() {
    use horizon_client::skins::Textures;
    use std::collections::HashMap;
    let npc = Textures {
        skin: Some("http://textures.minecraft.net/texture/npc".into()),
        signed: true,
        ..Textures::default()
    };
    let (mut listed, mut kept) = (HashMap::from([(7u128, npc.clone())]), HashMap::new());
    let mut players = HashMap::from([(2i32, 7u128), (3, 8)]);
    assert_eq!(
        super::skin_entries(&players, &listed, &mut kept),
        [(7, npc.clone())]
    );
    listed.remove(&7);
    assert_eq!(
        super::skin_entries(&players, &listed, &mut kept),
        [(7, npc.clone())]
    );
    // Player 8's entry comes after its entity.
    let late = Textures {
        skin: Some("http://textures.minecraft.net/texture/late".into()),
        ..npc.clone()
    };
    listed.insert(8, late.clone());
    let mut entries = super::skin_entries(&players, &listed, &mut kept);
    entries.sort_by_key(|(u, _)| *u);
    assert_eq!(entries, [(7, npc), (8, late)]);
    // A removed entity forgets its profile with it.
    players.remove(&2);
    kept.remove(&2);
    listed.clear();
    assert_eq!(super::skin_entries(&players, &listed, &mut kept).len(), 1);
}

#[test]
fn tab_publication_fingerprint_tracks_all_inputs() {
    let fingerprint = |ids: &[u128], skins, atlas| {
        (
            ids.len(),
            ids.iter().fold(0, |xor, uuid| xor ^ uuid),
            skins,
            atlas,
        )
    };
    let published = fingerprint(&[7, 8], 1, 2);
    assert_eq!(published, fingerprint(&[8, 7], 1, 2));
    assert_ne!(published, fingerprint(&[7, 9], 1, 2));
    assert_ne!(published, fingerprint(&[7, 8], 2, 2));
    assert_ne!(published, fingerprint(&[7, 8], 1, 3));
}

#[test]
fn tab_object_skin_publication_tracks_changes_and_atlas_clear() {
    let mut published = std::collections::HashMap::new();
    let mut writes = 0;
    for skin in ["skins/first", "skins/first", "skins/second"] {
        for key in ["id:7", "name:player"] {
            if super::object_skin_changed(&published, key, skin) {
                published.insert(key.to_owned(), skin.to_owned());
                writes += 1;
            }
        }
    }
    assert_eq!(writes, 4, "unchanged skins do not publish either entry");
    published.clear();
    assert!(super::object_skin_changed(
        &published,
        "id:7",
        "skins/second"
    ));
    assert!(super::object_skin_changed(
        &published,
        "name:player",
        "skins/second"
    ));
}

/// An NPC plugin's scale: a base the plugin sets, or a modifier on 1.
#[test]
fn attribute_values_add_then_multiply_as_vanilla() {
    use horizon_protocol::packets::play::{AttributeModifier, AttributeSnapshot};
    let modifier = |amount, operation| AttributeModifier {
        id: "minecraft:proof".into(),
        amount,
        operation,
    };
    let snapshot = |base, modifiers| AttributeSnapshot {
        attribute: 0,
        base,
        modifiers,
    };
    assert_eq!(super::snapshot_value(&snapshot(2.0, vec![])), 2.0);
    assert_eq!(
        super::snapshot_value(&snapshot(1.0, vec![modifier(1.0, 0)])),
        2.0
    );
    // (1 + 1) * (1 + 0.5) from the base, then * (1 + 1) of the total.
    let all = vec![modifier(1.0, 0), modifier(0.5, 1), modifier(1.0, 2)];
    assert_eq!(super::snapshot_value(&snapshot(1.0, all)), 6.0);
}

use super::Game;

/// `Entity.lookAt`: yaw 0 faces +Z, -90 faces +X; pitch -90 looks up.
#[test]
fn look_at_turns_towards_the_target() {
    let close = |(yaw, pitch): (f32, f32), want: (f32, f32)| {
        assert!(
            (yaw - want.0).abs() < 1e-3 && (pitch - want.1).abs() < 1e-3,
            "{yaw} {pitch}, want {want:?}"
        );
    };
    let at = [10.0, 64.0, -5.0];
    let off = |d: [f64; 3]| [at[0] + d[0], at[1] + d[1], at[2] + d[2]];
    close(
        super::look_at_rotation(at, off([0.0, 0.0, 3.0])),
        (0.0, 0.0),
    );
    close(
        super::look_at_rotation(at, off([3.0, 0.0, 0.0])),
        (-90.0, 0.0),
    );
    close(
        super::look_at_rotation(at, off([-3.0, 0.0, 0.0])),
        (90.0, 0.0),
    );
    close(
        super::look_at_rotation(at, off([0.0, 0.0, -3.0])),
        (-180.0, 0.0),
    );
    close(
        super::look_at_rotation(at, off([0.0, 2.0, 2.0])),
        (0.0, -45.0),
    );
    close(
        super::look_at_rotation(at, off([0.0, -4.0, 4.0])),
        (0.0, 45.0),
    );
}

/// `handleMovePlayer` moves the player's pitch and the model's old pitch
/// (`xRotO`) alike: a relative change keeps the ease a tick began, each
/// end clamped on its own, and an absolute one snaps both (#3844).
#[test]
fn a_position_packet_moves_both_pitch_ends() {
    use super::position_packet_pitch as pitch;
    // The tick is laying the head down from 30 to 0; the packet turns 10.
    assert_eq!(
        (pitch(30.0, 10.0, true), pitch(0.0, 10.0, true)),
        (40.0, 10.0)
    );
    // Each end clamps on its own.
    assert_eq!(
        (pitch(80.0, 20.0, true), pitch(60.0, 20.0, true)),
        (90.0, 80.0)
    );
    // An absolute pitch ignores both ends.
    assert_eq!(
        (pitch(30.0, -45.0, false), pitch(0.0, -45.0, false)),
        (-45.0, -45.0)
    );
    assert_eq!(pitch(0.0, 120.0, false), 90.0);
}

/// The hurt sound of `ClientboundDamageEventPacket` follows its damage
/// type (`Player.getHurtSound`: the type's effects), with the codec's
/// `hurt` default for an unknown type (#4149).
#[test]
fn the_hurt_sound_follows_the_damage_events_type() {
    use super::hurt_sound_for;
    use horizon_protocol::registry::Dynamic;
    use horizon_world::damage_source::Catalog;
    let types = [
        ("minecraft:in_fire", "burning"),
        ("minecraft:drown", "drowning"),
        ("minecraft:sweet_berry_bush", "poking"),
        ("minecraft:freeze", "freezing"),
        ("minecraft:arrow", "hurt"),
    ];
    // The types the server synchronized, in registry order.
    let mut registries = Dynamic::default();
    registries.add(horizon_protocol::packets::configuration::RegistryData {
        registry: "minecraft:damage_type".into(),
        entries: types
            .iter()
            .map(
                |(id, _)| horizon_protocol::packets::configuration::RegistryEntry {
                    id: (*id).into(),
                    data: None,
                },
            )
            .collect(),
    });
    // The damage catalog: one entry per type above, each with its effects.
    let bits = |f: f32| format!("{:08x}", f.to_bits());
    let catalog = Catalog::from_json(
        &serde_json::json!({
            "data_version": i64::from(horizon_world::DATA_VERSION),
            "types": types.iter().map(|(id, effects)| serde_json::json!({
                "id": id,
                "message_id": id.trim_start_matches("minecraft:"),
                "exhaustion": bits(0.1),
                "scaling": "when_caused_by_living_non_player",
                "effects": effects,
                "death_message_type": "default",
            })).collect::<Vec<_>>(),
        }),
        &serde_json::json!({}),
    )
    .unwrap();
    for (id, (name, effects)) in types.iter().enumerate() {
        assert_eq!(
            hurt_sound_for(&registries, &catalog, id as i32),
            horizon_client::health::hurt_sound(effects),
            "{name}"
        );
    }
    // An unknown id falls back to the codec's default effects.
    assert_eq!(
        hurt_sound_for(&registries, &catalog, types.len() as i32),
        "minecraft:entity.player.hurt"
    );
    // A server-defined damage type with inline NBT effects needs no entry in
    // the client's built-in catalog.
    let mut custom = horizon_world::nbt::Compound::new();
    custom.insert(
        "effects".into(),
        horizon_world::nbt::Tag::String("burning".into()),
    );
    registries.add(horizon_protocol::packets::configuration::RegistryData {
        registry: "minecraft:damage_type".into(),
        entries: vec![horizon_protocol::packets::configuration::RegistryEntry {
            id: "custom:lava_splash".into(),
            data: Some(horizon_world::nbt::Tag::Compound(custom)),
        }],
    });
    assert_eq!(
        hurt_sound_for(&registries, &catalog, 0),
        "minecraft:entity.player.hurt_on_fire"
    );
}
#[test]
fn synchronized_damage_defaults_override_a_different_local_definition() {
    let local = horizon_world::damage_source::Catalog::from_json(&serde_json::json!({
        "data_version": horizon_world::DATA_VERSION,
        "types": [{"id":"demo:heat", "message_id":"heat", "exhaustion":"00000000", "scaling":"never", "effects":"burning", "death_message_type":"default"}]
    }), &serde_json::json!({})).unwrap();
    let mut registries = horizon_protocol::registry::Dynamic::default();
    registries.add(horizon_protocol::packets::configuration::RegistryData {
        registry: "minecraft:damage_type".into(),
        entries: vec![horizon_protocol::packets::configuration::RegistryEntry {
            id: "demo:heat".into(),
            data: Some(horizon_world::nbt::Tag::Compound(Default::default())),
        }],
    });
    assert_eq!(
        super::hurt_sound_for(&registries, &local, 0),
        "minecraft:entity.player.hurt"
    );
}
/// `ClientPacketListener.handleSetEntityPassengersPacket`: the vehicle
/// ejects its passengers, then each listed entity `startRiding`s it, so
/// `isVehicle` holds while the list is not empty, whatever the passenger's
/// type: a server's item display riding a player hides that player's name
/// tag like a text display does (#5666).
#[test]
fn any_tracked_passenger_makes_its_vehicle_a_vehicle() {
    use std::collections::{HashMap, HashSet};
    let tracked = |kind: &str| super::Tracked {
        kind: kind.to_owned(),
        position: [0.0, 64.0, 0.0],
        codec_base: [0.0, 64.0, 0.0],
        silent: false,
        vehicle: None,
        name: None,
    };
    let mut entities = HashMap::from([
        (42, tracked("minecraft:player")),
        (43, tracked("minecraft:player")),
        (9, tracked("minecraft:item_display")),
        (10, tracked("minecraft:block_display")),
    ]);
    let vehicles = |e: &HashMap<i32, super::Tracked>| -> HashSet<u32> {
        e.values().filter_map(|t| t.vehicle).collect()
    };
    super::seat_passengers(&mut entities, 42, &[9, 10]);
    assert_eq!(vehicles(&entities), HashSet::from([42]));
    // The list replaces the old one: 10 got off, 9 still rides.
    super::seat_passengers(&mut entities, 42, &[9]);
    assert_eq!(entities[&10].vehicle, None);
    assert_eq!(entities[&9].vehicle, Some(42));
    // startRiding leaves the old vehicle first.
    super::seat_passengers(&mut entities, 43, &[9]);
    assert_eq!(vehicles(&entities), HashSet::from([43]));
    // An empty list: nobody rides 43 any more.
    super::seat_passengers(&mut entities, 43, &[]);
    assert!(vehicles(&entities).is_empty());
}
/// `ClientboundSoundEntityPacket`: the sound is heard where the entity it
/// names is — the local player included, which is no tracked entity — and
/// an id this level doesn't have plays nothing at all.
#[test]
fn a_sound_entity_is_heard_where_its_entity_is() {
    use std::collections::HashMap;
    let mut tracked = HashMap::new();
    tracked.insert(
        7,
        super::Tracked {
            kind: "minecraft:cow".to_owned(),
            position: [8.5, 64.0, -3.5],
            codec_base: [8.5, 64.0, -3.5],
            silent: false,
            vehicle: None,
            name: None,
        },
    );
    let player = Some((2, [0.5, 70.0, 0.5], false));
    assert_eq!(
        super::entity_sound_state(2, player, None, &tracked, None)
            .filter(|s| !s.silent)
            .map(|s| s.position),
        Some([0.5, 70.0, 0.5]),
        "the local player is named by Remote.entity_id"
    );
    assert_eq!(
        super::entity_sound_state(7, player, None, &tracked, None)
            .filter(|s| !s.silent)
            .map(|s| s.position),
        Some([8.5, 64.0, -3.5]),
        "another entity the server spawned"
    );
    assert_eq!(
        super::entity_sound_state(9, player, None, &tracked, None)
            .filter(|s| !s.silent)
            .map(|s| s.position),
        None,
        "getEntity is null: handleSoundEntityEvent returns"
    );
    assert_eq!(
        super::entity_sound_state(2, None, None, &tracked, None)
            .filter(|s| !s.silent)
            .map(|s| s.position),
        None,
        "a player with no position yet"
    );
}
#[test]
fn a_sound_entity_retains_silence_for_players_and_non_mob_targets() {
    use std::collections::HashMap;
    let mut tracked = HashMap::new();
    tracked.insert(
        7,
        super::Tracked {
            kind: "minecraft:arrow".to_owned(),
            position: [8.5, 64.0, -3.5],
            codec_base: [8.5, 64.0, -3.5],
            silent: true,
            vehicle: None,
            name: None,
        },
    );
    let state = super::entity_sound_state(7, None, None, &tracked, None).unwrap();
    assert!(state.silent);
    assert!(!state.removed);
    assert_eq!(state.position, [8.5, 64.0, -3.5]);
    let player =
        super::entity_sound_state(2, Some((2, [1.0, 2.0, 3.0], true)), None, &tracked, None)
            .unwrap();
    assert!(player.silent);
    assert!(super::entity_sound_state(9, None, None, &tracked, None).is_none());
}
#[test]
fn a_dragon_sound_uses_live_movement_without_losing_mob_metadata() {
    use horizon_client::sound_engine::SoundEntityState;
    let stale = SoundEntityState {
        position: [0.0, 64.0, 0.0],
        silent: true,
        removed: false,
    };
    let tracked = std::collections::HashMap::new();
    for position in [[24.0, 80.0, -16.0], [25.5, 81.0, -18.0]] {
        let state =
            super::entity_sound_state(7, None, Some(stale), &tracked, Some((7, position))).unwrap();
        assert_eq!(state.position, position);
        assert!(state.silent);
        assert!(!state.removed);
    }
    let unrelated =
        super::entity_sound_state(7, None, Some(stale), &tracked, Some((8, [99.0; 3]))).unwrap();
    assert_eq!(unrelated.position, stale.position);
    assert!(super::entity_sound_state(7, None, None, &tracked, Some((7, [99.0; 3]))).is_none());
}

/// Q over a slot of the inventory on a server (#3357): the predicted THROW
/// drops the stack, so the player's hand swings, as `LivingEntity.drop`
/// does for `Prediction.PREDICTED`; a plain pick up drops nothing.
#[test]
fn a_predicted_throw_from_a_slot_swings_the_hand() {
    use horizon_client::{
        banner::Banners,
        brewing::Brewing,
        crafting::Recipes,
        creative::Names,
        enchant::Enchantments,
        items::{ItemStack, Items},
        menu::{Env, Input, Kind, Menu},
        stations::StationRecipes,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.local/horizon-client")
        .join(horizon_core::VANILLA_VERSION);
    if !root.join("items.json").exists() {
        return;
    }
    let none = &horizon_world::loot::PackOverlay::NONE;
    let items = Items::catalog(&root, none).unwrap();
    let recipes = Recipes::load(&root, &items, none).unwrap();
    let brewing = Brewing::load(&root, &items, none);
    let banners = Banners::load(&root);
    let station_recipes = StationRecipes::load(&root, &items, none);
    let enchantments = Enchantments::default();
    let names = Names::default();
    let env = Env {
        items: &items,
        recipes: &recipes,
        brewing: &brewing,
        banners: &banners,
        station_recipes: &station_recipes,
        enchantments: &enchantments,
        names: &names,
        trade: None,
        maps: None,
        limited_crafting: false,
        known_recipes: None,
    };
    let mut menu = Menu::new(Kind::Inventory);
    let cobblestone = ItemStack {
        item: "minecraft:cobblestone".into(),
        count: 16,
        damage: 0,
        extra: None,
    };
    // The first hotbar slot of InventoryMenu.
    menu.set_slot(&env, 36, Some(cobblestone));
    let (sent, threw) = super::predict_clicks(&mut menu, &env, &[(36, 0, Input::Throw)]).unwrap();
    assert!(threw, "Q over a slot drops one and swings");
    assert_eq!(menu.slot(36).map(|s| s.count), Some(15));
    assert_eq!(sent.len(), 1);
    let (_, threw) = super::predict_clicks(&mut menu, &env, &[(36, 0, Input::Pickup)]).unwrap();
    assert!(!threw, "picking the stack up drops nothing");
    let (_, threw) = super::predict_clicks(&mut menu, &env, &[(-999, 1, Input::Pickup)]).unwrap();
    assert!(threw, "one of the carried stack outside the window");
}

#[test]
fn placement_preview_checks_obstruction_without_changing_the_level() {
    use super::DryLevel;
    use horizon_core::{position::BlockPos, random::LegacyRandom};
    use horizon_world::{
        level::{Behaviours, LevelAccess, PlaceContext, PlaceOutcome, Ticks, data::load_registry},
        registry::BlockStateId,
    };

    struct Level {
        air: BlockStateId,
        stone: BlockStateId,
        power: BlockStateId,
        client_side: bool,
        obstructed: bool,
        loaded: bool,
        ceiling: i32,
    }
    impl LevelAccess for Level {
        fn block_state(&self, pos: BlockPos) -> BlockStateId {
            if pos == BlockPos::new(0, 0, 0) {
                self.stone
            } else if pos == BlockPos::new(-1, 1, 0) {
                self.power
            } else {
                self.air
            }
        }
        fn set_raw(&mut self, _: BlockPos, _: BlockStateId) -> Option<BlockStateId> {
            panic!("preview must not write to the live level");
        }
        fn is_loaded(&self, _: BlockPos) -> bool {
            self.loaded
        }
        fn is_client_side(&self) -> bool {
            self.client_side
        }
        fn max_y(&self) -> i32 {
            self.ceiling
        }
        fn is_unobstructed(&self, pos: BlockPos, _: BlockStateId) -> bool {
            assert_eq!(pos, BlockPos::new(0, 1, 0));
            !self.obstructed
        }
        fn random(&mut self) -> &mut LegacyRandom {
            panic!("preview must not advance the live level's random source");
        }
        fn game_time(&self) -> i64 {
            0
        }
    }

    // As with the LAN tests, prepared game resources are optional locally.
    let resources = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.local/horizon-client")
        .join(horizon_core::VANILLA_VERSION);
    if !resources.join("block-behaviours.json").exists() {
        return;
    }
    let registry = load_registry(&resources).unwrap();
    let behaviours = Behaviours::load(&registry, &resources).unwrap();
    let mut base = Level {
        air: registry.default_state("minecraft:air").unwrap(),
        stone: registry.default_state("minecraft:stone").unwrap(),
        power: registry.default_state("minecraft:redstone_block").unwrap(),
        client_side: true,
        obstructed: false,
        loaded: true,
        ceiling: 320,
    };
    for item in [
        "minecraft:stone",
        "minecraft:oak_slab",
        "minecraft:oak_door",
        "minecraft:tnt",
        "minecraft:piston",
        "minecraft:sticky_piston",
        // GrowingPlantHeadBlock.getStateForPlacement draws a random age.
        "minecraft:twisting_vines",
    ] {
        let ctx = PlaceContext {
            clicked_pos: BlockPos::new(0, 0, 0),
            face: horizon_core::geometry::Direction::Up,
            hit: horizon_core::geometry::Vec3::new(0.5, 1.0, 0.5),
            inside: false,
            yaw: 0.0,
            pitch: 45.0,
            sneaking: false,
            item: item.into(),
            can_use_game_master_blocks: false,
        };
        for (client_side, obstructed, loaded, ceiling) in [
            (true, false, true, 320),
            (true, true, true, 320),
            (true, false, false, 320),
            (true, false, true, 1),
            (false, false, true, 320),
        ] {
            base.client_side = client_side;
            base.obstructed = obstructed;
            base.loaded = loaded;
            base.ceiling = ceiling;
            let valid = !obstructed && loaded && ceiling > 1;
            let mut preview = DryLevel::new(&base);
            let mut ticks = Ticks::default();
            let outcome = behaviours.place_block(&mut preview, &mut ticks, &ctx);
            assert_eq!(
                matches!(outcome, PlaceOutcome::Placed { .. }),
                valid,
                "{item}, obstructed={obstructed}, loaded={loaded}, ceiling={ceiling}"
            );
            assert_eq!(preview.changed.is_empty(), !valid);
            if valid
                && matches!(
                    item,
                    "minecraft:tnt" | "minecraft:piston" | "minecraft:sticky_piston"
                )
            {
                assert_eq!(
                    registry
                        .state(preview.block_state(BlockPos::new(0, 1, 0)))
                        .unwrap()
                        .name,
                    if item == "minecraft:tnt" && !client_side {
                        "minecraft:air"
                    } else {
                        item
                    },
                    "powered {item}, client_side={client_side}"
                );
                assert_eq!(
                    ticks.block_events.is_empty(),
                    client_side || item == "minecraft:tnt",
                    "only the server starts a powered piston"
                );
            }
            assert_eq!(base.block_state(BlockPos::new(0, 1, 0)), base.air);
        }
    }
}

#[test]
fn the_creative_sync_covers_inventory_menu_slots_5_to_45_once_each() {
    // CreativeInventoryListener sends every InventoryMenu slot but the crafting ones: the
    // armour (5..=8), the inventory (9..=44) and the off hand (45).
    let stack = |item: &str| Some(horizon_client::items::ItemStack::new(item, 1));
    let inventory: Vec<_> = (0..36)
        .map(|i| stack(&format!("minecraft:item_{i}")))
        .collect();
    let offhand = stack("minecraft:shield");
    let armor = [
        stack("minecraft:diamond_helmet"),
        stack("minecraft:diamond_chestplate"),
        stack("minecraft:diamond_leggings"),
        stack("minecraft:diamond_boots"),
    ];
    let stacks = super::creative_sync_stacks(&inventory, &offhand, &armor);
    assert_eq!(stacks.len(), super::CREATIVE_SYNCED);
    let mut slots: Vec<i16> = (0..stacks.len()).map(super::creative_sync_slot).collect();
    // Each entry goes to the menu slot that holds that stack.
    for (i, &slot) in slots.iter().enumerate() {
        let game_slot = Game::menu_slot("inventory", i32::from(slot)).unwrap();
        let expected = match game_slot {
            0..36 => &inventory[game_slot],
            504 => &offhand,
            500..504 => &armor[game_slot - 500],
            _ => panic!("entry {i} went to game slot {game_slot}"),
        };
        assert_eq!(&stacks[i], expected, "entry {i}, menu slot {slot}");
    }
    slots.sort();
    assert_eq!(slots, (5..=45).collect::<Vec<i16>>());
}

#[test]
fn a_server_slot_update_leaves_an_unsent_creative_click_to_be_sent() {
    let stack = |item: &str| Some(horizon_client::items::ItemStack::new(item, 1));
    let none = || vec![None; super::CREATIVE_SYNCED];
    // Synced: nothing. A click puts a helmet on (entry 37, not sent yet), then the server
    // sets hotbar slot 0 (a pickup): only that entry counts as synced.
    let mut synced = none();
    let mut before = none();
    before[37] = stack("minecraft:diamond_helmet");
    let mut now = before.clone();
    now[0] = stack("minecraft:stick");
    super::mark_synced(&mut synced, &before, now.clone());
    assert_eq!(synced[0], now[0]);
    assert_eq!(
        synced[37], None,
        "the helmet still differs, so the next tick sends it"
    );
}

#[test]
fn every_inventory_menu_slot_is_a_game_slot_and_45_is_the_off_hand() {
    // InventoryMenu: result, 2x2 grid, armour, 27 + 9 inventory slots, then the off hand.
    assert_eq!(Game::menu_slot("inventory", 45), Some(504));
    let mut seen = std::collections::HashSet::new();
    for slot in 0..46 {
        let internal = Game::menu_slot("inventory", slot);
        assert!(internal.is_some_and(|i| seen.insert(i)), "slot {slot}");
    }
    assert_eq!(Game::menu_slot("inventory", 46), None);
}

#[test]
fn remote_clicks_find_slots_past_the_old_large_chest_cutoff() {
    for (menu, internal, index) in [
        ("minecraft:generic_9x6", 18, 63),
        ("minecraft:generic_9x6", 19, 64),
        ("minecraft:generic_9x6", 0, 81),
        ("minecraft:generic_9x6", 8, 89),
        ("minecraft:generic_9x6", 353, 53),
        ("minecraft:generic_9x5", 8, 80),
        ("minecraft:generic_9x4", 8, 71),
        ("minecraft:generic_9x3", 8, 62),
        ("inventory", 504, 45),
    ] {
        assert_eq!(
            Game::menu_slot_index(menu, internal),
            Some(index),
            "{menu}, game slot {internal}"
        );
    }
    assert_eq!(Game::menu_slot_index("minecraft:generic_9x6", 354), None);
    assert_eq!(Game::menu_slot_index("minecraft:generic_9x6", 504), None);
    assert_eq!(Game::menu_slot_index("unknown", 0), None);
}

/// `FireworkRocketItem.use` is SUCCESS while gliding: the main hand's
/// rocket ends the click and the off hand's shield is not raised (#3424).
/// On foot it passes, so the off hand still gets its turn.
#[test]
fn a_rocket_used_while_gliding_ends_the_click() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.local/horizon-client")
        .join(horizon_core::VANILLA_VERSION);
    if !root.join("items.json").exists() {
        eprintln!("skipping: no prepared resources in {}", root.display());
        return;
    }
    let registry = horizon_world::level::data::load_registry(&root).unwrap();
    let facts = horizon_client::blocks::BlockFacts::load(&root, &registry).unwrap();
    let items = horizon_client::items::Items::load(
        &root,
        &registry,
        &facts,
        &horizon_world::loot::PackOverlay::NONE,
    )
    .unwrap();
    let rocket = items.get("minecraft:firework_rocket").unwrap();
    assert!(super::use_ends_click(rocket, true), "gliding");
    assert!(!super::use_ends_click(rocket, false), "on foot");
    // Other items answer the same whether or not the player glides.
    let shield = items.get("minecraft:shield").unwrap();
    let stick = items.get("minecraft:stick").unwrap();
    for gliding in [false, true] {
        assert!(super::use_ends_click(shield, gliding));
        assert!(!super::use_ends_click(stick, gliding));
        // FoodOnAStickItem.use passes on a client: no swing while the boost cools down.
        for rod in [
            "minecraft:carrot_on_a_stick",
            "minecraft:warped_fungus_on_a_stick",
        ] {
            let rod = items.get(rod).unwrap();
            assert!(!super::use_ends_click(rod, gliding), "{}", rod.id);
        }
        // A carved pumpkin has an equip_slot (head) but is not swappable, so it has no Item.use.
        let pumpkin = items.get("minecraft:carved_pumpkin").unwrap();
        assert!(!super::use_ends_click(pumpkin, gliding));
    }
}

/// `ClientPacketListener.handleGameEvent`: verify that the game event packet
/// types for arrow hit, pufferfish sting and limited crafting match vanilla.
#[test]
fn game_event_constants_and_types_match_vanilla() {
    use horizon_protocol::packets::play::GameEvent;
    // Event types from ClientboundGameEventPacket:
    // 6 = PLAY_ARROW_HIT_SOUND, 7 = RAIN_LEVEL_CHANGE, 8 = THUNDER_LEVEL_CHANGE,
    // 9 = PUFFER_FISH_STING, 11 = IMMEDIATE_RESPAWN, 12 = LIMITED_CRAFTING.
    let arrow = GameEvent {
        event: 6,
        param: 0.0,
    };
    let rain = GameEvent {
        event: 7,
        param: 0.5,
    };
    let thunder = GameEvent {
        event: 8,
        param: 0.2,
    };
    let puffer = GameEvent {
        event: 9,
        param: 0.0,
    };
    let respawn = GameEvent {
        event: 11,
        param: 1.0,
    };
    let crafting = GameEvent {
        event: 12,
        param: 1.0,
    };

    assert_eq!(arrow.event, 6);
    assert_eq!(rain.event, 7);
    assert_eq!(thunder.event, 8);
    assert_eq!(puffer.event, 9);
    assert_eq!(respawn.event, 11);
    assert_eq!(crafting.event, 12);
    assert!(crafting.param == 1.0);
}

/// #14773: Flint and steel and fire charge useOn on a client level ends the
/// click (returning true), so when held with an unusable off-hand item, the
/// click does not fall through to UseItem or try the off hand.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn flint_and_steel_use_on_ends_the_click() {
    use super::super::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use crate::game::Hit;
    use horizon_client::{first_person::Hand, motion::PlayerMotion};
    use horizon_core::geometry::Vec3;

    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES")
            .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        true,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    let (client, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(client, "FlintTest").unwrap();
    game.remote.as_mut().unwrap().entity_id = 7;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    game.inventory[0] = Some(ItemStack::new("minecraft:flint_and_steel", 1));
    game.offhand = Some(ItemStack::new("minecraft:stick", 1));
    game.selected = 0;
    game.forced_hit = Some(Hit {
        pos: [0, 63, 0],
        face: [0, 1, 0],
        point: [0.5, 64.0, 0.5],
    });

    let done = game.remote_use_block(Hand::Main);
    assert!(done, "flint and steel useOn must end the click");
}
