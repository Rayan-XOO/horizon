//! Native 1.21.11 (774) guest checks: chat, player list, entities, block
//! edits, GUI containers and mount screens, each read over the 774 wire. Moved
//! out of lan_bot.rs (which has left its size limit) so that file can keep
//! the shared helpers and the older checks.
use super::*;

#[test]
fn a_1_21_11_guest_offhand_swing_reaches_the_host_with_its_hand() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let _bot = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Swing", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let mut sent = false;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            }
            if let Ok(C::BlockChangedAck(a)) = C::decode(id, &payload)
                && a.sequence == 77
            {
                break;
            }
            if chunks >= 9 && !sent {
                sent = true;
                bot.send_raw(
                    horizon_protocol::v1_21_11_ids::play::serverbound::SWING,
                    &[1],
                )?;
                bot.send(
                    S::UseItemOn(play::UseItemOn {
                        hand: 0,
                        pos: [12, MIN_Y + 4, 12],
                        face: 1,
                        cursor: [0.5, 1.0, 0.5],
                        inside: false,
                        world_border: false,
                        sequence: 77,
                    })
                    .encode(),
                )?;
            }
        }
        assert!(sent, "the client never got its chunks");
        Ok(bot)
    });
    let hands: Vec<i32> = s
        .packets
        .iter()
        .filter_map(|p| match p {
            S::SwingHand(h) => Some(h.hand),
            _ => None,
        })
        .collect();
    assert_eq!(hands, [1], "the host never saw the off-hand swing");
    assert!(s.hub.guests[0].left_reason.is_empty());
}

/// A native 1.21.11 (774) guest sees another 774 guest's chat: the second
/// sends `S::Chat`, the host relays it to the first, and the first reads the
/// broadcast `PlayerChat` with the second's line. The single-guest chat test
/// only checked the sender reading its own echo; a line relayed to a *different*
/// 774 client goes through the hub's chat broadcast and the 774 writer that maps
/// the sender's uuid to its player-list entry, never exercised for a peer.
#[test]
fn a_1_21_11_guest_reads_another_guests_chat() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    // Reads until `line` arrives as a broadcast `PlayerChat` (any sender).
    let reader = thread::spawn(move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Hears", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".to_string());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )
                .map_err(|e| format!("batch: {e}"))?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            } else if let Ok(C::PlayerChat(p)) = C::decode(id, &payload)
                && p.content == "peer over 774"
            {
                return Ok(());
            }
        }
        Err(format!("peer chat never arrived ({chunks} chunks)"))
    });
    // Sends the line once its own chunks stream, then holds open while the reader reads.
    let speaker = thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Speaks", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        bot.c
            .reader
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut chunks = 0;
        let mut sent = false;
        let deadline = Instant::now() + Duration::from_secs(18);
        while Instant::now() < deadline {
            if let Ok((id, payload)) = bot.recv() {
                if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                    bot.send(
                        S::ChunkBatchReceived(play::ChunkBatchReceived {
                            chunks_per_tick: 20.0,
                        })
                        .encode(),
                    )
                    .map_err(|e| format!("batch: {e}"))?;
                } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                    chunks += 1;
                }
            }
            if chunks >= 4 && !sent {
                sent = true;
                bot.send(
                    S::Chat(play::Chat {
                        message: "peer over 774".into(),
                        timestamp: 1_000,
                        salt: 0,
                        signature: None,
                        last_seen: play::LastSeenUpdate {
                            offset: 0,
                            acknowledged: [0; 3],
                            checksum: 0,
                        },
                    })
                    .encode(),
                )
                .map_err(|e| format!("chat: {e}"))?;
            }
        }
        Ok::<(), String>(())
    });
    let start = Instant::now();
    while !reader.is_finished() {
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(30), "timed out");
    }
    reader.join().unwrap().unwrap();
    speaker.join().unwrap().unwrap();
}

/// A native 1.21.11 (774) guest's chat reaches the host and comes back to the
/// guest as the broadcast line every player sees. The hub test feeds `S::Chat`
/// straight into the inbox, so it reads the pinned client's packet and never the
/// 774 wire; this goes through `join_with`'s 774 encode/decode on both legs, so a
/// mistranslated serverbound chat id or layout shows up here.
#[test]
fn a_1_21_11_guest_chat_reaches_the_host_and_comes_back() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Talker", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let mut sent = false;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            } else if let Ok(C::PlayerChat(p)) = C::decode(id, &payload)
                && p.content == "hello over 774"
            {
                // The sender gets its own broadcast line back: the host accepted
                // and relayed it in the 774 layout the client can read.
                return Ok(());
            }
            if chunks >= 9 && !sent {
                sent = true;
                bot.send(
                    S::Chat(play::Chat {
                        message: "hello over 774".into(),
                        timestamp: 1_000,
                        salt: 0,
                        signature: None,
                        last_seen: play::LastSeenUpdate {
                            offset: 0,
                            acknowledged: [0; 3],
                            checksum: 0,
                        },
                    })
                    .encode(),
                )?;
            }
        }
        Err("the guest's chat never came back".into())
    });
    assert!(s.hub.guests[0].left_reason.is_empty());
}

/// A native 1.21.11 (774) guest sees its own entry in the player list (the Tab
/// list): the host sends the join's `PlayerInfoUpdate`, and the guest reads its
/// name back through the 774 wrencode/decode. The other player-list test uses a
/// 26.3 client (`connect`), so the native `PlayerInfoUpdate` that falls through
/// the 774 translation with its layout assumed alike was never exercised on the
/// wire; a mistranslated action byte or entry would leave the guest nameless.
#[test]
fn a_1_21_11_guest_reads_its_own_player_list_entry() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let name = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Listed", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::PlayerInfoUpdate(update)) = C::decode(id, &payload)
                && let Some(entry) = update
                    .entries
                    .iter()
                    .find(|e| e.uuid == offline_uuid("Listed"))
            {
                // The name survives the 774 wire; a wrong action byte would
                // have shifted the entry and read past it.
                return Ok(entry.name.clone());
            }
        }
        Err("the guest was never told its own player-list entry".into())
    });
    assert_eq!(
        name.as_deref(),
        Some("Listed"),
        "the guest read its own entry"
    );
}

/// Two native 1.21.11 (774) guests: the first is told the second joined by a
/// `PlayerInfoUpdate` that carries the second's offline UUID. The 774 play wire
/// had only been checked for a guest reading its own list entry; another
/// player's entry (multiplayer, the list a server player reads) is the other
/// half, and a wrong action byte would shift the entry and misname it.
#[test]
fn a_1_21_11_guest_reads_another_guest_in_its_player_list() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let first = thread::spawn(move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Listed", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        bot.c
            .reader
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let want = offline_uuid("Otherone");
        let deadline = Instant::now() + Duration::from_secs(25);
        while Instant::now() < deadline {
            let Ok((id, payload)) = bot.recv() else {
                continue;
            };
            use horizon_protocol::ids::play::clientbound as cb;
            if id == cb::DISCONNECT {
                return Err("disconnected".to_string());
            }
            if let Ok(C::PlayerInfoUpdate(update)) = C::decode(id, &payload)
                && let Some(entry) = update.entries.iter().find(|e| e.uuid == want)
            {
                return Ok(entry.name.clone());
            }
        }
        Err("the first guest was never told about the second".to_string())
    });
    let second = thread::spawn(move || {
        thread::sleep(Duration::from_millis(600));
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Otherone", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        // Keep the connection open (and ticked) while the first reads its list.
        thread::sleep(Duration::from_secs(6));
        drop(bot);
        Ok::<(), String>(())
    });
    let start = Instant::now();
    while !first.is_finished() {
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(30), "timed out");
    }
    let name = first.join().unwrap().unwrap();
    second.join().unwrap().unwrap();
    assert_eq!(
        name.as_deref(),
        Some("Otherone"),
        "the first guest read the second's list entry by its real name"
    );
}

/// A native 1.21.11 (774) guest is told when another guest leaves: the
/// `PlayerInfoRemove` naming the leaver's uuid, the list half of the leave
/// announcement, reaches the guest that stayed. The hub-level test in
/// `lan::arrivals` reads the 26.3 id; this pins the 774 wire id and that the
/// removed uuid is the leaver's, so a guest's list does not keep a ghost player.
#[test]
fn a_1_21_11_guest_is_told_another_guest_left() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let first = thread::spawn(move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Stayer1211", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        bot.c
            .reader
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let want = offline_uuid("Leaver1211");
        let deadline = Instant::now() + Duration::from_secs(25);
        let mut saw_join = false;
        while Instant::now() < deadline {
            let Ok((id, payload)) = bot.recv() else {
                continue;
            };
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".to_string());
            }
            if let Ok(C::PlayerInfoUpdate(update)) = C::decode(id, &payload)
                && update.entries.iter().any(|e| e.uuid == want)
            {
                saw_join = true;
            }
            if let Ok(C::PlayerInfoRemove(remove)) = C::decode(id, &payload)
                && remove.uuids.contains(&want)
            {
                assert!(saw_join, "the leaver was removed before it was listed");
                return Ok(());
            }
        }
        Err("the stayer was never told the other guest left".to_string())
    });
    let second = thread::spawn(move || {
        thread::sleep(Duration::from_millis(600));
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Leaver1211", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        // Stay listed for a moment, then leave while the first guest watches.
        thread::sleep(Duration::from_secs(2));
        drop(bot);
        Ok::<(), String>(())
    });
    let start = Instant::now();
    while !first.is_finished() {
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(30), "timed out");
    }
    first.join().unwrap().unwrap();
    second.join().unwrap().unwrap();
}

/// The 774 guest also sees another player as an entity, not only from the
/// list: once it streams and keeps sending its position, the host's tracker
/// adds the second guest to it. The 26.3 client covered this; the 774 play wire
/// never did, and a 774 `AddEntity` names entities in 1.21.11's own type table.
#[test]
fn a_1_21_11_guest_sees_another_guest_entity() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let first = thread::spawn(move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Watcher", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        bot.c
            .reader
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let want = offline_uuid("Seen");
        let mut at: Option<[f64; 3]> = None;
        let mut reminder = Instant::now();
        let deadline = Instant::now() + Duration::from_secs(25);
        while Instant::now() < deadline {
            if let Some([x, y, z]) = at
                && reminder.elapsed() >= Duration::from_secs(1)
            {
                bot.send(S::MovePlayerPos(play::MovePlayerPos { x, y, z, flags: 1 }).encode())
                    .map_err(|e| format!("move: {e}"))?;
                bot.send(S::ClientTickEnd(Empty).encode())
                    .map_err(|e| format!("tick: {e}"))?;
                reminder = Instant::now();
            }
            let Ok((id, payload)) = bot.recv() else {
                continue;
            };
            use horizon_protocol::ids::play::clientbound as cb;
            if id == cb::DISCONNECT {
                return Err("disconnected".to_string());
            }
            if id == cb::PLAYER_POSITION
                && let Ok(C::PlayerPosition(p)) = C::decode(id, &payload)
            {
                at = Some(p.position);
                bot.send(
                    S::AcceptTeleportation(play::AcceptTeleportation {
                        id: p.teleport,
                        x: p.position[0],
                        y: p.position[1],
                        z: p.position[2],
                        yaw: 0.0,
                        pitch: 0.0,
                    })
                    .encode(),
                )
                .map_err(|e| format!("ack: {e}"))?;
                continue;
            }
            if let Ok(C::AddEntity(a)) = C::decode(id, &payload)
                && a.uuid == want
            {
                return Ok(Some(a.uuid));
            }
        }
        Err("the first guest never saw the second's entity".to_string())
    });
    let second = thread::spawn(move || {
        thread::sleep(Duration::from_millis(600));
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Seen", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        thread::sleep(Duration::from_secs(8));
        drop(bot);
        Ok::<(), String>(())
    });
    let start = Instant::now();
    while !first.is_finished() {
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(30), "timed out");
    }
    let seen = first.join().unwrap().unwrap();
    second.join().unwrap().unwrap();
    assert_eq!(
        seen,
        Some(offline_uuid("Seen")),
        "the first guest saw the second's entity by its uuid"
    );
}

/// A client of each older release the adapter knows (26.1 down to 1.20.5) gets past configuration and is sent chunks without being
/// disconnected, on a server that accepts older clients.
#[test]
fn older_clients_of_each_release_join_and_are_sent_chunks() {
    let Some(resources) = resources() else {
        return;
    };
    for version in [
        ServerVersion::V26_1,
        ServerVersion::V1_21_11,
        ServerVersion::V1_21_10,
        ServerVersion::V1_21_8,
        ServerVersion::V1_21_6,
        ServerVersion::V1_21_5,
        ServerVersion::V1_21_4,
        ServerVersion::V1_21_3,
        ServerVersion::V1_21_1,
        ServerVersion::V1_20_6,
    ] {
        let net = NetConfig {
            accept_older_clients: true,
            older_clients_play: true,
            ..NetConfig::loopback(0, "Test - World".into(), 8)
        };
        let mut s = server_with(&resources, net);
        let port = s.hub.lan.port;
        let chunks = run(&mut s, move || {
            let (mut bot, _) = join_with(version, port, "Old", true)
                .map_err(|e| format!("{}: join: {e}", version.name()))?
                .map_err(|r| format!("refused: {r}"))?;
            let mut chunks = 0;
            let mut last = -1;
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline && chunks < 9 {
                let (id, _) = bot
                    .recv()
                    .map_err(|e| format!("{} after packet {last}: {e}", version.name()))?;
                last = id;
                use horizon_protocol::ids::play::clientbound as cb;
                if id == cb::DISCONNECT {
                    return Err("disconnected".into());
                }
                if id == cb::LEVEL_CHUNK_WITH_LIGHT {
                    chunks += 1;
                }
            }
            Ok(chunks)
        });
        assert!(chunks > 0, "{}: no chunks", version.name());
    }
}

/// A native 1.21.11 (774) guest that joins, leaves and comes back does not
/// tear the host: the hub stays up and the second login also gets chunks. This
/// is the path where a guest's disconnect used to take the host with it.
#[test]
fn a_1_21_11_guest_leaves_and_rejoins_without_tearing_the_host() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let join_until_chunks = |s: &mut Server, name: &'static str| {
        run(s, move || {
            let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, name, true)
                .map_err(|e| format!("{name}: join: {e}"))?
                .map_err(|r| format!("{name}: refused: {r}"))?;
            let mut chunks = 0;
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline && chunks < 9 {
                let (id, _) = bot.recv().map_err(|e| format!("{name}: {e}"))?;
                use horizon_protocol::ids::play::clientbound as cb;
                if id == cb::DISCONNECT {
                    return Err(format!("{name}: disconnected"));
                }
                if id == cb::LEVEL_CHUNK_WITH_LIGHT {
                    chunks += 1;
                }
            }
            Ok(chunks)
        })
    };
    assert!(
        join_until_chunks(&mut s, "Old") > 0,
        "first login got no chunks"
    );
    // The first bot is dropped here, closing its connection; tick until the hub
    // notices the leave and the guest list is empty.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !s.hub.guests.is_empty() {
        assert!(
            Instant::now() < deadline,
            "guest never left: {} still here",
            s.hub.guests.len()
        );
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
    }
    // The host is still serving: a second 774 login gets chunks again.
    assert!(
        join_until_chunks(&mut s, "Back") > 0,
        "rejoin got no chunks; the host did not survive the first guest"
    );
}

/// A native 1.21.11 (774) guest does not only join: its own actions reach the
/// world. It places a block with a 774 `UseItemOn`, the host applies it and
/// tells every guest, and the block-change acknowledgement for its sequence
/// comes back. This is 8.3's "joins and plays", the serverbound half the
/// join/leave test could not see.
#[test]
fn a_1_21_11_guest_places_a_block_the_host_accepts() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let placed_at = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Guest", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let mut sent = false;
        let mut seen_update = None;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            // Some 774 clientbound packets the session passes through undealt
            // with do not read in the pinned layout; only the ones this test
            // cares about need to.
            let Ok(packet) = C::decode(id, &payload) else {
                continue;
            };
            match packet {
                C::LevelChunkWithLight(_) => chunks += 1,
                C::ChunkBatchFinished(_) => bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?,
                C::BlockUpdate(u) if u.pos == [9, MIN_Y + 5, 9] => {
                    seen_update = Some(u.state);
                }
                C::BlockChangedAck(a) if a.sequence == 77 && seen_update.is_some() => {
                    return Ok(seen_update);
                }
                _ => {}
            }
            // Once the world has streamed in, act exactly as the 774 client
            // does: say the level is loaded, walk onto the floor and click the
            // block below to place one on top.
            if !sent && chunks >= 9 {
                sent = true;
                bot.send(S::PlayerLoaded(Empty).encode())?;
                bot.send(
                    S::MovePlayerPos(play::MovePlayerPos {
                        x: 9.5,
                        y: f64::from(MIN_Y + 5),
                        z: 9.5,
                        flags: 1,
                    })
                    .encode(),
                )?;
                bot.send(
                    S::UseItemOn(play::UseItemOn {
                        hand: 0,
                        pos: [9, MIN_Y + 4, 9],
                        face: 1,
                        cursor: [0.5, 1.0, 0.5],
                        inside: false,
                        world_border: false,
                        sequence: 77,
                    })
                    .encode(),
                )?;
            }
        }
        Err("the placed block was never broadcast and acknowledged".into())
    });
    assert_eq!(placed_at, Some(STONE as i32));
    assert_eq!(s.placed.len(), 1, "the 774 use was not applied");
    let (conn, at, _, sequence) = s.placed[0];
    assert_eq!(at, [9, MIN_Y + 5, 9]);
    assert_eq!(sequence, 77);
    assert!(s.hub.guest(conn).is_some(), "guest left after placing");
}

/// The world the host edits is the one its guest sees: a 1.21.11 guest that has
/// streamed the chunk is told about a block the host's own world changed (as a
/// `/fill` or a ticking machine does) with a `BlockUpdate`, not just about the
/// blocks the guest itself placed. This is the server half of the paired window
/// check where the host gathers a wall and the guest's screen shows it.
#[test]
fn a_hosts_own_block_edit_reaches_a_1_21_11_guest() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    // Join and stream the chunk at the origin; the guest never touches a block.
    let at = [5, MIN_Y + 5, 6];
    let (mut bot, _) = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Watcher", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline && chunks < 9 {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            }
        }
        assert!(chunks >= 9, "only {chunks} chunks");
        Ok((bot, ()))
    });
    assert!(s.hub.guests[0].sent_chunks.contains(&(0, 0)));
    // The host changes a block in its own world, as a command or a machine would.
    s.world.block_log = Some(Vec::new());
    s.world
        .set(at[0], at[1], at[2], BlockStateId(STONE))
        .unwrap();
    let seen = run(&mut s, move || {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if let Ok(C::BlockUpdate(u)) = C::decode(id, &payload)
                && u.pos == at
            {
                return Ok(u.state);
            }
        }
        Err("the host's edit was not sent to the guest".into())
    });
    assert_eq!(seen, STONE as i32, "the guest was told a different state");
}

/// A native 1.21.11 (774) guest does not only see the blocks around it: the
/// world's mobs reach it too. The guest streams the chunks, a zombie the host
/// ticks enters its view, and it gets a 774 `AddEntity` for it that reads back
/// in the pinned layout (774 entity ids, the tracked type and position). This
/// is 8.3's "and plays" for entities, the half the block tests could not see.
#[test]
fn a_1_21_11_guest_sees_a_mob_the_host_tracks() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let zombie = EntityState {
        id: 500,
        uuid: 9,
        kind: "minecraft:zombie".into(),
        position: [3.5, f64::from(MIN_Y + 5), 3.5],
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        on_ground: true,
        velocity: [0.0; 3],
        minecart_steps: None,
        data: 0,
        meta: Vec::new(),
        defaults: Vec::new(),
        equipment: Vec::new(),
        attributes: Vec::new(),
        precise: false,
        vertical_collision: false,
        horizontal_collision: false,
        needs_sync: false,
        sync_position: false,
        stepped: false,
        idle: false,
        bare: false,
        leash: None,
        spectator: false,
        watching: false,
        hidden: None,
    };
    let handle = thread::spawn(move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Watcher", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        // A vanilla client sends its position at least every 20 ticks even when
        // standing still (LocalPlayer's positionReminder); the server re-checks
        // which entities it sees on each move, so the guest must move to be
        // paired with a mob that entered the level before it.
        let mut at: [f64; 3] = [8.5, f64::from(MIN_Y + 5), 8.5];
        bot.c
            .reader
            .set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(|e| e.to_string())?;
        let mut chunks = 0;
        let mut loaded = false;
        let mut mob: Option<[f64; 3]> = None;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline && mob.is_none() {
            bot.send(
                S::MovePlayerPos(play::MovePlayerPos {
                    x: at[0],
                    y: at[1],
                    z: at[2],
                    flags: 1,
                })
                .encode(),
            )
            .ok();
            bot.send(S::ClientTickEnd(Empty).encode()).ok();
            let Ok((id, payload)) = bot.recv() else {
                // A read timeout: no packet this round, send the next move.
                continue;
            };
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            let Ok(packet) = C::decode(id, &payload) else {
                continue;
            };
            match packet {
                C::LevelChunkWithLight(_) => chunks += 1,
                C::ChunkBatchFinished(_) => bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?,
                C::PlayerPosition(p) => {
                    at = p.position;
                    bot.send(
                        S::AcceptTeleportation(play::AcceptTeleportation {
                            id: p.teleport,
                            x: p.position[0],
                            y: p.position[1],
                            z: p.position[2],
                            yaw: 0.0,
                            pitch: 0.0,
                        })
                        .encode(),
                    )?;
                }
                C::AddEntity(a) if a.id == 500 => {
                    // Read back: the tracked id survives the 774 writer/reader.
                    assert_eq!(a.uuid, 9, "the tracked uuid changed");
                    mob = Some(a.position);
                }
                _ => {}
            }
            if !loaded && chunks >= 9 {
                loaded = true;
                bot.send(S::PlayerLoaded(Empty).encode())?;
            }
        }
        mob.ok_or_else(|| "the guest was never sent the mob".to_string())
    });
    let start = Instant::now();
    while !handle.is_finished() {
        s.tick(std::slice::from_ref(&zombie));
        thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(40), "timed out");
    }
    let at = handle.join().unwrap().unwrap();
    assert_eq!(at, [3.5, f64::from(MIN_Y + 5), 3.5]);
}

/// A native 1.21.11 (774) guest that shift-clicks a slot of a chest the host
/// opened gets its click through the 774 wire layout into the host's menu: the
/// chest loses the stack, the guest's inventory gains it, and the host sends the
/// corrected slots back. The click used to be covered only when it was built in
/// the host's own layout, which cannot catch a mistranslated slot or input.
#[test]
fn a_1_21_11_guest_shift_clicks_a_chest_slot_the_host_applies() {
    use horizon_client::{
        containers::BlockEntity,
        items::ItemStack,
        lan::menu::{Rules, Slots},
    };
    struct NoRules;
    impl Rules for NoRules {
        fn items(&self) -> &horizon_client::items::Items {
            unreachable!("a diamond quick move asks only for the stack size")
        }
        fn max_stack(&self, _: &str) -> u32 {
            64
        }
        fn armor_index(&self, _: &str) -> Option<usize> {
            None
        }
    }
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    // Join as a 774 client and stream the spawn, as every other native guest test.
    let mut bot = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Mover", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline && chunks < 9 {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            }
        }
        assert!(chunks >= 9, "only {chunks} chunks");
        Ok(bot)
    });
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    s.world.set(key.0, key.1, key.2, BlockStateId(2)).unwrap();
    let mut items = vec![None; 27];
    let diamonds = Some(ItemStack::new("minecraft:diamond", 5));
    items[0] = diamonds.clone();
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(items.clone()));
    s.hub.open_container(
        conn,
        "minecraft:generic_9x3",
        horizon_protocol::text::translatable("container.chest", &[]),
        key,
        Slots::Block(key),
        items,
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let expected_stack = s.hub.stack(&diamonds);
    // The guest reads the menu state from the packet the host actually sent.
    let (mut bot, state) = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                assert_eq!(
                    p.items[0], expected_stack,
                    "the chest is empty at the guest"
                );
                return Ok((bot, p.state));
            }
        }
    });
    // The client sends the click in its own 774 layout; the host must read the
    // same slot, button and quick-move input out of it.
    let mut bot = run(&mut s, move || {
        bot.send(
            S::ContainerClick(play::ContainerClick {
                container: window,
                state,
                slot: 0,
                button: 0,
                input: 1,
                changed: Vec::new(),
                carried: None,
            })
            .encode(),
        )
        .map_err(|e| format!("click: {e}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let click = loop {
        if let Some(S::ContainerClick(p)) =
            s.packets.iter().find(|p| matches!(p, S::ContainerClick(_)))
        {
            break p.clone();
        }
        assert!(Instant::now() < deadline, "the host never saw the click");
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(click.container, window);
    assert_eq!(click.state, state);
    assert_eq!((click.slot, click.button, click.input), (0, 0, 1));
    s.hub.container_click(conn, &click, &mut s.world, &NoRules);
    assert_eq!(
        s.world
            .block_entities
            .get(&key)
            .map(|b| b.slots()[0].clone()),
        Some(None),
        "the chest still holds the diamonds"
    );
    // `moveItemStackTo` runs backwards for a container-to-inventory quick move,
    // so the last hotbar slot is the first one it fills.
    assert_eq!(s.hub.guests[0].inventory[8], diamonds);
    assert!(s.hub.guests[0].carried.is_none());
    let corrected = run(&mut s, move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut slots = Vec::new();
        while Instant::now() < deadline && slots.len() < 2 {
            let (id, payload) = bot.recv().map_err(|e| format!("correction: {e}"))?;
            if let Ok(C::ContainerSetSlot(p)) = C::decode(id, &payload)
                && p.container == window
            {
                slots.push((p.slot, p.item));
            }
        }
        Ok((bot, slots))
    });
    assert!(
        corrected
            .1
            .iter()
            .any(|(slot, item)| *slot == 0 && item.is_none()),
        "the guest was not told the chest slot is empty: {:?}",
        corrected.1
    );
    assert!(
        corrected
            .1
            .iter()
            .any(|(_, item)| item.as_ref().is_some_and(|h| h.count == 5)),
        "the guest was not told where the diamonds went: {:?}",
        corrected.1
    );
}

/// A 774 guest opening a brewing stand on the host sees its bottles, ingredient
/// and fuel through the wire's own menu: `ContainerSetContent` names the five
/// brewing slots before the player's inventory, in the content ids the guest
/// reads (`BrewingStandMenu` slots 0-2 bottles, 3 ingredient, 4 fuel).
#[test]
fn a_1_21_11_guest_reads_a_brewing_stands_bottles_and_fuel() {
    use horizon_client::{
        chunk::block_entity::BrewingStand, containers::BlockEntity, items::ItemStack,
    };
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Brewer", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // The stand's block entity holds the same five slots the menu opens over.
    let water = Some(ItemStack::new("minecraft:potion", 1));
    let wart = Some(ItemStack::new("minecraft:nether_wart", 3));
    let powder = Some(ItemStack::new("minecraft:blaze_powder", 2));
    let stand = BrewingStand {
        items: [water.clone(), None, None, wart.clone(), powder.clone()],
        ..BrewingStand::default()
    };
    s.world
        .block_entities
        .insert(key, BlockEntity::Brewing(Box::new(stand)));
    let items = vec![water.clone(), None, None, wart.clone(), powder.clone()];
    s.hub.open_container(
        conn,
        "minecraft:brewing_stand",
        horizon_protocol::text::translatable("container.brewing", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        items,
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..5]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    // The guest's packet carries wire ids; name each one with the host's own
    // item registry so the check does not read the stacks the host sent back.
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    // Slots 0-2 bottles (2 empty), 3 ingredient, 4 fuel: the content ids the
    // guest reads, before its own inventory.
    assert_eq!(
        named[3],
        Some(("minecraft:nether_wart", 3)),
        "slot 3 is the stand's ingredient: {seen:?}"
    );
    assert_eq!(
        named[4],
        Some(("minecraft:blaze_powder", 2)),
        "slot 4 is the stand's fuel: {seen:?}"
    );
    assert_eq!(
        named[0].map(|(n, _)| n),
        Some("minecraft:potion"),
        "slot 0 is the first bottle: {seen:?}"
    );
    assert_eq!(named[1], None, "slot 1 holds no bottle: {seen:?}");
    assert_eq!(named[2], None, "slot 2 holds no bottle: {seen:?}");
}

/// A native 1.21.11 (774) guest opening a dispenser sees its nine slots as a
/// `generic_3x3` screen, the way `lan_open_container` picks it for a 9-slot
/// block container. The brewing stand test shows the wire carries a five-slot
/// menu's contents; this pins the dispenser/dropper case, which is one of the
/// 9.4 containers that was not yet covered by a 774 guest.
#[test]
fn a_1_21_11_guest_reads_a_dispensers_nine_slots() {
    use horizon_client::{containers::BlockEntity, items::ItemStack};
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Dispenser", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // A dispenser keeps nine slots like a 3x3 chest: one arrow in slot 4.
    let mut slots: Vec<Option<ItemStack>> = vec![None; 9];
    slots[4] = Some(ItemStack::new("minecraft:arrow", 12));
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(slots.clone()));
    s.hub.open_container(
        conn,
        "minecraft:generic_3x3",
        horizon_protocol::text::translatable("container.dispenser", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        slots.clone(),
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..9]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    // Slot 4 is the arrow; every other slot is empty: a wrong slot layout or
    // a menu id the guest could not open would leave the counts elsewhere.
    assert_eq!(
        named[4],
        Some(("minecraft:arrow", 12)),
        "slot 4 is the dispenser's arrow: {seen:?}"
    );
    for (i, slot) in named.iter().enumerate() {
        if i != 4 {
            assert_eq!(*slot, None, "slot {i} is empty: {seen:?}");
        }
    }
}

/// A native 1.21.11 (774) guest opening a crafter sees its nine slots through
/// the crafter's own `minecraft:crafter_3x3` menu, not a plain chest: the
/// crafter is a block entity of its own (`Crafter`, disabled flags and all),
/// so its contents can be lost on the wire if the host ever sent the chest
/// menu for it. The stacks sit in slots 1 and 7 so a wrong stride or a menu
/// that reads the chest layout shows up as a shifted or missing count.
#[test]
fn a_1_21_11_guest_reads_a_crafters_nine_slots() {
    use horizon_client::{
        containers::{BlockEntity, Crafter},
        items::ItemStack,
    };
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Crafter", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    let mut crafter = Crafter::default();
    crafter.items[1] = Some(ItemStack::new("minecraft:iron_ingot", 6));
    crafter.items[7] = Some(ItemStack::new("minecraft:gold_ingot", 3));
    // The crafting grid slot: its redstone signal counts a filled slot, so a
    // menu that reads the wrong entity would also read the wrong signal.
    s.world
        .block_entities
        .insert(key, BlockEntity::Crafter(crafter));
    let items: Vec<Option<ItemStack>> = vec![
        None,
        Some(ItemStack::new("minecraft:iron_ingot", 6)),
        None,
        None,
        None,
        None,
        None,
        Some(ItemStack::new("minecraft:gold_ingot", 3)),
        None,
    ];
    s.hub.open_container(
        conn,
        "minecraft:crafter_3x3",
        horizon_protocol::text::translatable("container.crafter", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        items,
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..9]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    assert_eq!(
        named[1],
        Some(("minecraft:iron_ingot", 6)),
        "slot 1 is the crafter's first stack: {seen:?}"
    );
    assert_eq!(
        named[7],
        Some(("minecraft:gold_ingot", 3)),
        "slot 7 is the crafter's second stack: {seen:?}"
    );
    for (i, slot) in named.iter().enumerate() {
        if i != 1 && i != 7 {
            assert_eq!(*slot, None, "slot {i} is empty: {seen:?}");
        }
    }
}

/// A native 1.21.11 (774) guest opening a crafter is told its slot states as
/// well as its stacks: the nine `disabled` flags then the `triggered` flag
/// come as `ContainerSetData` ids 0 to 9, the way `CrafterScreen` fingers a
/// disabled slot and lights the triggered glow. This pins the crafter's own
/// ten-slot data shape, distinct from the furnace's four progress values.
#[test]
fn a_1_21_11_guest_reads_a_crafters_disabled_and_triggered_slots() {
    use horizon_client::containers::{BlockEntity, Crafter};
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "CrafterData", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // Slot 3 disabled, the machine triggered: two distinct non-zero ids and a
    // zero elsewhere catch a shifted range or a dropped triggered flag.
    let mut crafter = Crafter::default();
    crafter.disabled[3] = true;
    crafter.triggered = 1;
    s.world
        .block_entities
        .insert(key, BlockEntity::Crafter(crafter));
    s.hub.open_container(
        conn,
        "minecraft:crafter_3x3",
        horizon_protocol::text::translatable("container.crafter", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        vec![None; 9],
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let data = run(&mut s, move || {
        let mut slots: Vec<Option<i16>> = vec![None; 10];
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && slots.iter().any(Option::is_none) {
            let (id, payload) = bot.recv().map_err(|e| format!("data: {e}"))?;
            if let Ok(C::ContainerSetData(p)) = C::decode(id, &payload)
                && p.container == window
                && let Some(slot) = slots.get_mut(p.id as usize)
            {
                *slot = Some(p.value);
            }
        }
        Ok(slots)
    });
    let mut want = vec![Some(0); 10];
    want[3] = Some(1);
    want[9] = Some(1);
    assert_eq!(
        data, want,
        "the crafter's nine disabled flags then its triggered flag"
    );
}

/// A native 1.21.11 (774) guest opening a furnace sees its three slots as a
/// `minecraft:furnace` screen: input, fuel, result in that order, the way the
/// host lays them out. The brewing and dispenser tests pin a five- and a
/// nine-slot menu's contents; this pins the furnace's three-slot layout, one of
/// the 9.4 containers still uncovered by a 774 guest. An independent read back
/// is not the host's own stacks: the guest packet carries wire ids, named here
/// with the host's item registry, and the counts come from the packet.
#[test]
fn a_1_21_11_guest_reads_a_furnaces_input_fuel_and_result() {
    use horizon_client::{
        containers::{BlockEntity, Furnace, FurnaceKind},
        items::ItemStack,
    };
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Smelter", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // input, fuel, result. Distinct counts tell a swapped slot apart.
    let input = Some(ItemStack::new("minecraft:iron_ore", 4));
    let fuel = Some(ItemStack::new("minecraft:coal", 7));
    let result = Some(ItemStack::new("minecraft:iron_ingot", 2));
    let furnace = Furnace {
        kind: FurnaceKind::Furnace,
        items: [input.clone(), fuel.clone(), result.clone()],
        lit_remaining: 0,
        lit_total: 0,
        cooking_timer: 0,
        cooking_total: 0,
        speed: 1.0,
        recipes_used: Default::default(),
    };
    s.world
        .block_entities
        .insert(key, BlockEntity::Furnace(furnace));
    let items = vec![input.clone(), fuel.clone(), result.clone()];
    s.hub.open_container(
        conn,
        "minecraft:furnace",
        horizon_protocol::text::translatable("container.furnace", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        items,
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..3]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    // Slots 0/1/2 are input/fuel/result: a wrong order or a furnace that
    // reported its own stacks back would leave these counts elsewhere.
    assert_eq!(
        named[0],
        Some(("minecraft:iron_ore", 4)),
        "slot 0 is the furnace's input: {seen:?}"
    );
    assert_eq!(
        named[1],
        Some(("minecraft:coal", 7)),
        "slot 1 is the furnace's fuel: {seen:?}"
    );
    assert_eq!(
        named[2],
        Some(("minecraft:iron_ingot", 2)),
        "slot 2 is the furnace's result: {seen:?}"
    );
}

/// A native 1.21.11 (774) guest opening a lit furnace is told its progress,
/// not only its stacks: the four `AbstractFurnaceBlockEntity.dataAccess`
/// slots (lit time left, lit total, cooking timer, cooking total) come as
/// `ContainerSetData` in that order, the way the furnace screen draws its
/// flame and arrow. `ContainerSetData` was not read by any 774 guest test
/// before this one; a changed order or a dropped slot would leave the guest's
/// flame and arrow wrong while the stacks looked right.
#[test]
fn a_1_21_11_guest_reads_a_furnaces_progress_data_slots() {
    use horizon_client::{
        containers::{BlockEntity, Furnace, FurnaceKind},
        items::ItemStack,
    };
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Chef", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // Distinct values at each data slot catch a swapped or dropped index.
    let furnace = Furnace {
        kind: FurnaceKind::Furnace,
        items: [
            Some(ItemStack::new("minecraft:iron_ore", 4)),
            Some(ItemStack::new("minecraft:coal", 7)),
            None,
        ],
        lit_remaining: 981,
        lit_total: 1600,
        cooking_timer: 57,
        cooking_total: 200,
        speed: 1.0,
        recipes_used: Default::default(),
    };
    s.world
        .block_entities
        .insert(key, BlockEntity::Furnace(furnace));
    s.hub.open_container(
        conn,
        "minecraft:furnace",
        horizon_protocol::text::translatable("container.furnace", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        vec![
            Some(ItemStack::new("minecraft:iron_ore", 4)),
            Some(ItemStack::new("minecraft:coal", 7)),
            None,
        ],
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let data = run(&mut s, move || {
        let mut slots: Vec<Option<i16>> = vec![None; 4];
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && slots.iter().any(Option::is_none) {
            let (id, payload) = bot.recv().map_err(|e| format!("data: {e}"))?;
            if let Ok(C::ContainerSetData(p)) = C::decode(id, &payload)
                && p.container == window
                && let Some(slot) = slots.get_mut(p.id as usize)
            {
                *slot = Some(p.value);
            }
        }
        Ok(slots)
    });
    assert_eq!(
        data,
        [Some(981), Some(1600), Some(57), Some(200)],
        "the furnace's lit/total/cook/total-cook slots, in order"
    );
}

/// A native 1.21.11 (774) guest opening a shulker box sees its 27 slots under
/// `minecraft:shulker_box`, not a plain `generic_9x3` chest. `block_menu_type`
/// maps the block to the shulker's own menu, so the wire carries the distinct
/// menu id and the guest reads the box's contents slot by slot. This pins the
/// shulker case, one of the 9.4 containers still uncovered by a 774 guest; the
/// expected slots are named through the host's item registry and their counts
/// come from the guest's packet.
#[test]
fn a_1_21_11_guest_reads_a_shulker_boxs_contents() {
    use horizon_client::{containers::BlockEntity, items::ItemStack};
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Storer", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    // Three rows, 27 slots: a stack at the first, middle and last slot tells a
    // wrong row stride or a truncated content apart.
    let mut slots: Vec<Option<ItemStack>> = vec![None; 27];
    slots[0] = Some(ItemStack::new("minecraft:diamond", 5));
    slots[13] = Some(ItemStack::new("minecraft:gold_ingot", 11));
    slots[26] = Some(ItemStack::new("minecraft:redstone", 3));
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(slots.clone()));
    s.hub.open_container(
        conn,
        "minecraft:shulker_box",
        horizon_protocol::text::translatable("container.shulkerBox", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        slots.clone(),
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..27]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    assert_eq!(
        named[0],
        Some(("minecraft:diamond", 5)),
        "slot 0 is the box's first stack: {seen:?}"
    );
    assert_eq!(
        named[13],
        Some(("minecraft:gold_ingot", 11)),
        "slot 13 is the box's middle stack: {seen:?}"
    );
    assert_eq!(
        named[26],
        Some(("minecraft:redstone", 3)),
        "slot 26 is the box's last stack: {seen:?}"
    );
    for (i, slot) in named.iter().enumerate() {
        if !matches!(i, 0 | 13 | 26) {
            assert_eq!(*slot, None, "slot {i} is empty: {seen:?}");
        }
    }
}

/// A native 1.21.11 (774) guest opening a hopper sees its five slots under
/// `minecraft:hopper`. A hopper's menu is a one-row container whose slots 0-4
/// are distinct from a chest's stride, so a wrong menu id or slot count shows
/// up as a shifted stack. This pins the hopper, one of the 9.4 containers still
/// uncovered by a 774 guest.
#[test]
fn a_1_21_11_guest_reads_a_hoppers_five_slots() {
    use horizon_client::{containers::BlockEntity, items::ItemStack};
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Hoppers", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    let sand = Some(ItemStack::new("minecraft:sand", 9));
    let mut slots: Vec<Option<ItemStack>> = vec![None; 5];
    slots[0] = sand.clone();
    slots[4] = Some(ItemStack::new("minecraft:gravel", 6));
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(slots.clone()));
    s.hub.open_container(
        conn,
        "minecraft:hopper",
        horizon_protocol::text::translatable("container.hopper", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        slots.clone(),
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..5]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = seen
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    assert_eq!(
        named[0],
        Some(("minecraft:sand", 9)),
        "slot 0 is the hopper's first stack: {seen:?}"
    );
    assert_eq!(
        named[4],
        Some(("minecraft:gravel", 6)),
        "slot 4 is the hopper's last stack: {seen:?}"
    );
    for i in 1..4 {
        assert_eq!(named[i], None, "slot {i} is empty: {seen:?}");
    }
}

/// A native 1.21.11 (774) guest opening a mount's inventory gets the mount's own
/// screen (`ClientboundMountScreenOpenPacket`), not an `OpenScreen`: the
/// columns of the horse's or llama's chest and the mount's entity id travel in
/// one packet. This pins the mount path, the last 9.4 open still without a 774
/// guest check, and reads the packet's own fields rather than the host's.
#[test]
fn a_1_21_11_guest_receives_a_mount_screen_with_its_columns() {
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Rider", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    // A chested horse: five inventory columns, entity id 4212. Distinct values
    // catch a swapped container/columns/entity field.
    let window = s
        .hub
        .open_mount_window(conn, 5, 4212)
        .expect("the mount window opens for the guest");
    let seen = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("mount: {e}"))?;
            if let Ok(C::MountScreenOpen(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p);
            }
        }
    });
    assert_eq!(
        seen.container, window,
        "the mount screen names the open window"
    );
    assert_eq!(seen.columns, 5, "a chested horse's chest is five columns");
    assert_eq!(seen.entity, 4212, "the mount screen names the ridden horse");
}

/// A native 1.21.11 (774) guest is told about changes to its own inventory menu
/// (container 0) slot by slot, not only inside an open chest. After the host
/// puts a stack in the guest's first hotbar slot, the per-tick broadcast changes
/// sends a `ContainerSetSlot` for container 0 slot 36 (the inventory menu's
/// first hotbar slot), and the guest reads the item and count it holds. This
/// pins the player-inventory half of the release's "inventory" for a 774 guest;
/// the chest and station tests above only read a window whose container is not 0.
#[test]
fn a_1_21_11_guest_reads_a_change_to_its_own_inventory_menu() {
    use horizon_client::items::ItemStack;
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Carrier", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    // The host fills the guest's first hotbar slot, as a /give or a pickup does.
    // Inventory index 0 is the first hotbar slot, which the inventory menu names
    // slot 36 (slots 0-4 are the craft grid, 5-8 the armor, 9-35 the backpack).
    let diamonds = Some(ItemStack::new("minecraft:diamond", 5));
    s.hub.guests[0].inventory[0] = diamonds.clone();
    let expected = s.hub.stack(&diamonds);
    let seen = run(&mut s, move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let (id, payload) = bot.recv().map_err(|e| format!("slot: {e}"))?;
            if let Ok(C::ContainerSetSlot(p)) = C::decode(id, &payload)
                && p.container == 0
                && p.slot == 36
            {
                return Ok(p.item);
            }
        }
        Err("the guest was never told about its hotbar slot".into())
    });
    assert_eq!(
        seen, expected,
        "the guest reads the diamonds the host put in its first hotbar slot"
    );
}

/// A native 1.21.11 (774) guest is told about changes to the armor and
/// off-hand slots of its own inventory menu (container 0). After the host puts
/// a helmet in the guest's head slot and a shield in its off hand, the per-tick
/// broadcast sends `ContainerSetSlot` for container 0 slots 5 and 45, and the
/// guest reads each stack. The hotbar test above reads only slot 36, so the
/// armor (`5..=8`) and off-hand (`45`) halves of the inventory menu's diff had
/// no 774 guest-read test: a wrong `menu_slot` mapping would go unnoticed.
#[test]
fn a_1_21_11_guest_reads_its_armor_and_offhand_slots() {
    use horizon_client::items::ItemStack;
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Wearer", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "guest did not join");
        thread::yield_now();
    }
    // The host equips the guest, as a click on the inventory menu's armor slot
    // or a pickup into the off hand does. Armor index 0 is the head slot and 3
    // the feet, which the inventory menu names slots 5 and 8; the off hand is
    // slot 45. Two different armor pieces catch a slot mapped to the wrong
    // armor index.
    let helmet = Some(ItemStack::new("minecraft:leather_helmet", 1));
    let boots = Some(ItemStack::new("minecraft:iron_boots", 1));
    let shield = Some(ItemStack::new("minecraft:stick", 1));
    s.hub.guests[0].armor[0] = helmet.clone();
    s.hub.guests[0].armor[3] = boots.clone();
    s.hub.guests[0].offhand = shield.clone();
    let expected_helmet = s.hub.stack(&helmet);
    let expected_boots = s.hub.stack(&boots);
    let expected_shield = s.hub.stack(&shield);
    let (seen_head, seen_feet, seen_off) = run(&mut s, move || {
        let (mut head, mut feet, mut off) = (None, None, None);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && (head.is_none() || feet.is_none() || off.is_none()) {
            let (id, payload) = bot.recv().map_err(|e| format!("slot: {e}"))?;
            if let Ok(C::ContainerSetSlot(p)) = C::decode(id, &payload)
                && p.container == 0
            {
                match p.slot {
                    5 => head = Some(p.item),
                    8 => feet = Some(p.item),
                    45 => off = Some(p.item),
                    _ => {}
                }
            }
        }
        Ok((head, feet, off))
    });
    assert_eq!(
        seen_head,
        Some(expected_helmet),
        "the guest reads the helmet in its head slot"
    );
    assert_eq!(
        seen_feet,
        Some(expected_boots),
        "the guest reads the boots in its feet slot"
    );
    assert_eq!(
        seen_off,
        Some(expected_shield),
        "the guest reads the shield in its off hand"
    );
}

/// A native 1.21.11 (774) guest that drops while a chest is open leaves the
/// host serving: the connection closes mid-menu, the host frees that guest's
/// menu once it notices the leave, and a second 774 guest opens the same chest
/// and reads its contents. The rejoin test above opens no menu, so the path
/// where a leaving guest still held a window (`close_container_at` on the way
/// out, the per-tick menu sync skipping a gone guest) was never exercised.
#[test]
fn a_1_21_11_guest_leaving_with_a_chest_open_keeps_the_host_serving() {
    use horizon_client::{containers::BlockEntity, items::ItemStack};
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let key = (14, MIN_Y + 4, 14);
    let slots = vec![
        Some(ItemStack::new("minecraft:emerald", 7)),
        None,
        Some(ItemStack::new("minecraft:gold_ingot", 3)),
    ];
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(slots.clone()));
    // The first guest joins, opens the chest and reads it, then leaves with the
    // menu still open: the bot thread returns, closing its socket.
    let first = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Opening", true)
            .map_err(|e| format!("first join: {e}"))?
            .map_err(|r| format!("first refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "first guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    s.hub.open_container(
        conn,
        "minecraft:generic_9x3",
        horizon_protocol::text::translatable("container.chest", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        slots.clone(),
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let mut bot = first;
    run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                // Returning drops the bot with the chest still open on the
                // host: the socket closes and the leave is seen on the next tick.
                return Ok(());
            }
        }
    });
    // The bot is gone; tick until the hub frees the guest that held the menu.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !s.hub.guests.is_empty() {
        assert!(
            Instant::now() < deadline,
            "the first guest never left with its chest open"
        );
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.hub.guests.len(), 0, "the leaving guest freed its slot");
    // The host is still serving: a second 774 guest opens the same chest and
    // reads its contents, unaffected by the first guest's mid-menu drop.
    let second = run(&mut s, move || {
        let (bot, _) = join_with(ServerVersion::V1_21_11, port, "Second", true)
            .map_err(|e| format!("second join: {e}"))?
            .map_err(|r| format!("second refused: {r}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.hub.guests.is_empty() {
        s.tick(&[]);
        assert!(Instant::now() < deadline, "second guest did not join");
        thread::yield_now();
    }
    let conn = s.hub.guests[0].conn;
    s.hub.open_container(
        conn,
        "minecraft:generic_9x3",
        horizon_protocol::text::translatable("container.chest", &[]),
        key,
        horizon_client::lan::menu::Slots::Block(key),
        slots.clone(),
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let mut bot = second;
    let got = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok(p.items[..3]
                    .iter()
                    .map(|s| s.as_ref().map(|s| (s.item, s.count)))
                    .collect::<Vec<_>>());
            }
        }
    });
    let named: Vec<Option<(&str, i32)>> = got
        .iter()
        .map(|slot| {
            slot.map(|(item, count)| {
                (
                    s.hub.registry_name("minecraft:item", item).unwrap_or("?"),
                    count,
                )
            })
        })
        .collect();
    assert_eq!(
        named[0],
        Some(("minecraft:emerald", 7)),
        "the second guest reads the chest after the first dropped in it: {got:?}"
    );
    assert_eq!(named[1], None, "slot 1 is empty: {got:?}");
    assert_eq!(
        named[2],
        Some(("minecraft:gold_ingot", 3)),
        "slot 2 keeps its stack: {got:?}"
    );
}

/// A native 1.21.11 (774) guest clicking a slot past its open menu (the
/// "slot300" clamp) must not tear the host or the guest: `container_click`
/// keeps the guest, ignores the out-of-range slot, and drops nothing. The
/// older chest check only sends an in-range slot, so a missing clamp would
/// only show up as a moved stack, a dropped item or a kicked guest on the
/// real wire.
#[test]
fn a_1_21_11_guest_clicking_past_its_menu_keeps_the_host_serving() {
    use horizon_client::{
        containers::BlockEntity,
        items::ItemStack,
        lan::menu::{Rules, Slots},
    };
    struct NoRules;
    impl Rules for NoRules {
        fn items(&self) -> &horizon_client::items::Items {
            unreachable!("a refused click never asks for the item table")
        }
        fn max_stack(&self, _: &str) -> u32 {
            64
        }
        fn armor_index(&self, _: &str) -> Option<usize> {
            None
        }
    }
    let Some(resources) = resources() else {
        return;
    };
    let net = NetConfig {
        accept_older_clients: true,
        older_clients_play: true,
        ..NetConfig::loopback(0, "Test - World".into(), 8)
    };
    let mut s = server_with(&resources, net);
    let port = s.hub.lan.port;
    let mut bot = run(&mut s, move || {
        let (mut bot, _) = join_with(ServerVersion::V1_21_11, port, "Clamper", true)
            .map_err(|e| format!("join: {e}"))?
            .map_err(|r| format!("refused: {r}"))?;
        let mut chunks = 0;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline && chunks < 9 {
            let (id, payload) = bot.recv().map_err(|e| format!("packet: {e}"))?;
            if id == horizon_protocol::ids::play::clientbound::DISCONNECT {
                return Err("disconnected".into());
            }
            if let Ok(C::ChunkBatchFinished(_)) = C::decode(id, &payload) {
                bot.send(
                    S::ChunkBatchReceived(play::ChunkBatchReceived {
                        chunks_per_tick: 20.0,
                    })
                    .encode(),
                )?;
            } else if let Ok(C::LevelChunkWithLight(_)) = C::decode(id, &payload) {
                chunks += 1;
            }
        }
        assert!(chunks >= 9, "only {chunks} chunks");
        Ok(bot)
    });
    let conn = s.hub.guests[0].conn;
    let at = s.hub.guests[0].position;
    let key = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32 + 2,
    );
    s.world.set(key.0, key.1, key.2, BlockStateId(2)).unwrap();
    let mut items = vec![None; 27];
    items[0] = Some(ItemStack::new("minecraft:diamond", 5));
    items[5] = Some(ItemStack::new("minecraft:emerald", 2));
    s.world
        .block_entities
        .insert(key, BlockEntity::Chest(items.clone()));
    let before = items.clone();
    s.hub.open_container(
        conn,
        "minecraft:generic_9x3",
        horizon_protocol::text::translatable("container.chest", &[]),
        key,
        Slots::Block(key),
        items,
        None,
    );
    let window = s.hub.guests[0].menu.as_ref().unwrap().window;
    let (mut bot, state) = run(&mut s, move || {
        loop {
            let (id, payload) = bot.recv().map_err(|e| format!("content: {e}"))?;
            if let Ok(C::ContainerSetContent(p)) = C::decode(id, &payload)
                && p.container == window
            {
                return Ok((bot, p.state));
            }
        }
    });
    // A 27-slot chest has 63 clickable slots; 300 is far past the menu.
    let bot = run(&mut s, move || {
        bot.send(
            S::ContainerClick(play::ContainerClick {
                container: window,
                state,
                slot: 300,
                button: 0,
                input: 0,
                changed: Vec::new(),
                carried: None,
            })
            .encode(),
        )
        .map_err(|e| format!("click: {e}"))?;
        Ok(bot)
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let click = loop {
        if let Some(S::ContainerClick(p)) =
            s.packets.iter().find(|p| matches!(p, S::ContainerClick(_)))
        {
            break p.clone();
        }
        assert!(Instant::now() < deadline, "the host never saw the click");
        s.tick(&[]);
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!((click.container, click.slot), (window, 300));
    // The guard takes the click without dropping the guest or moving a stack,
    // the way `AbstractContainerMenu.clicked` refuses an invalid slot.
    let drops = s.hub.container_click(conn, &click, &mut s.world, &NoRules);
    assert!(drops.is_empty(), "a refused click drops nothing: {drops:?}");
    assert_eq!(
        s.world
            .block_entities
            .get(&key)
            .map(|b| b.slots().to_vec()),
        Some(before),
        "an out-of-range click must not move any slot"
    );
    assert!(
        s.hub.guests.iter().any(|g| g.conn == conn && g.left_reason.is_empty()),
        "the host dropped the guest over an out-of-range click"
    );
    drop(bot);
}


