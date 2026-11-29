//! Protocol 774 (1.21.11) as its own codec layer, for a 1.21.11 server without
//! the adapter in `crate::adapter`. Packet ids come from [`crate::v1_21_11_ids`]
//! and only packets whose *layout* changed between 1.21.11 and the pinned
//! release are rewritten; registry ids (block states, items, components) go
//! through untouched, because the client's own tables are the generator's
//! ([`crate::v1_21_11_ids`]).
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

use crate::{
    Result, State,
    adapter::ServerVersion,
    buf::{Codec, Opt, Reader, Writer},
    chunk::{Heightmaps, Layers, LightData, Paletted, Strategy},
    ids,
    packets::play,
    v1_21_11_ids as nids,
};

pub const PROTOCOL: i32 = nids::PROTOCOL;

const VERSION: ServerVersion = ServerVersion::V1_21_11;

mod serverbound;

fn to_u8(state: State) -> u8 {
    match state {
        State::Handshake => 0,
        State::Status => 1,
        State::Login => 2,
        State::Configuration => 3,
        State::Play => 4,
    }
}

fn from_u8(v: u8) -> State {
    match v {
        1 => State::Status,
        2 => State::Login,
        3 => State::Configuration,
        4 => State::Play,
        _ => State::Handshake,
    }
}

/// Writes what was read under the version's own structures back in its own numbers: the enum registries
/// (components, particles, serializers) go down again, the client's content tables untouched.
fn native_write() -> Option<crate::adapter::ids::Guard> {
    VERSION
        .ids()
        .map(|ids| crate::adapter::ids::renumbering(ids, crate::adapter::ids::Way::NativeWrite))
}

/// One connection's 1.21.11 states and layout conversions. Shared by a
/// connection's reader and writer.
pub struct Native774 {
    reading: AtomicU8,
    writing: AtomicU8,
    /// Whether the server checks accounts (the login hello's flag): 26.2 moved
    /// it from that packet into the play login.
    authenticates: AtomicBool,
    /// Entity types (pinned ids) by network id, for entity data laid out by type.
    kinds: Mutex<HashMap<i32, i32>>,
    uuids: Mutex<HashMap<i32, u128>>,
    /// Packets the translation made, for the client to read after the current one.
    incoming: Mutex<VecDeque<(i32, Vec<u8>)>>,
    /// Packet bodies to send right after the one being sent.
    outgoing: Mutex<Vec<Vec<u8>>>,
    /// Whether this session serves a 1.21.11 client, rather than joining a 1.21.11 server
    /// ([`Native774::server_session`]).
    server: AtomicBool,
    server_place: Mutex<serverbound::ServerPlace>,
}

impl Default for Native774 {
    fn default() -> Self {
        Self::new()
    }
}

impl Native774 {
    pub fn new() -> Self {
        Self {
            reading: AtomicU8::new(to_u8(State::Handshake)),
            writing: AtomicU8::new(to_u8(State::Handshake)),
            authenticates: AtomicBool::new(false),
            kinds: Mutex::new(HashMap::new()),
            uuids: Mutex::new(HashMap::new()),
            incoming: Mutex::new(VecDeque::new()),
            outgoing: Mutex::new(Vec::new()),
            server: AtomicBool::new(false),
            server_place: Mutex::new(serverbound::ServerPlace::default()),
        }
    }

    pub fn reading(&self) -> State {
        from_u8(self.reading.load(Ordering::Acquire))
    }

    pub fn writing(&self) -> State {
        from_u8(self.writing.load(Ordering::Acquire))
    }

    pub fn version(&self) -> ServerVersion {
        VERSION
    }

    /// Whether this session serves a 1.21.11 client (a server) rather than joining a 1.21.11
    /// server as a client: both directions move together with the connection's state, the
    /// serverbound direction read as a server reads it, the clientbound one written for the
    /// client ([`Self::serving_clientbound`]).
    pub fn is_server(&self) -> bool {
        self.server.load(Ordering::Acquire)
    }

    /// The same codec, serving a 1.21.11 client: [`ConnReader::recv`] takes what the client
    /// sent as its own serverbound layouts ([`Self::serverbound`], going up to the pinned
    /// structures). State changes of the handshake and the login/configuration acknowledgements
    /// move the reading side.
    pub fn server_session(self: &std::sync::Arc<Self>) -> std::sync::Arc<Self> {
        self.server.store(true, Ordering::Release);
        self.clone()
    }

    /// Move both directions to the login state, for a server that has taken a client's handshake and
    /// serves it from the login on.
    pub fn start_login(&self) {
        self.set_reading(State::Login);
        self.set_writing(State::Login);
    }

    /// The clientbound body a 1.21.11 client reads for the packet `body` (VarInt pinned id and
    /// payload) the server would send the pinned client. `None` when that client has no such
    /// packet, so the server sends nothing.
    pub fn serving_clientbound(&self, body: &[u8]) -> Result<Option<Vec<u8>>> {
        let state = self.writing();
        let mut r = Reader::new(body);
        let id = r.varint()?;
        let payload = r.rest();
        // The pinned release split arm swings into their own packet; 1.21.11
        // sends them as `animate` actions 0 and 3.
        if state == State::Play && id == ids::play::clientbound::SWING_ANIMATION {
            let Some(animate) = VERSION.clientbound_id_down(state, ids::play::clientbound::ANIMATE)
            else {
                return Ok(None);
            };
            let mut w = Writer::new();
            w.varint(animate);
            w.bytes(&swing_to_client(payload)?);
            return Ok(Some(w.data));
        }
        let Some(old) = VERSION.clientbound_id_down(state, id) else {
            return Ok(None);
        };
        // 1.21.11's equipment enum stops at BODY (6): the saddle slot (7) the
        // pinned release added does not exist there. A saddled mount's
        // equipment, sent whole or in part, loses that slot; a packet carrying
        // only it is not sent at all.
        if state == State::Play && id == ids::play::clientbound::SET_EQUIPMENT {
            let mut e = {
                let _pinned = crate::adapter::ids::pinned();
                play::SetEquipment::read(&mut Reader::new(payload))?
            };
            e.slots.retain(|(slot, _)| *slot != 7);
            if e.slots.is_empty() {
                return Ok(None);
            }
            let body = {
                let _write = native_write();
                let mut w = Writer::new();
                play::SetEquipment::write(&e, &mut w);
                w.data
            };
            let mut w = Writer::new();
            w.varint(old);
            w.bytes(&body);
            return Ok(Some(w.data));
        }
        // The server's writing side moves with what it tells the client.
        match (state, id) {
            (State::Login, ids::login::clientbound::LOGIN_FINISHED) => {
                self.set_writing(State::Configuration)
            }
            (State::Configuration, ids::configuration::clientbound::FINISH_CONFIGURATION) => {
                self.set_writing(State::Play)
            }
            (State::Play, ids::play::clientbound::START_CONFIGURATION) => {
                self.set_writing(State::Configuration)
            }
            _ => {}
        }
        if state == State::Play && id == ids::play::clientbound::PLAYER_POSITION {
            self.server_place
                .lock()
                .unwrap()
                .pending
                .push_back(play::PlayerPosition::read(&mut Reader::new(payload))?);
        }
        // The client's own content tables make the values say what they mean; only the structures
        // whose layouts differ are rewritten, in 1.21.11's numbering.
        let payload = {
            let _pinned = crate::adapter::ids::pinned();
            self.clientbound_to_client(state, id, payload)?
        };
        let mut w = Writer::new();
        w.varint(old);
        w.bytes(&payload);
        Ok(Some(w.data))
    }

    /// A pinned clientbound payload as a 1.21.11 client reads it: the inverse of
    /// [`Self::convert_clientbound`] where the layouts differ, as they were before the pinned
    /// release changed them.
    fn clientbound_to_client(&self, state: State, id: i32, payload: &[u8]) -> Result<Vec<u8>> {
        use ids::play::clientbound as cb;
        let body = match (state, id) {
            // The session id after the profile is the pinned release's; 1.21.11 has none.
            (State::Login, ids::login::clientbound::LOGIN_FINISHED) => {
                if payload.len() < 16 {
                    return Err(crate::Error::new(
                        "login finished shorter than its session id",
                    ));
                }
                payload[..payload.len() - 16].to_vec()
            }
            (State::Play, cb::LOGIN) => login_to_client(payload)?,
            (State::Play, cb::RESPAWN) => respawn_to_client(payload)?,
            (State::Play, cb::SET_PLAYER_TEAM) => team_to_client(payload)?,
            (State::Play, cb::SET_TIME) => set_time_to_client(payload)?,
            (State::Play, cb::LEVEL_CHUNK_WITH_LIGHT) => chunk_to_client(payload)?,
            (State::Play, cb::LIGHT_UPDATE) => light_update_to_client(payload)?,
            (State::Play, cb::SET_ENTITY_DATA) => self.entity_data_to_client(payload)?,
            // The pinned release sends the kind as an id in its own table; 1.21.11 a counted VarInt.
            (State::Play, cb::ADD_ENTITY) => {
                let mut r = Reader::new(payload);
                let entity = r.varint()?;
                let uuid = r.uuid()?;
                let kind = r.varint()?;
                // Content uses this server profile's registry. Only the metadata layout's
                // classification needs the shared enum's counterpart; the wire keeps its id.
                let pinned_kind = VERSION
                    .ids()
                    .and_then(|ids| ids.entity_type.up(kind))
                    .unwrap_or(kind);
                self.kinds.lock().unwrap().insert(entity, pinned_kind);
                self.uuids.lock().unwrap().insert(entity, uuid);
                let mut w = Writer::new();
                w.varint(entity);
                w.uuid(uuid);
                w.varint(kind);
                w.bytes(r.rest());
                w.data
            }
            (State::Play, cb::REMOVE_ENTITIES) => {
                let mut r = Reader::new(payload);
                let n = r.count(r.remaining())?;
                let mut kinds = self.kinds.lock().unwrap();
                let mut uuids = self.uuids.lock().unwrap();
                for _ in 0..n {
                    let entity = r.varint()?;
                    kinds.remove(&entity);
                    uuids.remove(&entity);
                }
                payload.to_vec()
            }
            (State::Play, cb::MOVE_ENTITY_POS) => move_entity_to_client(payload, true, false)?,
            (State::Play, cb::MOVE_ENTITY_POS_ROT) => move_entity_to_client(payload, true, true)?,
            (State::Play, cb::MOVE_ENTITY_ROT) => move_entity_to_client(payload, false, true)?,
            (State::Play, cb::ENTITY_POSITION_SYNC) => position_sync_to_client(payload)?,
            (State::Play, cb::LEVEL_PARTICLES) => particles_to_client(payload)?,
            // The pinned release tells whether the sound plays; 1.21.11 always plays it.
            (State::Play, cb::EXPLODE) => {
                let mut packet = play::Explode::read(&mut Reader::new(payload))?;
                if !packet.play_sound {
                    packet.sound = (-1, Some(("minecraft:intentionally_empty".into(), None)));
                }
                let mut w = Writer::new();
                let _write = native_write();
                play::Explode::write(&packet, &mut w);
                w.data.pop();
                w.data
            }
            (State::Play, cb::UPDATE_ADVANCEMENTS) => advancements_to_client(payload)?,
            (State::Play, cb::ANIMATE) => animate_to_client(payload)?,
            // Item stacks carry the pinned ids: the 1.21.11 client gets its own back.
            (
                State::Play,
                id @ (cb::CONTAINER_SET_CONTENT
                | cb::CONTAINER_SET_SLOT
                | cb::SET_CURSOR_ITEM
                | cb::SET_PLAYER_INVENTORY
                | cb::SET_EQUIPMENT
                | cb::MERCHANT_OFFERS
                | cb::RECIPE_BOOK_ADD
                | cb::PLACE_GHOST_RECIPE),
            ) => self.content_to_server(id, payload)?,
            _ => payload.to_vec(),
        };
        Ok(body)
    }

    /// A pinned packet whose item stacks are the pinned ones, written with the client's ids.
    fn content_to_server(&self, id: i32, payload: &[u8]) -> Result<Vec<u8>> {
        let packet = {
            let _pinned = crate::adapter::ids::pinned();
            play::Clientbound::decode(id, payload)?
        };
        let body = {
            let _write = native_write();
            let encoded = packet.encode();
            let mut r = Reader::new(&encoded);
            r.varint()?;
            r.rest().to_vec()
        };
        Ok(body)
    }

    /// Entity data of an AgeableMob with the entry 26.1 inserted after the baby
    /// flag (16) moved back out, as 1.21.11 laid it out.
    fn entity_data_to_client(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let mut p = play::SetEntityData::read(&mut Reader::new(payload))?;
        let kind = self.kinds.lock().unwrap().get(&p.id).copied();
        if kind.is_some_and(|kind| crate::adapter::AGEABLE_1_21_11.contains(&kind)) {
            for (index, _, _) in &mut p.values {
                if *index >= 18 {
                    *index -= 1;
                }
            }
        }
        let _write = native_write();
        let mut w = Writer::new();
        play::SetEntityData::write(&p, &mut w);
        Ok(w.data)
    }

    fn set_reading(&self, state: State) {
        self.reading.store(to_u8(state), Ordering::Release);
    }

    fn set_writing(&self, state: State) {
        self.writing.store(to_u8(state), Ordering::Release);
    }

    /// A packet the translation made that the client reads next (pinned id).
    pub fn next_incoming(&self) -> Option<(i32, Vec<u8>)> {
        self.incoming.lock().unwrap().pop_front()
    }

    /// Bodies the translation added after the packet just sent.
    pub fn take_outgoing(&self) -> Vec<Vec<u8>> {
        std::mem::take(&mut *self.outgoing.lock().unwrap())
    }

    /// A packet body from the server (VarInt id + 1.21.11 payload), as the
    /// pinned client reads it. `None`: the pinned client has no such packet.
    pub fn clientbound(&self, id: i32, payload: &[u8]) -> Result<Option<(i32, Vec<u8>)>> {
        // The client reads 1.21.11's structures with its own tables: the version's quirks, items and
        // other content tables numbered as it sent them, the codecs' own enum registries pinned.
        if let Some(ids) = VERSION.ids() {
            crate::adapter::ids::renumbering(ids, crate::adapter::ids::Way::Native).keep();
        }
        let state = self.reading();
        let Some(pinned) = VERSION.clientbound_id(state, id) else {
            return Ok(None);
        };
        self.transition_reading(state, pinned);
        if state == State::Login
            && pinned == ids::login::clientbound::HELLO
            && let Ok(crate::packets::login::Clientbound::Hello(hello)) =
                crate::packets::login::Clientbound::decode(pinned, payload)
        {
            self.authenticates
                .store(hello.should_authenticate, Ordering::Release);
        }
        match self.convert_clientbound(state, pinned, payload) {
            Ok((pinned, body)) => Ok(Some((pinned, body))),
            Err(e) => {
                // As with the adapter: a packet the translation can't read goes
                // on as it came, for the client's own reader to report or skip.
                log::warn!("Horizon: could not translate 1.21.11 {state:?} packet {id}: {e}");
                Ok(Some((pinned, payload.to_vec())))
            }
        }
    }

    fn transition_reading(&self, state: State, pinned: i32) {
        match (state, pinned) {
            (State::Login, ids::login::clientbound::LOGIN_FINISHED) => {
                self.set_reading(State::Configuration)
            }
            (State::Configuration, ids::configuration::clientbound::FINISH_CONFIGURATION) => {
                self.set_reading(State::Play)
            }
            (State::Play, ids::play::clientbound::START_CONFIGURATION) => {
                self.set_reading(State::Configuration)
            }
            _ => {}
        }
    }

    fn convert_clientbound(
        &self,
        state: State,
        pinned: i32,
        payload: &[u8],
    ) -> Result<(i32, Vec<u8>)> {
        use ids::play::clientbound as cb;
        let body = match (state, pinned) {
            // 26.2 adds the session's id after the profile; 1.21.11 has none to give.
            (State::Login, ids::login::clientbound::LOGIN_FINISHED) => {
                let mut body = payload.to_vec();
                body.extend_from_slice(&[0; 16]);
                body
            }
            // The world clocks 26.1 syncs as a registry; 1.21.11 keeps the day
            // time in `set_time`, so the registry arrives just before the phase ends.
            (State::Configuration, ids::configuration::clientbound::FINISH_CONFIGURATION) => {
                self.incoming
                    .lock()
                    .unwrap()
                    .push_back((pinned, payload.to_vec()));
                return Ok((
                    ids::configuration::clientbound::REGISTRY_DATA,
                    crate::adapter::world_clocks_1_21_11(),
                ));
            }
            (State::Play, cb::LOGIN) => login(payload, self.authenticates.load(Ordering::Acquire))?,
            (State::Play, cb::RESPAWN) => respawn(payload)?,
            (State::Play, cb::SET_PLAYER_TEAM) => team(payload)?,
            (State::Play, cb::SET_TIME) => set_time(payload)?,
            (State::Play, cb::LEVEL_CHUNK_WITH_LIGHT) => chunk(payload)?,
            (State::Play, cb::LIGHT_UPDATE) => light_update(payload)?,
            (State::Play, cb::SET_ENTITY_DATA) => self.entity_data(payload)?,
            (State::Play, cb::ADD_ENTITY) => {
                let mut r = Reader::new(payload);
                let entity = r.varint()?;
                let uuid = r.uuid()?;
                let kind = r.varint()?;
                self.uuids.lock().unwrap().insert(entity, uuid);
                if let Some(ids) = VERSION.ids()
                    && let Some(kind) = ids.entity_type.up(kind)
                {
                    self.kinds.lock().unwrap().insert(entity, kind);
                }
                payload.to_vec()
            }
            (State::Play, cb::REMOVE_ENTITIES) => {
                let mut r = Reader::new(payload);
                let n = r.count(r.remaining())?;
                let mut kinds = self.kinds.lock().unwrap();
                let mut uuids = self.uuids.lock().unwrap();
                for _ in 0..n {
                    let entity = r.varint()?;
                    kinds.remove(&entity);
                    uuids.remove(&entity);
                }
                payload.to_vec()
            }
            (State::Play, cb::MOVE_ENTITY_POS) => move_entity(payload, true, false)?,
            (State::Play, cb::MOVE_ENTITY_POS_ROT) => move_entity(payload, true, true)?,
            (State::Play, cb::MOVE_ENTITY_ROT) => move_entity(payload, false, true)?,
            (State::Play, cb::ENTITY_POSITION_SYNC) => position_sync(payload)?,
            (State::Play, cb::LEVEL_PARTICLES) => particles(payload)?,
            // 26.3 tells whether the sound plays; 1.21.11 always plays it.
            (State::Play, cb::EXPLODE) => {
                let mut body = payload.to_vec();
                body.push(1);
                body
            }
            (State::Play, cb::UPDATE_ADVANCEMENTS) => advancements(payload)?,
            (State::Play, cb::ANIMATE) => return animate(payload),
            _ => payload.to_vec(),
        };
        Ok((pinned, body))
    }

    /// Entity data of an AgeableMob moves past the entry 26.1 inserted after
    /// the baby flag (16).
    fn entity_data(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let mut p = play::SetEntityData::read(&mut Reader::new(payload))?;
        let kind = self.kinds.lock().unwrap().get(&p.id).copied();
        if kind.is_some_and(|kind| crate::adapter::AGEABLE_1_21_11.contains(&kind)) {
            for (index, _, _) in &mut p.values {
                if *index >= 17 {
                    *index += 1;
                }
            }
        }
        let _write = native_write();
        let mut w = Writer::new();
        play::SetEntityData::write(&p, &mut w);
        Ok(w.data)
    }

    /// A packet body the client sends (VarInt pinned id + payload), as the
    /// 1.21.11 server reads it. `None`: that server has no such packet, so
    /// nothing is sent.
    pub fn serverbound(&self, body: &[u8]) -> Result<Option<Vec<u8>>> {
        if self.is_server() {
            return self.serving_serverbound(body);
        }
        // A client session sends its serverbound packets from the state it writes in; a server
        // session reads the client's from the state it reads in.
        let server = self.is_server();
        let state = if server {
            self.reading()
        } else {
            self.writing()
        };
        let advance = |state: State| {
            if server {
                self.set_reading(state)
            } else {
                self.set_writing(state)
            }
        };
        let mut r = Reader::new(body);
        let id = r.varint()?;
        let payload = r.rest();
        match (state, id) {
            (State::Handshake, ids::handshake::serverbound::INTENTION) => {
                return self.intention(payload).map(Some);
            }
            (State::Login, ids::login::serverbound::LOGIN_ACKNOWLEDGED) => {
                advance(State::Configuration)
            }
            (State::Configuration, ids::configuration::serverbound::FINISH_CONFIGURATION) => {
                advance(State::Play)
            }
            (State::Play, ids::play::serverbound::CONFIGURATION_ACKNOWLEDGED) => {
                advance(State::Configuration)
            }
            _ => {}
        }
        let converted = match (state, id) {
            // 1.21.11 acknowledges a teleport by its id alone.
            (State::Play, ids::play::serverbound::ACCEPT_TELEPORTATION) => {
                let mut r = Reader::new(payload);
                let mut w = Writer::new();
                w.varint(r.varint()?);
                Some((nids::play::serverbound::ACCEPT_TELEPORTATION, w.data))
            }
            // 26.3 inserted CHANGE_DESTROY_DIRECTION at 1; 1.21.11 has no such action.
            (State::Play, ids::play::serverbound::PLAYER_ACTION) => {
                let mut r = Reader::new(payload);
                let action = match r.varint()? {
                    0 => 0,
                    1 => return Ok(None),
                    n => n - 1,
                };
                let mut w = Writer::new();
                w.varint(action);
                w.bytes(r.rest());
                Some((nids::play::serverbound::PLAYER_ACTION, w.data))
            }
            (State::Play, ids::play::serverbound::CLIENT_COMMAND) => {
                let mut r = Reader::new(payload);
                let action = r.varint()?;
                if action == 2 {
                    return Ok(None);
                }
                let mut w = Writer::new();
                w.varint(action);
                Some((nids::play::serverbound::CLIENT_COMMAND, w.data))
            }
            (State::Play, ids::play::serverbound::INTERACT) => {
                let ((id, body), then) = interact(payload)?;
                self.outgoing.lock().unwrap().push(then);
                Some((id, body))
            }
            (State::Play, ids::play::serverbound::ATTACK) => Some(attack(payload)?),
            // 26.3's punch took over 1.21.11's swing of the main hand.
            (State::Play, ids::play::serverbound::PUNCH) => {
                let mut w = Writer::new();
                w.varint(0);
                Some((nids::play::serverbound::SWING, w.data))
            }
            (State::Play, ids::play::serverbound::SIGN_UPDATE) => {
                Some((nids::play::serverbound::SIGN_UPDATE, sign_update(payload)?))
            }
            // Item stacks carry the codecs' enum registries (data components), which the client
            // numbers as the pin does: read them pinned, write them in 1.21.11's own numbers.
            (
                State::Play,
                id @ (ids::play::serverbound::SET_CREATIVE_MODE_SLOT
                | ids::play::serverbound::CONTAINER_CLICK),
            ) => {
                let packet = {
                    // The client encodes with its own tables: pinned numbers, whatever context the
                    // thread that handed the body over happens to carry.
                    let _pinned = crate::adapter::ids::pinned();
                    play::Serverbound::decode(id, payload)?
                };
                let body = {
                    let _write = native_write();
                    let encoded = packet.encode();
                    let mut r = Reader::new(&encoded);
                    r.varint()?;
                    r.rest().to_vec()
                };
                let Some(old) = VERSION.serverbound_id(state, id) else {
                    return Ok(None);
                };
                Some((old, body))
            }
            (State::Play, ids::play::serverbound::SPECTATOR_ACTION) => {
                let Some(target) = <crate::buf::OptVarInt>::read(&mut Reader::new(payload))? else {
                    return Ok(None);
                };
                let uuid = {
                    let uuids = self.uuids.lock().unwrap();
                    uuids.get(&target).copied()
                };
                let Some(uuid) = uuid else {
                    return Ok(None);
                };
                let mut w = Writer::new();
                w.uuid(uuid);
                Some((nids::play::serverbound::TELEPORT_TO_ENTITY, w.data))
            }
            _ => None,
        };
        let (old, payload) = match converted {
            Some((old, payload)) => (old, payload),
            None => {
                let Some(old) = VERSION.serverbound_id(state, id) else {
                    return Ok(None);
                };
                (old, payload.to_vec())
            }
        };
        let mut w = Writer::new();
        w.varint(old);
        w.bytes(&payload);
        Ok(Some(w.data))
    }

    /// The handshake states this server's protocol, and its intent moves both
    /// directions on.
    fn intention(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let mut r = Reader::new(payload);
        let protocol = r.varint()?;
        let host = r.string(255)?;
        let port = r.u16()?;
        let intent = r.varint()?;
        let next = if intent == crate::packets::handshake::STATUS {
            State::Status
        } else {
            State::Login
        };
        self.set_writing(next);
        self.set_reading(next);
        let mut w = Writer::new();
        w.varint(nids::handshake::serverbound::INTENTION);
        // A client states 774 to the server; a server passes the protocol the client stated.
        w.varint(if self.is_server() { protocol } else { PROTOCOL });
        w.string(&host);
        w.u16(port);
        w.varint(intent);
        Ok(w.data)
    }
}

/// 1.21.11's CommonPlayerSpawnInfo: the game types as bytes, -1 for none.
fn spawn_info(r: &mut Reader) -> Result<play::SpawnInfo> {
    let dimension_type = r.varint()?;
    let dimension = r.string(32767)?;
    let seed = r.i64()?;
    let game_type = i32::from(r.i8()?);
    let previous = r.i8()?;
    let debug = r.bool()?;
    let flat = r.bool()?;
    let last_death = <Opt<play::GlobalPos>>::read(r)?;
    Ok(play::SpawnInfo {
        dimension_type,
        dimension,
        seed,
        game_type,
        previous_game_type: (previous >= 0).then_some(i32::from(previous)),
        debug,
        flat,
        last_death,
        portal_cooldown: r.varint()?,
        sea_level: r.varint()?,
    })
}

fn login(payload: &[u8], authenticates: bool) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let player_id = r.i32()?;
    let hardcore = r.bool()?;
    let n = r.count(r.remaining())?;
    let mut levels = Vec::with_capacity(n);
    for _ in 0..n {
        levels.push(r.string(32767)?);
    }
    let max_players = r.varint()?;
    let chunk_radius = r.varint()?;
    let simulation_distance = r.varint()?;
    let reduced_debug_info = r.bool()?;
    let show_death_screen = r.bool()?;
    let limited_crafting = r.bool()?;
    let spawn = spawn_info(&mut r)?;
    let online_mode = r.bool()?;
    let mut w = Writer::new();
    play::Login::write(
        &play::Login {
            player_id,
            hardcore,
            levels,
            max_players,
            chunk_radius,
            simulation_distance,
            reduced_debug_info,
            show_death_screen,
            limited_crafting,
            spawn,
            online_mode,
            enforces_secure_chat: authenticates,
        },
        &mut w,
    );
    Ok(w.data)
}

fn respawn(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let spawn = spawn_info(&mut r)?;
    let keep = r.i8()?;
    let mut w = Writer::new();
    play::Respawn::write(&play::Respawn { spawn, keep }, &mut w);
    Ok(w.data)
}

/// 1.21.11's team parameters: name, options, visibility, collision, colour as a
/// ChatFormatting (RESET for none), prefix, suffix. The pinned release sends
/// name, prefix, suffix, visibility, collision, an optional colour and the
/// options last.
fn team(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.string(&r.string(32767)?);
    let method = r.i8()?;
    w.i8(method);
    if method == 0 || method == 2 {
        let name = r.nbt()?;
        let options = r.i8()?;
        let visibility = r.varint()?;
        let collision = r.varint()?;
        let color = r.varint()?;
        let prefix = r.nbt()?;
        let suffix = r.nbt()?;
        w.nbt(&name);
        w.nbt(&prefix);
        w.nbt(&suffix);
        w.varint(visibility);
        w.varint(collision);
        <Opt<crate::buf::VarInt>>::write(&(0..16).contains(&color).then_some(color), &mut w);
        w.i8(options);
    }
    w.bytes(r.rest());
    Ok(w.data)
}

/// 1.21.11 sends the game time, the day time and whether the day time runs;
/// the pinned release the game time and a state per world clock. The day time
/// becomes the overworld clock's (id 0 in `world_clocks_1_21_11`), standing
/// still when it doesn't run.
fn set_time(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let game_time = r.i64()?;
    let day_time = r.i64()?;
    let ticking = r.bool()?;
    let mut w = Writer::new();
    play::SetTime::write(
        &play::SetTime {
            game_time,
            clocks: vec![play::ClockState {
                clock: 0,
                total_ticks: day_time,
                partial_tick: 0.0,
                rate: if ticking { 1.0 } else { 0.0 },
            }],
        },
        &mut w,
    );
    Ok(w.data)
}

/// 1.21.11's sections hold the non-empty block count, then the states and
/// biomes; the pinned release adds the fluid count after the block count and
/// packs the states at its own global width (16 bits, against 1.21.11's 15).
fn chunk(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let x = r.i32()?;
    let z = r.i32()?;
    let heightmaps = Heightmaps::read(&mut r)?;
    let buffer = r.byte_array(r.remaining())?;
    let block_entities = <crate::buf::List<crate::chunk::BlockEntityInfo>>::read(&mut r)?;
    let light = light_data(&mut r)?;
    let mut sections = Reader::new(&buffer);
    let mut out = Vec::new();
    while sections.remaining() > 0 {
        let non_empty = sections.i16()?;
        let states = Paletted::read(&mut sections, Strategy::Blocks, 0)?;
        let biomes = Paletted::read(&mut sections, Strategy::Biomes, 0)?;
        out.push(crate::chunk::Section {
            non_empty,
            fluids: 0,
            states: states_up(&states, 16),
            biomes,
        });
    }
    let mut w = Writer::new();
    play::LevelChunkWithLight::write(
        &play::LevelChunkWithLight {
            x,
            z,
            chunk: crate::chunk::ChunkData {
                heightmaps,
                buffer: crate::chunk::ChunkData::from_sections(&out),
                block_entities,
            },
            light,
        },
        &mut w,
    );
    Ok(w.data)
}

/// The section's states packed for the pinned palette width. A palette is laid
/// out alike; the global palette has to be repacked.
fn states_up(states: &Paletted, bits: u8) -> Paletted {
    if !states.palette.is_empty() {
        return states.clone();
    }
    let values: Vec<i32> = (0..crate::chunk::BLOCKS).map(|i| states.get(i)).collect();
    Paletted::from_values(&values, Strategy::Blocks, bits)
}

fn light_update(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let x = r.varint()?;
    let z = r.varint()?;
    let light = light_data(&mut r)?;
    let mut w = Writer::new();
    play::LightUpdate::write(&play::LightUpdate { x, z, light }, &mut w);
    Ok(w.data)
}

/// 1.21.11's four light masks are `BitSet.toLongArray` (a VarInt count of
/// longs); the pinned release sends `toByteArray`, the same bits as
/// little-endian bytes without trailing zeros.
fn light_data(r: &mut Reader) -> Result<LightData> {
    fn mask(r: &mut Reader) -> Result<Vec<u8>> {
        let longs = r.long_array()?;
        let mut bytes: Vec<u8> = longs.iter().flat_map(|l| l.to_le_bytes()).collect();
        let len = bytes.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        bytes.truncate(len);
        Ok(bytes)
    }
    let sky_mask = mask(r)?;
    let block_mask = mask(r)?;
    let empty_sky_mask = mask(r)?;
    let empty_block_mask = mask(r)?;
    let sky = Layers::read(r)?;
    let block = Layers::read(r)?;
    Ok(LightData {
        sky_mask,
        block_mask,
        empty_sky_mask,
        empty_block_mask,
        sky,
        block,
    })
}

/// 1.21.11 sends a move as three Short deltas (1/4096 of a block) then
/// on-ground, and a turn as the two angles then on-ground; the pinned release
/// packs on-ground with the delta's step count and sends it before the angles.
fn move_entity(payload: &[u8], pos: bool, rot: bool) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let delta = if pos {
        Some(play::VecDelta::Linear([r.i16()?, r.i16()?, r.i16()?]))
    } else {
        None
    };
    let rotation = if rot { Some((r.i8()?, r.i8()?)) } else { None };
    let on_ground = r.bool()?;
    let m = play::MoveEntity {
        id,
        delta,
        rotation,
        on_ground,
    };
    let mut w = Writer::new();
    match (pos, rot) {
        (true, false) => play::MoveEntityPos::write(&play::MoveEntityPos(m), &mut w),
        (true, true) => play::MoveEntityPosRot::write(&play::MoveEntityPosRot(m), &mut w),
        _ => play::MoveEntityRot::write(&play::MoveEntityRot(m), &mut w),
    }
    Ok(w.data)
}

/// 1.21.11: the entity, position, motion, the two angles, on-ground. The
/// pinned release sends where it goes as a path, then the angles; the motion
/// is no longer sent.
fn position_sync(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let position = [r.f64()?, r.f64()?, r.f64()?];
    let _motion = [r.f64()?, r.f64()?, r.f64()?];
    let yaw = r.f32()?;
    let pitch = r.f32()?;
    let on_ground = r.bool()?;
    let mut w = Writer::new();
    play::EntityPositionSync::write(
        &play::EntityPositionSync {
            id,
            path: play::PositionPath::Linear(position),
            yaw,
            pitch,
            on_ground,
        },
        &mut w,
    );
    Ok(w.data)
}

/// 1.21.11 lays particles out as 26.2 does: flags, position, spread, one max
/// speed, an Int count, then the particle. The pinned release sends the
/// particle first, a speed per axis, a VarInt count and how the spread is drawn.
fn particles(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let override_limiter = r.bool()?;
    let always_show = r.bool()?;
    let pos = [r.f64()?, r.f64()?, r.f64()?];
    let dist = [r.f32()?, r.f32()?, r.f32()?];
    let speed = r.f32()?;
    let count = r.i32()?;
    let particle = crate::entity_data::Particle::read(&mut r)?;
    let _write = native_write();
    let mut w = Writer::new();
    play::LevelParticles::write(
        &play::LevelParticles {
            particle,
            override_limiter,
            always_show,
            pos,
            dist,
            max_speed: [speed; 3],
            count,
            randomization: 0,
        },
        &mut w,
    );
    Ok(w.data)
}

/// 1.21.11's animate swings hands too (0 main, 3 off), which the pinned release
/// sends as `swing_animation`; the others were renumbered (wake up 2 -> 0,
/// critical hits 4, 5 -> 1, 2).
fn animate(payload: &[u8]) -> Result<(i32, Vec<u8>)> {
    use ids::play::clientbound as cb;
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let action = r.u8()?;
    let mut w = Writer::new();
    if action == 0 || action == 3 {
        // A plain swing: SwingAnimationType WHACK over the default 6 ticks.
        play::SwingAnimation::write(
            &play::SwingAnimation {
                id,
                hand: i32::from(action == 3),
                kind: 1,
                duration: 6,
            },
            &mut w,
        );
        return Ok((cb::SWING_ANIMATION, w.data));
    }
    let action = match action {
        2 => 0,
        4 => 1,
        5 => 2,
        other => other,
    };
    w.varint(id);
    w.u8(action);
    Ok((cb::ANIMATE, w.data))
}

/// 1.21.11 keeps an advancement's tab position in its display (two floats after
/// the background); the pinned release sends it after the whole advancement,
/// displayed or not. What follows the added advancements is unchanged. The
/// display's text and icon are copied as they came: 1.21.11's own structures,
/// which is what the client reads them with, and re-encoding an icon's
/// components would not keep their length.
fn advancements(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.bool(r.bool()?);
    let n = r.count(r.remaining())?;
    w.varint(n as i32);
    // The bytes just read, for a part the rewrite only moves around.
    let taken = |r: &Reader, from: usize| -> Vec<u8> {
        let to = payload.len() - r.remaining();
        payload[from..to].to_vec()
    };
    for _ in 0..n {
        w.string(&r.string(32767)?);
        let parent = r.bool()?;
        w.bool(parent);
        if parent {
            w.string(&r.string(32767)?);
        }
        let mut position = (0.0, 0.0);
        let display = r.bool()?;
        w.bool(display);
        if display {
            let start = payload.len() - r.remaining();
            r.nbt()?;
            w.bytes(&taken(&r, start));
            let start = payload.len() - r.remaining();
            r.nbt()?;
            w.bytes(&taken(&r, start));
            let start = payload.len() - r.remaining();
            crate::item::Template::read(&mut r)?;
            w.bytes(&taken(&r, start));
            w.varint(r.varint()?);
            let flags = r.i32()?;
            w.i32(flags);
            if flags & 1 != 0 {
                w.string(&r.string(32767)?);
            }
            position = (r.f32()?, r.f32()?);
        }
        let groups = r.count(r.remaining())?;
        w.varint(groups as i32);
        for _ in 0..groups {
            let k = r.count(r.remaining())?;
            w.varint(k as i32);
            for _ in 0..k {
                w.string(&r.string(32767)?);
            }
        }
        w.bool(r.bool()?);
        w.f32(position.0);
        w.f32(position.1);
    }
    w.bytes(r.rest());
    Ok(w.data)
}

/// The client's interact (entity, hand, where on it, sneaking) is 1.21.11's
/// INTERACT_AT (action 2: the point as floats, then the hand), followed by
/// INTERACT (action 0: the hand), as vanilla 1.21.11 did.
fn interact(payload: &[u8]) -> Result<((i32, Vec<u8>), Vec<u8>)> {
    let mut r = Reader::new(payload);
    let entity = r.varint()?;
    let hand = r.varint()?;
    let at = crate::buf::LpVec3::read(&mut r)?;
    let sneaking = r.bool()?;
    let mut first = Writer::new();
    first.varint(entity);
    first.varint(2);
    at.iter().for_each(|v| first.f32(*v as f32));
    first.varint(hand);
    first.bool(sneaking);
    let mut then = Writer::new();
    then.varint(nids::play::serverbound::INTERACT);
    then.varint(entity);
    then.varint(0);
    then.varint(hand);
    then.bool(sneaking);
    Ok(((nids::play::serverbound::INTERACT, first.data), then.data))
}

fn attack(payload: &[u8]) -> Result<(i32, Vec<u8>)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.varint(r.varint()?);
    w.varint(1);
    w.bool(false);
    Ok((nids::play::serverbound::INTERACT, w.data))
}

/// 1.21.11's sign_update payload: position, side, four lines. The pinned release
/// sends the side after the lines as a VarInt, which for 0 and 1 is one byte
/// equal to the boolean.
fn sign_update(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let mut lines = Vec::with_capacity(4);
    for _ in 0..4 {
        lines.push(r.string(384)?);
    }
    let front = r.varint()? == 1;
    let mut w = Writer::new();
    w.i64(pos);
    w.bool(front);
    for line in &lines {
        w.string(line);
    }
    Ok(w.data)
}

/// A pinned CommonPlayerSpawnInfo as a 1.21.11 client reads it: the game types
/// as bytes (0xFF for none), and the portal cooldown and sea level after, which
/// the pinned release keeps in the same place. The rest is laid out alike.
fn spawn_info_to_client(spawn: &play::SpawnInfo, w: &mut Writer) {
    w.varint(spawn.dimension_type);
    w.string(&spawn.dimension);
    w.i64(spawn.seed);
    w.i8(spawn.game_type as i8);
    w.i8(spawn.previous_game_type.map_or(-1, |t| t as i8));
    w.bool(spawn.debug);
    w.bool(spawn.flat);
    <Opt<play::GlobalPos>>::write(&spawn.last_death, w);
    w.varint(spawn.portal_cooldown);
    w.varint(spawn.sea_level);
}

fn login_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::Login::read(&mut Reader::new(payload))?;
    let mut w = Writer::new();
    w.i32(p.player_id);
    w.bool(p.hardcore);
    w.varint(p.levels.len() as i32);
    for level in &p.levels {
        w.string(level);
    }
    w.varint(p.max_players);
    w.varint(p.chunk_radius);
    w.varint(p.simulation_distance);
    w.bool(p.reduced_debug_info);
    w.bool(p.show_death_screen);
    w.bool(p.limited_crafting);
    spawn_info_to_client(&p.spawn, &mut w);
    w.bool(p.online_mode);
    Ok(w.data)
}

fn respawn_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::Respawn::read(&mut Reader::new(payload))?;
    let mut w = Writer::new();
    spawn_info_to_client(&p.spawn, &mut w);
    w.i8(p.keep);
    Ok(w.data)
}

/// The pinned team parameters (name, prefix, suffix, visibility, collision, an
/// optional colour, the options) as 1.21.11's own (name, options, visibility,
/// collision, colour as a ChatFormatting, prefix, suffix).
fn team_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.string(&r.string(32767)?);
    let method = r.i8()?;
    w.i8(method);
    if method == 0 || method == 2 {
        let name = r.nbt()?;
        let prefix = r.nbt()?;
        let suffix = r.nbt()?;
        let visibility = r.varint()?;
        let collision = r.varint()?;
        let color = <Opt<crate::buf::VarInt>>::read(&mut r)?;
        let options = r.i8()?;
        w.nbt(&name);
        w.i8(options);
        w.varint(visibility);
        w.varint(collision);
        w.varint(color.unwrap_or(21));
        w.nbt(&prefix);
        w.nbt(&suffix);
    }
    w.bytes(r.rest());
    Ok(w.data)
}

/// The pinned `set_time` (game time and a state per world clock) as 1.21.11's
/// own (game time, day time, whether the day time runs), from the overworld
/// clock (id 0).
fn set_time_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::SetTime::read(&mut Reader::new(payload))?;
    let clock = p.clocks.iter().find(|c| c.clock == 0).or(p.clocks.first());
    let mut w = Writer::new();
    w.i64(p.game_time);
    w.i64(clock.map_or(0, |c| c.total_ticks));
    w.bool(clock.is_some_and(|c| c.rate != 0.0));
    Ok(w.data)
}

/// The pinned chunk (16-bit global palette, fluid count) back in 1.21.11's
/// sections: the non-empty count, the states at 15 bits, the biomes; the fluid
/// count is dropped.
fn chunk_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::LevelChunkWithLight::read(&mut Reader::new(payload))?;
    let mut sections = Vec::new();
    let mut r = Reader::new(&p.chunk.buffer);
    while r.remaining() > 0 {
        let non_empty = r.i16()?;
        let _fluids = r.i16()?;
        let states = Paletted::read(&mut r, Strategy::Blocks, 0)?;
        let biomes = Paletted::read(&mut r, Strategy::Biomes, 0)?;
        sections.push(crate::chunk::Section {
            non_empty,
            fluids: 0,
            states: states_down(&states, 15),
            biomes,
        });
    }
    let mut w = Writer::new();
    w.i32(p.x);
    w.i32(p.z);
    <Heightmaps as Codec<Vec<(i32, Vec<i64>)>>>::write(&p.chunk.heightmaps, &mut w);
    let mut buffer = Writer::new();
    for section in sections {
        buffer.i16(section.non_empty);
        section.states.write(&mut buffer);
        section.biomes.write(&mut buffer);
    }
    w.byte_array(&buffer.data);
    <crate::buf::List<crate::chunk::BlockEntityInfo>>::write(&p.chunk.block_entities, &mut w);
    light_data_to_client(&p.light, &mut w);
    Ok(w.data)
}

/// The section's states packed for 1.21.11's 15-bit palette width; a palette is
/// laid out alike.
fn states_down(states: &Paletted, bits: u8) -> Paletted {
    if !states.palette.is_empty() {
        return states.clone();
    }
    let values: Vec<i32> = (0..crate::chunk::BLOCKS).map(|i| states.get(i)).collect();
    Paletted::from_values(&values, Strategy::Blocks, bits)
}

fn light_update_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::LightUpdate::read(&mut Reader::new(payload))?;
    let mut w = Writer::new();
    w.varint(p.x);
    w.varint(p.z);
    light_data_to_client(&p.light, &mut w);
    Ok(w.data)
}

/// The pinned light masks (little-endian bytes) back as 1.21.11's `toLongArray`
/// (a VarInt count of longs), then the layers, which are laid out alike.
fn light_data_to_client(light: &LightData, w: &mut Writer) {
    fn mask(bytes: &[u8], w: &mut Writer) {
        let longs = bytes.len().div_ceil(8);
        w.varint(longs as i32);
        for i in 0..longs {
            let start = i * 8;
            let mut word = [0u8; 8];
            let end = (start + 8).min(bytes.len());
            word[..end - start].copy_from_slice(&bytes[start..end]);
            w.i64(i64::from_le_bytes(word));
        }
    }
    mask(&light.sky_mask, w);
    mask(&light.block_mask, w);
    mask(&light.empty_sky_mask, w);
    mask(&light.empty_block_mask, w);
    <Layers as Codec<Vec<Vec<u8>>>>::write(&light.sky, w);
    <Layers as Codec<Vec<Vec<u8>>>>::write(&light.block, w);
}

/// A pinned move (on-ground packed with the step count, before the angles) as
/// 1.21.11 reads it: three Short deltas then on-ground, or the angles then
/// on-ground.
fn move_entity_to_client(payload: &[u8], pos: bool, rot: bool) -> Result<Vec<u8>> {
    // 1.21.11 lays a move out as the VarInt id, three Short deltas (1/4096 of
    // a block) when it moves, two Byte angles when it turns, then on-ground
    // as a Bool. It sends no step-count VarInt, so the pinned reader must not
    // see these bytes: reading them as the 26.3 form (id, step VarInt, delta)
    // runs off the end of a move that fits.
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let delta = if pos {
        Some(play::VecDelta::Linear([r.i16()?, r.i16()?, r.i16()?]))
    } else {
        None
    };
    let rotation = if rot { Some((r.i8()?, r.i8()?)) } else { None };
    let on_ground = r.bool()?;
    let m = play::MoveEntity {
        id,
        delta,
        rotation,
        on_ground,
    };
    let mut w = Writer::new();
    match (pos, rot) {
        (true, false) => play::MoveEntityPos::write(&play::MoveEntityPos(m), &mut w),
        (true, true) => play::MoveEntityPosRot::write(&play::MoveEntityPosRot(m), &mut w),
        _ => play::MoveEntityRot::write(&play::MoveEntityRot(m), &mut w),
    }
    Ok(w.data)
}

/// A pinned `ENTITY_POSITION_SYNC` (where it goes as a path) as 1.21.11's own:
/// position, a zero motion, the two angles, on-ground.
fn position_sync_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::EntityPositionSync::read(&mut Reader::new(payload))?;
    let position = match p.path {
        play::PositionPath::Linear(position) => position,
        // 1.21.11 sends one place; a stepping path ends where the entity ends up.
        play::PositionPath::Stepped(steps) => steps.last().map_or([0.0; 3], |s| s.0),
    };
    let mut w = Writer::new();
    w.varint(p.id);
    for v in position {
        w.f64(v);
    }
    for _ in 0..3 {
        w.f64(0.0);
    }
    w.f32(p.yaw);
    w.f32(p.pitch);
    w.bool(p.on_ground);
    Ok(w.data)
}

/// A pinned `LEVEL_PARTICLES` (particle first, a speed per axis, a VarInt count)
/// as 1.21.11 lays it out: flags, position, spread, one max speed, an Int count,
/// then the particle. The host can give each axis its own speed; the client has
/// one, so the largest absolute component is the one that carries the spread.
fn particles_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let p = play::LevelParticles::read(&mut Reader::new(payload))?;
    let speed = p
        .max_speed
        .into_iter()
        .fold(0.0f32, |a, v| if v.abs() > a.abs() { v } else { a });
    let mut w = Writer::new();
    w.bool(p.override_limiter);
    w.bool(p.always_show);
    for v in p.pos {
        w.f64(v);
    }
    for v in p.dist {
        w.f32(v);
    }
    w.f32(speed);
    w.i32(p.count);
    let _write = native_write();
    crate::entity_data::Particle::write(&p.particle, &mut w);
    Ok(w.data)
}

/// The pinned advancements (tab position after the whole advancement) as
/// 1.21.11 keeps it, in the display after the background. Icons use that
/// release's count-first ItemStack codec and component IDs.
fn advancements_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.bool(r.bool()?);
    let n = r.count(r.remaining())?;
    w.varint(n as i32);
    let taken = |r: &Reader, from: usize| -> Vec<u8> {
        let to = payload.len() - r.remaining();
        payload[from..to].to_vec()
    };
    for _ in 0..n {
        w.string(&r.string(32767)?);
        let parent = r.bool()?;
        w.bool(parent);
        if parent {
            w.string(&r.string(32767)?);
        }
        let has_display = r.bool()?;
        w.bool(has_display);
        let mut display = Writer::new();
        if has_display {
            let start = payload.len() - r.remaining();
            r.nbt()?;
            display.bytes(&taken(&r, start));
            let start = payload.len() - r.remaining();
            r.nbt()?;
            display.bytes(&taken(&r, start));
            let icon = crate::item::Template::read(&mut r)?;
            {
                let _write = native_write();
                crate::item::Slot::write(&Some(icon), &mut display);
            }
            display.varint(r.varint()?);
            let flags = r.i32()?;
            display.i32(flags);
            if flags & 1 != 0 {
                display.string(&r.string(32767)?);
            }
        }
        let mut requirements = Writer::new();
        let groups = r.count(r.remaining())?;
        requirements.varint(groups as i32);
        for _ in 0..groups {
            let k = r.count(r.remaining())?;
            requirements.varint(k as i32);
            for _ in 0..k {
                requirements.string(&r.string(32767)?);
            }
        }
        let telemetry = r.bool()?;
        let x = r.f32()?;
        let y = r.f32()?;
        if has_display {
            w.bytes(&display.data);
            w.f32(x);
            w.f32(y);
        }
        w.bytes(&requirements.data);
        w.bool(telemetry);
    }
    w.bytes(r.rest());
    Ok(w.data)
}

/// The pinned `swing_animation` as 1.21.11's `animate`: the hand is the only
/// part of the swing this packet carries, as action 0 (main) or 3 (off).
fn swing_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let swing = play::SwingAnimation::read(&mut Reader::new(payload))?;
    let mut w = Writer::new();
    w.varint(swing.id);
    w.u8(if swing.hand == 1 { 3 } else { 0 });
    Ok(w.data)
}

/// The pinned `animate` (a byte action) as 1.21.11's own, back the way `animate`
/// renumbered it (wake up 0 -> 2, critical hits 1, 2 -> 4, 5).
fn animate_to_client(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let action = r.u8()?;
    let action = match action {
        0 => 2,
        1 => 4,
        2 => 5,
        other => other,
    };
    let mut w = Writer::new();
    w.varint(id);
    w.u8(action);
    Ok(w.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buf::Writer;

    fn body(id: i32, payload: &[u8]) -> Vec<u8> {
        let mut w = Writer::new();
        w.varint(id);
        w.bytes(payload);
        w.data
    }

    fn play_id(name: &str) -> i32 {
        (0..256)
            .find(|&id| {
                crate::v1_21_11_ids::name(State::Play, crate::Direction::Clientbound, id)
                    == Some(name)
            })
            .unwrap()
    }

    #[test]
    fn a_team_moves_the_colour_behind_the_collision_and_keeps_the_options() {
        use crate::buf::VarInt;
        use horizon_world::nbt::Tag;

        let display = Tag::String("Red".into());
        let prefix = Tag::String("[R] ".into());
        let suffix = Tag::String("!".into());
        let native = |color: i32| {
            let mut w = Writer::new();
            w.string("red");
            w.i8(0);
            w.nbt(&display);
            w.i8(3);
            w.varint(1);
            w.varint(2);
            w.varint(color);
            w.nbt(&prefix);
            w.nbt(&suffix);
            w.bytes(&[7, 8]);
            w.data
        };
        let pinned = |color: Option<i32>| {
            let mut w = Writer::new();
            w.string("red");
            w.i8(0);
            w.nbt(&display);
            w.nbt(&prefix);
            w.nbt(&suffix);
            w.varint(1);
            w.varint(2);
            <crate::buf::Opt<VarInt>>::write(&color, &mut w);
            w.i8(3);
            w.bytes(&[7, 8]);
            w.data
        };
        assert_eq!(team(&native(11)).unwrap(), pinned(Some(11)));
        assert_eq!(team(&native(21)).unwrap(), pinned(None));
        assert_eq!(team_to_client(&pinned(Some(11))).unwrap(), native(11));
        assert_eq!(team_to_client(&pinned(None)).unwrap(), native(21));
    }

    #[test]
    fn non_swing_animate_actions_keep_their_774_numbers_in_both_directions() {
        use ids::play::clientbound as cb;

        // 26.3 ClientboundAnimatePacket: WAKE_UP 0, CRITICAL_HIT 1,
        // MAGIC_CRITICAL_HIT 2. 1.21.11 inserts the two swings and uses
        // WAKE_UP 2, CRITICAL_HIT 4, MAGIC_CRITICAL_HIT 5 instead.
        let actions = [(2, 0), (4, 1), (5, 2), (7, 7)];
        let n = Native774::new();
        n.set_reading(State::Play);
        for (native_action, pinned_action) in actions {
            let mut payload = Writer::new();
            payload.varint(42);
            payload.u8(native_action);
            let (id, body) = n
                .clientbound(nids::play::clientbound::ANIMATE, &payload.data)
                .unwrap()
                .unwrap();
            assert_eq!(id, cb::ANIMATE, "native action {native_action}");
            let mut r = Reader::new(&body);
            assert_eq!(r.varint().unwrap(), 42);
            assert_eq!(r.u8().unwrap(), pinned_action);
            assert_eq!(r.remaining(), 0);
        }

        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        for (native_action, pinned_action) in actions {
            let packet = play::Clientbound::Animate(play::Animate {
                id: 42,
                action: pinned_action,
            })
            .encode();
            let served = server.serving_clientbound(&packet).unwrap().unwrap();
            let mut r = Reader::new(&served);
            assert_eq!(
                r.varint().unwrap(),
                nids::play::clientbound::ANIMATE,
                "pinned action {pinned_action}"
            );
            assert_eq!(r.varint().unwrap(), 42);
            assert_eq!(r.u8().unwrap(), native_action);
            assert_eq!(r.remaining(), 0);
        }
    }

    /// Every packet 1.21.11 can send or receive has a pinned counterpart: a
    /// container or recipe book packet with none would be dropped silently
    /// in native mode (`clientbound`/`serverbound` return `None`).
    #[test]
    fn every_1_21_11_packet_has_its_pinned_counterpart() {
        let names = |state: State, direction: crate::Direction| -> Vec<&'static str> {
            (0..256)
                .map_while(|id| crate::v1_21_11_ids::name(state, direction, id))
                .collect()
        };
        for (state, direction, what) in [
            (State::Login, crate::Direction::Clientbound, "login cb"),
            (
                State::Configuration,
                crate::Direction::Clientbound,
                "config cb",
            ),
            (State::Play, crate::Direction::Clientbound, "play cb"),
            (State::Login, crate::Direction::Serverbound, "login sb"),
            (
                State::Configuration,
                crate::Direction::Serverbound,
                "config sb",
            ),
            (State::Play, crate::Direction::Serverbound, "play sb"),
        ] {
            let all = names(state, direction);
            assert!(!all.is_empty(), "{what}");
            for id in 0..all.len() {
                let found = match direction {
                    crate::Direction::Clientbound => VERSION.clientbound_id(state, id as i32),
                    crate::Direction::Serverbound => VERSION.serverbound_id(state, id as i32),
                };
                if found.is_some() {
                    continue;
                }
                // 1.21.11 packets the pinned release has no packet for at all:
                // the client never sends them (debug queries, test blocks,
                // custom server-driven click screens), and the pin dropped
                // the "recipe seen" report with its book rework.
                let unsent = matches!(
                    (state, direction, all[id]),
                    (
                        State::Play,
                        crate::Direction::Serverbound,
                        "block_entity_tag_query"
                            | "custom_click_action"
                            | "debug_subscription_request"
                            | "entity_tag_query"
                            | "jigsaw_generate"
                            | "recipe_book_seen_recipe"
                            | "set_test_block"
                            | "test_instance_block_action"
                    )
                );
                assert!(
                    unsent,
                    "{what}: 1.21.11 sends {} (id {id}) and the pin has no counterpart",
                    all[id]
                );
            }
        }
    }

    #[test]
    fn login_finished_takes_the_session_id_of_the_pinned_release() {
        let n = Native774::new();
        n.set_reading(State::Login);
        let mut w = Writer::new();
        w.uuid(0x1234);
        w.string("Horizon");
        w.varint(0);
        let out = n
            .clientbound(
                crate::v1_21_11_ids::login::clientbound::LOGIN_FINISHED,
                &w.data,
            )
            .unwrap()
            .unwrap();
        assert_eq!(out.0, ids::login::clientbound::LOGIN_FINISHED);
        assert_eq!(out.1.len(), w.data.len() + 16);
        crate::packets::login::Clientbound::decode(out.0, &out.1).unwrap();
        assert_eq!(n.reading(), State::Configuration);
    }

    /// The full player list entry the hub writes on a join (`INFO_ACTIONS = 0xFF`)
    /// reaches a 774 guest: `serving_clientbound` re-numbers its packet id from the
    /// pinned 71 to 1.21.11's 68 and carries every field, the display name's NBT
    /// included. A wrong pin-side table entry would drop it (`Ok(None)`) and leave
    /// the guest with no list entry. The hub tests read the pinned packet off the
    /// channel, never through this translation, so the 774 path had no test.
    #[test]
    fn a_served_full_player_info_entry_reaches_a_774_guest() {
        use crate::packets::play::{PlayerInfo, PlayerInfoUpdate};

        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        server.set_reading(State::Play);
        let uuid = 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10;
        let entry = PlayerInfo {
            uuid,
            name: Some("Bob".into()),
            game_mode: Some(1),
            listed: Some(true),
            latency: Some(42),
            display_name: Some(Some(horizon_world::nbt::Tag::String("Bob".into()))),
            list_order: Some(5),
            show_hat: Some(false),
            ..PlayerInfo::default()
        };
        let update = PlayerInfoUpdate {
            actions: 0xFF,
            entries: vec![entry.clone()],
        };
        // The pinned action numbers as the hub writes them, before the 774 re-numbering.
        let _pin = crate::adapter::ids::pinned();
        let mut w = Writer::new();
        w.varint(ids::play::clientbound::PLAYER_INFO_UPDATE);
        PlayerInfoUpdate::write(&update, &mut w);
        let pinned_body = w.data;

        let served = server.serving_clientbound(&pinned_body).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            crate::v1_21_11_ids::play::clientbound::PLAYER_INFO_UPDATE
        );
        let pinned = PlayerInfoUpdate::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!(pinned.actions, 0xFF);
        assert_eq!(pinned.entries.len(), 1);
        let e = &pinned.entries[0];
        assert_eq!(e.uuid, uuid);
        assert_eq!(e.name.as_deref(), Some("Bob"));
        assert_eq!(e.game_mode, Some(1));
        assert_eq!(e.latency, Some(42));
        assert_eq!(e.listed, Some(true));
        assert_eq!(e.list_order, Some(5));
        assert_eq!(e.show_hat, Some(false));
        let Some(Some(name)) = &e.display_name else {
            panic!("display name lost");
        };
        match name {
            horizon_world::nbt::Tag::String(text) => assert_eq!(text.to_string_lossy(), "Bob"),
            other => panic!("name read as {other:?}"),
        }
        // The server's writing side is still in play.
        assert_eq!(server.writing(), State::Play);
    }

    /// 1.21.11 writes a tag slot display as the tag's bare name; with its quirk set, the client's
    /// own reader parses the recipe book's packets as sent, without translating them.
    #[test]
    fn a_tag_slot_display_reads_as_its_bare_name() {
        use crate::packets::recipes::{RecipeBookAdd, SlotDisplay};
        // One shapeless entry whose ingredient is the tag slot display (type 4) as its bare name.
        let mut w = Writer::new();
        w.varint(1);
        w.varint(7);
        w.varint(0); // shapeless
        w.varint(1); // one ingredient
        w.varint(4); // tag slot display, 1.21.11's number
        w.string("minecraft:planks");
        w.varint(0); // result: empty
        w.varint(0); // station: empty
        w.varint(0); // no group
        w.varint(0); // category
        w.bool(false); // no requirements
        w.i8(0); // no flags
        w.bool(false); // does not replace
        // The client reads the payload as the server sent it, in the version's own numbers.
        let _native = crate::adapter::ids::renumbering(
            VERSION.ids().unwrap(),
            crate::adapter::ids::Way::Native,
        );
        let packet = RecipeBookAdd::read(&mut Reader::new(&w.data)).unwrap();
        assert_eq!(
            packet.entries[0].display,
            crate::packets::recipes::RecipeDisplay::Shapeless {
                ingredients: vec![SlotDisplay::Tag(crate::packets::recipes::HolderSet::Tag(
                    "minecraft:planks".into()
                ))],
                result: SlotDisplay::Empty,
                station: SlotDisplay::Empty,
            }
        );
    }

    /// A container packet's item ids are 1.21.11's, and the client reads them as they are.
    #[test]
    fn a_container_set_content_keeps_the_1_21_11_item_ids() {
        use crate::packets::play::ContainerSetContent;
        let mut w = Writer::new();
        w.varint(0); // container
        w.varint(1); // state
        w.varint(2); // two slots
        // A slot: the count, the item, then its component patch (no added, no removed).
        w.varint(1);
        w.varint(300); // 1.21.11's item id
        w.varint(0); // no components added
        w.varint(0); // nor removed
        w.varint(0); // slot 1 empty
        w.varint(0); // cursor empty
        let n = Native774::new();
        n.set_reading(State::Play);
        let (id, body) = n
            .clientbound(ids::play::clientbound::CONTAINER_SET_CONTENT, &w.data)
            .unwrap()
            .unwrap();
        assert_eq!(id, ids::play::clientbound::CONTAINER_SET_CONTENT);
        assert_eq!(body, w.data, "a content packet passes through unchanged");
        let _native = crate::adapter::ids::renumbering(
            VERSION.ids().unwrap(),
            crate::adapter::ids::Way::Native,
        );
        let packet = ContainerSetContent::read(&mut Reader::new(&body)).unwrap();
        assert_eq!(packet.items[0].as_ref().unwrap().item, 300);
    }

    #[test]
    fn a_1_21_11_entity_move_reads_its_own_layout_not_the_pinned_one() {
        use crate::packets::play::{MoveEntity, MoveEntityPos, VecDelta};
        // 1.21.11 `move_entity_pos`: VarInt id, three Short deltas, on-ground
        // Bool. Eight bytes in all; the pinned reader (id, step VarInt, delta)
        // used to run off the end of exactly this payload.
        let mut w = Writer::new();
        w.varint(42);
        for d in [16i16, -8, 512] {
            w.i16(d);
        }
        w.bool(true);
        let body = move_entity_to_client(&w.data, true, false).unwrap();
        let m = MoveEntityPos::read(&mut Reader::new(&body)).unwrap().0;
        assert_eq!(m.id, 42);
        assert_eq!(m.delta, Some(VecDelta::Linear([16, -8, 512])));
        assert_eq!(m.rotation, None);
        assert!(m.on_ground);
        // The Turn-only variant has the two angles then on-ground (1.21.11's
        // order is id, [deltas], [angles], on-ground last, for every move).
        let mut w = Writer::new();
        w.varint(7);
        w.i8(90);
        w.i8(-10);
        w.bool(false);
        let body = move_entity_to_client(&w.data, false, true).unwrap();
        let MoveEntity { id, delta, rotation, on_ground } =
            match crate::packets::play::MoveEntityRot::read(&mut Reader::new(&body)) {
                Ok(p) => p.0,
                Err(_) => panic!("turn move"),
            };
        assert_eq!(id, 7);
        assert_eq!(delta, None);
        assert_eq!(rotation, Some((90, -10)));
        assert!(!on_ground);
    }

    #[test]
    fn a_1_21_11_entity_move_accepts_every_1_21_11_delta_width() {
        // The pinned form reads the id, the step VarInt (0) and the deltas the
        // 1.21.11 form wrote, whatever their sign or magnitude.
        for d in [-4096i16, -1, 0, 1, 2048, 4095] {
            let mut w = Writer::new();
            w.varint(3);
            for _ in 0..3 {
                w.i16(d);
            }
            w.i8(5);
            w.i8(6);
            w.bool(false);
            let body = move_entity_to_client(&w.data, true, true).unwrap();
            let m = crate::packets::play::MoveEntityPosRot::read(&mut Reader::new(&body))
                .unwrap()
                .0;
            assert_eq!(m.delta, Some(crate::packets::play::VecDelta::Linear([d, d, d])), "{d}");
            assert_eq!(m.rotation, Some((5, 6)), "{d}");
        }
    }

    #[test]
    fn a_stepped_position_sync_ends_at_the_last_step_without_motion() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let packet = play::Clientbound::EntityPositionSync(play::EntityPositionSync {
            id: 42,
            path: play::PositionPath::Stepped(vec![([1.0, 2.0, 3.0], 7), ([4.0, 5.0, 6.0], 13)]),
            yaw: 90.0,
            pitch: -45.0,
            on_ground: true,
        })
        .encode();
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::ENTITY_POSITION_SYNC
        );
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(
            [r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap()],
            [4.0, 5.0, 6.0]
        );
        assert_eq!(
            [r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap()],
            [0.0, 0.0, 0.0]
        );
        assert_eq!(r.f32().unwrap(), 90.0);
        assert_eq!(r.f32().unwrap(), -45.0);
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);

        let client = Native774::new();
        client.set_reading(State::Play);
        let mut w = Writer::new();
        w.varint(42);
        for v in [1.0, 2.0, 3.0] {
            w.f64(v);
        }
        for v in [9.0, 8.0, 7.0] {
            w.f64(v);
        }
        w.f32(10.0);
        w.f32(20.0);
        w.bool(false);
        let (id, body) = client
            .clientbound(nids::play::clientbound::ENTITY_POSITION_SYNC, &w.data)
            .unwrap()
            .unwrap();
        let play::Clientbound::EntityPositionSync(p) =
            play::Clientbound::decode(id, &body).unwrap()
        else {
            panic!("expected position sync")
        };
        assert_eq!(p.id, 42);
        assert_eq!(p.path, play::PositionPath::Linear([1.0, 2.0, 3.0]));
        assert_eq!((p.yaw, p.pitch, p.on_ground), (10.0, 20.0, false));
    }

    #[test]
    fn a_1_21_11_time_becomes_the_overworld_clock() {
        let mut w = Writer::new();
        w.i64(100);
        w.i64(6000);
        w.bool(false);
        let (id, body) = (ids::play::clientbound::SET_TIME, set_time(&w.data).unwrap());
        let play::Clientbound::SetTime(t) = play::Clientbound::decode(id, &body).unwrap() else {
            panic!()
        };
        assert_eq!(t.game_time, 100);
        assert_eq!((t.clocks[0].clock, t.clocks[0].total_ticks), (0, 6000));
        assert_eq!(t.clocks[0].rate, 0.0);
    }

    #[test]
    fn a_1_21_11_section_gets_the_fluid_count_and_16_bit_states() {
        assert!(play_id("level_chunk_with_light") < 256);
        let mut section = Writer::new();
        section.i16(2);
        section.u8(4); // palette, 4 bits
        section.varint(3);
        for state in [1, 2, 3] {
            section.varint(state);
        }
        for _ in 0..256 {
            section.i64(0); // 4 bits per entry over 4096 blocks
        }
        section.u8(0); // single biome
        section.varint(7);
        let mut w = Writer::new();
        w.i32(3);
        w.i32(-4);
        w.varint(0); // no heightmaps
        w.byte_array(&section.data);
        w.varint(0); // no block entities
        for _ in 0..4 {
            w.varint(0); // empty long masks
        }
        w.varint(0); // no sky layers
        w.varint(0); // no block layers
        let (id, body) = (
            ids::play::clientbound::LEVEL_CHUNK_WITH_LIGHT,
            chunk(&w.data).unwrap(),
        );
        let play::Clientbound::LevelChunkWithLight(c) =
            play::Clientbound::decode(id, &body).unwrap()
        else {
            panic!()
        };
        let mut r = Reader::new(&c.chunk.buffer);
        let section = crate::chunk::Section::read(&mut r, 16, 0).unwrap();
        assert_eq!(section.fluids, 0);
        assert_eq!(section.states.palette.len(), 3);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn an_attack_is_a_1_21_11_interact() {
        let mut w = Writer::new();
        w.varint(12);
        assert_eq!(
            attack(&w.data).unwrap(),
            (nids::play::serverbound::INTERACT, vec![12, 1, 0])
        );
    }

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn a_native_read_keeps_content_ids_and_pins_the_enum_ones() {
        use crate::adapter::ids::{self, Way};
        let ids = VERSION.ids().unwrap();
        let _native = ids::renumbering(ids, Way::Native);
        assert_eq!(crate::adapter::ids::item(26), 26);
        assert_eq!(ids::block_state(100), 100);
        assert_eq!(crate::adapter::ids::slot_display(4), 6);
        assert_eq!(crate::adapter::ids::component(41), 45);
        assert!(ids::quirks().stacks_in_components);
        let _write = ids::renumbering(ids, Way::NativeWrite);
        assert_eq!(crate::adapter::ids::component(45), 41);
        assert_eq!(crate::adapter::ids::item(26), 26);
    }

    #[test]
    fn recorded_play_packets_decode_as_the_pinned_client_reads_them() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-capture-5m/play.jsonl");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let n = Native774::new();
        n.set_reading(State::Play);
        let mut decoded = 0;
        let mut failures = Vec::new();
        for line in text.lines() {
            let Ok(packet) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if packet["dir"] != "clientbound" {
                continue;
            }
            let id = packet["id"].as_i64().unwrap() as i32;
            let payload = unhex(packet["payload_hex"].as_str().unwrap());
            let name = packet["name"].as_str().unwrap_or("?");
            let Some((pinned, body)) = n.clientbound(id, &payload).unwrap() else {
                continue;
            };
            decoded += 1;
            if let Err(e) = play::Clientbound::decode(pinned, &body) {
                failures.push(format!("{name}: {e}"));
            }
        }
        assert!(decoded > 1000, "{decoded} clientbound packets decoded");
        assert!(
            failures.is_empty(),
            "{} of {decoded}: {:?}",
            failures.len(),
            &failures[..failures.len().min(20)]
        );
    }

    #[test]
    fn served_sections_leave_out_the_pinned_fluid_count() {
        use crate::chunk::{ChunkData, Section};
        let section = Section {
            non_empty: 4096,
            fluids: 4096,
            states: Paletted::from_values(&[7; crate::chunk::BLOCKS], Strategy::Blocks, 16),
            biomes: Paletted::from_values(&[3; crate::chunk::BIOMES], Strategy::Biomes, 7),
        };
        let packet = play::Clientbound::LevelChunkWithLight(play::LevelChunkWithLight {
            x: 2,
            z: -3,
            chunk: ChunkData {
                heightmaps: vec![],
                buffer: ChunkData::from_sections(&[section]),
                block_entities: vec![],
            },
            light: LightData {
                sky_mask: vec![],
                block_mask: vec![],
                empty_sky_mask: vec![],
                empty_block_mask: vec![],
                sky: vec![],
                block: vec![],
            },
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::LEVEL_CHUNK_WITH_LIGHT
        );
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (2, -3));
        assert!(Heightmaps::read(&mut r).unwrap().is_empty());
        assert_eq!(r.byte_array(1024).unwrap(), [0x10, 0, 0, 7, 0, 3]);
    }

    #[test]
    fn a_served_explosion_particle_reads_pinned_then_writes_native() {
        let packet = play::Clientbound::LevelParticles(play::LevelParticles {
            particle: crate::entity_data::Particle { id: 30, data: None },
            override_limiter: false,
            always_show: false,
            pos: [1.0, 2.0, 3.0],
            dist: [0.0; 3],
            max_speed: [0.0; 3],
            count: 1,
            randomization: 0,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::LEVEL_PARTICLES
        );
        assert!(!r.bool().unwrap());
        assert!(!r.bool().unwrap());
        assert_eq!(
            [r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap()],
            [1.0, 2.0, 3.0]
        );
        for _ in 0..4 {
            assert_eq!(r.f32().unwrap(), 0.0);
        }
        assert_eq!(r.i32().unwrap(), 1);
        // Actual particle registries: explosion is 30 pinned and 23 in 1.21.11.
        assert_eq!(r.varint().unwrap(), 23);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn a_served_particle_speed_uses_the_largest_axis() {
        let packet = play::Clientbound::LevelParticles(play::LevelParticles {
            particle: crate::entity_data::Particle { id: 30, data: None },
            override_limiter: false,
            always_show: false,
            pos: [1.0, 2.0, 3.0],
            dist: [0.25, 0.5, 0.75],
            max_speed: [1.0, 3.0, -2.0],
            count: 2,
            randomization: 0,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::LEVEL_PARTICLES
        );
        assert!(!r.bool().unwrap());
        assert!(!r.bool().unwrap());
        assert_eq!(
            [r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap()],
            [1.0, 2.0, 3.0]
        );
        assert_eq!(
            [r.f32().unwrap(), r.f32().unwrap(), r.f32().unwrap()],
            [0.25, 0.5, 0.75]
        );
        assert_eq!(r.f32().unwrap(), 3.0);
        assert_eq!(r.i32().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 23);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn a_host_swing_reaches_a_774_guest_with_its_hand() {
        for (hand, action) in [(0, 0), (1, 3)] {
            let packet = play::Clientbound::SwingAnimation(play::SwingAnimation {
                id: 42,
                hand,
                kind: 1,
                duration: 6,
            })
            .encode();
            let server = std::sync::Arc::new(Native774::new()).server_session();
            server.set_writing(State::Play);
            let served = server.serving_clientbound(&packet).unwrap().unwrap();
            let mut r = Reader::new(&served);
            assert_eq!(
                r.varint().unwrap(),
                nids::play::clientbound::ANIMATE,
                "hand {hand}"
            );
            assert_eq!(r.varint().unwrap(), 42);
            assert_eq!(r.u8().unwrap(), action);
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn served_metadata_uses_the_1211_vector_serializer() {
        let packet = play::Clientbound::SetEntityData(play::SetEntityData {
            id: 7,
            values: vec![(
                8,
                crate::entity_data::serializer::VECTOR3,
                crate::entity_data::Value::Floats(vec![1.0, 2.0, 3.0]),
            )],
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::SET_ENTITY_DATA
        );
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.u8().unwrap(), 8);
        // EntityDataSerializers.<clinit> in the real 1.21.11 client registers VECTOR3 at 35.
        assert_eq!(r.varint().unwrap(), 35);
        assert_eq!(
            [r.f32().unwrap(), r.f32().unwrap(), r.f32().unwrap()],
            [1.0, 2.0, 3.0]
        );
        assert_eq!(r.u8().unwrap(), 255);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn a_native_servers_tnt_keeps_its_own_entity_type() {
        let packet = play::Clientbound::AddEntity(play::AddEntity {
            id: 7,
            uuid: 9,
            kind: 132,
            position: [1.0, 2.0, 3.0],
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(r.varint().unwrap(), nids::play::clientbound::ADD_ENTITY);
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.uuid().unwrap(), 9);
        // The 1.21.11 reports assign TNT 132 (the pinned reports assign 136).
        assert_eq!(r.varint().unwrap(), 132);
        assert_eq!(server.kinds.lock().unwrap().get(&7), Some(&136));
    }

    #[test]
    fn a_774_guest_reads_a_saddled_mounts_equipment_without_the_saddle() {
        let item = crate::item::Stack::new(1, 1);
        let packet = play::Clientbound::SetEquipment(play::SetEquipment {
            id: 4,
            slots: vec![(0, Some(item.clone())), (7, Some(item.clone())), (5, None)],
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(r.varint().unwrap(), nids::play::clientbound::SET_EQUIPMENT);
        let back = play::SetEquipment::read(&mut r).unwrap();
        assert_eq!(back.id, 4);
        assert_eq!(back.slots, vec![(0, Some(item)), (5, None)]);

        let only_saddle = play::Clientbound::SetEquipment(play::SetEquipment {
            id: 4,
            slots: vec![(7, Some(crate::item::Stack::new(1, 1)))],
        })
        .encode();
        assert!(server.serving_clientbound(&only_saddle).unwrap().is_none());
    }

    #[test]
    fn a_774_guest_spectator_pick_reaches_the_host_with_the_tracked_entity() {
        let uuid = 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10;
        let added = play::Clientbound::AddEntity(play::AddEntity {
            id: 7,
            uuid,
            kind: 132,
            position: [1.0, 2.0, 3.0],
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        server.serving_clientbound(&added).unwrap().unwrap();

        let mut pick = Writer::new();
        pick.uuid(uuid);
        let served = server
            .serving_serverbound(&body(
                nids::play::serverbound::TELEPORT_TO_ENTITY,
                &pick.data,
            ))
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&served);
        let id = r.varint().unwrap();
        assert_eq!(id, ids::play::serverbound::SPECTATOR_ACTION);
        let play::Serverbound::SpectatorAction(action) =
            play::Serverbound::decode(id, r.rest()).unwrap()
        else {
            panic!("expected spectator action")
        };
        assert_eq!(action.target, Some(7));

        let mut removed = Writer::new();
        removed.varint(1);
        removed.varint(7);
        server
            .serving_clientbound(&body(
                ids::play::clientbound::REMOVE_ENTITIES,
                &removed.data,
            ))
            .unwrap()
            .unwrap();
        assert!(
            server
                .serving_serverbound(&body(
                    nids::play::serverbound::TELEPORT_TO_ENTITY,
                    &pick.data
                ))
                .unwrap()
                .is_none()
        );
    }

    /// A 774 guest's station packets (anvil rename, menu button, trade pick,
    /// beacon powers, recipe placement, held-slot pick, crafter slot toggle)
    /// reach the host with the pinned id and byte-for-byte the same fields.
    /// These carry only scalars and a string, so their layout is the same in
    /// both releases and the reader renumbers the id and passes the body
    /// through; a wrong id mapping or a mistaken layout rewrite would corrupt
    /// the host's read while the guest saw nothing. No test drove them through
    /// the 774 server reader before.
    #[test]
    fn a_774_guests_station_packets_keep_their_fields_on_the_way_to_the_host() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let read_back = |wire: i32, payload: &[u8]| {
            let served = server
                .serving_serverbound(&body(wire, payload))
                .unwrap()
                .unwrap();
            let mut r = Reader::new(&served);
            let id = r.varint().unwrap();
            (id, play::Serverbound::decode(id, r.rest()).unwrap())
        };

        let mut rename = Writer::new();
        rename.string("Blade");
        let (id, packet) = read_back(nids::play::serverbound::RENAME_ITEM, &rename.data);
        assert_eq!(id, ids::play::serverbound::RENAME_ITEM);
        assert_eq!(
            packet,
            play::Serverbound::RenameItem(play::RenameItem {
                name: "Blade".into()
            })
        );

        let mut button = Writer::new();
        button.varint(3);
        button.varint(200);
        let (id, packet) = read_back(nids::play::serverbound::CONTAINER_BUTTON_CLICK, &button.data);
        assert_eq!(id, ids::play::serverbound::CONTAINER_BUTTON_CLICK);
        assert_eq!(
            packet,
            play::Serverbound::ContainerButtonClick(play::ContainerButtonClick {
                container: 3,
                button: 200,
            })
        );

        let mut trade = Writer::new();
        trade.varint(7);
        let (id, packet) = read_back(nids::play::serverbound::SELECT_TRADE, &trade.data);
        assert_eq!(id, ids::play::serverbound::SELECT_TRADE);
        assert_eq!(
            packet,
            play::Serverbound::SelectTrade(play::SelectTrade { item: 7 })
        );

        let mut beacon = Writer::new();
        beacon.bool(true);
        beacon.varint(7);
        beacon.bool(false);
        let (id, packet) = read_back(nids::play::serverbound::SET_BEACON, &beacon.data);
        assert_eq!(id, ids::play::serverbound::SET_BEACON);
        assert_eq!(
            packet,
            play::Serverbound::SetBeacon(play::SetBeacon {
                primary: Some(7),
                secondary: None,
            })
        );

        let mut place = Writer::new();
        place.varint(6);
        place.varint(42);
        place.bool(true);
        let (id, packet) = read_back(nids::play::serverbound::PLACE_RECIPE, &place.data);
        assert_eq!(id, ids::play::serverbound::PLACE_RECIPE);
        assert_eq!(
            packet,
            play::Serverbound::PlaceRecipe(crate::packets::recipes::PlaceRecipe {
                container: 6,
                recipe: 42,
                use_max: true,
            })
        );

        let mut carried = Writer::new();
        carried.i16(8);
        let (id, packet) = read_back(nids::play::serverbound::SET_CARRIED_ITEM, &carried.data);
        assert_eq!(id, ids::play::serverbound::SET_CARRIED_ITEM);
        assert_eq!(
            packet,
            play::Serverbound::SetCarriedItem(play::SetCarriedItem { slot: 8 })
        );

        let mut toggle = Writer::new();
        toggle.varint(4);
        toggle.varint(2);
        toggle.bool(false);
        let (id, packet) =
            read_back(nids::play::serverbound::CONTAINER_SLOT_STATE_CHANGED, &toggle.data);
        assert_eq!(id, ids::play::serverbound::CONTAINER_SLOT_STATE_CHANGED);
        assert_eq!(
            packet,
            play::Serverbound::ContainerSlotStateChanged(play::ContainerSlotStateChanged {
                slot: 4,
                container: 2,
                enabled: false,
            }            )
        );
    }

    #[test]
    fn a_774_guests_container_click_rewrites_hashed_component_ids_for_the_host() {
        use crate::adapter::ids as context;
        use crate::item::{Hashed, component};

        let wire_item = 1;
        let expected = Hashed {
            item: wire_item,
            count: 3,
            added: vec![(component::DYED_COLOR, 0x1122_3344)],
            removed: Vec::new(),
        };
        let hashed = |w: &mut Writer, item: i32, count: i32, hash: i32| {
            w.bool(true);
            w.varint(item);
            w.varint(count);
            w.varint(1);
            w.varint(42);
            w.i32(hash);
            w.varint(0);
        };
        let mut click = Writer::new();
        click.varint(7);
        click.varint(1);
        click.i16(13);
        click.i8(0);
        click.varint(2);
        click.varint(1);
        click.i16(13);
        hashed(&mut click, 1, 3, 0x1122_3344);
        hashed(&mut click, 1, 5, 0x5566_7788);

        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let served = server
            .serving_serverbound(&body(nids::play::serverbound::CONTAINER_CLICK, &click.data))
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(r.varint().unwrap(), ids::play::serverbound::CONTAINER_CLICK);
        match play::Serverbound::decode(ids::play::serverbound::CONTAINER_CLICK, r.rest()).unwrap()
        {
            play::Serverbound::ContainerClick(p) => {
                let mut carried = expected.clone();
                carried.count = 5;
                carried.added[0].1 = 0x5566_7788;
                assert_eq!(p.container, 7);
                assert_eq!(p.state, 1);
                assert_eq!(p.slot, 13);
                assert_eq!(p.button, 0);
                assert_eq!(p.input, 2);
                assert_eq!(p.changed, vec![(13, Some(expected))]);
                assert_eq!(p.carried, Some(carried));
            }
            other => panic!("{other:?}"),
        }

        let client = Native774::new();
        client.set_writing(State::Play);
        let outgoing = client
            .serverbound(
                &play::Serverbound::ContainerClick(play::ContainerClick {
                    container: 7,
                    state: 1,
                    slot: 13,
                    button: 0,
                    input: 2,
                    changed: vec![(
                        13,
                        Some(Hashed {
                            item: wire_item,
                            count: 3,
                            added: vec![(component::DYED_COLOR, 0x1122_3344)],
                            removed: Vec::new(),
                        }),
                    )],
                    carried: None,
                })
                .encode(),
            )
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&outgoing);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::serverbound::CONTAINER_CLICK
        );
        let payload = r.rest();
        let mut r = Reader::new(payload);
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.i16().unwrap(), 13);
        assert_eq!(r.i8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.i16().unwrap(), 13);
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 1, "item");
        assert_eq!(r.varint().unwrap(), 3, "count");
        assert_eq!(r.varint().unwrap(), 1, "added components");
        assert_eq!(r.varint().unwrap(), 42, "dyed_color in 774");
        assert_eq!(r.i32().unwrap(), 0x1122_3344);
        assert_eq!(r.varint().unwrap(), 0, "removed components");
        assert!(!r.bool().unwrap(), "carried");
        assert_eq!(r.remaining(), 0);
        let decoded = {
            let _native = context::renumbering(VERSION.ids().unwrap(), context::Way::Native);
            play::Serverbound::decode(ids::play::serverbound::CONTAINER_CLICK, payload).unwrap()
        };
        match decoded {
            play::Serverbound::ContainerClick(p) => {
                assert_eq!(
                    p.changed,
                    vec![(
                        13,
                        Some(Hashed {
                            item: wire_item,
                            count: 3,
                            added: vec![(component::DYED_COLOR, 0x1122_3344)],
                            removed: Vec::new(),
                        })
                    )]
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_served_silent_explosion_keeps_its_particles() {
        let _pinned = crate::adapter::ids::pinned();
        let packet = play::Clientbound::Explode(play::Explode {
            center: [1.0, 2.0, 3.0],
            radius: 4.0,
            block_count: 12,
            knockback: None,
            particle: crate::entity_data::Particle { id: 29, data: None },
            sound: (-1, Some(("minecraft:entity.generic.explode".into(), None))),
            block_particles: vec![play::ExplosionParticle {
                particle: crate::entity_data::Particle { id: 30, data: None },
                scaling: 0.5,
                speed: 1.0,
                weight: 1,
            }],
            play_sound: false,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        let id = r.varint().unwrap();
        let client = Native774::new();
        client.set_reading(State::Play);
        let (id, payload) = client.clientbound(id, r.rest()).unwrap().unwrap();
        let play::Clientbound::Explode(p) = play::Clientbound::decode(id, &payload).unwrap() else {
            panic!("expected explosion")
        };
        assert_eq!(p.center, [1.0, 2.0, 3.0]);
        assert_eq!(p.block_count, 12);
        assert_eq!(p.particle.id, 29);
        assert_eq!(p.block_particles[0].particle.id, 30);
        assert_eq!(
            p.sound,
            (-1, Some(("minecraft:intentionally_empty".into(), None)))
        );
    }

    #[test]
    fn served_recipe_displays_use_774_types_and_native_items() {
        use crate::packets::recipes::{RecipeBookAdd, RecipeBookEntry, RecipeDisplay, SlotDisplay};
        let packet = play::Clientbound::RecipeBookAdd(RecipeBookAdd {
            entries: vec![RecipeBookEntry {
                id: 7,
                display: RecipeDisplay::Shapeless {
                    ingredients: vec![SlotDisplay::Item(1403)],
                    result: SlotDisplay::ItemStack(crate::item::Stack::new(1404, 4)),
                    station: SlotDisplay::Empty,
                },
                group: 0,
                category: 0,
                requirements: None,
                flags: 0,
            }],
            replace: false,
        })
        .encode();
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server.serving_clientbound(&packet).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::RECIPE_BOOK_ADD
        );
        // ItemStackSlotDisplay (3) uses ItemStack.STREAM_CODEC: count, native item ID, patch.
        assert_eq!(
            r.rest(),
            &[
                1, 7, 0, 1, 2, 0xfb, 0x0a, 3, 4, 0xfc, 0x0a, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn served_place_ghost_recipe_uses_774_id_and_keeps_its_display() {
        use crate::packets::recipes::{PlaceGhostRecipe, RecipeDisplay, SlotDisplay};
        // A recipe book's ghost placement: a crafting menu (window 3) fading a
        // shapeless recipe in. It shares the item-carrying serving branch but
        // had no test, so the 9.5 "place recipe" wire was uncovered.
        let packet = play::Clientbound::PlaceGhostRecipe(PlaceGhostRecipe {
            container: 3,
            display: RecipeDisplay::Shapeless {
                ingredients: vec![SlotDisplay::Item(1403)],
                result: SlotDisplay::ItemStack(crate::item::Stack::new(1404, 2)),
                station: SlotDisplay::Empty,
            },
        });
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let served = server
            .serving_clientbound(&packet.clone().encode())
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::PLACE_GHOST_RECIPE,
            "a ghost recipe goes out as 774's place_ghost_recipe"
        );
        // The body is the same recipe in 1.21.11's own numbering: the display
        // and slot-display types and the item ids the native client reads.
        let play::Clientbound::PlaceGhostRecipe(ghost) = packet else {
            unreachable!();
        };
        let mut w = Writer::new();
        let _write = native_write();
        PlaceGhostRecipe::write(&ghost, &mut w);
        assert_eq!(r.rest(), &w.data, "the ghost recipe keeps its display");
    }

    #[test]
    fn a_served_time_reads_back_as_the_overworld_clock() {
        // The server holds the pinned packet; the client reads it in 1.21.11's own layout; a
        // client's own read of the same bytes must give the same clock back.
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.start_login();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let mut w = Writer::new();
        w.varint(ids::play::clientbound::SET_TIME);
        play::SetTime::write(
            &play::SetTime {
                game_time: 200,
                clocks: vec![play::ClockState {
                    clock: 0,
                    total_ticks: 6000,
                    partial_tick: 0.0,
                    rate: 1.0,
                }],
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            crate::v1_21_11_ids::play::clientbound::SET_TIME
        );
        let client = Native774::new();
        client.set_reading(State::Play);
        let (id, body) = client
            .clientbound(crate::v1_21_11_ids::play::clientbound::SET_TIME, r.rest())
            .unwrap()
            .unwrap();
        let play::Clientbound::SetTime(t) = play::Clientbound::decode(id, &body).unwrap() else {
            panic!()
        };
        assert_eq!(t.game_time, 200);
        assert_eq!((t.clocks[0].clock, t.clocks[0].total_ticks), (0, 6000));
        assert_eq!(t.clocks[0].rate, 1.0);
    }

    #[test]
    fn a_served_login_finished_leaves_out_the_session_id() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.start_login();
        let mut w = Writer::new();
        w.varint(ids::login::clientbound::LOGIN_FINISHED);
        w.uuid(0x1234);
        w.string("Horizon");
        w.uuid(0x5678); // the pinned session id
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            crate::v1_21_11_ids::login::clientbound::LOGIN_FINISHED
        );
        assert_eq!(r.uuid().unwrap(), 0x1234);
        assert_eq!(r.string(16).unwrap(), "Horizon");
        assert_eq!(r.remaining(), 0);
        // The server's writing side follows into configuration.
        assert_eq!(server.writing(), State::Configuration);
    }

    #[test]
    fn a_served_move_carries_the_deltas_after_the_id() {
        // 1.21.11 wire: the id, the three Short deltas, on-ground last.
        let mut w = Writer::new();
        w.varint(7);
        w.i16(16);
        w.i16(-32);
        w.i16(48);
        w.bool(true);
        let body = move_entity_to_client(&w.data, true, false).unwrap();
        // The translate emits the pinned form (id, step VarInt, deltas, ...)
        // the 26.3 reader it feeds downstream expects.
        let m = play::MoveEntityPos::read(&mut Reader::new(&body)).unwrap().0;
        assert_eq!(m.id, 7);
        assert_eq!(m.delta, Some(play::VecDelta::Linear([16, -32, 48])));
        assert_eq!(m.rotation, None);
        assert!(m.on_ground);
    }

    #[test]
    fn served_client_actions_are_read_from_774_into_server_structures() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let teleport = play::Clientbound::PlayerPosition(play::PlayerPosition {
            teleport: 7,
            position: [12.5, 80.0, -3.5],
            delta: [0.0; 3],
            yaw: 45.0,
            pitch: -10.0,
            relatives: 0,
        });
        server
            .serving_clientbound(&teleport.encode())
            .unwrap()
            .unwrap();
        // Actual 774 wire fixtures: teleport acknowledgement has only the id.
        let ack = server.serverbound(&[0, 7]).unwrap().unwrap();
        let mut r = Reader::new(&ack);
        let id = r.varint().unwrap();
        let play::Serverbound::AcceptTeleportation(p) =
            play::Serverbound::decode(id, r.rest()).unwrap()
        else {
            panic!("expected teleport acknowledgement")
        };
        assert_eq!(
            (p.id, p.x, p.y, p.z, p.yaw, p.pitch),
            (7, 12.5, 80.0, -3.5, 45.0, -10.0)
        );
        for (wire, expected) in [
            (vec![12], ids::play::serverbound::CLIENT_TICK_END),
            (
                vec![27, 0, 0, 0, 0, 0, 0, 0, 9],
                ids::play::serverbound::KEEP_ALIVE,
            ),
            (vec![60, 0], ids::play::serverbound::PUNCH),
            (vec![25, 99, 1, 0], ids::play::serverbound::ATTACK),
        ] {
            let packet = server.serverbound(&wire).unwrap().unwrap();
            let mut r = Reader::new(&packet);
            assert_eq!(r.varint().unwrap(), expected);
            play::Serverbound::decode(expected, r.rest()).unwrap();
        }
    }

    #[test]
    fn a_774_relative_teleport_ack_rebuilds_every_queued_step() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let mut pos = Writer::new();
        pos.varint(nids::play::serverbound::MOVE_PLAYER_POS);
        for v in [10.0, -60.0, 10.0] {
            pos.f64(v);
        }
        pos.bool(true);
        server.serverbound(&pos.data).unwrap();
        let mut rot = Writer::new();
        rot.varint(nids::play::serverbound::MOVE_PLAYER_ROT);
        rot.f32(90.0);
        rot.f32(30.0);
        rot.bool(false);
        server.serverbound(&rot.data).unwrap();
        for teleport in [
            play::PlayerPosition {
                teleport: 2,
                position: [1.0, 2.0, 3.0],
                delta: [0.0; 3],
                yaw: 10.0,
                pitch: 5.0,
                relatives: 31,
            },
            play::PlayerPosition {
                teleport: 3,
                position: [0.5, -1.0, 0.25],
                delta: [0.0; 3],
                yaw: -20.0,
                pitch: -150.0,
                relatives: 31,
            },
        ] {
            server
                .serving_clientbound(&play::Clientbound::PlayerPosition(teleport).encode())
                .unwrap()
                .unwrap();
        }
        let ack = |id| {
            let mut w = Writer::new();
            w.varint(nids::play::serverbound::ACCEPT_TELEPORTATION);
            w.varint(id);
            let packet = server.serverbound(&w.data).unwrap().unwrap();
            let mut r = Reader::new(&packet);
            let id = r.varint().unwrap();
            let play::Serverbound::AcceptTeleportation(p) =
                play::Serverbound::decode(id, r.rest()).unwrap()
            else {
                panic!("expected teleport acknowledgement")
            };
            p
        };
        let p = ack(3);
        assert_eq!(
            (p.id, p.x, p.y, p.z, p.yaw, p.pitch),
            (3, 11.5, -59.0, 13.25, 80.0, -90.0)
        );
        let p = ack(9);
        assert_eq!(
            (p.id, p.x, p.y, p.z, p.yaw, p.pitch),
            (9, 11.5, -59.0, 13.25, 80.0, -90.0)
        );
    }

    #[test]
    fn served_advancements_use_1211_display_positions_and_count_first_icons() {
        use crate::item::{Component, Stack, component};
        use horizon_world::nbt::Tag;
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let title = Tag::String("Title".into());
        let description = Tag::String("Description".into());
        let background = "minecraft:gui/advancements/backgrounds/stone";
        let mut icon = Stack::new(1000, 3);
        icon.added
            .push((component::DYED_COLOR, Component::Int(0x123456)));
        let packet = play::Clientbound::UpdateAdvancements(play::UpdateAdvancements {
            reset: true,
            added: vec![
                play::Advancement {
                    id: "test:root".into(),
                    parent: None,
                    display: None,
                    requirements: vec![],
                    telemetry: false,
                    x: 98.0,
                    y: 99.0,
                },
                play::Advancement {
                    id: "test:child".into(),
                    parent: Some("test:root".into()),
                    display: Some(play::AdvancementDisplay {
                        title: title.clone(),
                        description: description.clone(),
                        icon,
                        frame: 2,
                        show_toast: true,
                        hidden: false,
                        background: Some(background.into()),
                    }),
                    requirements: vec![vec!["one".into(), "two".into()], vec!["three".into()]],
                    telemetry: true,
                    x: 1.5,
                    y: -2.0,
                },
            ],
            removed: vec!["test:gone".into()],
            progress: vec![("test:child".into(), vec![("one".into(), Some(5))])],
            show: true,
        });
        // DisplayInfo.serializeToNetwork in the real 1.21.11 jar writes
        // ItemStack.STREAM_CODEC, background, then x/y inside the display.
        let mut expected = Writer::new();
        expected.varint(nids::play::clientbound::UPDATE_ADVANCEMENTS);
        expected.bool(true);
        expected.varint(2);
        expected.string("test:root");
        expected.bool(false);
        expected.bool(false);
        expected.varint(0);
        expected.bool(false);
        expected.string("test:child");
        expected.bool(true);
        expected.string("test:root");
        expected.bool(true);
        expected.nbt(&title);
        expected.nbt(&description);
        expected.varint(3);
        expected.varint(1000); // count, native item ID
        expected.varint(1);
        expected.varint(0);
        expected.varint(42); // native dyed_color
        expected.i32(0x123456);
        expected.varint(2);
        expected.i32(3);
        expected.string(background);
        expected.f32(1.5);
        expected.f32(-2.0);
        expected.varint(2);
        expected.varint(2);
        expected.string("one");
        expected.string("two");
        expected.varint(1);
        expected.string("three");
        expected.bool(true);
        expected.varint(1);
        expected.string("test:gone");
        expected.varint(1);
        expected.string("test:child");
        expected.varint(1);
        expected.string("one");
        expected.bool(true);
        expected.i64(5);
        expected.bool(true);
        let _pinned = crate::adapter::ids::pinned();
        let wire = server
            .serving_clientbound(&packet.encode())
            .unwrap()
            .unwrap();
        assert_eq!(wire, expected.data);
    }

    #[test]
    fn the_handshake_of_a_served_client_keeps_its_protocol() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        let mut w = Writer::new();
        w.varint(ids::handshake::serverbound::INTENTION);
        w.varint(PROTOCOL);
        w.string("Horizon");
        w.u16(25566);
        w.varint(crate::packets::handshake::LOGIN);
        let out = server.serverbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), nids::handshake::serverbound::INTENTION);
        assert_eq!(r.varint().unwrap(), PROTOCOL);
        assert_eq!(r.string(255).unwrap(), "Horizon");
        assert_eq!(server.reading(), State::Login);
    }

    #[test]
    fn a_client_command_never_sends_the_removed_game_rules_action() {
        let n = Native774::new();
        n.set_writing(State::Play);
        let mut body2 = Writer::new();
        body2.varint(2);
        assert!(
            n.serverbound(&body(ids::play::serverbound::CLIENT_COMMAND, &body2.data))
                .unwrap()
                .is_none()
        );
        for action in [0, 1] {
            let n = Native774::new();
            n.set_writing(State::Play);
            let mut payload = Writer::new();
            payload.varint(action);
            let out = n
                .serverbound(&body(ids::play::serverbound::CLIENT_COMMAND, &payload.data))
                .unwrap()
                .unwrap();
            let mut expected = Writer::new();
            expected.varint(nids::play::serverbound::CLIENT_COMMAND);
            expected.varint(action);
            assert_eq!(out, expected.data, "pinned client command {action}");
        }
    }

    #[test]
    fn recorded_serverbound_packets_have_a_1_21_11_id_or_a_rewrite() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-capture-5m/play.jsonl");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        use ids::play::serverbound as sb;
        let rewritten = [
            sb::ACCEPT_TELEPORTATION,
            sb::PLAYER_ACTION,
            sb::INTERACT,
            sb::ATTACK,
            sb::PUNCH,
            sb::SIGN_UPDATE,
        ];
        let mut checked = 0;
        let mut missing = Vec::new();
        for line in text.lines() {
            let Ok(packet) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if packet["dir"] != "serverbound" {
                continue;
            }
            let name = packet["name"].as_str().unwrap_or("?");
            let Some(pinned) = (0..256).find(|&id| {
                ids::name(State::Play, crate::Direction::Serverbound, id) == Some(name)
            }) else {
                continue;
            };
            checked += 1;
            if VERSION.serverbound_id(State::Play, pinned).is_none() && !rewritten.contains(&pinned)
            {
                missing.push(name.to_owned());
            }
        }
        assert!(checked > 100, "{checked} serverbound packets checked");
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "no 1.21.11 id: {missing:?}");
    }

    #[test]
    fn a_punch_is_the_main_hand_swing() {
        let n = Native774::new();
        n.set_writing(State::Play);
        let out = n
            .serverbound(&body(ids::play::serverbound::PUNCH, &[]))
            .unwrap()
            .unwrap();
        assert_eq!(out, vec![nids::play::serverbound::SWING as u8, 0]);
    }

    #[test]
    fn a_custom_click_action_uses_the_1_21_11_play_id() {
        let n = Native774::new();
        n.set_writing(State::Play);
        let payload = b"click";
        let out = n
            .serverbound(&body(ids::play::serverbound::CUSTOM_CLICK_ACTION, payload))
            .unwrap()
            .expect("custom_click_action has a 1.21.11 play id");
        let mut r = Reader::new(&out);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::serverbound::CUSTOM_CLICK_ACTION
        );
        assert_eq!(r.rest(), payload);
    }

    #[test]
    fn a_spectator_action_sends_the_tracked_entitys_uuid() {
        let n = Native774::new();
        n.set_reading(State::Play);
        n.set_writing(State::Play);
        let uuid = 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10;
        let mut added = Writer::new();
        added.varint(7);
        added.uuid(uuid);
        added.varint(0);
        n.clientbound(nids::play::clientbound::ADD_ENTITY, &added.data)
            .unwrap();

        let mut pick = Writer::new();
        crate::buf::OptVarInt::write(&Some(7), &mut pick);
        let out = n
            .serverbound(&body(ids::play::serverbound::SPECTATOR_ACTION, &pick.data))
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::serverbound::TELEPORT_TO_ENTITY
        );
        assert_eq!(r.uuid().unwrap(), uuid);
    }

    #[test]
    fn a_player_action_maps_stab_to_1_21_11_seven() {
        // 26.3 inserted CHANGE_DESTROY_DIRECTION at 1, so later actions shift
        // down by one: pinned STAB 8 is native 7, while pinned 1 has no counterpart.
        for (pinned, native) in [
            (0, Some(0)),
            (2, Some(1)),
            (5, Some(4)),
            (1, None),
            (8, Some(7)),
        ] {
            let n = Native774::new();
            n.set_writing(State::Play);
            let mut w = Writer::new();
            w.varint(pinned);
            w.i64(0x0102_0304_0506_0708);
            let out = n
                .serverbound(&body(ids::play::serverbound::PLAYER_ACTION, &w.data))
                .unwrap();
            match native {
                Some(native) => {
                    let out = out.unwrap();
                    let mut expected = Writer::new();
                    expected.varint(nids::play::serverbound::PLAYER_ACTION);
                    expected.varint(native);
                    expected.i64(0x0102_0304_0506_0708);
                    assert_eq!(out, expected.data, "pinned action {pinned}");
                }
                None => assert!(
                    out.is_none(),
                    "pinned action {pinned} has no 1.21.11 packet"
                ),
            }
        }
    }

    #[test]
    fn a_teleport_acknowledgement_drops_the_position_26_3_echoes() {
        let n = Native774::new();
        n.set_writing(State::Play);
        let mut w = Writer::new();
        w.varint(42);
        w.f64(1.5);
        let out = n
            .serverbound(&body(ids::play::serverbound::ACCEPT_TELEPORTATION, &w.data))
            .unwrap()
            .unwrap();
        let mut expected = Writer::new();
        expected.varint(nids::play::serverbound::ACCEPT_TELEPORTATION);
        expected.varint(42);
        assert_eq!(out, expected.data);
    }

    #[test]
    fn a_creative_slot_carries_its_components_in_the_1_21_11_numbers() {
        use crate::adapter::ids as context;
        use crate::item::{Component, DelimitedSlot, Stack, component};
        let n = Native774::new();
        n.set_writing(State::Play);
        // The client's stack: dyed_color is 47 in the pin, 42 in 1.21.11.
        let mut stack = Stack::new(1, 1);
        stack
            .added
            .push((component::DYED_COLOR, Component::Int(-6265536)));
        let mut w = Writer::new();
        w.i16(36);
        DelimitedSlot::write(&Some(stack.clone()), &mut w);
        let out = n
            .serverbound(&body(
                ids::play::serverbound::SET_CREATIVE_MODE_SLOT,
                &w.data,
            ))
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::serverbound::SET_CREATIVE_MODE_SLOT
        );
        let payload = r.rest();
        let mut r = Reader::new(payload);
        assert_eq!(r.i16().unwrap(), 36);
        assert_eq!(r.varint().unwrap(), 1, "count");
        assert_eq!(r.varint().unwrap(), 1, "item");
        assert_eq!(r.varint().unwrap(), 1, "one added component");
        assert_eq!(r.varint().unwrap(), 0, "none removed");
        assert_eq!(r.varint().unwrap(), 42, "dyed_color as 1.21.11 numbers it");
        // Read back the way the client reads 1.21.11: the same component under the pinned id.
        let decoded = {
            let _native = context::renumbering(VERSION.ids().unwrap(), context::Way::Native);
            play::Serverbound::decode(ids::play::serverbound::SET_CREATIVE_MODE_SLOT, payload)
        };
        match decoded.unwrap() {
            play::Serverbound::SetCreativeModeSlot(p) => {
                assert_eq!(p.item.unwrap().added, stack.added);
            }
            other => panic!("{other:?}"),
        }
    }

    /// 1.21.11 puts a displayed advancement's tab position inside its display;
    /// the pinned release reads it after the whole entry, and every entry has
    /// one. The display's text and icon are 1.21.11's own structures and must
    /// come through byte for byte (re-encoding an icon's components can change
    /// their length and shift everything after it).
    #[test]
    fn advancement_tab_positions_move_out_of_the_display() {
        use horizon_world::nbt::{JavaString, Tag};
        let text = || Tag::String(JavaString::from("test"));
        let mut w = Writer::new();
        w.bool(false);
        w.varint(2);
        // A displayed advancement with a position in its display.
        w.string("test:a");
        w.bool(false);
        w.bool(true);
        w.nbt(&text());
        w.nbt(&text());
        w.varint(1); // item
        w.varint(1); // count
        w.varint(0); // no components added
        w.varint(0); // none removed
        w.varint(0); // frame
        w.i32(0); // flags
        w.f32(1.5);
        w.f32(-2.0);
        w.varint(1);
        w.varint(1);
        w.string("crit");
        w.bool(true); // telemetry
        // One with no display and so no position of its own.
        w.string("test:b");
        w.bool(false);
        w.bool(false);
        w.varint(0);
        w.bool(false);
        // What follows the added advancements.
        w.varint(0);
        w.varint(0);
        w.bool(false);
        let input = w.data;
        let rewritten = advancements(&input).unwrap();
        assert_eq!(
            rewritten.len(),
            input.len() + 8,
            "two floats for the entry without a display"
        );
        let _native = crate::adapter::ids::renumbering(
            VERSION.ids().unwrap(),
            crate::adapter::ids::Way::Native,
        );
        let mut r = Reader::new(&rewritten);
        let packet = crate::packets::play::UpdateAdvancements::read(&mut r).unwrap();
        assert_eq!(r.remaining(), 0);
        assert_eq!(packet.added.len(), 2);
        assert_eq!((packet.added[0].x, packet.added[0].y), (1.5, -2.0));
        assert_eq!((packet.added[1].x, packet.added[1].y), (0.0, 0.0));
        assert!(packet.added[0].display.is_some());
        assert_eq!(packet.added[0].requirements, vec![vec!["crit".to_string()]]);
        assert!(packet.added[0].telemetry);
        assert!(!packet.show);
    }

    /// A real 1.21.11 `level_chunk_with_light` body comes out of `clientbound`
    /// as pinned chunk data carrying exactly the server's block states, whole
    /// sections and nothing left over: the client draws the server's world.
    #[test]
    fn a_774_chunk_translates_to_a_pinned_chunk_the_client_reads() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/1.21.11-capture-5m/play.jsonl");
        if !path.exists() {
            eprintln!("skip: {} missing", path.display());
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut checked = 0;
        for line in text.lines() {
            let Ok(row) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            if row["name"] != "level_chunk_with_light" {
                continue;
            }
            let hex = row["payload_hex"].as_str().unwrap_or("");
            let payload: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            let n = Native774::new();
            n.set_reading(State::Play);
            let (id, body) = n
                .clientbound(play_id("level_chunk_with_light"), &payload)
                .unwrap()
                .expect("the pinned client has a chunk packet");
            assert_eq!(id, ids::play::clientbound::LEVEL_CHUNK_WITH_LIGHT);
            let mut r = Reader::new(&body);
            r.i32().unwrap();
            r.i32().unwrap();
            let chunk = crate::chunk::ChunkData::read(&mut r).unwrap();
            let sections = chunk.sections(24, 0, 0).unwrap();
            assert_eq!(sections.len(), 24);
            // The same payload read as 1.21.11 lays it out: the pinned client's
            // sections must carry exactly these block states, or the translation
            // shifted a byte somewhere.
            let native = super::super::read_chunk(&payload).unwrap();
            assert_eq!(native.sections.len(), 24);
            for (i, (got, want)) in sections.iter().zip(&native.sections).enumerate() {
                for cell in 0..crate::chunk::BLOCKS {
                    assert_eq!(
                        got.states.get(cell),
                        want.states.get(cell),
                        "section {i} block {cell}"
                    );
                }
            }
            // A whole number of sections, nothing left over.
            let mut br = Reader::new(&chunk.buffer);
            for _ in 0..24 {
                br.i16().unwrap();
                br.i16().unwrap();
                crate::chunk::Paletted::read(&mut br, crate::chunk::Strategy::Blocks, 0).unwrap();
                crate::chunk::Paletted::read(&mut br, crate::chunk::Strategy::Biomes, 0).unwrap();
            }
            assert_eq!(br.remaining(), 0, "the pinned buffer holds whole sections");
            checked += 1;
            if checked == 8 {
                break;
            }
        }
        assert!(checked > 0, "no captured chunks to check");
    }

    #[test]
    fn the_intention_states_774_and_moves_both_directions_on() {
        let n = Native774::new();
        let mut w = Writer::new();
        w.varint(crate::PROTOCOL_VERSION);
        w.string("example.org");
        w.u16(25565);
        w.varint(crate::packets::handshake::LOGIN);
        let out = n.intention(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), nids::handshake::serverbound::INTENTION);
        assert_eq!(r.varint().unwrap(), 774);
        assert_eq!(r.string(255).unwrap(), "example.org");
        assert_eq!(r.u16().unwrap(), 25565);
        assert_eq!(r.varint().unwrap(), crate::packets::handshake::LOGIN);
        assert_eq!(r.remaining(), 0);
        assert_eq!((n.reading(), n.writing()), (State::Login, State::Login));
    }
}

#[cfg(test)]
mod interact_tests {
    use super::*;

    // The client's pinned INTERACT carries a low-precision location; 1.21.11 has
    // no such packet. A right-click on a mob becomes 1.21.11's INTERACT_AT (the
    // point as floats, then the hand) followed by INTERACT (the hand), both
    // ending with the sneaking boolean, as ServerboundInteractPacket read them.
    #[test]
    fn a_served_interact_reaches_the_host_but_a_native_follow_up_is_dropped() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let wire = |action: i32| {
            let mut w = Writer::new();
            w.varint(nids::play::serverbound::INTERACT);
            w.varint(12); // entity
            w.varint(action);
            if action == 2 {
                w.f32(1.0);
                w.f32(2.0);
                w.f32(3.0);
            }
            w.varint(1); // hand
            w.bool(true); // sneaking
            w.data
        };
        let body = server.serverbound(&wire(0)).unwrap().unwrap();
        let mut r = Reader::new(&body);
        let id = r.varint().unwrap();
        assert_eq!(id, ids::play::serverbound::INTERACT);
        let play::Serverbound::Interact(p) = play::Serverbound::decode(id, r.rest()).unwrap()
        else {
            panic!("expected a plain interact")
        };
        assert_eq!((p.id, p.hand, p.secondary), (12, 1, true));

        // A native client sends INTERACT_AT and then a duplicate plain INTERACT.
        assert!(server.serverbound(&wire(2)).unwrap().is_some());
        assert!(server.serverbound(&wire(0)).unwrap().is_none());
        assert!(server.serverbound(&wire(0)).unwrap().is_some());

        // A packet between the two makes the plain INTERACT a genuine click again.
        assert!(server.serverbound(&wire(2)).unwrap().is_some());
        assert!(server.serverbound(&[12]).unwrap().is_some());
        assert!(server.serverbound(&wire(0)).unwrap().is_some());
    }

    #[test]
    fn a_swing_or_attack_after_interact_at_keeps_the_next_plain_interact() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        server.set_writing(State::Play);
        let wire = |action: i32| {
            let mut w = Writer::new();
            w.varint(nids::play::serverbound::INTERACT);
            w.varint(12);
            w.varint(action);
            if action == 2 {
                w.f32(1.0);
                w.f32(2.0);
                w.f32(3.0);
            }
            w.varint(1);
            w.bool(true);
            w.data
        };
        let delivered = |packet: Vec<u8>, expected: i32| {
            let mut r = Reader::new(&packet);
            assert_eq!(r.varint().unwrap(), expected);
            play::Serverbound::decode(expected, r.rest()).unwrap()
        };

        assert!(server.serverbound(&wire(2)).unwrap().is_some());
        let punch = server
            .serverbound(&[nids::play::serverbound::SWING as u8, 0])
            .unwrap()
            .unwrap();
        assert!(matches!(
            delivered(punch, ids::play::serverbound::PUNCH),
            play::Serverbound::Punch(_)
        ));
        let interact = server.serverbound(&wire(0)).unwrap().unwrap();
        assert!(matches!(
            delivered(interact, ids::play::serverbound::INTERACT),
            play::Serverbound::Interact(_)
        ));

        assert!(server.serverbound(&wire(2)).unwrap().is_some());
        let mut attack = Writer::new();
        attack.varint(nids::play::serverbound::INTERACT);
        attack.varint(12);
        attack.varint(1);
        attack.bool(false);
        let attack = server.serverbound(&attack.data).unwrap().unwrap();
        assert!(matches!(
            delivered(attack, ids::play::serverbound::ATTACK),
            play::Serverbound::Attack(_)
        ));
        let interact = server.serverbound(&wire(0)).unwrap().unwrap();
        assert!(matches!(
            delivered(interact, ids::play::serverbound::INTERACT),
            play::Serverbound::Interact(_)
        ));

        assert!(server.serverbound(&wire(2)).unwrap().is_some());
        let mut other = Writer::new();
        other.varint(nids::play::serverbound::INTERACT);
        other.varint(99);
        other.varint(0);
        other.varint(1);
        other.bool(true);
        assert!(server.serverbound(&other.data).unwrap().is_some());
        let interact = server.serverbound(&wire(0)).unwrap().unwrap();
        assert!(matches!(
            delivered(interact, ids::play::serverbound::INTERACT),
            play::Serverbound::Interact(_)
        ));
    }

    #[test]
    fn a_served_offhand_swing_keeps_its_hand() {
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_reading(State::Play);
        let out = server
            .serverbound(&[nids::play::serverbound::SWING as u8, 1])
            .unwrap()
            .unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), ids::play::serverbound::SWING_HAND);
        assert_eq!(
            play::Serverbound::decode(ids::play::serverbound::SWING_HAND, r.rest()).unwrap(),
            play::Serverbound::SwingHand(play::SwingHand { hand: 1 })
        );
    }

    #[test]
    fn a_pinned_interact_becomes_a_1_21_11_interact_at_and_interact() {
        let mut w = Writer::new();
        w.varint(12); // entity
        w.varint(1); // hand: off hand
        crate::buf::LpVec3::write(&[0.5, 1.0, -0.25], &mut w);
        w.bool(true); // sneaking
        let ((first_id, first), then) = interact(&w.data).unwrap();

        assert_eq!(first_id, nids::play::serverbound::INTERACT);
        let mut r = Reader::new(&first);
        assert_eq!(r.varint().unwrap(), 12); // entity
        assert_eq!(r.varint().unwrap(), 2); // INTERACT_AT action
        r.f32().unwrap(); // the hit point, as floats
        r.f32().unwrap();
        r.f32().unwrap();
        assert_eq!(r.varint().unwrap(), 1); // hand, as an enum
        assert!(r.bool().unwrap()); // sneaking
        assert_eq!(r.remaining(), 0);

        // The follow-up plain INTERACT, framed with its id as `send` does.
        assert_eq!(
            then,
            vec![nids::play::serverbound::INTERACT as u8, 12, 0, 1, 1]
        );
    }

    /// The host's scoreboard and team updates reach a 774 client under 774's
    /// own ids (`v1_21_11_ids`, not the pinned release's), and their payloads
    /// decode to the same values. The host sends these through
    /// `lan/scoreboard.rs`; a guest that sees a `/scoreboard` sidebar or a team
    /// relies on the id renumbering and the shared layouts lining up, so this
    /// pins all five packet shapes over the 774 wire at once. The ids differ
    /// from the pinned release (`SET_SCORE` 112 vs 108, `SET_OBJECTIVE` 108 vs
    /// 104), so a pass-through without renumbering would land on the wrong
    /// client handler.
    #[test]
    fn served_scoreboard_packets_use_774_ids_with_the_same_contents() {
        use crate::packets::play::{
            NumberFormat, ResetScore, SetDisplayObjective, SetObjective, SetPlayerTeam, SetScore,
            TeamParameters,
        };
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        // One request per packet: the pinned id and layout the host writes, the
        // 774 id the client reads, and the decoded value it must equal.
        let _pinned = crate::adapter::ids::pinned();

        let mut w = Writer::new();
        w.varint(ids::play::clientbound::SET_OBJECTIVE);
        SetObjective::write(
            &SetObjective {
                name: "audit".into(),
                method: 0,
                display: Some((
                    horizon_world::nbt::Tag::String("Audit".into()),
                    0,
                    Some(NumberFormat::Blank),
                )),
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::SET_OBJECTIVE,
            "objective goes out as 774's SET_OBJECTIVE"
        );
        let objective = SetObjective::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!(objective.name, "audit");
        assert_eq!(objective.method, 0);
        assert_eq!(objective.display.as_ref().map(|d| d.1), Some(0));

        let mut w = Writer::new();
        w.varint(ids::play::clientbound::SET_DISPLAY_OBJECTIVE);
        SetDisplayObjective::write(
            &SetDisplayObjective {
                slot: 1,
                objective: "audit".into(),
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::SET_DISPLAY_OBJECTIVE
        );
        let display = SetDisplayObjective::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!((display.slot, display.objective.as_str()), (1, "audit"));

        let mut w = Writer::new();
        w.varint(ids::play::clientbound::SET_SCORE);
        SetScore::write(
            &SetScore {
                owner: "Alpha".into(),
                objective: "audit".into(),
                score: 7,
                display: None,
                number_format: None,
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(r.varint().unwrap(), nids::play::clientbound::SET_SCORE);
        let score = SetScore::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!(
            (score.owner.as_str(), score.objective.as_str(), score.score),
            ("Alpha", "audit", 7)
        );

        let mut w = Writer::new();
        w.varint(ids::play::clientbound::RESET_SCORE);
        ResetScore::write(
            &ResetScore {
                owner: "Alpha".into(),
                objective: Some("audit".into()),
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(r.varint().unwrap(), nids::play::clientbound::RESET_SCORE);
        let reset = ResetScore::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!(reset.owner, "Alpha");
        assert_eq!(reset.objective.as_deref(), Some("audit"));

        // A team add carries its parameters in the pinned layout; the served
        // body must read back as the same team in 774.
        let mut w = Writer::new();
        w.varint(ids::play::clientbound::SET_PLAYER_TEAM);
        SetPlayerTeam::write(
            &SetPlayerTeam {
                name: "red".into(),
                method: 0,
                parameters: Some(TeamParameters {
                    display_name: horizon_world::nbt::Tag::String("Red".into()),
                    prefix: horizon_world::nbt::Tag::String("[".into()),
                    suffix: horizon_world::nbt::Tag::String("]".into()),
                    name_tag_visibility: 0,
                    collision_rule: 0,
                    color: Some(12),
                    options: 1,
                }),
                players: vec!["Alpha".into()],
            },
            &mut w,
        );
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::SET_PLAYER_TEAM
        );
        // 774 reorders the team parameters; `team()` is the pinned-layout
        // reader for a served body, then the shared codec decodes it.
        let back = team(r.rest()).unwrap();
        let team = SetPlayerTeam::read(&mut Reader::new(&back)).unwrap();
        assert_eq!(team.name, "red");
        assert_eq!(team.method, 0);
        assert_eq!(team.players, ["Alpha"]);
        let params = team.parameters.expect("the team keeps its parameters");
        assert_eq!(params.color, Some(12));
        assert_eq!(params.options, 1);
    }

    /// A villager trade a host opens reaches a 1.21.11 client as 774's
    /// `merchant_offers` (id 50, not the pinned 53), with its cost and result
    /// stacks intact. `MERCHANT_OFFERS` shares the item-carrying branch of the
    /// serving rewrite but had no test over it, so a villager on a 1.21.11
    /// server could lose its offers silently.
    #[test]
    fn served_merchant_offers_use_774_id_with_their_stacks() {
        use crate::item::Stack;
        use crate::packets::play::{MerchantOffers, NetCost, NetOffer};
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        let _pinned = crate::adapter::ids::pinned();
        let offers = MerchantOffers {
            container: 4,
            offers: vec![NetOffer {
                cost_a: NetCost {
                    item: 5,
                    count: 1,
                    components: Vec::new(),
                },
                result: Stack::new(300, 2),
                cost_b: Some(NetCost {
                    item: 7,
                    count: 3,
                    components: Vec::new(),
                }),
                out_of_stock: false,
                uses: 12,
                max_uses: 16,
                xp: 5,
                special_price: 0,
                price_multiplier: 0.05,
                demand: 0,
            }],
            level: 2,
            xp: 40,
            show_progress: true,
            can_restock: false,
        };
        let mut w = Writer::new();
        w.varint(ids::play::clientbound::MERCHANT_OFFERS);
        MerchantOffers::write(&offers, &mut w);
        let served = server.serving_clientbound(&w.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::MERCHANT_OFFERS,
            "offers go out as 774's merchant_offers"
        );
        let back = MerchantOffers::read(&mut Reader::new(r.rest())).unwrap();
        assert_eq!(back.container, 4);
        assert_eq!((back.level, back.xp), (2, 40));
        assert!(back.show_progress);
        assert!(!back.can_restock);
        let offer = &back.offers[0];
        assert_eq!((offer.cost_a.item, offer.cost_a.count), (5, 1));
        assert_eq!((offer.result.item, offer.result.count), (300, 2));
        let cost_b = offer.cost_b.as_ref().expect("the second cost is kept");
        assert_eq!((cost_b.item, cost_b.count), (7, 3));
        assert_eq!((offer.uses, offer.max_uses), (12, 16));
    }

    /// A carried stack a host sends reaches a 1.21.11 client as 774's
    /// `set_cursor_item` with its component patch in 774's component numbers.
    /// Most 774 guests only ever got carried stacks through this packet when
    /// they picked an item up in a container, so its item branch was never
    /// driven: `SET_CURSOR_ITEM` fell to the pass-through arm, which left the
    /// pinned component id (41) in a body the guest reads as 774's (45). The
    /// served patch is compared against the same stack encoded natively, so a
    /// missing remap shows up byte for byte.
    #[test]
    fn served_cursor_item_rewrites_its_component_to_774_numbers() {
        use crate::adapter::ids::Way;
        use crate::item::{Component, Stack};
        use crate::packets::play::SetCursorItem;
        let server = std::sync::Arc::new(Native774::new()).server_session();
        server.set_writing(State::Play);
        // Component `stored_enchantments` is the pinned kind 45 and 1.21.11's id 41
        // (`component::STORED_ENCHANTMENTS`, remapped by `DATA_COMPONENT_TYPE_DOWN`).
        // An empty list carries no inner enchantment ids, so only the type id moves.
        let stack = Stack {
            added: vec![(
                crate::item::component::STORED_ENCHANTMENTS,
                Component::Enchantments(Vec::new()),
            )],
            ..Stack::new(26, 2)
        };
        let packet = SetCursorItem {
            item: Some(stack.clone()),
        };
        // What the host writes: the pinned id, then the patch in pinned numbers.
        let mut pinned = Writer::new();
        {
            let _pinned = crate::adapter::ids::pinned();
            pinned.varint(ids::play::clientbound::SET_CURSOR_ITEM);
            SetCursorItem::write(&packet, &mut pinned);
        }
        let served = server.serving_clientbound(&pinned.data).unwrap().unwrap();
        let mut r = Reader::new(&served);
        assert_eq!(
            r.varint().unwrap(),
            nids::play::clientbound::SET_CURSOR_ITEM,
            "the carried stack goes out as 774's set_cursor_item"
        );
        // The same packet written in 1.21.11's numbers is the body the guest expects.
        let expected = {
            let _write = VERSION
                .ids()
                .map(|ids| crate::adapter::ids::renumbering(ids, Way::NativeWrite));
            let mut w = Writer::new();
            SetCursorItem::write(&packet, &mut w);
            w.data
        };
        assert_eq!(
            r.rest(),
            &expected[..],
            "the patch carries 774's component id, not the pinned one"
        );
    }
}
