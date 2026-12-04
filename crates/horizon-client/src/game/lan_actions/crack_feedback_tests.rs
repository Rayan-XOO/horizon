use super::*;
use crate::game::{Audio, Options, Progress, Settings, load_resources};
use horizon_client::{
    chunk::Chunk,
    lan::{Joined, NetConfig, Out, PlayerSender, guest::Guest, hub::HubConfig},
};
use horizon_protocol::packets::configuration::ClientInformation;
use horizon_world::registry::BlockStateId;
use std::sync::{Arc, atomic::AtomicI32, mpsc};

fn observer(conn: u32, position: [f64; 3], dimension: &str) -> (Guest, mpsc::Receiver<Out>) {
    let (tx, rx) = mpsc::channel();
    let mut guest = Guest::new(
        Joined {
            conn,
            uuid: u128::from(conn),
            name: format!("Crack{conn}"),
            properties: Vec::new(),
            info: ClientInformation::new(2),
            brand: "test".into(),
            sender: PlayerSender::new(tx, Arc::default()),
            latency: Arc::new(AtomicI32::new(0)),
            address: "127.0.0.1:25565".parse().unwrap(),
            expected: false,
            configured: Default::default(),
        },
        conn as i32,
        position,
        2,
    );
    guest.placed = true;
    guest.loaded = true;
    guest.dimension = dimension.into();
    guest.on_ground = true;
    (guest, rx)
}

fn cracks(rx: &mpsc::Receiver<Out>) -> Vec<(i32, [i32; 3], u8)> {
    let mut result = Vec::new();
    for out in rx.try_iter() {
        let bodies = match out {
            Out::Packet(body) => vec![body],
            Out::Packets(bodies) => bodies,
            Out::Disconnect(_) => panic!("unexpected disconnect"),
        };
        for body in bodies {
            let mut reader = horizon_protocol::buf::Reader::new(&body);
            let id = reader.varint().unwrap();
            if let C::BlockDestruction(packet) = C::decode(id, reader.rest()).unwrap() {
                result.push((packet.id, packet.pos, packet.progress));
            }
        }
    }
    result
}

/// Exercise actual packet handling, dig feedback, and encoded observer packets without
/// starting a listener, a server loop, a window, or audio output.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn crack_packets_follow_start_clock_and_strict_observer_radius() {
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
    let scratch =
        std::env::temp_dir().join(format!("horizon-crack-feedback-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    game.world_root = scratch.clone();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let pos = [0, 100, 0];
    let stone = BlockStateId(
        game.res
            .facts()
            .states
            .iter()
            .position(|f| &*f.name == "minecraft:stone")
            .unwrap() as u32,
    );
    game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
    game.lan_host(
        super::super::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "crack-test".into(), 6)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 6,
            integrated: false,
            levels: Default::default(),
        },
    )
    .unwrap();
    let mut host = game.lan.take().unwrap();
    let mut receivers = Vec::new();
    for (index, (position, dimension)) in [
        ([0.5, 100.0, 0.5], "minecraft:overworld"),
        ([31.999, 100.0, 0.0], "minecraft:overworld"),
        ([32.0, 100.0, 0.0], "minecraft:overworld"),
        ([40.0, 100.0, 0.0], "minecraft:overworld"),
        ([0.0, 100.0, 0.0], "minecraft:the_nether"),
    ]
    .into_iter()
    .enumerate()
    {
        let (guest, rx) = observer(index as u32 + 1, position, dimension);
        host.hub.guests.push(guest);
        receivers.push(rx);
    }
    let action = |action| {
        S::PlayerAction(play::PlayerAction {
            action,
            pos,
            direction: 1,
            sequence: 1,
        })
    };
    host.hub.ticks = 100;
    game.lan_guest_packet(&mut host, 1, action(0));
    let mut trace = cracks(&receivers[1]);
    assert_eq!(trace, [(1, pos, 0)], "START sends stage zero immediately");
    for tick in 101..=103 {
        host.hub.ticks = tick;
        host.hub.guests[0].inventory[0] =
            (tick != 102).then(|| ItemStack::new("minecraft:diamond_pickaxe", 1));
        game.as_guest(&mut host, 1, |g| {
            g.forced_hit = Some(Hit {
                pos,
                face: [0, 1, 0],
                point: [0.5, 100.5, 0.5],
            });
            g.tick_mining().unwrap();
            g.forced_hit = None;
        });
        game.guest_dig_feedback(&mut host, 1);
        game.guest_dig_feedback(&mut host, 1);
    }
    // Stone: hand 1/1.5/100; diamond pickaxe 8/1.5/30. Each tick
    // recomputes current speed against elapsed START time, rather than summing it.
    let ticks = cracks(&receivers[1]);
    assert_eq!(ticks, [(1, pos, 3), (1, pos, 0), (1, pos, 7)]);
    trace.extend(ticks);
    game.lan_guest_packet(&mut host, 1, action(3));
    let stop = cracks(&receivers[1]);
    assert_eq!(stop, [(1, pos, 255)], "accepted STOP clears the crack");
    trace.extend(stop);
    game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
    host.hub.guests[0].inventory[0] = None;
    game.lan_guest_packet(&mut host, 1, action(0));
    game.lan_guest_packet(&mut host, 1, action(2));
    let abort = cracks(&receivers[1]);
    assert_eq!(
        abort,
        [(1, pos, 0), (1, pos, 255)],
        "ABORT clears the crack"
    );
    trace.extend(abort);
    // A restricted START must not publish the previous dig's mining state for
    // a different target, nor replace its START clock.
    game.lan_guest_packet(&mut host, 1, action(0));
    assert_eq!(cracks(&receivers[1]), [(1, pos, 0)]);
    let start = host.play[&1].dig_start;
    host.hub.guests[0].game_mode = 2;
    let other = [1, 100, 0];
    game.world.set(other[0], other[1], other[2], stone).unwrap();
    game.lan_guest_packet(
        &mut host,
        1,
        S::PlayerAction(play::PlayerAction {
            action: 0,
            pos: other,
            direction: 1,
            sequence: 2,
        }),
    );
    assert!(cracks(&receivers[1]).is_empty());
    assert_eq!(host.play[&1].digging.map(|(pos, _)| pos), Some(pos));
    assert_eq!(host.play[&1].dig_start, start);
    game.lan_guest_packet(&mut host, 1, action(2));
    assert_eq!(cracks(&receivers[1]), [(1, pos, 255)]);
    game.lan_guest_packet(&mut host, 1, action(0));
    assert!(cracks(&receivers[1]).is_empty(), "fresh restricted START");
    host.hub.guests[0].game_mode = 1;
    game.lan_guest_packet(&mut host, 1, action(0));
    assert!(cracks(&receivers[1]).is_empty(), "creative START");
    host.hub.guests[0].game_mode = 0;
    let torch = BlockStateId(
        game.res
            .facts()
            .states
            .iter()
            .position(|f| &*f.name == "minecraft:torch")
            .unwrap() as u32,
    );
    game.world.set(pos[0], pos[1], pos[2], torch).unwrap();
    game.lan_guest_packet(&mut host, 1, action(0));
    assert!(cracks(&receivers[1]).is_empty(), "instant START");
    for (index, rx) in receivers.iter().enumerate() {
        assert!(
            cracks(rx).is_empty(),
            "unexpected crack for observer {index}"
        );
    }
    // ServerLevel.destroyBlockProgress sends stages and clears only within
    // 32 blocks, in both 26.3 and 1.21.11. A machine or a mob breaking a
    // block used to reach observers twice as far away.
    game.lan = Some(host);
    game.server_destroy_block_progress(99, pos, 4);
    host = game.lan.take().unwrap();
    assert_eq!(cracks(&receivers[0]), [(99, pos, 4)]);
    assert_eq!(
        cracks(&receivers[1]),
        [(99, pos, 4)],
        "just inside 32 blocks"
    );
    assert!(cracks(&receivers[2]).is_empty(), "exactly 32 blocks away");
    assert!(cracks(&receivers[3]).is_empty());
    assert!(cracks(&receivers[4]).is_empty(), "another dimension");
    if let Some(path) = std::env::var_os("HORIZON_CRACK_TRACE") {
        let stages: Vec<_> = trace.iter().map(|(_, _, stage)| *stage).collect();
        std::fs::write(path, serde_json::to_vec(&stages).unwrap()).unwrap();
    }
    drop(host);
    drop(game);
    std::fs::remove_dir_all(scratch).unwrap();
}

/// A Bedrock player (in through the crossplay bridge) digs on Bedrock's times: its STOP breaks the
/// block and wears the tool, even well before Java's count would be done.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_bridged_players_stop_breaks_the_block() {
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
    let scratch =
        std::env::temp_dir().join(format!("horizon-bridge-dig-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    game.world_root = scratch.clone();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let pos = [0, 100, 0];
    let stone = BlockStateId(
        game.res
            .facts()
            .states
            .iter()
            .position(|f| &*f.name == "minecraft:stone")
            .unwrap() as u32,
    );
    game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
    game.lan_host(
        super::super::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "crack-test".into(), 6)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 6,
            integrated: false,
            levels: Default::default(),
        },
    )
    .unwrap();
    let mut host = game.lan.take().unwrap();
    horizon_hooks::crossplay::admit("Crack1");
    assert!(horizon_hooks::crossplay::engine::take_admitted("Crack1"));
    let (mut guest, _rx) = observer(1, [0.5, 101.0, 0.5], "minecraft:overworld");
    guest.inventory[0] = Some(ItemStack::new("minecraft:wooden_pickaxe", 1));
    assert!(guest.bridged());
    host.hub.guests.push(guest);
    let action = |action| {
        S::PlayerAction(play::PlayerAction { action, pos, direction: 1, sequence: 1 })
    };
    host.hub.ticks = 100;
    game.lan_guest_packet(&mut host, 1, action(0));
    host.hub.ticks = 102;
    game.lan_guest_packet(&mut host, 1, action(3));
    let state = game.world.block(pos[0], pos[1], pos[2]);
    let name = game.res.facts().get(state).name.to_string();
    eprintln!("after STOP: {name}, tool {:?}", host.hub.guests[0].inventory[0]);
    assert_eq!(name, "minecraft:air");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_bridged_players_refused_break_is_put_back_on_their_client() {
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
    let scratch =
        std::env::temp_dir().join(format!("horizon-bridge-ghost-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    game.world_root = scratch.clone();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let pos = [0, 100, 0];
    let stone = BlockStateId(
        game.res
            .facts()
            .states
            .iter()
            .position(|f| &*f.name == "minecraft:stone")
            .unwrap() as u32,
    );
    game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
    game.lan_host(
        super::super::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "crack-test".into(), 6)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 6,
            integrated: false,
            levels: Default::default(),
        },
    )
    .unwrap();
    let mut host = game.lan.take().unwrap();
    horizon_hooks::crossplay::admit("Crack1");
    assert!(horizon_hooks::crossplay::engine::take_admitted("Crack1"));
    let (mut guest, rx) = observer(1, [0.5, 101.0, 12.5], "minecraft:overworld");
    guest.inventory[0] = Some(ItemStack::new("minecraft:wooden_pickaxe", 1));
    assert!(guest.bridged());
    // PlayerLoaded came: its actions are handled.
    guest.load_timeout = 0;
    host.hub.guests.push(guest);
    host.hub.ticks = 100;
    game.lan = Some(host);
    // Its client took the block away (a predicted break); the server keeps it.
    game.lan.as_mut().unwrap().hub.guests[0].inbox.push_back((
        S::PlayerAction(play::PlayerAction { action: 3, pos, direction: 1, sequence: 7 }),
        0,
    ));
    for _ in 0..3 {
        game.level_pass.first = false;
        game.level_pass.packets_drained = false;
        game.tick_lan(false);
        // What a tick sends is held; production hands it over after the tick.
        horizon_client::lan::flush_all(game.lan.as_ref().unwrap().hub.guests.iter().map(|g| &g.sender));
    }
    let state = game.world.block(pos[0], pos[1], pos[2]);
    assert_eq!(&*game.res.facts().get(state).name, "minecraft:stone");
    let mut told = Vec::new();
    for out in rx.try_iter() {
        let bodies = match out {
            Out::Packet(body) => vec![body],
            Out::Packets(bodies) => bodies,
            Out::Disconnect(_) => continue,
        };
        for body in bodies {
            let mut reader = horizon_protocol::buf::Reader::new(&body);
            let id = reader.varint().unwrap();
            match C::decode(id, reader.rest()) {
                Ok(C::BlockUpdate(p)) if p.pos == pos => told.push(format!("block {}", p.state)),
                Ok(C::BlockChangedAck(p)) => told.push(format!("ack {}", p.sequence)),
                _ => {}
            }
        }
    }
    eprintln!("told: {told:?}");
    let block = told.iter().position(|t| *t == format!("block {}", stone.0));
    let ack = told.iter().position(|t| t == "ack 7");
    assert!(block.is_some() && ack.is_some() && block < ack, "the stone, then the ack: {told:?}");
}

/// A Bedrock player crawls into a gap one block high on its own, and Java's pose follows only a
/// tick later: its moves under the ceiling stand, it is not sent back out.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_bridged_player_crawls_into_a_gap_one_block_high() {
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
    let scratch =
        std::env::temp_dir().join(format!("horizon-bridge-crawl-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    game.world_root = scratch.clone();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let stone = BlockStateId(
        game.res
            .facts()
            .states
            .iter()
            .position(|f| &*f.name == "minecraft:stone")
            .unwrap() as u32,
    );
    // A floor, and a ceiling from x 2 on: the gap between them is one block high.
    for x in 0..6 {
        game.world.set(x, 100, 0, stone).unwrap();
    }
    for x in 2..6 {
        game.world.set(x, 102, 0, stone).unwrap();
    }
    game.lan_host(
        super::super::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "crack-test".into(), 6)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 6,
            integrated: false,
            levels: Default::default(),
        },
    )
    .unwrap();
    let mut host = game.lan.take().unwrap();
    horizon_hooks::crossplay::admit("Crack1");
    assert!(horizon_hooks::crossplay::engine::take_admitted("Crack1"));
    let (mut guest, rx) = observer(1, [0.5, 101.0, 0.5], "minecraft:overworld");
    assert!(guest.bridged());
    guest.load_timeout = 0;
    host.hub.guests.push(guest);
    host.hub.ticks = 100;
    game.lan = Some(host);
    for step in 1..=6 {
        let x = 0.5 + 0.5 * f64::from(step);
        game.lan.as_mut().unwrap().hub.guests[0]
            .inbox
            .push_back((S::MovePlayerPos(play::MovePlayerPos { x, y: 101.0, z: 0.5, flags: 1 }), 0));
        // One move per client tick, as a client sends them.
        game.lan.as_mut().unwrap().hub.guests[0]
            .inbox
            .push_back((S::ClientTickEnd(horizon_protocol::packets::Empty), 0));
        game.level_pass.first = false;
        game.level_pass.packets_drained = false;
        game.tick_lan(false);
        horizon_client::lan::flush_all(game.lan.as_ref().unwrap().hub.guests.iter().map(|g| &g.sender));
    }
    let mut sent_back = Vec::new();
    for out in rx.try_iter() {
        let bodies = match out {
            Out::Packet(body) => vec![body],
            Out::Packets(bodies) => bodies,
            Out::Disconnect(_) => continue,
        };
        for body in bodies {
            let mut reader = horizon_protocol::buf::Reader::new(&body);
            let id = reader.varint().unwrap();
            if let Ok(C::PlayerPosition(p)) = C::decode(id, reader.rest()) {
                sent_back.push(p);
            }
        }
    }
    let at = game.lan.as_ref().unwrap().hub.guests[0].position;
    assert!(sent_back.is_empty(), "sent back: {sent_back:?}");
    assert!((at[0] - 3.5).abs() < 1e-9 && (at[1] - 101.0).abs() < 1e-9, "at {at:?}");
}
