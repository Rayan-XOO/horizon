//! The bridge's host: Bedrock players joining over NetherNet are put into a Java server's world
//! (offline mode), each through a Java session of its own, or into a flat test world without one.
//! [`start`] runs it on a thread of its own until [`Host::stop`]; the probe binary and the game's
//! "Open to Bedrock" both use it.

use std::collections::HashMap;
use horizon_protocol::packets::play;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::conn::{Conn, Step};
use crate::java::{FromJava, JavaSession};
use crate::nethernet::{NetEvent, NetherNetServer, ServerIdentity, Status};
use crate::proto::{self, PlayStatus};
use crate::world::{self, GameMode, Spawn};
use crate::items::{self, Place};
use crate::{Gate, GateEvent, palette};

/// What the host serves and where.
#[derive(Clone)]
pub struct HostConfig {
    /// UDP (RakNet) and TCP (NetherNet signaling) port.
    pub port: u16,
    /// NetherNet's media (WebRTC) port; `port + 1` when none. Equal to `port`: RakNet is not served.
    pub media_port: Option<u16>,
    /// The name Bedrock players see in their server list.
    pub name: String,
    /// The address announced to clients outside a NAT.
    pub public_ip: Option<std::net::IpAddr>,
    /// The Java world (host, port); none: a flat test world.
    pub java: Option<(String, u16)>,
    /// Where the host keeps its NetherNet identity (clients pin it).
    pub dir: PathBuf,
    /// Mojang's token keys, when the caller fetched them; without, offers are taken on their word.
    pub jwks: Option<crate::mojang::Jwks>,
    /// Fetches the token keys on the host's thread once its ports are open, when `jwks` is none.
    pub fetch_jwks: Option<fn() -> Option<crate::mojang::Jwks>>,
    /// Answer LAN discovery (UDP 7551): the world shows in Bedrock's LAN list.
    pub lan: bool,
    /// Told each Java name just before its session connects (an online-mode LAN world lets the
    /// name in from loopback: horizon_hooks::crossplay::admit).
    pub admit: Option<fn(&str)>,
}

/// A running host.
pub struct Host {
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<HostStatus>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// What a running host says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostStatus {
    /// Listening.
    pub listening: bool,
    /// Why it stopped or could not start.
    pub error: Option<String>,
    /// Bedrock players in the world.
    pub players: usize,
}

impl Host {
    pub fn status(&self) -> HostStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Stops the host: every Bedrock player is let go and the ports are closed.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts the host on a thread of its own.
pub fn start(cfg: HostConfig) -> Host {
    let stop = Arc::new(AtomicBool::new(false));
    let status = Arc::new(Mutex::new(HostStatus::default()));
    let (s, st) = (stop.clone(), status.clone());
    let thread = std::thread::Builder::new()
        .name("horizon-bedrock".into())
        .spawn(move || {
            if let Err(e) = run(&cfg, &s, &st) {
                log::warn!("Bedrock host: {e}");
                if let Ok(mut st) = st.lock() {
                    st.error = Some(e.to_string());
                }
            }
            if let Ok(mut st) = st.lock() {
                st.listening = false;
            }
        })
        .ok();
    // The ports open in a moment; wait for them, so the caller can say where to join.
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        let s = status.lock().map(|s| s.clone()).unwrap_or_default();
        if s.listening || s.error.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Host { stop, status, thread }
}

/// Runs the host until `stop`. An error: a port could not be opened.
pub fn run(cfg: &HostConfig, stop: &AtomicBool, status: &Mutex<HostStatus>) -> std::io::Result<()> {
    let port = cfg.port;
    let addr: SocketAddr = ([0, 0, 0, 0], port).into();
    let media_arg = cfg.media_port;
    let mut gate = (media_arg != Some(port)).then(|| Gate::bind(addr)).transpose()?;
    if let Some(g) = gate.as_mut() {
        g.set_listing(&cfg.name, "Horizon", 8);
    }
    log::info!("listening on UDP {port}; versions: {}", crate::proto::VERSIONS.iter().map(|v| v.name).collect::<Vec<_>>().join(", "));
    // Current clients join over NetherNet: HTTP signaling on TCP `port`, WebRTC on UDP `port + 1`.
    let status_line = Status { name: cfg.name.clone(), level: "Horizon".into(), players: 0, max_players: 8 };
    let media: u16 = media_arg.unwrap_or(port + 1);
    let mut nn = NetherNetServer::bind(addr, ([0, 0, 0, 0], media).into(), load_identity(&cfg.dir), status_line)?;
    nn.public_ip = cfg.public_ip;
    if cfg.lan {
        match nn.enable_lan() {
            Ok(()) => log::info!("LAN discovery on UDP {}", crate::lan::PORT),
            Err(e) => log::warn!("no LAN discovery (UDP {}: {e}); players add the world by address", crate::lan::PORT),
        }
    }
    log::info!("NetherNet: signaling on TCP {port}, media on UDP {media}, announced as {:?}", nn.public_ip);
    let backend = cfg.java.clone();
    log::info!("world: {}", backend.as_ref().map_or("flat test world".into(), |(h, p)| format!("Java server {h}:{p}")));
    crate::recipes::global(); // load them now, not during a join
    // Java clients may use the same address: the signaling port hands them to the Java server.
    nn.java_forward = backend.as_ref().and_then(|(h, p)| std::net::ToSocketAddrs::to_socket_addrs(&(h.as_str(), *p)).ok()?.next());
    if let Ok(mut st) = status.lock() {
        st.listening = true;
        st.error = None;
    }
    nn.jwks = cfg.jwks.clone().or_else(|| cfg.fetch_jwks.and_then(|fetch| fetch()));
    log::info!("Mojang token keys: {}", if nn.jwks.is_some() { "loaded, offers are verified" } else { "none, offers are NOT verified" });
    let mut conns: HashMap<u64, Conn> = HashMap::new();
    let mut players: HashMap<u64, Player> = HashMap::new();
    // The Java names of the Bedrock players, whose skins the others get (skins::set_bedrock).
    let mut bedrock_names: HashMap<u64, String> = HashMap::new();
    let mut closing: Vec<(u64, Instant)> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        if let Ok(mut st) = status.lock() {
            st.players = players.len();
        }
        let now = Instant::now();
        for ev in nn.poll(now) {
            match ev {
                NetEvent::Connected(id) => {
                    log::info!("nethernet peer {id}: data channel open");
                    let Some(offer) = nn.offer(id) else { continue };
                    let xuid = offer.verified.then(|| offer.xuid.clone()).flatten();
                    // A LAN offer may name no one; then the login stands on its own.
                    let conn = match offer.key {
                        Some(key) => Conn::nethernet(key, xuid),
                        None => Conn::nethernet_unbound(),
                    };
                    conns.insert(id, conn);
                }
                NetEvent::Message(id, msg) => {
                    let Some(c) = conns.get_mut(&id) else { continue };
                    let mut batch = Vec::with_capacity(msg.len() + 1);
                    batch.push(0xfe);
                    batch.extend(msg);
                    for step in c.receive(&batch) {
                        match step {
                            Step::Joined => {
                                let identity = c.identity.clone().unwrap();
                                let version = c.version.unwrap();
                                log::info!(
                                    "JOINED nethernet {id}: {} (xuid {}, {}) on {} [{}], game {:?}, device {:?}",
                                    identity.name,
                                    identity.xuid,
                                    if identity.verified { "verified by Xbox" } else { "NOT verified" },
                                    version.name,
                                    version.protocol,
                                    identity.client_data.get("GameVersion"),
                                    identity.client_data.get("DeviceOS"),
                                );
                                if let Some((host, port)) = &backend {
                                    let name = java_name(&identity.name);
                                    log::info!("nethernet {id}: joining {host}:{port} as {name}");
                                    if let Some(admit) = cfg.admit {
                                        admit(&name);
                                    }
                                    let skin = crate::skins::from_client_data(&identity.client_data);
                                    log::info!(
                                        "nethernet {id}: skin {}",
                                        skin.as_ref().map_or("none".into(), |s| format!("{}x{}{}", s.image.0, s.image.1, if s.persona { " persona" } else { "" }))
                                    );
                                    crate::skins::set_bedrock(&name, skin);
                                    bedrock_names.insert(id, name.clone());
                                    players.insert(id, Player::new(JavaSession::connect(host, *port, &name)));
                                    continue;
                                }
                                // A flat test world: StartGame and the items now, chunks once the
                                // client says how far it sees.
                                let spawn = Spawn {
                                    entity_id: id as i64,
                                    position: [0.5, -60.0 + 1.62, 0.5],
                                    yaw: 0.0,
                                    pitch: 0.0,
                                    mode: GameMode::Creative,
                                    world_name: "Horizon".into(),
                                    dimension: 0,
                                };
                                let mut first = world::before_start_game();
                                first.push(world::start_game(version, &spawn));
                                first.push(world::item_registry(palette::for_version(version)));
                                for p in first {
                                    c.send(&[p]);
                                }
                            }
                            Step::Packet(world::id::REQUEST_CHUNK_RADIUS, body) if players.contains_key(&id) => {
                                let asked = world::read_request_chunk_radius(&body).unwrap_or(4);
                                let p = players.get_mut(&id).unwrap();
                                p.radius = Some(asked.clamp(2, 8));
                                c.send(&[world::chunk_radius_updated(p.radius.unwrap())]);
                                p.publish(c);
                                for chunk in p.pending.drain(..) {
                                    c.send(&[chunk]);
                                }
                                c.send(&[proto::play_status(PlayStatus::PlayerSpawn)]);
                            }
                            Step::Packet(world::id::PLAYER_AUTH_INPUT, body) if players.contains_key(&id) => {
                                let version = c.version.unwrap();
                                match world::read_auth_input_full(version, &body) {
                                    Ok(a) => players.get_mut(&id).unwrap().input(id, c, a, now),
                                    Err(e) => log::info!("nethernet {id}: unreadable PlayerAuthInput: {e:?}"),
                                }
                            }
                            Step::Packet(world::INVENTORY_TRANSACTION, body)
                                if players.contains_key(&id) && world::read_entity_use(c.version.unwrap(), &body).is_some() =>
                            {
                                let (runtime, action, slot) = world::read_entity_use(c.version.unwrap(), &body).unwrap();
                                let p = &players[&id];
                                // Others' Bedrock runtime ids are their Java entity ids.
                                let target = runtime as i32;
                                let known = p.players.contains(&target) || p.entities.contains(&target);
                                log::info!("nethernet {id}: {} entity {target} (known {known})", if action == 1 { "attacks" } else { "uses" });
                                if (p.players.contains(&target) || p.entities.contains(&target)) && runtime != p.runtime_id {
                                    if (0..9).contains(&slot) {
                                        p.java.hold(slot as i16);
                                    }
                                    match action {
                                        1 => p.java.attack(target),
                                        0 => p.java.interact(target, [0.0; 3]),
                                        _ => {}
                                    }
                                }
                            }
                            Step::Packet(world::INVENTORY_TRANSACTION, body) if players.contains_key(&id) => {
                                let version = c.version.unwrap();
                                match world::read_transaction(version, &body) {
                                    Some((kind, actions)) if kind != 2 && kind != 3 => log::info!("nethernet {id}: transaction kind {kind}: {actions:?}"),
                                    Some(_) => {}
                                    None => log::info!("nethernet {id}: unreadable transaction ({} bytes)", body.len()),
                                }
                                if let Some((slot, all)) = world::read_drop(version, &body) {
                                    // Thrown from the hotbar: Java throws from the held slot.
                                    log::info!("nethernet {id}: drops from slot {slot} (all {all})");
                                    let java = &players[&id].java;
                                    if (0..9).contains(&slot) && slot as usize != java.held() {
                                        java.hold(slot as i16);
                                    }
                                    java.player_action(if all { 4 } else { 5 }, [0, 0, 0], 0);
                                }
                                if let Some(u) = world::read_item_use(version, &body) {
                                    if (0..9).contains(&u.hotbar_slot) {
                                        players[&id].java.hold(u.hotbar_slot as i16);
                                    }
                                    if u.action == 0 {
                                        players.get_mut(&id).unwrap().use_on(id, u.pos, u.face, u.click, now);
                                    }
                                    let java = &players[&id].java;
                                    match u.action {
                                        0 => {}
                                        1 => {
                                            log::info!("nethernet {id}: uses the item in slot {} (transaction)", u.hotbar_slot);
                                            if !players[&id].shield_in_hand() {
                                                java.use_item(0, players[&id].look.0, players[&id].look.1)
                                            }
                                        }
                                        2 => java.break_block(u.pos, u.face),
                                        _ => {}
                                    }
                                }
                            }
                            Step::Packet(world::id::ANIMATE, _) if players.contains_key(&id) => players[&id].java.swing(),
                            Step::Packet(world::RESPAWN, body) if players.contains_key(&id) => {
                                let state = world::read_respawn_state(&body);
                                log::info!("nethernet {id}: client respawn state {state:?}");
                                if state == Some(2) {
                                    players[&id].java.respawn();
                                }
                            }
                            Step::Packet(world::TEXT, body) if players.contains_key(&id) => {
                                if let Some(message) = world::read_chat(&body) {
                                    players[&id].java.chat(&message);
                                }
                            }
                            Step::Packet(world::COMMAND_REQUEST, body) if players.contains_key(&id) => {
                                if let Some(command) = world::read_command(&body) {
                                    let command = if command.starts_with('/') { command } else { format!("/{command}") };
                                    players[&id].java.chat(&command);
                                }
                            }
                            // A sign the client wrote on: Java's four lines for the side Java opened.
                            Step::Packet(world::BLOCK_ENTITY_DATA, body) if players.contains_key(&id) => match world::read_block_entity(&body) {
                                Ok((pos, tag)) if tag.get("id").and_then(|i| i.as_str()).is_some_and(|i| i.ends_with("Sign")) => {
                                    let p = &players[&id];
                                    let hanging = tag.get("id").and_then(|i| i.as_str()) == Some("HangingSign");
                                    let side = if p.sign_front { "FrontText" } else { "BackText" };
                                    let text = tag.get(side).and_then(|s| s.get("Text")).and_then(|t| t.as_str()).unwrap_or_default();
                                    p.java.sign_update(pos, world::sign_lines(text, hanging), p.sign_front);
                                }
                                Ok(_) => {}
                                Err(e) => log::info!("nethernet {id}: unreadable block entity data: {e}"),
                            },
                            Step::Packet(items::TOGGLE_CRAFTER_SLOT, body) if players.contains_key(&id) => {
                                let p = &players[&id];
                                if let (Ok((slot, disabled)), Some(w)) = (items::read_crafter_toggle(&body), p.inventory.window.as_ref().filter(|w| w.kind == items::kind::CRAFTER)) {
                                    p.java.crafter_slot(w.java_id, i32::from(slot), !disabled);
                                }
                            }
                            Step::Packet(items::LECTERN_UPDATE, body) if players.contains_key(&id) => {
                                let p = players.get_mut(&id).unwrap();
                                if let (Ok(page), Some(w)) = (items::read_lectern_update(&body), p.inventory.window.as_ref().filter(|w| w.kind == items::kind::LECTERN)) {
                                    let container = w.java_id;
                                    let current = w.data[0] / 2;
                                    let last = w.slots[0].map_or(0, |b| (items::book_page_count(b.extra) - 1).max(0) / 2);
                                    if page == current {
                                        // The same page: the client closed the book.
                                        p.java.close_inventory(container);
                                        p.inventory.window = None;
                                        p.close_lectern(c);
                                    } else {
                                        // Java turns one page a click (1 back, 2 on); Bedrock shows two.
                                        let to = page.clamp(current - 1, current + 1).clamp(0, last);
                                        let button = if to > current { 2 } else { 1 };
                                        for _ in 0..(to - current).abs() * 2 {
                                            p.java.button_click(container, button);
                                        }
                                    }
                                }
                            }
                            Step::Packet(items::BOOK_EDIT, body) if players.contains_key(&id) => match items::read_book_edit(&body) {
                                Ok(edit) => players.get_mut(&id).unwrap().edit_book(id, &edit),
                                Err(e) => log::info!("nethernet {id}: unreadable book edit: {e}"),
                            },
                            Step::Packet(items::INTERACT, body) if players.contains_key(&id) => {
                                if items::read_interact(&body) == Ok(3) {
                                    // Leave the vehicle: a sneak the Java server sees for a tick or two.
                                    players.get_mut(&id).unwrap().leave = 3;
                                }
                                if items::read_interact(&body) == Ok(4) {
                                    // Looking at an entity: name the touch button for it.
                                    let p = &players[&id];
                                    let target = items::read_interact_target(&body).unwrap_or(0) as i32;
                                    let text = match p.entity_kinds.get(&target).copied() {
                                        _ if p.vehicle.is_some() => "",
                                        _ if p.boats.contains(&target) => "action.interact.ride.boat",
                                        Some(k) if k.ends_with("boat") => "action.interact.ride.boat",
                                        Some(k) if k.ends_with("minecart") => "action.interact.ride.minecart",
                                        _ => "",
                                    };
                                    if p.mouseover != target {
                                        log::info!("nethernet {id}: looks at {target} ({:?}): {text:?}", p.entity_kinds.get(&target));
                                    }
                                    c.send(&[world::interact_text(p.runtime_id, text)]);
                                    players.get_mut(&id).unwrap().mouseover = target;
                                }
                                if items::read_interact(&body) == Ok(6) {
                                    let p = &players[&id];
                                    // On a horse, donkey, llama, camel or in a chest boat: the
                                    // vehicle's inventory, which Java opens (PlayerCommand
                                    // OPEN_INVENTORY), as Geyser does.
                                    let vehicle = p.vehicle.and_then(|v| p.entity_kinds.get(&v)).filter(|k| {
                                        ["horse", "donkey", "mule", "llama", "camel", "nautilus", "chest_boat"].iter().any(|m| k.contains(m))
                                    });
                                    if let Some(kind) = vehicle {
                                        log::info!("nethernet {id}: opens the inventory of its {kind}");
                                        p.java.command(p.entity_id, 5);
                                    } else {
                                        let f = p.feet;
                                        c.send(&[items::open_inventory([f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32])]);
                                    }
                                }
                            }
                            Step::Packet(items::CONTAINER_CLOSE, body) if players.contains_key(&id) => {
                                if let Ok(answer) = items::close_container(&body) {
                                    c.send(&[answer]);
                                }
                                let p = players.get_mut(&id).unwrap();
                                let closed = items::closed_window(&body).unwrap_or(0);
                                if let Some(trader) = p.trader.take() {
                                    c.send(&[world::remove_entity(trader)]);
                                }
                                p.close_lectern(c);
                                p.restore_fake(c, palette::for_version(c.version.unwrap()));
                                match p.inventory.window.take() {
                                    Some(w) if w.bedrock_id == closed => p.java.close_inventory(w.java_id),
                                    Some(w) => p.inventory.window = Some(w), // an older screen
                                    None => p.java.close_inventory(0),
                                }
                                p.inventory.cursor = None;
                                p.inventory.grid = [None; 4];
                                for packet in items::clear_ui(items::for_version(c.version.unwrap())) {
                                    c.send(&[packet]);
                                }
                            }
                            Step::Packet(items::MOB_EQUIPMENT, body) if players.contains_key(&id) => {
                                if let Ok(slot) = items::read_mob_equipment(&body)
                                    && slot < 9
                                {
                                    players[&id].java.hold(slot as i16);
                                }
                            }
                            Step::Packet(items::ITEM_STACK_REQUEST, body) if players.contains_key(&id) => {
                                let version = c.version.unwrap();
                                match items::read_requests(version, &body) {
                                    Ok(reqs) => players.get_mut(&id).unwrap().stack_requests(id, c, version, reqs),
                                    Err(e) => log::info!("nethernet {id}: unreadable ItemStackRequest: {e}"),
                                }
                            }
                            // The client's own sounds (hits, eating, ...): Bedrock plays them only
                            // once the server sends them back, as Geyser does.
                            Step::Packet(world::LEVEL_SOUND_EVENT, body) if players.contains_key(&id) => {
                                c.send(&[proto::packet(world::LEVEL_SOUND_EVENT, |w| {
                                    w.bytes(&body);
                                })]);
                            }
                            Step::Packet(world::PLAYER_ACTION, body) if players.contains_key(&id) => {
                                let p = &players[&id];
                                match world::read_player_action(&body) {
                                    // Leave the bed: Java's PlayerCommand STOP_SLEEPING.
                                    Some(6) => p.java.command(p.entity_id, 0),
                                    Some(action) => log::info!("nethernet {id}: player action {action}"),
                                    None => {}
                                }
                            }
                            Step::Packet(world::PACKET_VIOLATION_WARNING, body) => {
                                if let Some((packet, context)) = world::read_violation(&body) {
                                    log::info!("nethernet {id}: the client found packet {packet} malformed: {context}");
                                }
                            }
                            Step::Packet(world::id::REQUEST_CHUNK_RADIUS, body) => {
                                let version = c.version.unwrap();
                                let asked = world::read_request_chunk_radius(&body).unwrap_or(4);
                                let radius = asked.clamp(2, 6);
                                log::info!("nethernet {id} asks for {asked} chunks, gets {radius}");
                                let r = palette::for_version(version);
                                let mut out = vec![world::chunk_radius_updated(radius), world::chunk_publisher([0, -60, 0], radius as u32 * 16)];
                                for cx in -radius..=radius {
                                    for cz in -radius..=radius {
                                        out.push(world::level_chunk(version, cx, cz, &world::flat_sections(r), &[1]));
                                    }
                                }
                                out.push(proto::play_status(PlayStatus::PlayerSpawn));
                                for p in out {
                                    c.send(&[p]);
                                }
                            }
                            Step::Packet(world::id::SET_LOCAL_PLAYER_AS_INITIALIZED, _) => {
                                log::info!("SPAWNED nethernet {id}: the player is in the world");
                            }
                            Step::Packet(world::id::PLAYER_AUTH_INPUT, _) => {}
                            Step::Packet(pid, _) => log::info!("packet {pid} from nethernet {id}"),
                            Step::Close(reason) => {
                                log::info!("refused nethernet {id}: {reason}");
                                closing.push((id, now + Duration::from_secs(2)));
                            }
                        }
                    }
                    for b in c.outbox.drain(..) {
                        nn.send(id, &b);
                    }
                }
                NetEvent::Closed(id) => {
                    log::info!("nethernet peer {id} left");
                    conns.remove(&id);
                    players.remove(&id);
                    if let Some(name) = bedrock_names.remove(&id) {
                        crate::skins::set_bedrock(&name, None);
                    }
                }
            }
        }
        // What the Java server said, in Bedrock.
        for (&id, p) in players.iter_mut() {
            let Some(c) = conns.get_mut(&id) else { continue };
            let Some(version) = c.version else { continue };
            let r = palette::for_version(version);
            for ev in p.java.poll() {
                match ev {
                    FromJava::Ready { entity_id, game_type, dimension, position, yaw, pitch } => {
                        p.entity_id = entity_id;
                        p.creative = game_type == 1;
                        log::info!("nethernet {id}: in the Java world ({dimension}) at {position:?}, game type {game_type}");
                        p.runtime_id = entity_id as u64;
                        p.feet = position;
                        let spawn = Spawn {
                            entity_id: entity_id as i64,
                            position: [position[0] as f32, (position[1] + EYE_HEIGHT) as f32, position[2] as f32],
                            yaw,
                            pitch,
                            mode: match game_type {
                                0 => GameMode::Survival,
                                2 => GameMode::Adventure,
                                _ => GameMode::Creative,
                            },
                            world_name: "Horizon".into(),
                            dimension: world::bedrock_dimension(&dimension),
                        };
                        p.dimension = spawn.dimension;
                        let mut first = world::before_start_game();
                        first.push(world::start_game(version, &spawn));
                        first.push(world::item_registry(r));
                        let it = items::for_version(version);
                        first.push(it.creative_content());
                        // Trim patterns and materials before the recipes (as BDS and Geyser).
                        if let Some(trims) = crate::recipes::trim_packet() {
                            first.push(trims.to_vec());
                        }
                        first.push(crate::recipes::packet_for(version).to_vec());
                        first.extend(p.inventory.contents(it));
                        for packet in first {
                            c.send(&[packet]);
                        }
                        p.started = true;
                        p.spawned_at = Some(Instant::now());
                        // Who is on the server, before the client could be told.
                        for (uuid, name) in &p.listed {
                            c.send(&[listed_entry(version, *uuid, name, p.skins.get(uuid))]);
                        }
                        let groups: Vec<u128> = p.waypoints.keys().copied().collect();
                        for group in groups {
                            if let Some(packet) = p.waypoint(group, world::locator_action::ADD, 63) {
                                c.send(&[packet]);
                            }
                        }
                        // Gravity, collision, climbing: without them the client floats as if flying.
                        c.send(&[world::set_entity_flags_2(p.runtime_id, world::flag::BASE, 0, p.tick)]);
                        // Bedrock moves very fast (and widens the view) until it is told its speed.
                        c.send(&[world::update_attributes(p.runtime_id, &[("minecraft:movement", 0.0, 1024.0, p.speed, 0.1)], p.tick)]);
                        // Effects Java gave before the client could show them.
                        for (&effect, &(amplifier, duration, flags)) in &p.effects {
                            if let Some(b) = world::bedrock_effect(effect) {
                                c.send(&[world::mob_effect(p.runtime_id, world::effect_event::ADD, b, amplifier, flags & 2 != 0, duration, flags & 1 != 0, p.tick)]);
                            }
                        }
                        if let Some((flags, fly, walk)) = p.abilities {
                            c.send(&[world::update_abilities(p.runtime_id as i64, flags, fly, walk, p.spectator)]);
                        }
                        if p.dead {
                            // Joined dead (left on the death screen): Bedrock starts alive, so
                            // the player comes back at once rather than walk around dead.
                            log::info!("nethernet {id}: joined dead, respawning");
                            p.java.respawn();
                        }
                    }
                    FromJava::Inventory { state, slots } => {
                        if let Some(state) = state {
                            p.window_state = state;
                        }
                        let it = items::for_version(version);
                        let mut changed = Vec::new();
                        for (slot, item) in slots {
                            if let Some(place) = Place::from_java_slot(slot)
                                && p.inventory.set_java(place, item)
                            {
                                changed.push(place);
                            }
                        }
                        if p.started && !changed.is_empty() {
                            if changed.len() > 4 {
                                for packet in p.inventory.contents(it) {
                                    c.send(&[packet]);
                                }
                            } else {
                                for place in changed {
                                    c.send(&[p.inventory.slot_packet(it, place)]);
                                }
                            }
                        }
                    }
                    FromJava::OpenWindow { container, menu, title } => {
                        let it = items::for_version(version);
                        p.restore_fake(c, r);
                        match items::window_for_menu(menu) {
                            // A lectern: the book opens once Java has sent it (FromJava::Window).
                            Some((kind, layout)) if kind == items::kind::LECTERN && p.started && (1..=100).contains(&container) => {
                                p.inventory.window = Some(items::Window::new(container, kind, layout));
                                p.inventory.cursor = None;
                                p.lectern = Some((p.last_click, false));
                            }
                            // A villager: the screen opens with its offers (FromJava::Trades).
                            Some((kind, layout)) if kind == items::kind::TRADE && p.started && (1..=100).contains(&container) => {
                                p.inventory.window = Some(items::Window::new(container, kind, layout));
                                p.inventory.cursor = None;
                                p.trade_title = title;
                            }
                            Some((kind, layout)) if p.started && (1..=100).contains(&container) => {
                                let slots = layout.len();
                                p.inventory.window = Some(items::Window::new(container, kind, layout));
                                p.inventory.cursor = None;
                                if let Some(pos) = p.screen_place(c, r, kind, slots) {
                                    // On a fake block: the screen opens once the client has it.
                                    p.last_click = pos;
                                    p.pending_open = Some((Instant::now(), container as u8, kind, pos));
                                    log::info!("nethernet {id}: Java menu {menu} opens as Bedrock container {kind} on a fake block at {pos:?}");
                                } else {
                                    c.send(&[items::open_container(container as u8, kind, p.last_click)]);
                                    for packet in p.inventory.window_packets(it) {
                                        c.send(&[packet]);
                                    }
                                    log::info!("nethernet {id}: opened Java menu {menu} as Bedrock container {kind} at {:?}", p.last_click);
                                }
                            }
                            _ => {
                                // A menu Bedrock has no screen for: close it on Java too, so the
                                // player is not stuck in it.
                                p.java.close_inventory(container);
                                c.send(&[world::text("Этот интерфейс пока не поддерживается для Bedrock", true)]);
                                log::info!("nethernet {id}: Java menu {menu} is not supported");
                            }
                        }
                    }
                    FromJava::Window { container, state, slots } => {
                        let it = items::for_version(version);
                        if let Some(w) = p.inventory.window.as_mut().filter(|w| w.java_id == container) {
                            w.state = state;
                        } else {
                            continue;
                        }
                        let mut changed = Vec::new();
                        for (slot, item) in slots {
                            if let Some(place) = p.inventory.from_java(container, slot)
                                && p.inventory.set_java(place, item)
                            {
                                changed.push(place);
                            }
                        }
                        if p.lectern.is_some() {
                            p.show_lectern(c, version);
                            continue;
                        }
                        if !changed.is_empty() {
                            if changed.len() > 4 {
                                for packet in p.inventory.window_packets(it) {
                                    c.send(&[packet]);
                                }
                                for packet in p.inventory.contents(it) {
                                    c.send(&[packet]);
                                }
                            } else {
                                for place in changed {
                                    c.send(&[p.inventory.slot_packet(it, place)]);
                                }
                            }
                        }
                    }
                    FromJava::WindowData { container, id: key, value } => {
                        let Some(w) = p.inventory.window.as_mut().filter(|w| w.java_id == container) else {
                            continue;
                        };
                        if let Some(slot) = w.data.get_mut(key as usize) {
                            *slot = i32::from(value);
                        }
                        if p.started {
                            for packet in w.progress(key, i32::from(value)) {
                                c.send(&[packet]);
                            }
                            // A crafter's disabled slots and crafting state.
                            if w.kind == items::kind::CRAFTER {
                                c.send(&[items::crafter_entity(p.last_click, &w.data)]);
                            }
                            // A lectern's page (Java's).
                            if w.kind == items::kind::LECTERN && key == 0 {
                                p.show_lectern(c, version);
                                continue;
                            }
                            // A beacon's powers (Java's data 1 and 2 are Bedrock's effect ids).
                            if w.kind == items::kind::BEACON && (1..=2).contains(&key) {
                                c.send(&[world::beacon_entity(p.last_click, w.data[1], w.data[2])]);
                            }
                        }
                        // Java sends the levels (7-9) last: then the options are whole.
                        if p.started && key == 9 {
                            let mut next = p.inventory.next_net_id();
                            let w = p.inventory.window.as_mut().expect("checked above");
                            if let Some(options) = w.enchant_options(&mut || {
                                next += 1;
                                next as u32
                            }) {
                                p.inventory.set_next_net_id(next);
                                c.send(&[options]);
                            }
                        }
                    }
                    FromJava::MountWindow { container, columns, entity_id, kind } => {
                        if !p.started || !(1..=100).contains(&container) {
                            p.java.close_inventory(container);
                            continue;
                        }
                        let (window, open) = items::mount_window(container, columns, i64::from(entity_id), kind);
                        p.inventory.window = Some(window);
                        p.inventory.cursor = None;
                        c.send(&[open]);
                        for packet in p.inventory.window_packets(items::for_version(version)) {
                            c.send(&[packet]);
                        }
                        log::info!("nethernet {id}: the inventory of entity {entity_id} (type {kind}, {columns} chest columns)");
                    }
                    FromJava::Trades { container, trades, level, show_progress } => {
                        let Some(w) = p.inventory.window.as_mut().filter(|w| w.java_id == container && w.kind == items::kind::TRADE) else {
                            continue;
                        };
                        w.trades = trades;
                        // The offers come again after each trade: the entity stays.
                        let trader = match p.trader {
                            Some(t) => t,
                            None => {
                                let t = (1 << 42) + i64::from(container);
                                c.send(&[world::add_trader(version, t as u64, feet32(p.feet))]);
                                p.trader = Some(t);
                                t
                            }
                        };
                        if !show_progress {
                            log::info!("nethernet {id}: a wandering trader's offers");
                        }
                        let w = p.inventory.window.as_ref().expect("checked above");
                        c.send(&[items::update_trade(items::for_version(version), palette::for_version(version), container as u8, trader, p.runtime_id as i64, &p.trade_title, &w.trades, level)]);
                        log::info!("nethernet {id}: {} trades at level {level}", w.trades.len());
                    }
                    FromJava::CloseWindow(container) => {
                        if let Some(trader) = p.trader.take() {
                            c.send(&[world::remove_entity(trader)]);
                        }
                        if p.inventory.window.as_ref().is_some_and(|w| w.java_id == container) {
                            p.close_lectern(c);
                            p.restore_fake(c, r);
                        }
                        if let Some(w) = p.inventory.window.take_if(|w| w.java_id == container) {
                            c.send(&[items::server_close(w.bedrock_id, w.kind)]);
                            p.inventory.cursor = None;
                            p.inventory.grid = [None; 4];
                            for packet in items::clear_ui(items::for_version(version)) {
                                c.send(&[packet]);
                            }
                        }
                    }
                    FromJava::Health { health, food, saturation } => {
                        let was_dead = p.dead;
                        p.dead = health <= 0.0;
                        if p.started {
                            if was_dead && !p.dead && !p.respawning {
                                // Saved by a totem: the client left its death screen.
                                c.send(&[world::respawn(eyes(p.feet))]);
                            }
                            let just_joined = p.spawned_at.is_none_or(|t| t.elapsed() < Duration::from_secs(10));
                            if !was_dead && p.dead {
                                log::info!("nethernet {id}: died{}", if just_joined { " on joining, respawning" } else { "" });
                            }
                            if !was_dead && p.dead && just_joined {
                                // Left dead, so the server kills the player again as it joins:
                                // Bedrock starts alive and would walk around dead for Java.
                                p.java.respawn();
                            } else if !was_dead && p.dead {
                                // The death screen's respawn button waits for the server.
                                c.send(&[world::respawn_state(eyes(p.feet), 0), world::respawn_state(eyes(p.feet), 1)]);
                            }
                            c.send(&[world::update_attributes(
                                p.runtime_id,
                                &[
                                    ("minecraft:health", 0.0, 20.0, health.max(0.0).ceil(), 20.0),
                                    ("minecraft:player.hunger", 0.0, 20.0, food as f32, 20.0),
                                    ("minecraft:player.saturation", 0.0, 20.0, saturation, 5.0),
                                ],
                                p.tick,
                            )]);
                        }
                    }
                    FromJava::Experience { level, progress } => {
                        if p.started {
                            c.send(&[world::update_attributes(
                                p.runtime_id,
                                &[("minecraft:player.level", 0.0, 24791.0, level as f32, 0.0), ("minecraft:player.experience", 0.0, 1.0, progress, 0.0)],
                                p.tick,
                            )]);
                        }
                    }
                    FromJava::Respawned { dimension, game_type } => {
                        log::info!("nethernet {id}: respawned in {dimension}, game type {game_type}");
                        p.respawning = true;
                        p.creative = game_type == 1;
                        let dim = world::bedrock_dimension(&dimension);
                        if p.started && dim != p.dimension {
                            p.dimension = dim;
                            p.blocks.clear();
                            p.fake.clear();
                            // The client forgets everything it had of the old dimension.
                            p.entities.clear();
                            p.players.clear();
                            p.gear.clear();
                            for packet in world::change_dimension(version, dim, p.runtime_id) {
                                c.send(&[packet]);
                            }
                        }
                    }
                    FromJava::Time(ticks) => {
                        if p.started {
                            c.send(&[world::set_time(ticks)]);
                        }
                    }
                    FromJava::Equipment { entity_id, slots } => {
                        let it = items::for_version(version);
                        let gear = p.gear.entry(entity_id).or_insert([None; 6]);
                        let mut armor = false;
                        let mut hands = Vec::new();
                        for (slot, item) in slots {
                            if (slot as usize) < 6 && gear[slot as usize] != item {
                                gear[slot as usize] = item;
                                if slot < 2 {
                                    hands.push(slot);
                                } else {
                                    armor = true;
                                }
                            }
                        }
                        let gear = *gear;
                        if p.started && (p.entities.contains(&entity_id) || p.players.contains(&entity_id)) {
                            let write = |w: &mut crate::io::Writer, item: Option<(i32, i32)>| {
                                let k = item.and_then(|(id, count)| Some((it.bedrock(id)?, count.clamp(1, 255) as u16, 0)));
                                it.write_stack(w, k);
                            };
                            for slot in hands {
                                let container = if slot == 0 { 0 } else { 119 };
                                c.send(&[world::mob_equipment(entity_id as u64, container, |w| write(w, gear[slot as usize]))]);
                            }
                            if armor {
                                // Java: 5 head, 4 chest, 3 legs, 2 feet.
                                c.send(&[world::mob_armor(entity_id as u64, |w, i| write(w, if i < 4 { gear[5 - i] } else { None }))]);
                            }
                        }
                    }
                    FromJava::Chat(line) => {
                        if p.started {
                            c.send(&[world::text(&line, false)]);
                        }
                    }
                    FromJava::Tip(line) => {
                        if p.started {
                            c.send(&[world::text(&line, true)]);
                        }
                    }
                    FromJava::Weather { rain, thunder } => {
                        // As Geyser keeps them: thunder only while it rains (the client would
                        // start rain for it), and a storm that starts or stops with the rain.
                        let was_raining = p.rain > 0.0;
                        let mut packets = Vec::new();
                        if let Some(rain) = rain {
                            p.rain = rain;
                            let raining = rain > 0.0;
                            packets.push(world::level_event(if raining { 3001 } else { 3003 }, [0.0; 3], (rain * 65535.0) as i32));
                            if raining != was_raining && p.thunder > 0.0 {
                                let data = if raining { (p.thunder * 65535.0) as i32 } else { 0 };
                                packets.push(world::level_event(if raining { 3002 } else { 3004 }, [0.0; 3], data));
                            }
                        }
                        if let Some(thunder) = thunder {
                            p.thunder = thunder;
                            if p.rain > 0.0 {
                                packets.push(world::level_event(if thunder > 0.0 { 3002 } else { 3004 }, [0.0; 3], (thunder * 65535.0) as i32));
                            }
                        }
                        if p.started {
                            for packet in packets {
                                c.send(&[packet]);
                            }
                        }
                    }
                    FromJava::GameMode(mode) => {
                        p.creative = mode == 1;
                        p.spectator = mode == 3;
                        if p.started {
                            // Bedrock: 0 survival, 1 creative, 2 adventure, 6 spectator.
                            c.send(&[world::set_game_type(if mode == 3 { 6 } else { mode as i32 })]);
                            if let Some((flags, fly, walk)) = p.abilities {
                                c.send(&[world::update_abilities(p.runtime_id as i64, flags, fly, walk, p.spectator)]);
                            }
                        }
                    }
                    FromJava::Flags { entity_id, shared, pose } => {
                        p.shared_flags.insert(entity_id, (shared, pose));
                        let known = p.players.contains(&entity_id) || p.entities.contains(&entity_id);
                        if p.started && known {
                            c.send(&[{ let (f, f2) = p.other_flags(entity_id); world::set_entity_flags_2(entity_id as u64, f, f2, 0) }]);
                        }
                    }
                    FromJava::Using { entity_id, using, .. } => {
                        if using {
                            p.using.insert(entity_id);
                        } else {
                            p.using.remove(&entity_id);
                        }
                        if p.started && p.players.contains(&entity_id) {
                            c.send(&[{ let (f, f2) = p.other_flags(entity_id); world::set_entity_flags_2(entity_id as u64, f, f2, 0) }]);
                        }
                    }
                    FromJava::Hurt(entity_id) => {
                        if p.started {
                            let runtime = if entity_id == p.entity_id { Some(p.runtime_id) } else { (p.players.contains(&entity_id) || p.entities.contains(&entity_id)).then_some(entity_id as u64) };
                            if let Some(runtime) = runtime {
                                c.send(&[world::entity_event(runtime, 2)]);
                            }
                        }
                    }
                    FromJava::Sound { sound, position, volume, pitch } => {
                        let near = (0..3).map(|i| (position[i] - p.feet[i]).powi(2)).sum::<f64>() < 64.0 * 64.0;
                        if p.started && near
                            && let Some(packet) = world::java_sound(version, sound, [position[0] as f32, position[1] as f32, position[2] as f32], volume, pitch)
                        {
                            c.send(&[packet]);
                        }
                    }
                    FromJava::Died(entity_id) => {
                        if p.started && (p.players.contains(&entity_id) || p.entities.contains(&entity_id)) {
                            c.send(&[world::entity_event(entity_id as u64, 3)]);
                        }
                    }
                    FromJava::BlockBroken { pos, state } => {
                        if p.started {
                            let at = [pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32 + 0.5];
                            let block = r.java_block(state) as i32;
                            p.cracks.remove(&pos);
                            c.send(&[world::level_event(world::level_event::PARTICLE_DESTROY_BLOCK, at, block), world::level_sound("break", at, block)]);
                        }
                    }
                    FromJava::Breaking { pos, progress } => {
                        if p.started {
                            use world::level_event::*;
                            let at = [pos[0] as f32, pos[1] as f32, pos[2] as f32];
                            let now = Instant::now();
                            if progress > 9 {
                                p.cracks.remove(&pos);
                                c.send(&[world::level_event(BLOCK_STOP_BREAK, at, 0)]);
                            } else {
                                // Bedrock wants a speed, Java gives stages: estimate from the last one.
                                let speed = match p.cracks.get(&pos) {
                                    Some(&(t, stage)) if progress > stage => {
                                        let per_stage = now.duration_since(t).as_secs_f32() * 20.0 / (progress - stage) as f32;
                                        Some(65535.0 / (10.0 * per_stage.max(1.0)))
                                    }
                                    _ => None,
                                };
                                match speed {
                                    Some(speed) => c.send(&[world::level_event(BLOCK_UPDATE_BREAK, at, speed as i32)]),
                                    None if !p.cracks.contains_key(&pos) => c.send(&[world::level_event(BLOCK_START_BREAK, at, 65535 / 6000)]),
                                    None => {}
                                }
                                p.cracks.insert(pos, (now, progress));
                            }
                        }
                    }
                    FromJava::Swing(entity_id) => {
                        if p.started {
                            c.send(&[world::swing(version, entity_id as u64)]);
                        }
                    }
                    FromJava::Motion(v) => {
                        if p.started {
                            c.send(&[world::set_entity_motion(p.runtime_id, [v[0] as f32, v[1] as f32, v[2] as f32], p.tick)]);
                        }
                    }
                    FromJava::HeldSlot(slot) => {
                        p.java.set_held(slot as i16);
                        if p.started && (0..9).contains(&slot) {
                            c.send(&[items::select_hotbar(slot as u8)]);
                        }
                    }
                    FromJava::Abilities { flags, fly_speed, walk_speed } => {
                        log::info!("nethernet {id}: abilities {flags:#x}, fly {fly_speed}, walk {walk_speed}");
                        p.abilities = Some((flags, fly_speed, walk_speed));
                        if p.started {
                            c.send(&[world::update_abilities(p.runtime_id as i64, flags, fly_speed, walk_speed, p.spectator)]);
                        }
                    }
                    FromJava::Chunk { x, z, blocks, biomes, signs } => {
                        p.blocks.put(world::dimension_layout(p.dimension).0, x, z, &blocks);
                        let chunk = world::level_chunk_in(version, p.dimension, x, z, &world::java_sections(r, &blocks), &biomes);
                        // Extended pistons' arms and double chests (block entities), after the
                        // chunk they stand in.
                        let mut arms = world::piston_arms(p.dimension, x, z, &blocks);
                        arms.extend(world::chest_pairs(p.dimension, x, z, &blocks));
                        arms.extend(world::lecterns(p.dimension, x, z, &blocks));
                        arms.extend(signs.iter().map(|(pos, text)| world::sign_entity(*pos, text)));
                        if p.radius.is_some() {
                            c.send(&[chunk]);
                            for arm in arms {
                                c.send(&[arm]);
                            }
                        } else {
                            p.pending.push(chunk);
                            p.pending.extend(arms);
                        }
                    }
                    FromJava::Center { x, z } => {
                        p.center = [x, z];
                        p.blocks.keep_near([x, z]);
                        if p.radius.is_some() {
                            p.publish(c);
                        }
                    }
                    FromJava::Teleport { position, yaw, pitch } => {
                        let off = (0..3).map(|i| (position[i] - p.feet[i]).powi(2)).sum::<f64>().sqrt();
                        log::info!("nethernet {id}: the Java server moved the player to {position:?} (the client was at {:?}, {off:.3} away)", p.feet);
                        p.feet = position;
                        // Moves the client sends before it takes the teleport are from where it
                        // was: Java would refuse them and teleport again, round and round.
                        p.teleport = Some((position, pitch, yaw, Instant::now()));
                        p.teleport_tries = 0;
                        if p.started && p.respawning {
                            // Fresh flags after death: nothing held over from before.
                            p.own_flags = (0, 0);
                            p.swimming = false;
                            p.crawling = false;
                            p.java_crawl = false;
                            p.blocking = None;
                            c.send(&[world::set_entity_flags_2(p.runtime_id, world::flag::BASE, 0, p.tick)]);
                        }
                        if p.started && std::mem::take(&mut p.respawning) {
                            // Back from death: the client waits for the server's Respawn first.
                            c.send(&[world::respawn(eyes(position))]);
                            // The client emptied its inventory when it died. With keepInventory
                            // Java keeps it and sends nothing new, so the bridge's copy goes again.
                            for packet in p.inventory.contents(items::for_version(version)) {
                                c.send(&[packet]);
                            }
                        }
                        if p.started {
                            let eyes = [position[0] as f32, (position[1] + EYE_HEIGHT) as f32, position[2] as f32];
                            c.send(&[world::move_player(p.runtime_id, eyes, pitch, yaw)]);
                        }
                    }
                    FromJava::PlayerAdded { entity_id, uuid, name, position, yaw, pitch, head_yaw } => {
                        p.player_ids.insert(uuid, entity_id);
                        if p.started {
                            log::info!("nethernet {id}: {name} in view");
                            c.send(&[world::player_list_add(version, uuid, entity_id as i64, &name, p.skins.get(&uuid))]);
                            c.send(&[world::add_player(version, uuid, &name, entity_id as u64, eyes(position), pitch, yaw, head_yaw)]);
                            p.players.insert(entity_id);
                        }
                    }
                    FromJava::PlayerMoved { entity_id, position, yaw, pitch, head_yaw, on_ground } => {
                        if p.started {
                            c.send(&[world::move_other_player(entity_id as u64, eyes(position), pitch, yaw, head_yaw, on_ground)]);
                        }
                    }
                    FromJava::EntityAdded { entity_id, kind, position, yaw, pitch, head_yaw } => {
                        if p.started
                            && let Some(identifier) = world::bedrock_entity(kind)
                            && identifier != "minecraft:item"
                        {
                            let boat = identifier.ends_with("boat");
                            let turn = if boat { 90.0 } else { 0.0 };
                            let lift = if boat { 0.375 } else { 0.0 };
                            let at = feet32(position);
                            c.send(&[world::add_entity(version, entity_id as u64, identifier, [at[0], at[1] + lift, at[2]], pitch, yaw + turn, head_yaw + turn)]);
                            if boat {
                                c.send(&[world::boat_data(entity_id as u64)]);
                                p.boats.insert(entity_id);
                            }
                            p.entity_kinds.insert(entity_id, identifier);
                            p.entities.insert(entity_id);
                            p.entity_pos.insert(entity_id, position);
                        }
                    }
                    FromJava::ItemEntity { entity_id, item, count, extra, position } => {
                        let it = items::for_version(version);
                        if p.started
                            && !p.entities.contains(&entity_id)
                            && let Some(k) = it.bedrock(item)
                        {
                            let count = count.clamp(1, 255) as u16;
                            c.send(&[world::add_item_entity(entity_id as u64, feet32(position), |w| it.write_java(w, k, count, 0, extra))]);
                            p.entities.insert(entity_id);
                        }
                    }
                    FromJava::EntityMoved { entity_id, position, yaw, pitch, head_yaw, on_ground } => {
                        p.entity_pos.insert(entity_id, position);
                        // The boat the player drives is the client's own to move.
                        if p.entities.contains(&entity_id) && p.vehicle != Some(entity_id) {
                            let (turn, lift) = if p.boats.contains(&entity_id) { (90.0, 0.375) } else { (0.0, 0.0) };
                            let at = feet32(position);
                            c.send(&[world::move_entity(entity_id as u64, [at[0], at[1] + lift, at[2]], pitch, yaw + turn, head_yaw + turn, on_ground)]);
                        }
                    }
                    FromJava::Passengers { vehicle, passengers } => {
                        let old = p.links.remove(&vehicle).unwrap_or_default();
                        let me = p.entity_id;
                        if p.started && p.entities.contains(&vehicle) {
                            let mut packets = Vec::new();
                            for &e in &old {
                                let known = e == me || p.players.contains(&e) || p.entities.contains(&e);
                                if known && !passengers.contains(&e) {
                                    let runtime = if e == me { p.runtime_id } else { e as u64 };
                                    packets.push(world::set_entity_link(vehicle as i64, runtime as i64, 0));
                                    let named = if p.players.contains(&e) { world::flag::CAN_SHOW_NAME | world::flag::ALWAYS_SHOW_NAME } else { 0 };
                                    packets.push(world::rider_data(runtime, world::flag::BASE | named, None, false));
                                }
                            }
                            let boat = p.boats.contains(&vehicle);
                            let chest = boat && p.entity_kinds.get(&vehicle).is_some_and(|k| k.contains("chest"));
                            for (i, &e) in passengers.iter().enumerate() {
                                if e == me || p.players.contains(&e) || p.entities.contains(&e) {
                                    let runtime = if e == me { p.runtime_id } else { e as u64 };
                                    packets.push(world::set_entity_link(vehicle as i64, runtime as i64, if i == 0 { 1 } else { 2 }));
                                    let player = e == me || p.players.contains(&e);
                                    let named = if p.players.contains(&e) { world::flag::CAN_SHOW_NAME | world::flag::ALWAYS_SHOW_NAME } else { 0 };
                                    // Players sit at Geyser's boat seat; other riders on top of it.
                                    let seat = if boat && player { world::boat_seat(chest, i == 0, passengers.len()) } else { [0.0, 0.0, 0.0] };
                                    packets.push(world::rider_data(runtime, world::flag::BASE | world::flag::RIDING | named, Some(seat), boat));
                                }
                            }
                            for packet in packets {
                                c.send(&[packet]);
                            }
                        }
                        if passengers.contains(&me) {
                            log::info!("nethernet {id}: riding {vehicle}");
                            p.vehicle = Some(vehicle);
                            p.vehicle_offset = None;
                        } else if p.vehicle == Some(vehicle) {
                            log::info!("nethernet {id}: off {vehicle}");
                            p.vehicle = None;
                        }
                        if !passengers.is_empty() {
                            p.links.insert(vehicle, passengers);
                        }
                    }
                    FromJava::EntityRemoved { entity_id } => {
                        p.links.remove(&entity_id);
                        p.boats.remove(&entity_id);
                        p.entity_kinds.remove(&entity_id);
                        p.entity_pos.remove(&entity_id);
                        if p.vehicle == Some(entity_id) {
                            p.vehicle = None;
                        }
                        p.gear.remove(&entity_id);
                        if p.entities.remove(&entity_id) {
                            c.send(&[world::remove_entity(entity_id as i64)]);
                        }
                    }
                    FromJava::PlayerRemoved { entity_id, uuid } => {
                        p.player_ids.remove(&uuid);
                        // Its waypoint stops following the entity (Geyser re-tracks it).
                        if p.started && p.waypoints.contains_key(&uuid) {
                            for (action, flags) in [(world::locator_action::REMOVE, 0), (world::locator_action::ADD, 63)] {
                                if let Some(packet) = p.waypoint(uuid, action, flags) {
                                    c.send(&[packet]);
                                }
                            }
                        }
                        p.players.remove(&entity_id);
                        p.gear.remove(&entity_id);
                        if p.started {
                            c.send(&[world::remove_entity(entity_id as i64)]);
                            // Out of view is not off the server: the list keeps them (Geyser).
                            if !p.listed.contains_key(&uuid) {
                                c.send(&[world::player_list_remove(uuid)]);
                            }
                        }
                    }
                    FromJava::Waypoint { op, id: group, color, target } => {
                        use horizon_protocol::packets::play::waypoint_operation as wop;
                        let known = p.waypoints.contains_key(&group);
                        if op == wop::UNTRACK || (op == wop::TRACK && known) || matches!(target, play::WaypointTarget::Empty) {
                            if known && p.started
                                && let Some(packet) = p.waypoint(group, world::locator_action::REMOVE, 0)
                            {
                                c.send(&[packet]);
                            }
                            p.waypoints.remove(&group);
                        }
                        if op != wop::UNTRACK && !matches!(target, play::WaypointTarget::Empty) {
                            let fresh = !p.waypoints.contains_key(&group);
                            let kept = p.waypoints.get(&group).map(|w| w.1);
                            let color = color.map(|c| c as u32 & 0xff_ffff).or(kept.map(|c| c & 0xff_ffff)).unwrap_or_else(|| java_uuid_hash(group) & 0xff_ffff);
                            let sent = p.waypoints.get(&group).and_then(|w| w.2);
                            p.waypoints.insert(group, (target, 0xff00_0000 | color, sent));
                            if p.started {
                                let (action, flags) = if fresh { (world::locator_action::ADD, 63) } else { (world::locator_action::UPDATE, 1 | 4 | 8) };
                                if let Some(packet) = p.waypoint(group, action, flags) {
                                    c.send(&[packet]);
                                }
                            }
                        }
                    }
                    FromJava::Listed { uuid, name } => {
                        if p.listed.insert(uuid, name.clone()).is_none() && p.started {
                            c.send(&[listed_entry(version, uuid, &name, p.skins.get(&uuid))]);
                        }
                    }
                    FromJava::Skin { uuid, skin } => {
                        if p.started && p.listed.contains_key(&uuid) {
                            c.send(&[world::player_skin(version, uuid, &skin)]);
                        }
                        p.skins.insert(uuid, skin);
                    }
                    FromJava::Unlisted(uuid) => {
                        if p.listed.remove(&uuid).is_some() && p.started {
                            c.send(&[world::player_list_remove(uuid)]);
                        }
                    }
                    FromJava::Title { kind, text } => {
                        if p.started {
                            c.send(&[world::set_title(kind, &text, p.title_times)]);
                        }
                    }
                    FromJava::TitleTimes(times) => {
                        p.title_times = times;
                        if p.started {
                            c.send(&[world::set_title(5, "", times)]);
                        }
                    }
                    FromJava::Boss { id: boss, change } => {
                        if !p.started {
                            continue;
                        }
                        let feet = [p.feet[0] as f32, p.feet[1] as f32, p.feet[2] as f32];
                        let next = (1u64 << 43) + p.bosses.len() as u64;
                        // Java's colours in Bedrock's order (white is 7 there; overlay 1, Geyser's).
                        let colour = |c: i32| if c == 6 { 7 } else { c.clamp(0, 5) as u8 };
                        let entity = *p.bosses.entry(boss).or_insert(next);
                        match change {
                            crate::java::BossChange::Add { name, progress, color, .. } => {
                                c.send(&[world::add_boss_holder(version, entity, feet)]);
                                c.send(&[world::boss_event(version, entity as i64, 0, &name, progress, colour(color), 1)]);
                            }
                            crate::java::BossChange::Remove => {
                                c.send(&[world::boss_event(version, entity as i64, 2, "", 0.0, 0, 0)]);
                                c.send(&[world::remove_entity(entity as i64)]);
                                p.bosses.remove(&boss);
                            }
                            crate::java::BossChange::Progress(progress) => c.send(&[world::boss_event(version, entity as i64, 4, "", progress, 0, 0)]),
                            crate::java::BossChange::Name(name) => c.send(&[world::boss_event(version, entity as i64, 5, &name, 0.0, 0, 0)]),
                            crate::java::BossChange::Style { color, .. } => c.send(&[world::boss_event(version, entity as i64, 7, "", 0.0, colour(color), 1)]),
                        }
                    }
                    FromJava::BlockEvent { pos, kind, param } => {
                        // Which block it is, from the bridge's copy of the world (as Geyser asks
                        // its world).
                        let state = p.blocks.get(pos).unwrap_or(0);
                        let name = palette::java_block_name(state).unwrap_or("");
                        if !p.started {
                            continue;
                        }
                        if kind == 1 && (name.contains("chest") || name.contains("shulker_box")) {
                            c.send(&[world::block_event(pos, 1, i32::from(param > 0))]);
                        } else if let Some(note) = palette::java_note(state) {
                            c.send(&[world::block_event(pos, 0, note)]);
                        } else if name == "minecraft:bell" && kind == 1 {
                            c.send(&[world::bell_ringing(pos, param)]);
                        }
                    }
                    FromJava::Painting { entity_id, variant, facing, position } => {
                        if p.started
                            && let Some(packet) = world::add_painting(entity_id as u64, &variant, facing, position)
                        {
                            if p.entities.contains(&entity_id) {
                                c.send(&[world::remove_entity(entity_id as i64)]);
                            }
                            c.send(&[packet]);
                            p.entities.insert(entity_id);
                        }
                    }
                    FromJava::Particles { kind, pos, dist, count } => {
                        let near = (0..3).map(|i| (pos[i] - p.feet[i]).powi(2)).sum::<f64>() < 64.0 * 64.0;
                        if p.started && near
                            && let Some(identifier) = world::java_particle(kind)
                        {
                            for packet in world::java_particles(p.dimension, identifier, pos, dist, count, &mut p.seed) {
                                c.send(&[packet]);
                            }
                        }
                    }
                    FromJava::Explosion { center, big, knockback, sound } => {
                        if !p.started {
                            continue;
                        }
                        let at = [center[0] as f32, center[1] as f32, center[2] as f32];
                        let particle = if big { "minecraft:huge_explosion_emitter" } else { "minecraft:large_explosion" };
                        c.send(&[world::spawn_particle(p.dimension, at, particle)]);
                        if let Some(packet) = world::java_sound(version, sound, at, 4.0, 0.7) {
                            c.send(&[packet]);
                        }
                        // The push the blast gives the player (Geyser adds it to the motion).
                        if let Some(v) = knockback {
                            c.send(&[world::set_entity_motion(p.runtime_id, [v[0] as f32, v[1] as f32, v[2] as f32], p.tick)]);
                        }
                    }
                    FromJava::Sign { pos, text } => {
                        if p.started {
                            c.send(&[world::sign_entity(pos, &text)]);
                        }
                    }
                    FromJava::SignEditor { pos, front } => {
                        p.sign_front = front;
                        if p.started {
                            c.send(&[world::open_sign(pos, front)]);
                        }
                    }
                    FromJava::Block { pos, state } => {
                        p.unconfirmed.retain(|(q, _)| *q != pos);
                        p.blocks.set(pos, state);
                        // A fake container block stays while its screen is open.
                        if p.started && !p.fake.contains(&pos) {
                            for packet in world::java_block_update(r, pos, state) {
                                c.send(&[packet]);
                            }
                            // Bedrock draws a piston's arm from its block entity.
                            if let Some((extended, sticky)) = palette::java_piston(state) {
                                c.send(&[world::piston_arm(pos, extended, sticky)]);
                            }
                            // A chest that joined or left a pair.
                            if let Some((facing, kind)) = palette::java_chest(state) {
                                c.send(&[world::chest_entity(pos, facing, kind)]);
                            }
                            // A lectern's book (not the one being read: a page turn powers it).
                            if let Some(book) = palette::java_lectern(state)
                                && p.lectern.is_none_or(|(at, _)| at != pos)
                            {
                                c.send(&[world::lectern_entity(pos, book.then(world::closed_book), 0, 0)]);
                            }
                            p.click_sounds(c, r, pos, state);
                        }
                    }
                    FromJava::OwnPose(pose) => {
                        // Java's SWIMMING out of water is crawling (a gap one block high): the
                        // flags follow with the next input, as Geyser takes the pose.
                        p.java_crawl = pose == 3 && !p.swimming;
                    }
                    FromJava::Effect { effect, amplifier, duration, flags } => {
                        // Java's endless effects (-1) as Bedrock's longest.
                        let duration = if duration < 0 { i32::MAX } else { duration };
                        p.effects.insert(effect, (amplifier, duration, flags));
                        if p.started
                            && let Some(b) = world::bedrock_effect(effect)
                        {
                            c.send(&[world::mob_effect(p.runtime_id, world::effect_event::ADD, b, amplifier, flags & 2 != 0, duration, flags & 1 != 0, p.tick)]);
                        }
                    }
                    FromJava::EffectGone(effect) => {
                        p.effects.remove(&effect);
                        if p.started
                            && let Some(b) = world::bedrock_effect(effect)
                        {
                            c.send(&[world::mob_effect(p.runtime_id, world::effect_event::REMOVE, b, 0, false, 0, false, p.tick)]);
                        }
                    }
                    FromJava::Speed(speed) => {
                        if speed != p.speed {
                            p.speed = speed;
                            if p.started {
                                c.send(&[world::update_attributes(p.runtime_id, &[("minecraft:movement", 0.0, 1024.0, speed, 0.1)], p.tick)]);
                            }
                        }
                    }
                    FromJava::Record { pos, song } => {
                        // A song still on there stops first (a disc swapped).
                        if let Some(handle) = p.records.remove(&pos)
                            && p.started
                        {
                            c.send(&[world::stop_record(version, pos, handle)]);
                        }
                        if let Some(song) = song
                            && p.started
                        {
                            p.next_sound += 1;
                            let handle = p.next_sound;
                            let song = song.trim_start_matches("minecraft:");
                            log::info!("nethernet {id}: the jukebox at {pos:?} plays {song}");
                            for packet in world::start_record(version, &format!("record.{song}"), pos, handle) {
                                c.send(&[packet]);
                            }
                            p.records.insert(pos, handle);
                        }
                    }
                    FromJava::Closed(reason) => {
                        log::info!("nethernet {id}: Java side closed: {reason}");
                        c.kick(&format!("Horizon: {reason}"));
                        closing.push((id, now + Duration::from_secs(2)));
                    }
                }
            }
            for b in c.outbox.drain(..) {
                nn.send(id, &b);
            }
        }
        closing.retain(|&(id, at)| {
            if now < at {
                return true;
            }
            nn.close(id);
            conns.remove(&id);
            false
        });
        let Some(gate) = gate.as_mut() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        for ev in gate.poll(Instant::now()) {
            match ev {
                GateEvent::Joined { addr, version, identity } => {
                    log::info!(
                        "JOINED {addr}: {} (xuid {}, {}) on {} [{}], language {:?}, device {:?}",
                        identity.name,
                        identity.xuid,
                        if identity.verified { "verified by Xbox" } else { "NOT verified" },
                        version.name,
                        version.protocol,
                        identity.language(),
                        identity.client_data.get("DeviceOS"),
                    );
                    // The world is served over NetherNet only: a RakNet join (an old client, or
                    // a LAN listing) is told how to come in.
                    let text = if identity.language().is_some_and(|l| l.starts_with("ru")) {
                        "Horizon: добавьте этот мир как сервер (Серверы → Добавить сервер) по адресу из чата хоста."
                    } else {
                        "Horizon: add this world as a server (Servers → Add Server) with the address shown in the host's chat."
                    };
                    gate.kick(addr, text);
                }
                GateEvent::Packet { addr, id, .. } => log::info!("packet {id} from {addr}"),
                GateEvent::Left { addr } => log::info!("left: {addr}"),
                GateEvent::Refused { addr, reason } => log::info!("refused {addr}: {reason}"),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // Dropping the Java sessions closes them; the Bedrock clients see the server go.
    players.clear();
    Ok(())
}

/// Bedrock reports the player's eyes; Java its feet.
const EYE_HEIGHT: f64 = 1.62;

/// The Java feet of a Bedrock player's eyes, as Geyser takes them (CollisionManager
/// .adjustBedrockPosition): each float read by its shortest decimal, not widened bit for bit.
/// 300.7f widened is 300.70001220703125, which puts the side of a player standing against a
/// wall 0.00001 inside it, and Java sends the player back for "moving wrongly". The height is
/// trimmed to five places (Geyser's DECIMAL_FORMAT): 66.62 - 1.62 lands a hair off the block.
/// java.util.UUID.hashCode: a waypoint's colour when Java gives none (as Geyser takes it).
fn java_uuid_hash(u: u128) -> u32 {
    let hilo = ((u >> 64) as u64) ^ (u as u64);
    (((hilo >> 32) as u32) ^ (hilo as u32)) & 0xffff_ffff
}

/// A player-list entry for someone on the server: an entity id no entity has (they may not be
/// in view); AddPlayer's own entry, with the real one, replaces it when they come into view.
fn listed_entry(version: proto::Version, uuid: u128, name: &str, skin: Option<&crate::skins::Skin>) -> Vec<u8> {
    world::player_list_add(version, uuid, (1 << 40) + i64::from(uuid as u32), name, skin)
}

fn java_feet(eyes: [f32; 3]) -> [f64; 3] {
    let exact = |v: f32| -> f64 { format!("{v}").parse().unwrap_or(f64::from(v)) };
    let y = exact(eyes[1]) - EYE_HEIGHT;
    [exact(eyes[0]), (y * 100_000.0).round() / 100_000.0, exact(eyes[2])]
}

fn feet32(feet: [f64; 3]) -> [f32; 3] {
    [feet[0] as f32, feet[1] as f32, feet[2] as f32]
}

/// A player's Bedrock position from Java's feet position.
fn eyes(feet: [f64; 3]) -> [f32; 3] {
    [feet[0] as f32, (feet[1] + EYE_HEIGHT) as f32, feet[2] as f32]
}

/// A Bedrock player in a Java server's world.
/// Java 26.3's shield item.
const SHIELD: i32 = 1446;

struct Player {
    java: JavaSession,
    /// StartGame sent.
    started: bool,
    /// The chunk radius the client was given, once it asked.
    radius: Option<i32>,
    /// Chunks that came before the client could take them.
    pending: Vec<Vec<u8>>,
    center: [i32; 2],
    feet: [f64; 3],
    runtime_id: u64,
    /// Java's last abilities: flags, fly speed, walk speed.
    abilities: Option<(u8, f32, f32)>,
    /// The Java entity id (for PlayerCommand) and whether the player is in creative.
    entity_id: i32,
    creative: bool,
    spectator: bool,
    /// The block being broken, as Java was told.
    breaking: Option<[i32; 3]>,
    /// The block whose break was just sent (Geyser's lastMinedPosition): the same break comes
    /// again as BLOCK_PREDICT_DESTROY behind an item use, and must not start a dig on the air.
    mined: Option<[i32; 3]>,
    /// The players on the Java server's list (Tab), shown in the client's player list.
    listed: HashMap<u128, String>,
    /// An open merchant screen: its title, and the entity the trading screen hangs on.
    trade_title: String,
    trader: Option<i64>,
    /// Java players' skins, once fetched (by UUID).
    skins: HashMap<u128, crate::skins::Skin>,
    /// Locator-bar waypoints from Java (players far and near): what they point at, their colour,
    /// and where the client was last told.
    waypoints: HashMap<u128, (play::WaypointTarget, u32, Option<[f32; 3]>)>,
    /// Players in view by UUID: their entity, for waypoints that follow them.
    player_ids: HashMap<u128, i32>,
    /// Another block the client says it digs, and in how many packets running: the dig moves
    /// there only when the client keeps at it without the current one.
    switch_to: Option<([i32; 3], u8)>,
    /// Breaks sent to Java with no block change back yet: when sent (diagnostics).
    unconfirmed: Vec<([i32; 3], Instant)>,
    /// The keys last sent to Java (PlayerInput flags).
    keys: u8,
    /// The client's last tick (PlayerAuthInput): what data about the player itself is dated.
    tick: u64,
    /// The own flags last sent (FLAGS, FLAGS_2), and the swimming and crawling the client
    /// reports for itself.
    own_flags: (i64, i64),
    swimming: bool,
    crawling: bool,
    /// Java's own pose says crawling (SWIMMING out of water: a gap one block high).
    java_crawl: bool,
    /// Java's movement speed (its attribute with modifiers, but sprinting).
    speed: f32,
    /// The effects Java has on the player: amplifier, duration, flags.
    effects: HashMap<i32, (i32, i32, u8)>,
    /// Jukeboxes playing, by the sound handle their record was started under.
    records: HashMap<[i32; 3], i64>,
    next_sound: i64,
    /// Other entities' last Java flags and pose, and the players using an item.
    shared_flags: HashMap<i32, (u8, i32)>,
    using: std::collections::HashSet<i32>,
    /// The entity the client last said it looks at.
    mouseover: i32,
    /// Ground check state: the last tick's vertical movement, vertical collisions seen, ticks.
    last_dy: f32,
    collisions: u64,
    ticks: u64,
    /// Yaw and pitch from the last PlayerAuthInput.
    look: (f32, f32),
    /// The hand holding a shield up (sneaking with it).
    blocking: Option<i32>,
    /// When the client got into the world.
    spawned_at: Option<Instant>,
    /// The vehicle (Java id) the player rides, and the client's offset from it once known.
    vehicle: Option<i32>,
    vehicle_offset: Option<[f64; 3]>,
    /// Ticks left to hold sneak: Java gets off a vehicle on a sneak its tick sees.
    leave: u8,
    /// A book and quill's pages (and title, to sign it) for Java, and when the last went: at
    /// most one a second, as Geyser sends them (Spigot kicks for more).
    book: Option<(i32, Vec<String>, Option<String>)>,
    book_sent: Option<Instant>,
    /// The lectern being read: where, and whether its book is open on the client.
    lectern: Option<([i32; 3], bool)>,
    /// The loaded chunks' Java blocks: what a fake container's block stood in for.
    blocks: crate::blocks::Cache,
    /// The titles' fade in, stay and fade out (ticks), as Java last set them.
    title_times: [i32; 3],
    /// The rain's and the thunder's strength (0-1).
    rain: f32,
    thunder: f32,
    /// The particles' spread (a xorshift state).
    seed: u64,
    /// Java's boss bars and the entity each hangs on for the client.
    bosses: HashMap<u128, u64>,
    /// The side of the sign Java opened the editor on.
    sign_front: bool,
    /// Fake container blocks shown for the open screen, put back when it closes.
    fake: Vec<[i32; 3]>,
    /// A screen to open on a fake block once the client has it: when, window, kind, where.
    pending_open: Option<(Instant, u8, u8, [i32; 3])>,
    paddles: (bool, bool),
    /// Boats in view (Bedrock turns them a quarter), entities' last positions, riders by vehicle.
    boats: std::collections::HashSet<i32>,
    entity_pos: HashMap<i32, [f64; 3]>,
    links: HashMap<i32, Vec<i32>>,
    /// Bedrock identifiers of the entities in view.
    entity_kinds: HashMap<i32, &'static str>,
    /// A Java teleport the client has not taken yet: where, pitch, yaw, when it was sent.
    teleport: Option<([f64; 3], f32, f32, Instant)>,
    teleport_tries: u8,
    /// The client marks the tick it took a teleport on (HANDLE_TELEPORT).
    handles_teleports: bool,
    inventory: items::Inventory,
    /// The state id of Java's inventory menu, which clicks must name.
    window_state: i32,
    /// Blocks others are breaking: when the last stage came, and which.
    cracks: HashMap<[i32; 3], (Instant, u8)>,
    /// The block the player last used, where a container screen opens.
    last_click: [i32; 3],
    /// The last click on a block that went to Java: where, on which face, when.
    last_use: Option<([i32; 3], u8, Instant)>,
    /// A block the player used and where it may have placed one, until Java changes them (or
    /// a second goes by): their sounds are the client's on Java, so Java sends them no one.
    interaction: Option<([i32; 3], Instant)>,
    placing: Option<([i32; 3], Instant)>,
    /// Non-player entities the client was given.
    entities: std::collections::HashSet<i32>,
    /// Dead (health 0) and waiting to respawn; a Java Respawn came and its teleport has not.
    dead: bool,
    respawning: bool,
    /// The Bedrock dimension the client is in.
    dimension: i32,
    /// Players the client was given.
    players: std::collections::HashSet<i32>,
    /// What each entity in view holds and wears, by Java equipment slot.
    gear: HashMap<i32, [Option<(i32, i32)>; 6]>,
}

impl Player {
    /// A shield in the main hand: raised by sneaking only (as Geyser), so a tap on nothing does
    /// not raise it on Java with no release ever following.
    fn shield_in_hand(&self) -> bool {
        self.inventory.inv[self.java.held()].is_some_and(|s| s.java == SHIELD)
    }

    /// Where a container screen opens: None at the block clicked, when it holds such a screen;
    /// else on a fake block above the player's head (or below its feet) where nothing with a
    /// block entity stands, as Geyser does. None too when there is no room for one.
    fn screen_place(&mut self, c: &mut Conn, r: &palette::Registry, kind: u8, slots: usize) -> Option<[i32; 3]> {
        let clicked = self.interaction.is_some_and(|(q, t)| q == self.last_click && t.elapsed() < Duration::from_secs(3));
        let name = self.blocks.get(self.last_click).and_then(palette::java_block_name);
        if clicked && name.is_none_or(|n| items::screen_fits(kind, n)) {
            return None;
        }
        let block = items::screen_block(kind)?;
        let double = kind == items::kind::CONTAINER && slots > 27;
        let [x, y, z] = [self.feet[0].floor() as i32, (self.feet[1] + 1.62).floor() as i32, self.feet[2].floor() as i32];
        let free = |p: [i32; 3]| self.blocks.get(p).and_then(palette::java_block_name).is_some_and(|n| !palette::keeps_block_entity(n));
        let pos = [[x, y + 1, z], [x, y - 3, z]].into_iter().find(|&p| free(p) && (!double || free([p[0] + 1, p[1], p[2]])))?;
        let north = [("minecraft:cardinal_direction", crate::nbt::Tag::String("north".into()))];
        let id = r.block(block, &north).or_else(|| r.block(block, &[]))?;
        let other = [pos[0] + 1, pos[1], pos[2]];
        self.fake = if double { vec![pos, other] } else { vec![pos] };
        for &at in &self.fake {
            c.send(&[world::update_block(at, id), world::update_block_layer(at, r.air(), 1)]);
        }
        if double {
            c.send(&[world::chest_entity(pos, 0, 1), world::chest_entity(other, 0, 2)]);
        } else if kind == items::kind::CONTAINER {
            c.send(&[world::chest_entity(pos, 0, 0)]);
        }
        Some(pos)
    }

    /// The blocks under fake container blocks, back as Java has them.
    fn restore_fake(&mut self, c: &mut Conn, r: &palette::Registry) {
        self.pending_open = None;
        for pos in std::mem::take(&mut self.fake) {
            let state = self.blocks.get(pos).unwrap_or(0);
            for packet in world::java_block_update(r, pos, state) {
                c.send(&[packet]);
            }
        }
    }

    /// The lectern's book as Java has it, at Java's page: the client opens it the first time.
    fn show_lectern(&mut self, c: &mut Conn, version: proto::Version) {
        let Some((pos, open)) = self.lectern else { return };
        let Some(w) = self.inventory.window.as_ref().filter(|w| w.kind == items::kind::LECTERN) else { return };
        let Some(book) = w.slots[0] else { return };
        let item = (book.java, i32::from(book.count.max(1)), book.extra);
        let nbt = items::item_nbt(items::for_version(version), palette::for_version(version), item);
        let total = items::book_page_count(book.extra);
        let page = (w.data[0] / 2).clamp(0, (total - 1).max(0) / 2);
        c.send(&[world::lectern_entity(pos, Some(nbt), page, total)]);
        if !open {
            c.send(&[items::open_container(w.bedrock_id, items::kind::LECTERN, pos)]);
            self.lectern = Some((pos, true));
        }
    }

    /// The lectern's book closed: an empty lectern sent to the client closes its book (as Geyser
    /// does, Bedrock has no other way), then the lectern as it stands.
    fn close_lectern(&mut self, c: &mut Conn) {
        if let Some((pos, _)) = self.lectern.take() {
            c.send(&[world::lectern_entity(pos, None, 0, 0)]);
            c.send(&[world::lectern_entity(pos, Some(world::closed_book()), 0, 0)]);
        }
    }

    /// A change to the book and quill in hand: kept on the bridge's copy, so the next one builds
    /// on it, and sent on to Java (a signature at once).
    fn edit_book(&mut self, id: impl std::fmt::Display, edit: &items::BookEdit) {
        let slot = self.java.held();
        let Some(s) = self.inventory.inv[slot].filter(|s| s.java == items::WRITABLE_BOOK) else {
            log::info!("nethernet {id}: a book edit without a book and quill in hand");
            return;
        };
        let Some(pages) = items::edit_book(items::book_pages(s.extra), edit) else {
            log::info!("nethernet {id}: a book edit Java would refuse: {edit:?}");
            return;
        };
        let title = match edit {
            items::BookEdit::Sign { title } => Some(title.clone()),
            _ => None,
        };
        let sign = title.is_some();
        if !sign {
            self.inventory.inv[slot] = Some(items::Stack { extra: items::with_pages(s.extra, &pages), ..s });
        }
        self.book = Some((slot as i32, pages, title));
        if sign {
            self.send_book();
        }
    }

    fn send_book(&mut self) {
        if let Some((slot, pages, title)) = self.book.take() {
            self.java.edit_book(slot, pages, title);
            self.book_sent = Some(Instant::now());
        }
    }

    /// Bedrock flags for another entity: its Java flags and pose, riding, a name tag for players
    /// and a raised shield (an item in use while a shield is held).
    fn other_flags(&self, entity_id: i32) -> (i64, i64) {
        let (shared, pose) = self.shared_flags.get(&entity_id).copied().unwrap_or((0, 0));
        let mut flags = world::flag::BASE | world::java_flags(shared, pose);
        if self.links.values().any(|r| r.contains(&entity_id)) {
            flags |= world::flag::RIDING;
        }
        if self.players.contains(&entity_id) {
            flags |= world::flag::CAN_SHOW_NAME | world::flag::ALWAYS_SHOW_NAME;
        }
        let shield = self.gear.get(&entity_id).is_some_and(|g| g[..2].iter().any(|i| i.is_some_and(|(id, _)| id == SHIELD)));
        let blocking = if shield && self.using.contains(&entity_id) { world::flag::BLOCKING_2 } else { 0 };
        (flags, blocking)
    }

    fn new(java: JavaSession) -> Self {
        Self {
            java,
            started: false,
            radius: None,
            pending: Vec::new(),
            center: [0, 0],
            feet: [0.0; 3],
            runtime_id: 1,
            abilities: None,
            entity_id: 0,
            creative: false,
            spectator: false,
            breaking: None,
            keys: 0,
            tick: 0,
            own_flags: (0, 0),
            swimming: false,
            crawling: false,
            java_crawl: false,
            speed: 0.1,
            effects: HashMap::new(),
            records: HashMap::new(),
            next_sound: 0,
            shared_flags: Default::default(),
            using: Default::default(),
            mouseover: 0,
            last_dy: 0.0,
            collisions: 0,
            ticks: 0,
            look: (0.0, 0.0),
            blocking: None,
            spawned_at: None,
            vehicle: None,
            vehicle_offset: None,
            leave: 0,
            book: None,
            book_sent: None,
            lectern: None,
            blocks: Default::default(),
            fake: Vec::new(),
            sign_front: true,
            title_times: [10, 70, 20],
            bosses: HashMap::new(),
            seed: 0x9e37_79b9_7f4a_7c15,
            rain: 0.0,
            thunder: 0.0,
            pending_open: None,
            paddles: (false, false),
            boats: Default::default(),
            entity_pos: Default::default(),
            links: Default::default(),
            entity_kinds: Default::default(),
            teleport: None,
            teleport_tries: 0,
            handles_teleports: false,
            mined: None,
            listed: Default::default(),
            trade_title: String::new(),
            trader: None,
            skins: Default::default(),
            waypoints: Default::default(),
            player_ids: Default::default(),
            switch_to: None,
            unconfirmed: Vec::new(),
            inventory: items::Inventory::default(),
            window_state: 0,
            cracks: HashMap::new(),
            last_click: [0; 3],
            last_use: None,
            interaction: None,
            placing: None,
            entities: Default::default(),
            players: Default::default(),
            gear: HashMap::new(),
            dead: false,
            respawning: false,
            dimension: 0,
        }
    }

    /// The client's inventory moves. A creative player's are played on the bridge's copy and
    /// sent to Java as SetCreativeModeSlot; a survival player's are refused for now (the client
    /// puts the items back), until the bridge clicks Java's menu for them.
    fn stack_requests(&mut self, id: impl std::fmt::Display, c: &mut Conn, version: proto::Version, reqs: Vec<items::Request>) {
        let it = items::for_version(version);
        for req in reqs {
            // A tool's wear from a break: Java wears it itself and sends the slot; acknowledged.
            if !req.actions.is_empty() && req.actions.iter().all(|a| matches!(a, items::ReqAction::MineBlock { .. })) {
                c.send(&[items::stack_response(version, it, &self.inventory, req.id, Some(&items::Applied::default()))]);
                continue;
            }
            log::info!("nethernet {id}: inventory request {} ({}): {:?}", req.id, if self.creative { "creative" } else { "survival" }, req.actions);
            // An enchanting table's option: Java's button, then Java sends the enchanted item
            // and what is left of the lapis.
            if let Some(w) = self.inventory.window.as_ref().filter(|w| w.kind == items::kind::ENCHANTMENT)
                && let Some(button) = req.actions.iter().find_map(|a| match a {
                    items::ReqAction::CraftRecipe { net, .. } => w.enchant_button(*net),
                    _ => None,
                })
            {
                self.java.button_click(w.java_id, button);
                log::info!("nethernet {id}: enchanting option {button}");
                c.send(&[items::stack_response(version, it, &self.inventory, req.id, Some(&items::Applied::default()))]);
                continue;
            }
            // A beacon's powers: Java takes the payment itself. Ones Java would refuse (it
            // disconnects for them) are not sent.
            if let Some(w) = self.inventory.window.as_ref().filter(|w| w.kind == items::kind::BEACON)
                && let Some((primary, secondary)) = req.actions.iter().find_map(|a| match a {
                    items::ReqAction::Beacon { primary, secondary } => Some((*primary, *secondary)),
                    _ => None,
                })
            {
                let applied = w.beacon_powers(primary, secondary).map(|(p, s)| {
                    self.java.set_beacon(p, s);
                    log::info!("nethernet {id}: beacon powers {p:?} {s:?}");
                    let payment = items::Place::Win(0);
                    if let Some(st) = self.inventory.get(payment) {
                        self.inventory.set_java(payment, (st.count > 1).then_some((st.java, st.count as i32 - 1, st.extra)));
                    }
                    items::Applied { places: vec![payment], dropped: Vec::new() }
                });
                c.send(&[items::stack_response(version, it, &self.inventory, req.id, applied.as_ref())]);
                continue;
            }
            // A villager's offer is picked on Java first: Java moves the payment in.
            if let Some(w) = self.inventory.window.as_ref().filter(|w| w.kind == items::kind::TRADE)
                && let Some(net) = req.actions.iter().find_map(|a| match a {
                    items::ReqAction::CraftRecipe { net, .. } | items::ReqAction::CraftAuto { net, .. } => Some(*net),
                    _ => None,
                })
            {
                if net == 0 || net as usize > w.trades.len() {
                    c.send(&[items::stack_response(version, it, &self.inventory, req.id, None)]);
                    continue;
                }
                self.java.select_trade(net as i32 - 1);
            }
            // A stonecutter's recipe and a loom's pattern are Java buttons, pressed before the
            // result is taken. One Java has no button for is refused.
            if let Some(w) = self.inventory.window.as_ref().filter(|w| matches!(w.kind, items::kind::STONECUTTER | items::kind::LOOM)) {
                let button = req.actions.iter().find_map(|a| match a {
                    items::ReqAction::CraftRecipe { net, .. } if w.kind == items::kind::STONECUTTER => {
                        Some(w.slots.first().copied().flatten().and_then(|input| crate::recipes::stonecutter_button(crate::recipes::global(), *net, input.java)))
                    }
                    items::ReqAction::Loom { pattern } => Some(crate::recipes::loom_button(crate::recipes::loom_patterns(), pattern, w.slots.get(2).is_some_and(Option::is_some))),
                    _ => None,
                });
                match button {
                    Some(Some(b)) => {
                        log::info!("nethernet {id}: button {b} of window {}", w.java_id);
                        self.java.button_click(w.java_id, b);
                    }
                    Some(None) => {
                        log::info!("nethernet {id}: no Java button for {:?}", req.actions);
                        c.send(&[items::stack_response(version, it, &self.inventory, req.id, None)]);
                        continue;
                    }
                    None => {}
                }
            }
            // An anvil's name goes to Java before its result is taken.
            if self.inventory.window.as_ref().is_some_and(|w| w.kind == items::kind::ANVIL)
                && let Some(name) = req.actions.iter().find_map(|a| match a {
                    items::ReqAction::CraftOptional { filter, .. } => req.filters.get(*filter as usize),
                    _ => None,
                })
            {
                self.java.rename(name);
            }
            // In a container everyone clicks, as Java's creative client does too.
            let applied = if self.creative && self.inventory.window.is_none() && !req.crafts() {
                self.inventory.apply(&req, |net| it.creative.get((net as usize).checked_sub(1)?).and_then(|(k, _)| it.java_stack_of(k)))
            } else {
                let mut copy = self.inventory.clone();
                let recipes = crate::recipes::global();
                match copy.survival_crafting(&req, &|net| crate::recipes::get(recipes, net)) {
                    Some((applied, clicks)) => {
                        self.inventory = copy;
                        for click in &clicks {
                            let state = match &self.inventory.window {
                                Some(w) if w.java_id == click.container => w.state,
                                _ => self.window_state,
                            };
                            self.java.click(state, click);
                        }
                        // The clicks did it on Java: nothing more to set there.
                        log::info!("nethernet {id}: {} clicks for {:?}", clicks.len(), req.actions);
                        c.send(&[items::stack_response(version, it, &self.inventory, req.id, Some(&applied))]);
                        continue;
                    }
                    None => None,
                }
            };
            match &applied {
                Some(a) => {
                    for place in &a.places {
                        if let Some(slot) = place.java_slot() {
                            let s = self.inventory.get(*place);
                            self.java.set_creative_slot(slot, s.map(|s| (s.java, s.count as i32, s.extra)));
                        }
                    }
                    for d in &a.dropped {
                        self.java.set_creative_slot(-1, Some((d.java, d.count as i32, d.extra)));
                    }
                }
                None => log::info!("nethernet {id}: refused inventory request {:?}", req.actions),
            }
            c.send(&[items::stack_response(version, it, &self.inventory, req.id, applied.as_ref())]);
        }
    }

    /// One PlayerAuthInput: the move (unless a teleport is still on its way), held keys, and
    /// server-authoritative block breaking turned into Java's PlayerActions.
    /// Whether the client stands on something: it collided vertically while moving down (last
    /// tick's end velocity, as Geyser). A client that never reports collisions is taken as on
    /// the ground, as before: Java breaks blocks five times slower in the air.
    fn on_ground(&mut self, a: &world::AuthInput) -> bool {
        let collided = a.has(world::input::VERTICAL_COLLISION);
        if collided {
            self.collisions += 1;
        }
        if self.collisions == 0 {
            return true;
        }
        collided && (self.last_dy < 0.0 || a.delta[1] <= 0.0)
    }

    /// A click on a block (place, open, press) for Java, once: 26.x sends each click both in
    /// PlayerAuthInput and as an InventoryTransaction, and a held touch repeats it. Like Geyser,
    /// one goes through per 110 ms on the same block face; twice through, a trapdoor or a door
    /// opened and shut again at once.
    fn use_on(&mut self, id: impl std::fmt::Display, pos: [i32; 3], face: u8, click: [f32; 3], now: Instant) {
        if self.last_use.is_some_and(|(q, f, t)| q == pos && f == face && now.saturating_duration_since(t) < Duration::from_millis(110)) {
            log::info!("nethernet {id}: the same click on {pos:?} face {face} again: not sent");
            return;
        }
        self.last_use = Some((pos, face, now));
        self.last_click = pos;
        self.interaction = Some((pos, now));
        self.placing = Some((world::face_offset(pos, face), now));
        self.java.use_item_on(pos, face, click);
    }

    /// The sounds Java leaves to the clicking player's own client, played when the block
    /// changes as Geyser does: a door, trapdoor, gate, button or lever used, a block placed.
    fn click_sounds(&mut self, c: &mut Conn, r: &palette::Registry, pos: [i32; 3], state: u32) {
        let recent = |t: Instant| t.elapsed() < Duration::from_secs(1);
        let at = [pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32 + 0.5];
        let block = r.java_block(state);
        if self.interaction.is_some_and(|(q, t)| q == pos && recent(t)) {
            self.interaction = None;
            match palette::java_special(state) {
                Some(palette::Special::Click(sound)) => c.send(&[world::level_sound(sound, at, block as i32)]),
                // LevelEvent SOUND_CLICK, its pitch in thousandths.
                Some(palette::Special::Lever(on)) => {
                    c.send(&[world::level_event(1000, [pos[0] as f32, pos[1] as f32, pos[2] as f32], if on { 600 } else { 500 })])
                }
                _ => {}
            }
        }
        if self.placing.is_some_and(|(q, t)| q == pos && recent(t)) && block != r.air() {
            self.placing = None;
            c.send(&[world::level_sound("place", at, block as i32)]);
        }
    }

    fn input(&mut self, id: impl std::fmt::Display, c: &mut Conn, mut a: world::AuthInput, now: Instant) {
        self.tick = a.tick;
        // A screen on a fake block, once the client has had the block a moment (Geyser waits).
        if let Some((t, window, kind, pos)) = self.pending_open
            && now.saturating_duration_since(t) >= Duration::from_millis(150)
            && let Some(version) = c.version
        {
            self.pending_open = None;
            if self.inventory.window.as_ref().is_some_and(|w| w.bedrock_id == window) {
                c.send(&[items::open_container(window, kind, pos)]);
                for packet in self.inventory.window_packets(items::for_version(version)) {
                    c.send(&[packet]);
                }
            }
        }
        if let (Some(req), Some(version)) = (a.stack_request.take(), c.version) {
            self.stack_requests(&id, c, version, vec![req]);
        }
        use world::{action, input};
        self.look = (a.yaw, a.pitch);
        let feet = java_feet(a.eyes);
        if let Some(vehicle) = self.vehicle {
            // Driving: the client moved the boat; Java takes it as the vehicle's move.
            if let (Some(rot), true) = (a.vehicle_rotation, a.has(input::IN_CLIENT_PREDICTED_VEHICLE)) {
                let boat = self.entity_pos.get(&vehicle).copied().unwrap_or(feet);
                let off = *self.vehicle_offset.get_or_insert([feet[0] - boat[0], feet[1] - boat[1], feet[2] - boat[2]]);
                let at = [feet[0] - off[0], feet[1] - off[1], feet[2] - off[2]];
                let turn = if self.boats.contains(&vehicle) { 90.0 } else { 0.0 };
                self.java.move_vehicle(at, rot[1] - turn, rot[0], false);
                self.entity_pos.insert(vehicle, at);
            }
            // Where the rider looks: without it Java keeps the head of the moment it sat down.
            self.java.rotate(a.yaw, a.pitch, false);
            let paddles = (a.has(input::PADDLE_LEFT), a.has(input::PADDLE_RIGHT));
            if paddles != self.paddles {
                self.paddles = paddles;
                self.java.paddle(paddles.0, paddles.1);
            }
            self.teleport = None;
            self.feet = feet;
        } else {
        match self.teleport {
            Some((at, pitch, yaw, sent)) => {
                // Taken: the client says so (HANDLE_TELEPORT, on the tick it moved there). A client
                // that never says it, within 0.1 of the place (Geyser's TeleportCache). A near place
                // alone does not do for one that says it: a teleport a step back finds the client
                // within reach before it took it, and its next steps, from before, would be sent
                // back again and again.
                let handled = a.has(input::HANDLE_TELEPORT);
                self.handles_teleports |= handled;
                let near = (0..3).all(|i| (feet[i] - at[i]).abs() < 0.1);
                if handled || (near && !self.handles_teleports) {
                    self.teleport = None;
                } else if self.teleport_tries >= 2 {
                    // The client would not go there: follow it rather than freeze the Java
                    // player (who then picks nothing up and may not build far away).
                    log::info!("nethernet {id}: the client did not take the teleport, following it");
                    self.teleport = None;
                    self.java.move_to(feet, a.yaw, a.pitch, true);
                } else if now.duration_since(sent) > Duration::from_secs(1) {
                    self.teleport_tries += 1;
                    // Lost or ignored: send it again.
                    let eyes = [at[0] as f32, (at[1] + EYE_HEIGHT) as f32, at[2] as f32];
                    c.send(&[world::move_player(self.runtime_id, eyes, pitch, yaw)]);
                    self.teleport = Some((at, pitch, yaw, now));
                }
            }
            None => {
                // On the ground: stopped by something below while moving down (as Geyser).
                let on_ground = self.on_ground(&a);
                self.java.move_to(feet, a.yaw, a.pitch, on_ground)
            }
        }
        if self.teleport.is_none() {
            self.feet = feet;
        }
        }
        let sneak = a.has(input::SNEAKING) || self.leave > 0;
        if a.has(input::SNEAKING) != (self.keys & 0x20 != 0) {
            log::info!("nethernet {id}: sneaking {} holding {:?} off hand {:?}", a.has(input::SNEAKING), self.inventory.inv[self.java.held()].map(|s| s.java), self.inventory.offhand.map(|s| s.java));
        }
        // Bedrock raises a shield by sneaking; Java by using it.
        // The offhand first: a shield there is what Bedrock players block with, and the main
        // hand's use would win on Java if it is something usable too.
        let shield = if self.inventory.offhand.is_some_and(|s| s.java == SHIELD) {
            Some(1)
        } else if self.inventory.inv[self.java.held()].is_some_and(|s| s.java == SHIELD) {
            Some(0)
        } else {
            None
        };
        match (a.has(input::SNEAKING) && self.vehicle.is_none(), shield, self.blocking) {
            (true, Some(hand), None) => {
                log::info!("nethernet {id}: shield up ({})", if hand == 0 { "main hand" } else { "off hand" });
                self.java.use_item(hand, a.yaw, a.pitch);
                self.blocking = Some(hand);
            }
            (false, _, Some(_)) | (_, None, Some(_)) => {
                log::info!("nethernet {id}: shield down");
                self.java.release_use();
                self.blocking = None;
            }
            _ => {}
        }
        // The own player's flags, as Geyser keeps them: sneaking and a raised shield, sent on
        // every change (the client draws its shield only from these, and keeps a flag it was
        // given until told otherwise).
        // Swimming and crawling are the client's own (START/STOP inputs, as Geyser keeps them):
        // flags sent without them would stop its swimming animation.
        if a.has(input::START_SWIMMING) {
            self.swimming = true;
        }
        if a.has(input::STOP_SWIMMING) {
            self.swimming = false;
        }
        if a.has(input::START_CRAWLING) {
            self.crawling = true;
        }
        if a.has(input::STOP_CRAWLING) {
            self.crawling = false;
        }
        let mut flags = world::flag::BASE;
        let mut flags_2 = 0;
        for (on, bit) in [(a.has(input::SNEAKING), world::flag::SNEAKING), (a.has(input::SPRINTING), world::flag::SPRINTING), (self.swimming, world::flag::SWIMMING)] {
            if on {
                flags |= bit;
            }
        }
        for (on, bit) in [(self.blocking.is_some(), world::flag::BLOCKING_2), (self.crawling || self.java_crawl, world::flag::CRAWLING_2)] {
            if on {
                flags_2 |= bit;
            }
        }
        for (bit, what) in [(input::START_SWIMMING, "starts swimming"), (input::STOP_SWIMMING, "stops swimming"), (input::START_CRAWLING, "starts crawling"), (input::STOP_CRAWLING, "stops crawling")] {
            if a.has(bit) {
                log::info!("nethernet {id}: the client {what}");
            }
        }
        if (flags, flags_2) != self.own_flags {
            log::info!("nethernet {id}: own flags {flags:#x} / {flags_2:#x} (runtime {})", self.runtime_id);
            self.own_flags = (flags, flags_2);
            // With the box of the pose (Geyser's dimensions): crawling and swimming 0.6 high,
            // sneaking 1.5.
            let low = flags & world::flag::SWIMMING != 0 || flags_2 & world::flag::CRAWLING_2 != 0;
            let height = if low { 0.6 } else if flags & world::flag::SNEAKING != 0 { 1.5 } else { 1.8 };
            c.send(&[world::set_own_flags(self.runtime_id, flags, flags_2, height, a.tick)]);
        }
        self.leave = self.leave.saturating_sub(1);
        if self.book.is_some() && self.book_sent.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            self.send_book();
        }
        let keys = (u8::from(a.has(input::JUMPING)) << 4) | (u8::from(sneak) << 5) | (u8::from(a.has(input::SPRINTING)) << 6);
        if keys != self.keys {
            self.keys = keys;
            self.java.input(keys);
        }
        if a.has(input::START_FLYING) {
            self.java.fly(true);
        }
        if a.has(input::STOP_FLYING) {
            self.java.fly(false);
        }
        if a.has(input::START_SPRINTING) {
            self.java.command(self.entity_id, 1);
        }
        if a.has(input::STOP_SPRINTING) {
            self.java.command(self.entity_id, 2);
        }
        // 26.x sends clicks on blocks here too: 0 use on a block (placing), 2 a creative break.
        if let Some(u) = &a.item_use {
            if (0..9).contains(&u.hotbar_slot) {
                self.java.hold(u.hotbar_slot as i16);
            }
            match u.action {
                0 => {
                    log::info!("nethernet {id}: places on {:?} face {} at {:?} with {:?}", u.pos, u.face, u.click, self.inventory.inv[self.java.held()].map(|s| s.java));
                    let (pos, face, click) = (u.pos, u.face, u.click);
                    self.use_on(&id, pos, face, click, now);
                }
                1 => {
                    log::info!("nethernet {id}: uses {:?} (slot {})", self.inventory.inv[self.java.held()].map(|s| s.java), self.java.held());
                    // A click on nothing: eat, put armour on, draw a bow, throw.
                    if !self.shield_in_hand() {
                        self.java.use_item(0, a.yaw, a.pitch);
                    }
                }
                // The block is broken: StartGame leaves block breaking client-authoritative, so
                // the end of a survival break comes here (not as BLOCK_PREDICT_DESTROY).
                2 if self.mined == Some(u.pos) => {}
                2 => {
                    log::info!("nethernet {id}: breaks {:?} face {} (survival {})", u.pos, u.face, !self.creative);
                    let face = u.face.clamp(0, 5);
                    if self.creative || self.breaking != Some(u.pos) {
                        self.java.player_action(0, u.pos, face);
                    }
                    if !self.creative {
                        self.java.player_action(3, u.pos, face);
                    }
                    self.breaking = None;
                    self.mined = Some(u.pos);
                    self.unconfirmed.push((u.pos, now));
                    self.java.swing();
                }
                _ => {}
            }
        }
        // A break Java never answered with a block change: logged, for diagnostics.
        if let Some(i) = self.unconfirmed.iter().position(|(_, at)| now.duration_since(*at) > Duration::from_millis(1500)) {
            let (pos, _) = self.unconfirmed.swap_remove(i);
            log::warn!("nethernet {id}: Java never broke {pos:?}");
        }
        let on_ground = self.on_ground(&a);
        self.ticks += 1;
        if self.ticks % 200 == 1 {
            log::info!("nethernet {id}: ground check: collision {}, dy {:.4}, last dy {:.4}, collisions seen {}", a.has(input::VERTICAL_COLLISION), a.delta[1], self.last_dy, self.collisions);
        }
        self.last_dy = a.delta[1];
        // The blocks this packet goes on digging: the client names a neighbour with the block it
        // digs (seen on 26.x, every tick), and taking each as a new dig aborted the real one at
        // once, so Java never got far enough to break anything.
        let continued: Vec<[i32; 3]> = a
            .block_actions
            .iter()
            .filter(|(k, _, _)| [action::CONTINUE_BREAK, action::BLOCK_CONTINUE_DESTROY].contains(k))
            .map(|&(_, p, _)| p)
            .collect();
        for (kind, pos, face) in a.block_actions {
            if ![action::CONTINUE_BREAK, action::BLOCK_CONTINUE_DESTROY].contains(&kind) {
                log::info!("nethernet {id}: block action {kind} at {pos:?} face {face}, on ground {on_ground}");
            }
            let face = face.clamp(0, 5) as u8;
            match kind {
                action::START_BREAK | action::CREATIVE_DESTROY_BLOCK => {
                    self.mined = None;
                    if let Some(old) = self.breaking.take().filter(|o| *o != pos) {
                        self.java.player_action(2, old, face); log::info!("nethernet {id}: dig {old:?} aborted by action {kind} at {pos:?}");
                    }
                    self.java.player_action(0, pos, face);
                    self.java.swing();
                    self.breaking = Some(pos);
                }
                action::BLOCK_CONTINUE_DESTROY | action::CONTINUE_BREAK => {
                    let held = match self.breaking {
                        Some(b) if b == pos => {
                            self.switch_to = None;
                            true
                        }
                        // The neighbour named next to the block being dug.
                        Some(b) if continued.contains(&b) => true,
                        // Another block, packet after packet: the aim moved.
                        Some(_) => {
                            let n = match self.switch_to {
                                Some((q, n)) if q == pos => n + 1,
                                _ => 1,
                            };
                            self.switch_to = (n < 3).then_some((pos, n));
                            n < 3
                        }
                        None => false,
                    };
                    if !held {
                        if let Some(old) = self.breaking.take()
                            && !self.creative
                        {
                            self.java.player_action(2, old, face); log::info!("nethernet {id}: dig {old:?} aborted by action {kind} at {pos:?}");
                        }
                        self.java.player_action(0, pos, face);
                        self.breaking = Some(pos);
                    }
                    self.java.swing();
                }
                // STOP_BREAK only says the button was let go (at 0, 0, 0): the block's own end is
                // BLOCK_PREDICT_DESTROY, as Geyser reads it. Taking STOP_BREAK as a break started
                // a new one at the origin and threw away the progress on the real block.
                action::STOP_BREAK => {}
                action::BLOCK_PREDICT_DESTROY if self.mined == Some(pos) => {
                    self.mined = None;
                }
                action::BLOCK_PREDICT_DESTROY => {
                    log::info!("nethernet {id}: predicts the break of {pos:?} (digging {:?})", self.breaking);
                    self.unconfirmed.push((pos, now));
                    if self.creative {
                        if self.breaking != Some(pos) {
                            self.java.player_action(0, pos, face);
                        }
                    } else {
                        if self.breaking != Some(pos) {
                            self.java.player_action(0, pos, face);
                        }
                        self.java.player_action(3, pos, face);
                    }
                    self.breaking = None;
                }
                action::ABORT_BREAK => {
                    self.switch_to = None;
                    if let Some(old) = self.breaking.take() {
                        self.java.player_action(2, old, face); log::info!("nethernet {id}: dig {old:?} aborted by action {kind} at {pos:?}");
                    }
                }
                _ => {}
            }
        }
        if self.ticks % 10 == 0 && !self.waypoints.is_empty() {
            self.tick_waypoints(c);
        }
        // One PlayerAuthInput is one Bedrock tick: Java's player ticks with it, after its move
        // and actions, as the Java client ends its tick (it was sent first, and a second time
        // behind each move: two client ticks for every one).
        self.java.tick_end();
    }

    /// The LocatorBar packet for waypoint `group`: where it points from here (a chunk at the
    /// player's height, an angle far off along it), the vanilla dot for its distance (Geyser's
    /// VanillaWaypoint: near 128, far 332), and the entity it follows if in view.
    fn waypoint(&mut self, group: u128, action: u8, flags: u32) -> Option<Vec<u8>> {
        let feet = self.feet;
        let entity = self.player_ids.get(&group).map(|&e| i64::from(e));
        let w = self.waypoints.get_mut(&group)?;
        let position = match w.0 {
            play::WaypointTarget::Empty => return None,
            play::WaypointTarget::Block(b) => [b[0] as f32, b[1] as f32, b[2] as f32],
            play::WaypointTarget::Chunk(c) => [c[0] as f32 * 16.0 + 8.0, feet[1] as f32, c[1] as f32 * 16.0 + 8.0],
            play::WaypointTarget::Azimuth(a) => {
                let far = i32::MAX as f64;
                [(feet[0] - f64::from(a).sin() * far) as f32, feet[1] as f32, (feet[2] + f64::from(a).cos() * far) as f32]
            }
        };
        let d = ((f64::from(position[0]) - feet[0]).powi(2) + (f64::from(position[1]) - feet[1]).powi(2) + (f64::from(position[2]) - feet[2]).powi(2)).sqrt();
        let (texture, size) = if d < 128.0 {
            ("textures/ui/locator_bar_dot_0", [1.0, 1.0])
        } else if d >= 332.0 {
            ("textures/ui/locator_bar_dot_3", [0.2, 0.2])
        } else if (d - 128.0) / (332.0 - 128.0) < 0.5 {
            ("textures/ui/locator_bar_dot_1", [1.0, 1.0])
        } else {
            ("textures/ui/locator_bar_dot_2", [0.6, 0.6])
        };
        w.2 = Some(position);
        let wp = world::LocatorWaypoint { flags, position, dimension: self.dimension, texture, size, color: w.1, entity };
        Some(world::locator_bar(group, &wp, action))
    }

    /// Waypoints that hang on the player's own place (a chunk's, an angle's) or changed size
    /// with the distance: told again once they moved more than a block (Geyser's TickingWaypoint).
    fn tick_waypoints(&mut self, c: &mut Conn) {
        let groups: Vec<u128> = self.waypoints.iter().filter(|(_, w)| !matches!(w.0, play::WaypointTarget::Block(_))).map(|(g, _)| *g).collect();
        for group in groups {
            let before = self.waypoints.get(&group).and_then(|w| w.2);
            if let Some(packet) = self.waypoint(group, world::locator_action::UPDATE, 1 | 4 | 8) {
                let after = self.waypoints.get(&group).and_then(|w| w.2);
                let moved = match (before, after) {
                    (Some(b), Some(a)) => (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>() > 1.0,
                    _ => true,
                };
                if moved {
                    c.send(&[packet]);
                } else if let Some(w) = self.waypoints.get_mut(&group) {
                    w.2 = before;
                }
            }
        }
    }

    /// Tells the client which chunks to keep: around the Java server's view centre.
    fn publish(&self, c: &mut Conn) {
        let radius = self.radius.unwrap_or(4) as u32;
        let block = [self.center[0] * 16 + 8, self.feet[1] as i32, self.center[1] * 16 + 8];
        c.send(&[world::chunk_publisher(block, radius * 16)]);
    }
}

/// A Java name for a Bedrock player: the gamertag with spaces and other characters Java names
/// lack as underscores, 16 characters at most (no Floodgate dot: players asked for their own name).
fn java_name(gamertag: &str) -> String {
    let mut name: String = gamertag.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    name.truncate(16);
    name
}

/// The signing key, kept in `nethernet-identity.key` next to where the probe runs: clients pin
/// it, and refuse a server whose key changed since they last joined.
fn load_identity(dir: &Path) -> ServerIdentity {
    let path = dir.join("nethernet-identity.key");
    let path = path.as_path();
    if let Some(id) = std::fs::read(path).ok().and_then(|b| ServerIdentity::from_secret_bytes(&b)) {
        return id;
    }
    let id = ServerIdentity::generate();
    if let Err(e) = std::fs::write(path, id.secret_bytes()) {
        log::warn!("cannot keep the identity in {}: {e}", path.display());
    }
    id
}

/// Mojang's token keys, fetched with curl (the probe has no HTTPS client of its own). Without
/// them the probe still runs, taking offers on their word.
/// Mojang's token keys fetched with curl, for the probe (the game fetches them itself).
pub fn fetch_jwks() -> Option<crate::mojang::Jwks> {
    let out = std::process::Command::new("curl").args(["-sf", "-m", "15", crate::mojang::JWKS_URL]).output();
    let jwks = out.ok().filter(|o| o.status.success()).and_then(|o| crate::mojang::Jwks::parse(&String::from_utf8_lossy(&o.stdout)).ok());
    match &jwks {
        Some(k) => log::info!("Mojang token keys: {} loaded, offers are verified", k.len()),
        None => log::info!("Mojang token keys could not be fetched: offers are NOT verified"),
    }
    jwks
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_waypoint_without_a_colour_takes_the_uuids_hash_as_java_does() {
        // new UUID(1, 2).hashCode() == 3; new UUID(0x1_0000_0000, 0).hashCode() == 1.
        assert_eq!(super::java_uuid_hash((1 << 64) | 2), 3);
        assert_eq!(super::java_uuid_hash(0x1_0000_0000 << 64), 1);
    }

    #[test]
    fn feet_are_read_as_geyser_reads_them() {
        // Against a wall at x = 301: widened bit for bit, the side would be inside it.
        assert!(f64::from(300.7_f32) + 0.3 > 301.0);
        let feet = super::java_feet([300.7, 66.62, -12.3]);
        assert_eq!(feet, [300.7, 65.0, -12.3]);
        assert!(feet[0] + 0.3 <= 301.0);
    }

    use super::*;

    #[test]
    fn host_opens_its_ports_and_stops_promptly() {
        let dir = std::env::temp_dir().join(format!("horizon-bedrock-host-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = HostConfig {
            port: 39_132,
            media_port: None,
            name: "test".into(),
            public_ip: None,
            java: None,
            dir: dir.clone(),
            jwks: None,
            fetch_jwks: None,
            admit: None,
            lan: false,
        };
        let host = start(cfg.clone());
        assert!(host.status().listening, "{:?}", host.status());
        assert!(dir.join("nethernet-identity.key").is_file());
        // A second host on the same ports says why it could not open.
        let second = start(cfg);
        let status = second.status();
        assert!(!status.listening && status.error.is_some(), "{status:?}");
        second.stop();
        let t = Instant::now();
        host.stop();
        assert!(t.elapsed() < Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(dir);
    }
}
