//! Native protocol 774 (1.21.11). Ids are the data generator's
//! ([`crate::v1_21_11_ids`]), not a translation of protocol 777.
//! Shared codecs are used only where the wire layout is the same.
//! `login_finished` is the profile alone: 1.21.11 has no session id after it.
use std::time::{Duration, Instant};

use crate::{
    Direction, Error, Result, State,
    buf::{Codec, Reader, Writer},
    connection::Connection,
    crypto::offline_uuid,
    packets::{
        configuration::{self, ClientInformation},
        handshake,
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
    let mut keep_alives = 0;
    let mut pings = 0;
    let end = Instant::now() + hold;
    while Instant::now() < end {
        let (id, payload) = match c.recv() {
            Ok(packet) => packet,
            Err(err) if err.is_timed_out() => continue,
            Err(err) => return Err(err),
        };
        let packet_name = ids::name(State::Play, Direction::Clientbound, id)
            .unwrap_or("unknown")
            .to_string();
        packets.push(WirePacket {
            direction: "clientbound",
            id,
            name: packet_name,
            payload: payload.clone(),
        });
        if id == ids::play::clientbound::DISCONNECT {
            return Err(Error::new(format!(
                "play disconnect after {} packets ({} bytes)",
                packets.len(),
                payload.len()
            )));
        }
        if id == ids::play::clientbound::KEEP_ALIVE {
            let reply = echo(ids::play::serverbound::KEEP_ALIVE, &payload);
            c.send(&reply)?;
            packets.push(WirePacket {
                direction: "serverbound",
                id: ids::play::serverbound::KEEP_ALIVE,
                name: "keep_alive".into(),
                payload,
            });
            keep_alives += 1;
        } else if id == ids::play::clientbound::PING {
            let reply = echo(ids::play::serverbound::PONG, &payload);
            c.send(&reply)?;
            packets.push(WirePacket {
                direction: "serverbound",
                id: ids::play::serverbound::PONG,
                name: "pong".into(),
                payload,
            });
            pings += 1;
        }
    }
    if keep_alives == 0 {
        return Err(Error::new(format!(
            "no play keep_alive in {}s ({} packets)",
            hold.as_secs(),
            packets.len()
        )));
    }
    Ok(Hold {
        player: profile.name,
        packets,
        keep_alives,
        pings,
    })
}

fn echo(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(id);
    w.bytes(payload);
    w.data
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
            | ids::configuration::clientbound::RESOURCE_PACK_PUSH
            | ids::configuration::clientbound::COOKIE_REQUEST => {}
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
}
