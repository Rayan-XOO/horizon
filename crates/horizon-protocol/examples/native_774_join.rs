//! Join a 1.21.11 server through the native codec the window uses
//! (`Connection::native_774`: pinned packets in, 1.21.11 packets on the wire),
//! then drive what stage 3 and 5 ask for: chunks, the player's position,
//! keep-alive, walking, breaking, placing, the hotbar and chat. Stage 9 points
//! 4 and 5 add a real chest menu (open it, move a stack in) and the recipe
//! book (its packets arrive and a placement is asked for).
//!
//! `native_774_join.exe <host> <port> <name> <seconds>`
use std::time::{Duration, Instant};

use horizon_protocol::{
    Direction, State,
    buf::{Codec, Reader, Writer},
    connection::Connection,
    crypto::offline_uuid,
    ids,
    item::{self, Stack},
    packets::{
        Empty,
        configuration::{self as cfg, KeepAlive as KeepAlivePacket, Ping as PingPacket},
        handshake, login, play,
    },
};

fn brand() -> Vec<u8> {
    let mut w = Writer::new();
    w.string("horizon");
    w.data
}

fn send(c: &mut Connection, packet: play::Serverbound) {
    // The window's game thread encodes with its own (pinned) tables; this probe
    // reads on the thread it sends from, which may still carry the version the
    // last packet was read under.
    horizon_protocol::adapter::ids::reset();
    if let Err(e) = c.send(&packet.encode()) {
        eprintln!("send failed: {e}");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".into());
    let port = args.next().and_then(|p| p.parse().ok()).unwrap_or(25567u16);
    let name = args.next().unwrap_or_else(|| "NetProbe".into());
    let seconds = args.next().and_then(|p| p.parse().ok()).unwrap_or(25u64);
    match join(&host, port, &name, Duration::from_secs(seconds)) {
        Ok(()) => {}
        Err(err) => {
            eprintln!("join failed: {err}");
            std::process::exit(1);
        }
    }
}

fn join(host: &str, port: u16, name: &str, hold: Duration) -> horizon_protocol::Result<()> {
    let mut c = Connection::connect(host, port, Duration::from_secs(10))?;
    c.native_774();
    c.reader.set_read_timeout(Some(Duration::from_secs(15)))?;
    c.send(
        &handshake::Serverbound::Intention(handshake::Intention {
            // The native layer states 774 on the wire.
            protocol: horizon_protocol::PROTOCOL_VERSION,
            host: host.to_owned(),
            port,
            intent: handshake::LOGIN,
        })
        .encode(),
    )?;
    c.send(
        &login::Serverbound::Hello(login::ServerHello {
            name: name.to_owned(),
            uuid: offline_uuid(name),
        })
        .encode(),
    )?;
    let profile = loop {
        let (id, payload) = c.recv()?;
        match login::Clientbound::decode(id, &payload)? {
            login::Clientbound::Compression(p) => c.set_compression(p.threshold),
            login::Clientbound::LoginFinished(p) => break p.profile,
            login::Clientbound::Disconnect(d) => {
                return Err(horizon_protocol::Error::new(format!(
                    "disconnected during login: {}",
                    d.reason_json
                )));
            }
            login::Clientbound::Hello(_) => {
                return Err(horizon_protocol::Error::new(
                    "the server asks for an account (online mode)",
                ));
            }
            _ => {}
        }
    };
    if profile.name != name {
        return Err(horizon_protocol::Error::new(format!(
            "server named the player {}, expected {name}",
            profile.name
        )));
    }
    c.send(&login::Serverbound::LoginAcknowledged(Empty).encode())?;
    c.send(
        &cfg::Serverbound::CustomPayload(cfg::CustomPayload {
            channel: "minecraft:brand".into(),
            data: brand(),
        })
        .encode(),
    )?;
    c.send(&cfg::Serverbound::ClientInformation(cfg::ClientInformation::new(8)).encode())?;

    let mut registries = 0;
    loop {
        let (id, payload) = match c.recv() {
            Ok(packet) => packet,
            Err(err) if err.is_timed_out() => continue,
            Err(err) => return Err(err),
        };
        match cfg::Clientbound::decode(id, &payload) {
            Ok(cfg::Clientbound::SelectKnownPacks(_)) => c.send(
                &cfg::Serverbound::SelectKnownPacks(cfg::SelectKnownPacks { packs: Vec::new() })
                    .encode(),
            )?,
            Ok(cfg::Clientbound::Ping(p)) => c.send(&cfg::Serverbound::Pong(p).encode())?,
            Ok(cfg::Clientbound::KeepAlive(k)) => {
                c.send(&cfg::Serverbound::KeepAlive(k).encode())?
            }
            Ok(cfg::Clientbound::RegistryData(_)) => registries += 1,
            Ok(cfg::Clientbound::FinishConfiguration(_)) => {
                c.send(&cfg::Serverbound::FinishConfiguration(Empty).encode())?;
                break;
            }
            Ok(cfg::Clientbound::Disconnect(d)) => {
                return Err(horizon_protocol::Error::new(format!(
                    "disconnected during configuration: {:?}",
                    d.reason
                )));
            }
            Ok(_) => {}
            Err(err) => eprintln!("configuration packet {id}: {err}"),
        }
    }

    let end = Instant::now() + hold;
    let mut chunks = 0;
    let mut keep_alives = 0;
    let mut teleports = 0;
    let mut acks = 0;
    let mut block_updates = 0;
    let mut chats = 0;
    let mut logged_in = false;
    let mut loaded_sent = false;
    let mut position: Option<[f64; 3]> = None;
    let mut step = 0u8;
    let mut step_at = Instant::now();
    let mut decode_errors = 0;
    // The player's own menu, as the server last sent it: a click names this state.
    let mut menu_state = 0;
    // Stage 9 points 4 and 5: the chest menu the server opened (id != 0), its
    // state, and the recipe book traffic (entries, the placement answer).
    let mut chest_menu: Option<i32> = None;
    let mut chest_state = 0;
    let mut chest_slots: Vec<Option<Stack>> = Vec::new();
    let mut recipe_entries = 0u32;
    let mut recipe_placements = 0u32;
    let mut recipe_id: Option<i32> = None;
    // The stack the probe puts in hotbar slot 0: a filled map, whose 1.21.11
    // id differs from the pin's, with a component the pin numbers differently.
    let mut stack = Stack::new(1104, 64);
    stack
        .added
        .push((item::component::DYED_COLOR, item::Component::Int(-6265536)));
    while Instant::now() < end {
        if position.is_some() && step == 0 && chunks > 0 {
            step = 1;
            step_at = Instant::now();
        }
        if step > 0 && step < 22 && step_at.elapsed() >= Duration::from_millis(600) {
            if let Some(pos) = position {
                act(
                    &mut c,
                    step,
                    pos,
                    menu_state,
                    chest_menu,
                    chest_state,
                    recipe_id,
                    &stack,
                );
            }
            step += 1;
            step_at = Instant::now();
        }
        let (id, payload) = match c.recv() {
            Ok(packet) => packet,
            Err(err) if err.is_timed_out() => continue,
            Err(err) => {
                println!("read ended: {err}");
                break;
            }
        };
        let Some(packet) = ids::name(State::Play, Direction::Clientbound, id) else {
            decode_errors += 1;
            continue;
        };
        let mut r = Reader::new(&payload);
        match packet {
            "keep_alive" => match KeepAlivePacket::read(&mut r) {
                Ok(k) => {
                    send(&mut c, play::Serverbound::KeepAlive(k));
                    keep_alives += 1;
                }
                Err(err) => {
                    decode_errors += 1;
                    eprintln!("keep_alive: {err}");
                }
            },
            "ping" => match PingPacket::read(&mut r) {
                Ok(p) => send(&mut c, play::Serverbound::Pong(p)),
                Err(err) => {
                    decode_errors += 1;
                    eprintln!("ping: {err}");
                }
            },
            "player_position" => match play::PlayerPosition::read(&mut r) {
                Ok(p) => {
                    position.get_or_insert(p.position);
                    teleports += 1;
                    send(
                        &mut c,
                        play::Serverbound::AcceptTeleportation(play::AcceptTeleportation {
                            id: p.teleport,
                            x: p.position[0],
                            y: p.position[1],
                            z: p.position[2],
                            yaw: p.yaw,
                            pitch: p.pitch,
                        }),
                    );
                }
                Err(err) => {
                    decode_errors += 1;
                    eprintln!("player_position: {err}");
                }
            },
            "login" => logged_in = true,
            "level_chunk_with_light" => {
                chunks += 1;
                if !loaded_sent {
                    loaded_sent = true;
                    send(&mut c, play::Serverbound::PlayerLoaded(Empty));
                }
            }
            "system_chat" => {
                chats += 1;
                if let Ok(p) = play::SystemChat::read(&mut Reader::new(&payload)) {
                    // Resolve the component to plain text so a command's
                    // `say horizon-...-ok` marker is readable in the log.
                    let text = horizon_protocol::text::plain(
                        &p.content,
                        &std::collections::HashMap::new(),
                    );
                    if let Some(marker) =
                        text.split_whitespace().find(|w| w.starts_with("horizon-"))
                    {
                        println!("marker: {marker}");
                    }
                }
            }
            "player_chat" | "disguised_chat" => chats += 1,
            "block_changed_ack" => acks += 1,
            "block_update" => block_updates += 1,
            "container_set_content" => {
                if let Ok(p) = play::ContainerSetContent::read(&mut Reader::new(&payload)) {
                    if p.container == 0 {
                        menu_state = p.state;
                    } else {
                        // A real container menu (a chest): its id names the slots
                        // a click quotes, its content is what the server holds.
                        chest_menu = Some(p.container);
                        chest_state = p.state;
                        let slots = p.items.len();
                        chest_slots = p.items;
                        println!("chest menu {} with {} slots", p.container, slots);
                    }
                }
            }
            "container_set_slot" => {
                if let Ok(p) = play::ContainerSetSlot::read(&mut Reader::new(&payload)) {
                    if p.container == 0 {
                        menu_state = p.state;
                    } else {
                        chest_menu = Some(p.container);
                        chest_state = p.state;
                    }
                }
            }
            "open_screen" => {
                if let Ok(p) = play::OpenScreen::read(&mut Reader::new(&payload))
                    && p.container != 0
                {
                    chest_menu = Some(p.container);
                }
            }
            "recipe_book_add" => {
                if let Ok(p) = horizon_protocol::packets::recipes::RecipeBookAdd::read(
                    &mut Reader::new(&payload),
                ) {
                    recipe_entries += p.entries.len() as u32;
                    if recipe_id.is_none()
                        && let Some(entry) = p.entries.first()
                    {
                        recipe_id = Some(entry.id);
                    }
                } else {
                    decode_errors += 1;
                }
            }
            "place_recipe" | "place_ghost_recipe" => recipe_placements += 1,
            "disconnect" => {
                println!("disconnected in play");
                break;
            }
            _ => {}
        }
    }
    println!(
        "player:{} logged_in:{} registries:{} chunks:{} keep_alives:{} teleports:{} chats:{} acks:{} block_updates:{} steps:{} chest_menu:{:?} chest_slots:{} recipe_entries:{} recipe_placements:{} decode_errors:{}",
        profile.name,
        logged_in,
        registries,
        chunks,
        keep_alives,
        teleports,
        chats,
        acks,
        block_updates,
        step.saturating_sub(1),
        chest_menu,
        chest_slots.len(),
        recipe_entries,
        recipe_placements,
        decode_errors
    );
    Ok(())
}

/// What the client does once it stands in a loaded world: creative mode, a
/// stone with a component, a chat command, a block placed and broken, a step,
/// an unsigned chat line and a container click carrying a hashed stack. Then,
/// for stage 9 points 4 and 5: a chest opened and a stack moved into it, and a
/// recipe book placement asked for.
fn act(
    c: &mut Connection,
    step: u8,
    at: [f64; 3],
    menu_state: i32,
    chest_menu: Option<i32>,
    chest_state: i32,
    recipe_id: Option<i32>,
    stack: &Stack,
) {
    let (x, y, z) = (
        at[0].floor() as i32,
        at[1].floor() as i32,
        at[2].floor() as i32,
    );
    let block = [x + 2, y - 1, z];
    match step {
        1 => send(
            c,
            play::Serverbound::ChatCommand(play::ChatCommand {
                command: "gamemode creative".into(),
            }),
        ),
        2 => send(
            c,
            play::Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot {
                slot: 36,
                item: Some(stack.clone()),
            }),
        ),
        3 => {
            send(
                c,
                play::Serverbound::ChatCommand(play::ChatCommand {
                    command: "execute if items entity @s hotbar.0 minecraft:filled_map run say horizon-item-ok".into(),
                }),
            );
            send(
                c,
                play::Serverbound::ChatCommand(play::ChatCommand {
                    command: "execute if data entity @s Inventory[{Slot:0b}].components.\"minecraft:dyed_color\" run say horizon-component-ok".into(),
                }),
            );
        }
        // A real pickup: the slot empties, the cursor takes the stack. Its
        // hashed form names the item and the component in 1.21.11's numbers.
        4 => send(
            c,
            play::Serverbound::ContainerClick(play::ContainerClick {
                container: 0,
                state: menu_state,
                slot: 36,
                button: 0,
                input: 0,
                changed: vec![(36, None)],
                carried: Some(item::Hashed::of(stack)),
            }),
        ),
        5 => send(
            c,
            play::Serverbound::ChatCommand(play::ChatCommand {
                command:
                    "execute unless data entity @s Inventory[{Slot:0b}] run say horizon-click-ok"
                        .into(),
            }),
        ),
        6 => send(
            c,
            play::Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot {
                slot: 36,
                item: Some(Stack::new(1, 64)),
            }),
        ),
        7 => send(
            c,
            play::Serverbound::SetCarriedItem(play::SetCarriedItem { slot: 0 }),
        ),
        8 => {
            // A guaranteed solid anchor below the target (the world's own ground
            // may be anywhere): the held stone is then placed on its top face.
            send(
                c,
                play::Serverbound::ChatCommand(play::ChatCommand {
                    command: format!(
                        "setblock {} {} {} minecraft:stone replace",
                        block[0], block[1], block[2]
                    ),
                }),
            );
            send(
                c,
                play::Serverbound::ChatCommand(play::ChatCommand {
                    command: format!(
                        "setblock {} {} {} minecraft:air replace",
                        block[0],
                        block[1] + 1,
                        block[2]
                    ),
                }),
            );
            send(
                c,
                play::Serverbound::UseItemOn(play::UseItemOn {
                    hand: 0,
                    pos: block,
                    face: 1,
                    cursor: [0.5, 1.0, 0.5],
                    inside: false,
                    world_border: false,
                    sequence: 1,
                }),
            );
        }
        9 => send(
            c,
            play::Serverbound::ChatCommand(play::ChatCommand {
                command: format!(
                    "execute if block {} {} {} minecraft:stone run say horizon-place-ok",
                    block[0],
                    block[1] + 1,
                    block[2]
                ),
            }),
        ),
        10 => {
            for (sequence, action) in [(2, 0), (3, 3)] {
                send(
                    c,
                    play::Serverbound::PlayerAction(play::PlayerAction {
                        action,
                        pos: [block[0], block[1] + 1, block[2]],
                        direction: 1,
                        sequence,
                    }),
                );
            }
        }
        11 => send(
            c,
            play::Serverbound::ChatCommand(play::ChatCommand {
                command: format!(
                    "execute if block {} {} {} minecraft:air run say horizon-break-ok",
                    block[0],
                    block[1] + 1,
                    block[2]
                ),
            }),
        ),
        12 => send(
            c,
            play::Serverbound::MovePlayerPos(play::MovePlayerPos {
                x: at[0] + 0.5,
                y: at[1],
                z: at[2] + 0.5,
                flags: 1,
            }),
        ),
        13 => send(
            c,
            play::Serverbound::Chat(play::Chat {
                message: "horizon native 774".into(),
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as i64),
                salt: 0,
                signature: None,
                last_seen: play::LastSeenUpdate {
                    offset: 0,
                    acknowledged: [0; 3],
                    checksum: 0,
                },
            }),
        ),
        // Stage 9 point 4: a real chest, placed and opened by a right-click.
        14 => {
            // The place sounds can't reach us, but a block the client sets is
            // read from the server's own view, so the chest is where we opened it.
            // An anchor under it keeps the click on a solid surface in any world.
            for cmd in [
                format!(
                    "setblock {} {} {} minecraft:stone replace",
                    block[0],
                    block[1] + 1,
                    block[2]
                ),
                format!(
                    "setblock {} {} {} minecraft:chest replace",
                    block[0],
                    block[1] + 2,
                    block[2]
                ),
            ] {
                send(
                    c,
                    play::Serverbound::ChatCommand(play::ChatCommand { command: cmd }),
                );
            }
        }
        // Open the chest: a right-click on the block itself.
        15 => send(
            c,
            play::Serverbound::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [block[0], block[1] + 2, block[2]],
                face: 1,
                cursor: [0.5, 1.0, 0.5],
                inside: false,
                world_border: false,
                sequence: 2,
            }),
        ),
        // Move the hotbar's stone (slot 36) into the chest with a quick-move,
        // quoting the chest menu the server just opened as its state.
        16 => {
            if let Some(container) = chest_menu {
                send(
                    c,
                    play::Serverbound::ContainerClick(play::ContainerClick {
                        container,
                        state: chest_state,
                        slot: 36,
                        button: 0,
                        input: 1,
                        changed: vec![(36, None)],
                        carried: None,
                    }),
                );
            }
        }
        // The chest really holds what the click moved; the slot the client
        // named was a chest slot (its id is above the player's own 0..45).
        17 => send(
            c,
            play::Serverbound::ChatCommand(play::ChatCommand {
                command: format!(
                    "execute if data block {} {} {} Items run say horizon-chest-ok",
                    block[0],
                    block[1] + 2,
                    block[2]
                ),
            }),
        ),
        // Stage 9 point 5: unlock every recipe, so the book's `recipe_book_add`
        // arrives and names display ids the client can later ask to place.
        18 => {
            // The chest menu from point 4 is still the active window: the
            // player's own menu (container 0) is what `place_recipe` targets, so
            // close the chest first, as a client does when it leaves the screen.
            if let Some(container) = chest_menu {
                send(
                    c,
                    play::Serverbound::ContainerClose(play::ContainerClose { container }),
                );
            }
            send(
                c,
                play::Serverbound::ChatCommand(play::ChatCommand {
                    command: "recipe give @s *".into(),
                }),
            );
        }
        // Ask the server to lay a recipe from the book into the inventory's 2x2
        // crafting grid; it answers with `place_recipe` (clientbound).
        19 => {
            if let Some(recipe) = recipe_id {
                send(
                    c,
                    play::Serverbound::PlaceRecipe(
                        horizon_protocol::packets::recipes::PlaceRecipe {
                            container: 0,
                            recipe,
                            use_max: false,
                        },
                    ),
                );
            }
        }
        _ => {}
    }
}
