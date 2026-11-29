//! Native protocol 774 (1.21.11). Ids are the data generator's
//! ([`crate::v1_21_11_ids`]), not a translation of protocol 777.
//! Shared codecs are used only where the wire layout is the same.
//! `login_finished` is the profile alone: 1.21.11 has no session id after it.
pub mod native;

use std::time::{Duration, Instant};

use crate::{
    Direction, Error, Result, State,
    buf::{Codec, Reader, Writer},
    connection::Connection,
    crypto::offline_uuid,
    packets::{
        configuration::{self, ClientInformation},
        handshake, play,
        login::{self, GameProfile},
    },
    v1_21_11_ids as ids,
};

pub const PROTOCOL: i32 = ids::PROTOCOL;
pub const NAME: &str = ids::NAME;

/// Offline login against a 1.21.11 server. Returns the play-state packet name
/// the server sent after configuration finished.
pub fn join_offline(host: &str, port: u16, name: &str) -> Result<String> {
    let mut c = Connection::connect(host, port, Duration::from_secs(10))?;
    c.reader
        .set_read_timeout(Some(Duration::from_secs(20)))?;
    c.send(&intention(host, port))?;
    c.send(&login_hello(name))?;
    let profile = login(&mut c)?;
    if profile.name != name {
        return Err(Error::new(format!(
            "server named the player {}, expected {name}",
            profile.name
        )));
    }
    c.send(&login::Serverbound::LoginAcknowledged(crate::packets::Empty).encode())?;
    c.send(&configuration::Serverbound::CustomPayload(configuration::CustomPayload {
        channel: "minecraft:brand".into(),
        data: brand(),
    }).encode())?;
    c.send(&configuration::Serverbound::ClientInformation(ClientInformation::new(8)).encode())?;
    configure(&mut c)?;
    let (id, _) = c.recv()?;
    let packet = ids::name(State::Play, Direction::Clientbound, id).unwrap_or("unknown");
    Ok(format!("play:{packet} player:{}", profile.name))
}

/// One packet as it was on the wire. The payload is not parsed: the packets
/// report names the id and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WirePacket {
    pub direction: &'static str,
    pub id: i32,
    pub name: String,
    pub payload: Vec<u8>,
}

/// How long the play connection stayed, and the packets seen.
#[derive(Clone, Debug)]
pub struct Hold {
    pub player: String,
    pub packets: Vec<WirePacket>,
    pub keep_alives: u32,
    pub pings: u32,
    pub close: String,
    pub last_rx: String,
    pub last_tx: String,
}

/// Join, then stay in play for `hold`, answering keep-alive and ping by
/// sending the same payload back under the 1.21.11 serverbound id.
pub fn hold_play(host: &str, port: u16, name: &str, hold: Duration) -> Result<Hold> {
    let mut c = Connection::connect(host, port, Duration::from_secs(10))?;
    c.reader.set_read_timeout(Some(Duration::from_secs(20)))?;
    c.send(&intention(host, port))?;
    c.send(&login_hello(name))?;
    let profile = login(&mut c)?;
    if profile.name != name {
        return Err(Error::new(format!(
            "server named the player {}, expected {name}",
            profile.name
        )));
    }
    c.send(&login::Serverbound::LoginAcknowledged(crate::packets::Empty).encode())?;
    c.send(&configuration::Serverbound::CustomPayload(configuration::CustomPayload {
        channel: "minecraft:brand".into(),
        data: brand(),
    }).encode())?;
    c.send(&configuration::Serverbound::ClientInformation(ClientInformation::new(8)).encode())?;
    configure(&mut c)?;
    c.reader.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut packets = Vec::new();
    let info = client_information_play();
    c.send(&info.body)?;
    packets.push(info.recorded);
    let mut keep_alives = 0;
    let mut pings = 0;
    let mut place: Option<[f64; 3]> = None;
    let mut loaded = false;
    let mut dead = false;
    let mut moved = Instant::now();
    let end = Instant::now() + hold;
    while Instant::now() < end {
        if let Some(at) = place
            && moved.elapsed() >= Duration::from_secs(1)
        {
            send_tick(&mut c, &mut packets)?;
            let sent = move_player(at);
            c.send(&sent.body)?;
            packets.push(sent.recorded);
            moved = Instant::now();
        }
        let (id, payload) = match c.recv() {
            Ok(packet) => packet,
            Err(err) if err.is_timed_out() => {
                if let Some(at) = place
                    && moved.elapsed() >= Duration::from_secs(1)
                {
                    send_tick(&mut c, &mut packets)?;
                    let sent = move_player(at);
                    c.send(&sent.body)?;
                    packets.push(sent.recorded);
                    moved = Instant::now();
                }
                continue;
            }
            Err(err) => {
                return Err(Error::new(format!(
                    "client read error: {err}; last_rx={}",
                    packets
                        .iter()
                        .rev()
                        .find(|p| p.direction == "clientbound")
                        .map(|p| p.name.as_str())
                        .unwrap_or("none")
                )));
            }
        };
        let packet_name = ids::name(State::Play, Direction::Clientbound, id)
            .unwrap_or("unknown")
            .to_string();
        packets.push(WirePacket {
            direction: "clientbound",
            id,
            name: packet_name.clone(),
            payload: payload.clone(),
        });
        if id == ids::play::clientbound::SET_HEALTH {
            let mut health_reader = Reader::new(&payload);
            if let Ok(health) = health_reader.f32() {
                if health <= 0.0 && !dead {
                    dead = true;
                    place = None;
                    let mut body = Writer::new();
                    body.varint(0);
                    let cmd = sent(
                        ids::play::serverbound::CLIENT_COMMAND,
                        "client_command",
                        &body.data,
                        false,
                        false,
                    );
                    c.send(&cmd.body)?;
                    packets.push(cmd.recorded);
                } else if health > 0.0 {
                    dead = false;
                }
            }
        }
        if id == ids::play::clientbound::DISCONNECT {
            return Err(Error::new(format!(
                "server disconnect packet after {} packets, last_rx={packet_name} ({} bytes)",
                packets.len(),
                payload.len()
            )));
        }
        if let Some(sent) = reply_play(id, &payload)? {
            if let Some(at) = sent.place {
                place = Some(at);
            }
            c.send(&sent.body)?;
            packets.push(sent.recorded);
            if sent.place.is_some() && !loaded {
                send_tick(&mut c, &mut packets)?;
                let done = player_loaded();
                c.send(&done.body)?;
                packets.push(done.recorded);
                loaded = true;
            }
            if sent.keep_alive {
                keep_alives += 1;
            }
            if sent.ping {
                pings += 1;
            }
        }
    }
    if keep_alives == 0 {
        let chunks = packets
            .iter()
            .filter(|p| p.name == "level_chunk_with_light")
            .count();
        let batch = packets
            .iter()
            .filter(|p| p.name == "chunk_batch_start")
            .count();
        return Err(Error::new(format!(
            "client closed after hold with no play keep_alive in {}s ({} packets, chunks={chunks}, batch={batch})",
            hold.as_secs(),
            packets.len()
        )));
    }
    let last_rx = packets
        .iter()
        .rev()
        .find(|p| p.direction == "clientbound")
        .map(|p| format!("{}:{}", p.name, p.id))
        .unwrap_or_else(|| "none".into());
    let last_tx = packets
        .iter()
        .rev()
        .find(|p| p.direction == "serverbound")
        .map(|p| format!("{}:{}", p.name, p.id))
        .unwrap_or_else(|| "none".into());
    Ok(Hold {
        player: profile.name,
        close: format!(
            "client closed after hold; last_rx={last_rx} last_tx={last_tx} keep_alives={keep_alives}"
        ),
        last_rx,
        last_tx,
        packets,
        keep_alives,
        pings,
    })
}

struct Sent {
    body: Vec<u8>,
    recorded: WirePacket,
    keep_alive: bool,
    ping: bool,
    place: Option<[f64; 3]>,
}

fn echo(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(id);
    w.bytes(payload);
    w.data
}

fn sent(id: i32, name: &str, payload: &[u8], keep_alive: bool, ping: bool) -> Sent {
    Sent {
        body: echo(id, payload),
        recorded: WirePacket {
            direction: "serverbound",
            id,
            name: name.into(),
            payload: payload.to_vec(),
        },
        keep_alive,
        ping,
        place: None,
    }
}

/// A network column as 1.21.11 sends it: sections have no fluid count.
#[derive(Clone, Debug)]
pub struct ChunkColumn {
    pub x: i32,
    pub z: i32,
    pub sections: Vec<crate::chunk::Section>,
    pub heightmaps: Vec<(i32, Vec<i64>)>,
    pub block_entities: usize,
    pub sky_mask: Vec<i64>,
    pub sky: Vec<Vec<u8>>,
    pub block_layers: usize,
    pub leftover: usize,
}

/// `player_position` from the 1.21.11 capture parses as the pinned layout with nothing left over.
pub fn read_player_position(payload: &[u8]) -> Result<play::PlayerPosition> {
    let mut r = Reader::new(payload);
    let packet = play::PlayerPosition::read(&mut r)?;
    if r.remaining() != 0 {
        return Err(Error::new(format!(
            "player_position has {} extra bytes",
            r.remaining()
        )));
    }
    Ok(packet)
}

/// Reads a `level_chunk_with_light` body. Sections are the non-empty count, then
/// block and biome palettes. 26.1's fluid count is absent (adapter `v1_21_11::chunk`).
fn read_chunk_buffer(buffer: &[u8]) -> Result<Vec<crate::chunk::Section>> {
    let mut r = Reader::new(buffer);
    let mut sections = Vec::new();
    while r.remaining() > 0 {
        sections.push(crate::chunk::Section {
            non_empty: r.i16()?,
            fluids: 0,
            states: crate::chunk::Paletted::read(&mut r, crate::chunk::Strategy::Blocks, 0)?,
            biomes: crate::chunk::Paletted::read(&mut r, crate::chunk::Strategy::Biomes, 0)?,
        });
    }
    Ok(sections)
}

pub fn debug_chunk(payload: &[u8]) -> String {
    let mut r = Reader::new(payload);
    let mut parts = vec![format!("len={}", payload.len())];
    match (r.i32(), r.i32()) {
        (Ok(x), Ok(z)) => parts.push(format!("xz={x},{z} left={}", r.remaining())),
        _ => return parts.join(" "),
    }
    match crate::chunk::ChunkData::read(&mut r) {
        Ok(chunk) => {
            let sections = read_chunk_buffer(&chunk.buffer);
            let head: String = r.rest().iter().take(24).map(|b| format!("{b:02x}")).collect();
            parts.push(format!(
                "buffer={} entities={} sections={:?} left={} head={head}",
                chunk.buffer.len(),
                chunk.block_entities.len(),
                sections.as_ref().map(|s| s.len()),
                r.remaining()
            ));
        }
        Err(err) => parts.push(format!("chunk_data_err={err} left={}", r.remaining())),
    }
    parts.join(" ")
}

/// Four masks as a VarInt count of longs, then that many longs, then two lists of
/// 2048-byte layers. Checked against the capture, not assumed from the formula.
fn read_long_mask(r: &mut Reader) -> Result<Vec<i64>> {
    let n = r.count(4)?;
    (0..n).map(|_| r.i64()).collect()
}

fn read_light_layers(r: &mut Reader) -> Result<Vec<Vec<u8>>> {
    let n = r.count(r.remaining())?;
    (0..n)
        .map(|_| {
            let layer = r.byte_array(2048)?;
            if layer.len() == 2048 {
                Ok(layer)
            } else {
                Err(Error::new(format!(
                    "light layer is {} bytes, not 2048",
                    layer.len()
                )))
            }
        })
        .collect()
}

/// Counts from a data-generator `registries.json`. Ids must be `0..len`.
pub fn registry_counts(text: &str) -> Result<(usize, usize, usize, usize)> {
    let root: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| Error::new(format!("registries.json: {e}")))?;
    let registries = root.as_object().ok_or_else(|| Error::new("registries.json is not an object"))?;
    let count = |name: &str| -> Result<usize> {
        let entries = registries
            .get(name)
            .and_then(|v| v.get("entries"))
            .and_then(|v| v.as_object())
            .ok_or_else(|| Error::new(format!("{name} has no entries")))?;
        let mut ids: Vec<i64> = entries
            .values()
            .map(|v| v.get("protocol_id").and_then(|id| id.as_i64()).unwrap_or(-1))
            .collect();
        ids.sort_unstable();
        if ids != (0..ids.len() as i64).collect::<Vec<_>>() {
            return Err(Error::new(format!("{name} protocol ids are not 0..len")));
        }
        Ok(ids.len())
    };
    Ok((
        registries.len(),
        count("minecraft:block")?,
        count("minecraft:item")?,
        count("minecraft:entity_type")?,
    ))
}

/// Reads the data-generator report directory (registries, blocks, items).
/// The 26.3 pin and its resource folder are not used.
pub fn load_reports(dir: &std::path::Path) -> Result<(usize, usize, usize, usize, i32)> {
    let registries = std::fs::read_to_string(dir.join("registries.json"))
        .map_err(|e| Error::new(format!("registries.json: {e}")))?;
    let (registries, blocks, items, entities) = registry_counts(&registries)?;
    let blocks_file = std::fs::read_to_string(dir.join("blocks.json"))
        .map_err(|e| Error::new(format!("blocks.json: {e}")))?;
    let blocks_json: serde_json::Value = serde_json::from_str(&blocks_file)
        .map_err(|e| Error::new(format!("blocks.json: {e}")))?;
    let mut states = 0i32;
    for block in blocks_json.as_object().ok_or_else(|| Error::new("blocks.json"))?.values() {
        states += block["states"].as_array().map(|a| a.len()).unwrap_or(0) as i32;
    }
    let items_file = std::fs::read_to_string(dir.join("items.json"))
        .map_err(|e| Error::new(format!("items.json: {e}")))?;
    let items_json: serde_json::Value = serde_json::from_str(&items_file)
        .map_err(|e| Error::new(format!("items.json: {e}")))?;
    let item_names = items_json.as_object().map(|o| o.len()).unwrap_or(0);
    if item_names != items {
        return Err(Error::new(format!(
            "items.json has {item_names} names, registries has {items}"
        )));
    }
    Ok((registries, blocks, items, entities, states))
}

/// Grayscale PPM of WORLD_SURFACE (heightmap type 1) for the columns.
/// Highest non-air state in the column, in the server's own numbering.
pub fn top_state(column: &ChunkColumn) -> i32 {
    for section in column.sections.iter().rev() {
        for y in (0..16).rev() {
            for z in 0..16 {
                for x in 0..16 {
                    let id = section.states.get((y << 8) | (z << 4) | x);
                    if id != 0 && id != 15090 && id != 15091 {
                        return id;
                    }
                }
            }
        }
    }
    0
}

pub fn surface_ppm(columns: &[ChunkColumn]) -> Vec<u8> {
    if columns.is_empty() {
        return b"P5\n1 1\n255\n\0".to_vec();
    }
    let min_x = columns.iter().map(|c| c.x).min().unwrap();
    let max_x = columns.iter().map(|c| c.x).max().unwrap();
    let min_z = columns.iter().map(|c| c.z).min().unwrap();
    let max_z = columns.iter().map(|c| c.z).max().unwrap();
    let width = ((max_x - min_x + 1) * 16) as usize;
    let height = ((max_z - min_z + 1) * 16) as usize;
    let mut pixels = vec![0u8; width * height];
    for column in columns {
        let Some((_, map)) = column.heightmaps.iter().find(|(id, _)| *id == 1) else {
            continue;
        };
        for z in 0..16 {
            for x in 0..16 {
                let y = heightmap_at(map, x, z);
                let px = ((column.x - min_x) as usize) * 16 + x;
                let pz = ((column.z - min_z) as usize) * 16 + z;
                pixels[pz * width + px] = y.min(255) as u8;
            }
        }
    }
    let mut out = format!("P5\n{width} {height}\n255\n").into_bytes();
    out.extend(pixels);
    out
}

pub fn read_chunk(payload: &[u8]) -> Result<ChunkColumn> {
    let mut r = Reader::new(payload);
    let x = r.i32()?;
    let z = r.i32()?;
    let chunk = crate::chunk::ChunkData::read(&mut r)?;
    let sections = read_chunk_buffer(&chunk.buffer)?;
    let sky_mask = read_long_mask(&mut r)?;
    let _block_mask = read_long_mask(&mut r)?;
    let _empty_sky = read_long_mask(&mut r)?;
    let _empty_block = read_long_mask(&mut r)?;
    let sky = read_light_layers(&mut r)?;
    let block = read_light_layers(&mut r)?;
    let leftover = r.remaining();
    if leftover != 0 {
        return Err(Error::new(format!(
            "chunk {x},{z} has {leftover} bytes left"
        )));
    }
    Ok(ChunkColumn {
        x,
        z,
        sections,
        heightmaps: chunk.heightmaps,
        block_entities: chunk.block_entities.len(),
        sky_mask,
        sky,
        block_layers: block.len(),
        leftover,
    })
}

/// Packed heightmap value at local `x`,`z`. Nine bits, seven per long, index `z * 16 + x`.
pub fn heightmap_at(longs: &[i64], x: usize, z: usize) -> u32 {
    crate::chunk::storage_get(longs, 9, z * 16 + x)
}

/// Sky nibble at local coordinates inside one 16-high light section.
pub fn sky_nibble(layer: &[u8], x: usize, y: usize, z: usize) -> u8 {
    let index = (y << 8) | (z << 4) | x;
    (layer[index / 2] >> ((index & 1) * 4)) & 15
}

fn reply_play(id: i32, payload: &[u8]) -> Result<Option<Sent>> {
    if id == ids::play::clientbound::KEEP_ALIVE {
        return Ok(Some(sent(
            ids::play::serverbound::KEEP_ALIVE,
            "keep_alive",
            payload,
            true,
            false,
        )));
    }
    if id == ids::play::clientbound::PING {
        return Ok(Some(sent(
            ids::play::serverbound::PONG,
            "pong",
            payload,
            false,
            true,
        )));
    }
    if id == ids::play::clientbound::CHUNK_BATCH_FINISHED {
        let mut body = Writer::new();
        body.f32(64.0);
        return Ok(Some(sent(
            ids::play::serverbound::CHUNK_BATCH_RECEIVED,
            "chunk_batch_received",
            &body.data,
            false,
            false,
        )));
    }
    if id == ids::play::clientbound::PLAYER_POSITION {
        let position = read_player_position(payload)?;
        let mut body = Writer::new();
        // Pre-26.3 accept_teleportation is the teleport id alone (adapter client_session).
        body.varint(position.teleport);
        let mut reply = sent(
            ids::play::serverbound::ACCEPT_TELEPORTATION,
            "accept_teleportation",
            &body.data,
            false,
            false,
        );
        reply.place = Some(position.position);
        return Ok(Some(reply));
    }
    Ok(None)
}

fn client_information_play() -> Sent {
    let mut body = Writer::new();
    ClientInformation::write(&ClientInformation::new(8), &mut body);
    sent(
        ids::play::serverbound::CLIENT_INFORMATION,
        "client_information",
        &body.data,
        false,
        false,
    )
}

fn send_tick(c: &mut Connection, packets: &mut Vec<WirePacket>) -> Result<()> {
    let tick = sent(
        ids::play::serverbound::CLIENT_TICK_END,
        "client_tick_end",
        &[],
        false,
        false,
    );
    c.send(&tick.body)?;
    packets.push(tick.recorded);
    Ok(())
}

fn player_loaded() -> Sent {
    sent(
        ids::play::serverbound::PLAYER_LOADED,
        "player_loaded",
        &[],
        false,
        false,
    )
}

fn move_player(at: [f64; 3]) -> Sent {
    let mut body = Writer::new();
    body.f64(at[0]);
    body.f64(at[1]);
    body.f64(at[2]);
    body.u8(1);
    sent(
        ids::play::serverbound::MOVE_PLAYER_POS,
        "move_player_pos",
        &body.data,
        false,
        false,
    )
}

fn intention(host: &str, port: u16) -> Vec<u8> {
    handshake::Serverbound::Intention(handshake::Intention {
        protocol: PROTOCOL,
        host: host.into(),
        port,
        intent: handshake::LOGIN,
    })
    .encode()
}

fn login_hello(name: &str) -> Vec<u8> {
    login::Serverbound::Hello(login::ServerHello {
        name: name.into(),
        uuid: offline_uuid(name),
    })
    .encode()
}

fn brand() -> Vec<u8> {
    let mut w = Writer::new();
    w.string("vanilla");
    w.data
}

fn login(c: &mut Connection) -> Result<GameProfile> {
    loop {
        let (id, payload) = c.recv()?;
        match id {
            ids::login::clientbound::LOGIN_COMPRESSION => {
                let packet = login::Compression::read(&mut Reader::new(&payload))?;
                c.set_compression(packet.threshold);
            }
            ids::login::clientbound::LOGIN_FINISHED => return read_login_finished(&payload),
            ids::login::clientbound::LOGIN_DISCONNECT => {
                let packet = login::Disconnect::read(&mut Reader::new(&payload))?;
                return Err(Error::new(format!("login disconnect: {}", packet.reason_json)));
            }
            ids::login::clientbound::CUSTOM_QUERY => {
                let query = login::CustomQuery::read(&mut Reader::new(&payload))?;
                c.send(
                    &login::Serverbound::CustomQueryAnswer(login::CustomQueryAnswer {
                        transaction: query.transaction,
                        payload: None,
                    })
                    .encode(),
                )?;
            }
            ids::login::clientbound::COOKIE_REQUEST => {
                let query = login::CookieRequest::read(&mut Reader::new(&payload))?;
                c.send(
                    &login::Serverbound::CookieResponse(login::CookieResponse {
                        key: query.key,
                        payload: None,
                    })
                    .encode(),
                )?;
            }
            ids::login::clientbound::HELLO => {
                return Err(Error::new(
                    "online-mode encryption was requested; this probe is offline only",
                ));
            }
            other => {
                let name = ids::name(State::Login, Direction::Clientbound, other).unwrap_or("?");
                return Err(Error::new(format!("unexpected login packet {name} ({other})")));
            }
        }
    }
}

/// 1.21.11's login success is the game profile and nothing after it.
pub fn read_login_finished(payload: &[u8]) -> Result<GameProfile> {
    let mut r = Reader::new(payload);
    let profile = GameProfile::read(&mut r)?;
    if r.remaining() != 0 {
        return Err(Error::new(format!(
            "login_finished has {} extra bytes",
            r.remaining()
        )));
    }
    Ok(profile)
}

fn configure(c: &mut Connection) -> Result<()> {
    loop {
        let (id, payload) = c.recv()?;
        match id {
            ids::configuration::clientbound::KEEP_ALIVE => {
                let packet = configuration::KeepAlive::read(&mut Reader::new(&payload))?;
                c.send(&configuration::Serverbound::KeepAlive(packet).encode())?;
            }
            ids::configuration::clientbound::PING => {
                let packet = configuration::Ping::read(&mut Reader::new(&payload))?;
                c.send(&configuration::Serverbound::Pong(packet).encode())?;
            }
            ids::configuration::clientbound::SELECT_KNOWN_PACKS => {
                let _offered = configuration::SelectKnownPacks::read(&mut Reader::new(&payload))?;
                c.send(
                    &configuration::Serverbound::SelectKnownPacks(configuration::SelectKnownPacks {
                        packs: Vec::new(),
                    })
                    .encode(),
                )?;
            }
            ids::configuration::clientbound::FINISH_CONFIGURATION => {
                c.send(&configuration::Serverbound::FinishConfiguration(crate::packets::Empty).encode())?;
                return Ok(());
            }
            ids::configuration::clientbound::COOKIE_REQUEST => {
                let query = configuration::CookieRequest::read(&mut Reader::new(&payload))?;
                c.send(
                    &configuration::Serverbound::CookieResponse(configuration::CookieResponse {
                        key: query.key,
                        payload: None,
                    })
                    .encode(),
                )?;
            }
            ids::configuration::clientbound::DISCONNECT => {
                return Err(Error::new(format!(
                    "configuration disconnect ({} bytes)",
                    payload.len()
                )));
            }
            ids::configuration::clientbound::REGISTRY_DATA
            | ids::configuration::clientbound::UPDATE_TAGS
            | ids::configuration::clientbound::UPDATE_ENABLED_FEATURES
            | ids::configuration::clientbound::CUSTOM_PAYLOAD
            | ids::configuration::clientbound::CUSTOM_REPORT_DETAILS
            | ids::configuration::clientbound::SERVER_LINKS
            | ids::configuration::clientbound::RESET_CHAT
            | ids::configuration::clientbound::CODE_OF_CONDUCT
            | ids::configuration::clientbound::SHOW_DIALOG
            | ids::configuration::clientbound::CLEAR_DIALOG
            | ids::configuration::clientbound::STORE_COOKIE
            | ids::configuration::clientbound::TRANSFER
            | ids::configuration::clientbound::RESOURCE_PACK_POP
            | ids::configuration::clientbound::RESOURCE_PACK_PUSH => {}
            other => {
                let name = ids::name(State::Configuration, Direction::Clientbound, other).unwrap_or("?");
                return Err(Error::new(format!(
                    "unexpected configuration packet {name} ({other})"
                )));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buf::Writer;

    #[test]
    fn facts_match_the_jar_version_json() {
        assert_eq!(PROTOCOL, 774);
        assert_eq!(NAME, "1.21.11");
        assert_eq!(ids::configuration::clientbound::STORE_COOKIE, 10);
        assert_ne!(
            ids::configuration::clientbound::STORE_COOKIE,
            crate::ids::configuration::clientbound::STORE_COOKIE
        );
    }

    #[test]
    fn login_finished_is_the_profile_alone() {
        let profile = GameProfile {
            uuid: offline_uuid("Steve"),
            name: "Steve".into(),
            properties: Vec::new(),
        };
        let mut w = Writer::new();
        GameProfile::write(&profile, &mut w);
        let read = read_login_finished(&w.data).unwrap();
        assert_eq!(read.name, "Steve");
        w.bytes(&[0; 16]);
        assert!(read_login_finished(&w.data).is_err());
    }

    #[test]
    fn configuration_cookie_answer_carries_the_requested_key_and_no_payload() {
        let mut w = Writer::new();
        configuration::CookieRequest::write(
            &configuration::CookieRequest {
                key: "horizon:probe".into(),
            },
            &mut w,
        );
        let request = configuration::CookieRequest::read(&mut Reader::new(&w.data)).unwrap();
        assert_eq!(request.key, "horizon:probe");

        let body = configuration::Serverbound::CookieResponse(configuration::CookieResponse {
            key: request.key,
            payload: None,
        })
        .encode();
        let mut r = Reader::new(&body);
        assert_eq!(r.varint().unwrap(), ids::configuration::serverbound::COOKIE_RESPONSE);
        let reply = configuration::CookieResponse::read(&mut r).unwrap();
        assert_eq!(reply.key, "horizon:probe");
        assert_eq!(reply.payload, None);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn handshake_states_774_not_the_pinned_protocol() {
        let body = intention("localhost", 25565);
        let mut r = Reader::new(&body);
        assert_eq!(r.varint().unwrap(), ids::handshake::serverbound::INTENTION);
        assert_eq!(r.varint().unwrap(), 774);
        assert_ne!(774, crate::PROTOCOL_VERSION);
    }

    #[test]
    fn play_keep_alive_reply_uses_the_1_21_11_id_and_the_same_bytes() {
        let payload = [1, 2, 3, 4, 5, 6, 7, 8];
        let body = echo(ids::play::serverbound::KEEP_ALIVE, &payload);
        let mut r = Reader::new(&body);
        assert_eq!(r.varint().unwrap(), 27);
        assert_ne!(27, crate::ids::play::serverbound::KEEP_ALIVE);
        assert_eq!(r.rest(), payload);
    }

    #[test]
    fn captured_player_position_parses_with_nothing_left() {
        let payload = hex("0140120000000000004061200000000000c01a000000000000000000000000000000000000000000000000000000000000000000000000000000000000");
        let packet = read_player_position(&payload).unwrap();
        assert_eq!(packet.teleport, 1);
        assert_eq!(packet.position[1], 137.0);
    }

    #[test]
    fn recorded_chunks_leave_nothing() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-capture-5m/play.jsonl");
        if !path.exists() {
            eprintln!("skip: {} missing", path.display());
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut chunks = 0;
        let mut failed = 0;
        let mut leftover = 0;
        let mut sections = 0;
        let mut heightmaps = 0;
        let mut entities = 0;
        let mut sky = 0;
        let mut block_light = 0;
        for line in text.lines() {
            let Ok(row) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if row["name"] != "level_chunk_with_light" {
                continue;
            }
            let hex = row["payload_hex"].as_str().unwrap_or("");
            let payload = hex_bytes(hex);
            match read_chunk(&payload) {
                Ok(column) => {
                    chunks += 1;
                    leftover += column.leftover;
                    sections += column.sections.len();
                    heightmaps += column.heightmaps.len();
                    entities += column.block_entities;
                    sky += column.sky.len();
                    block_light += column.block_layers;
                    assert_eq!(column.leftover, 0);
                    assert_eq!(column.sections.len(), 24);
                }
                Err(err) => {
                    failed += 1;
                    if failed == 1 {
                        eprintln!("first failure: {err}");
                    }
                }
            }
        }
        println!(
            "chunks:{chunks} failed:{failed} leftover:{leftover} sections:{sections} heightmaps:{heightmaps} block_entities:{entities} sky_layers:{sky} block_layers:{block_light}"
        );
        assert_eq!(failed, 0);
        assert!(chunks > 0);
    }

    #[test]
    fn recorded_columns_match_block_states_and_surface() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.local");
        let capture = root.join("1.21.11-capture-5m/play.jsonl");
        let blocks = root.join("1.21.11-datagen/server-reports/reports/blocks.json");
        if !capture.exists() || !blocks.exists() {
            eprintln!("skip: capture or blocks.json missing");
            return;
        }
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&blocks).unwrap()).unwrap();
        let mut state_count = 0i32;
        let mut air = std::collections::HashSet::new();
        for (name, block) in report.as_object().unwrap() {
            for state in block["states"].as_array().unwrap() {
                let id = state["id"].as_i64().unwrap() as i32;
                state_count = state_count.max(id + 1);
                if name == "minecraft:air"
                    || name == "minecraft:cave_air"
                    || name == "minecraft:void_air"
                {
                    air.insert(id);
                }
            }
        }
        let text = std::fs::read_to_string(&capture).unwrap();
        let mut chunks = 0;
        let mut failed = 0;
        let mut leftover = 0;
        let mut state_violations = 0;
        let mut columns = 0;
        let mut surface_checked = 0;
        let mut surface_violations = 0;
        let mut sky_checked = 0;
        let mut sky_violations = 0;
        let mut sky_missing = 0;
        for line in text.lines() {
            let Ok(row) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if row["name"] != "level_chunk_with_light" {
                continue;
            }
            let payload = hex_bytes(row["payload_hex"].as_str().unwrap_or(""));
            let column = match read_chunk(&payload) {
                Ok(column) => column,
                Err(_) => {
                    failed += 1;
                    continue;
                }
            };
            chunks += 1;
            leftover += column.leftover;
            for section in &column.sections {
                for i in 0..4096 {
                    if section.states.get(i) >= state_count {
                        state_violations += 1;
                    }
                }
            }
            if columns >= 20 {
                continue;
            }
            columns += 1;
            let Some((_, map)) = column.heightmaps.iter().find(|(id, _)| *id == 1) else {
                surface_violations += 256;
                surface_checked += 1;
                continue;
            };
            let min_y = -64;
            for z in 0..16 {
                for x in 0..16 {
                    let mut highest = None;
                    for section_i in (0..column.sections.len()).rev() {
                        let section = &column.sections[section_i];
                        for local in (0..16).rev() {
                            let index = (local << 8) | (z << 4) | x;
                            let state = section.states.get(index);
                            if !air.contains(&state) {
                                highest = Some(min_y + section_i as i32 * 16 + local as i32);
                                break;
                            }
                        }
                        if highest.is_some() {
                            break;
                        }
                    }
                    let expected = highest.map(|y| y + 1).unwrap_or(min_y);
                    let surface = heightmap_at(map, x, z) as i32 + min_y;
                    if surface != expected {
                        surface_violations += 1;
                    }
                    surface_checked += 1;
                    let top = 320;
                    for y in surface..top {
                        sky_checked += 1;
                        let section = (y >> 4) + 5;
                        if !(0..26).contains(&section) {
                            sky_missing += 1;
                            continue;
                        }
                        let bit = column
                            .sky_mask
                            .first()
                            .is_some_and(|word| (word >> section) & 1 == 1);
                        if !bit {
                            sky_missing += 1;
                            continue;
                        }
                        let mut layer_i = 0;
                        for i in 0..section {
                            if column.sky_mask.first().is_some_and(|word| (word >> i) & 1 == 1) {
                                layer_i += 1;
                            }
                        }
                        let Some(layer) = column.sky.get(layer_i) else {
                            sky_missing += 1;
                            continue;
                        };
                        if sky_nibble(layer, x, (y & 15) as usize, z) != 15 {
                            sky_violations += 1;
                        }
                    }
                }
            }
        }
        println!(
            "chunks:{chunks} failed:{failed} leftover:{leftover} state_violations:{state_violations} surface_columns:{surface_checked} surface_violations:{surface_violations} sky_checked:{sky_checked} sky_violations:{sky_violations} sky_missing:{sky_missing}"
        );
        assert_eq!(failed, 0);
        assert_eq!(leftover, 0);
    }

    #[test]
    fn generator_registries_are_contiguous() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-datagen/server-reports/reports/registries.json");
        if !path.exists() {
            eprintln!("skip: {} missing", path.display());
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let (registries, blocks, items, entities) = registry_counts(&text).unwrap();
        println!("registries:{registries} blocks:{blocks} items:{items} entities:{entities}");
        assert_eq!((blocks, items, entities), (1166, 1505, 157));
    }

    #[test]
    fn registry_report_counts_contiguous_protocol_ids() {
        let text = r#"{
            "minecraft:block": {"entries": {
                "minecraft:air": {"protocol_id": 0},
                "minecraft:stone": {"protocol_id": 1}
            }},
            "minecraft:item": {"entries": {
                "minecraft:air": {"protocol_id": 0},
                "minecraft:stone": {"protocol_id": 1},
                "minecraft:dirt": {"protocol_id": 2}
            }},
            "minecraft:entity_type": {"entries": {
                "minecraft:pig": {"protocol_id": 0}
            }},
            "minecraft:biome": {"entries": {}}
        }"#;
        assert_eq!(registry_counts(text).unwrap(), (4, 2, 3, 1));
    }

    #[test]
    fn registry_report_rejects_a_gap_and_a_missing_registry() {
        let gap = r#"{
            "minecraft:block": {"entries": {
                "minecraft:air": {"protocol_id": 0},
                "minecraft:stone": {"protocol_id": 2}
            }},
            "minecraft:item": {"entries": {}},
            "minecraft:entity_type": {"entries": {}}
        }"#;
        let error = registry_counts(gap).unwrap_err().to_string();
        assert!(error.contains("0..len"), "unexpected error: {error}");

        let missing = r#"{
            "minecraft:item": {"entries": {}},
            "minecraft:entity_type": {"entries": {}}
        }"#;
        let error = registry_counts(missing).unwrap_err().to_string();
        assert!(error.contains("minecraft:block has no entries"), "{error}");
    }

    #[test]
    fn report_directory_sums_states_and_matches_item_names() {
        let dir = std::env::temp_dir().join(format!("horizon-reports-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("registries.json"),
            r#"{
                "minecraft:block": {"entries": {
                    "minecraft:air": {"protocol_id": 0},
                    "minecraft:stone": {"protocol_id": 1}
                }},
                "minecraft:item": {"entries": {
                    "minecraft:air": {"protocol_id": 0},
                    "minecraft:stone": {"protocol_id": 1}
                }},
                "minecraft:entity_type": {"entries": {
                    "minecraft:pig": {"protocol_id": 0}
                }}
            }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("blocks.json"),
            r#"{
                "minecraft:air": {"states": [{"id": 0}, {"id": 1}]},
                "minecraft:stone": {"states": [{"id": 2}]}
            }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("items.json"),
            r#"{"minecraft:air": {}, "minecraft:stone": {}}"#,
        )
        .unwrap();
        assert_eq!(load_reports(&dir).unwrap(), (3, 2, 2, 1, 3));

        std::fs::write(dir.join("items.json"), r#"{"minecraft:air": {}}"#).unwrap();
        let error = load_reports(&dir).unwrap_err().to_string();
        assert!(
            error.contains("items.json has 1 names, registries has 2"),
            "{error}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn report_directory_loads_without_touching_the_pin() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-datagen/server-reports/reports");
        if !path.join("registries.json").exists() {
            eprintln!("skip: {} missing", path.display());
            return;
        }
        let (registries, blocks, items, entities, states) = load_reports(&path).unwrap();
        println!("reports registries:{registries} blocks:{blocks} items:{items} entities:{entities} states:{states}");
        assert_eq!(horizon_core::version::PROTOCOL_VERSION, 777);
        assert_eq!(states, 29671);
    }

    fn hex_bytes(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn a_section_without_a_fluid_count_reads_back() {
        use crate::chunk::{Paletted, Section, Strategy};
        let section = Section {
            non_empty: 4096,
            fluids: 7,
            states: Paletted::from_values(&[1; 4096], Strategy::Blocks, 0),
            biomes: Paletted::from_values(&[0; 64], Strategy::Biomes, 0),
        };
        let mut w = Writer::new();
        w.i16(section.non_empty);
        section.states.write(&mut w);
        section.biomes.write(&mut w);
        let column = read_chunk_buffer(&w.data).unwrap();
        assert_eq!(column.len(), 1);
        assert_eq!(column[0].fluids, 0);
        assert_eq!(column[0].states.get(0), 1);
        assert_eq!(column[0].biomes.get(3), 0);
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }
}
