//! Bedrock protocol versions, packet ids and the packets of the login, written for each version
//! a client may join with. A version is one row of [`VERSIONS`]; where a packet changed between
//! versions its writer branches on [`Version::at_least`].
//!
//! Layouts follow CloudburstMC/Protocol's serializers (Apache 2.0) for the same protocol numbers.

use crate::io::{Reader, Res, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub protocol: u32,
    /// The game version as the client shows it.
    pub name: &'static str,
}

impl Version {
    pub fn at_least(&self, protocol: u32) -> bool {
        self.protocol >= protocol
    }
}

/// Every Bedrock version the bridge speaks, oldest first. Each one Mojang ships is a new row and,
/// where its packets changed, a branch in the writers (see docs/bedrock.md, "A new Bedrock
/// version").
pub const VERSIONS: &[Version] = &[
    Version { protocol: 2168, name: "1.26.40" },
    Version { protocol: 2169, name: "1.26.45" },
    Version { protocol: 2193, name: "1.26.50" },
    Version { protocol: 2225, name: "1.26.60" },
    Version { protocol: 2259, name: "1.26.70" },
];

pub fn version(protocol: u32) -> Option<Version> {
    VERSIONS.iter().copied().find(|v| v.protocol == protocol)
}

/// The version a client's game build speaks, from the login's `GameVersion` ("1.26.62").
/// Mojang changes packets in hotfixes without a new protocol number (26.44 still says 2169 and
/// talks 2168), so the build decides, as in Geyser's `GameProtocol`.
pub fn version_for_game(game: &str) -> Option<Version> {
    let mut parts = game.strip_prefix("1.").unwrap_or(game).split('.');
    let (major, minor): (u32, u32) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    if major != 26 {
        return None;
    }
    let protocol = match minor {
        40..=44 => 2168,
        45..=49 => 2169,
        50..=59 => 2193,
        60..=69 => 2225,
        70..=79 => 2259,
        _ => return None,
    };
    version(protocol)
}

pub fn newest() -> Version {
    *VERSIONS.last().unwrap()
}

pub fn oldest() -> Version {
    VERSIONS[0]
}

pub mod id {
    pub const LOGIN: u32 = 1;
    pub const PLAY_STATUS: u32 = 2;
    pub const SERVER_TO_CLIENT_HANDSHAKE: u32 = 3;
    pub const CLIENT_TO_SERVER_HANDSHAKE: u32 = 4;
    pub const DISCONNECT: u32 = 5;
    pub const RESOURCE_PACKS_INFO: u32 = 6;
    pub const RESOURCE_PACK_STACK: u32 = 7;
    pub const RESOURCE_PACK_CLIENT_RESPONSE: u32 = 8;
    pub const NETWORK_SETTINGS: u32 = 143;
    pub const REQUEST_NETWORK_SETTINGS: u32 = 193;
}

/// The line a server list shows for this server (RakNet's unconnected pong).
pub fn advertisement(motd: &str, world: &str, players: usize, max: usize, guid: u64, port: u16) -> String {
    let clean = |s: &str| s.replace(';', ",");
    let v = newest();
    format!(
        "MCPE;{};{};{};{players};{max};{guid};{};Survival;1;{port};{port};0;",
        clean(motd),
        v.protocol,
        v.name,
        clean(world)
    )
}

/// A game packet's header: its id; sub-client ids stay 0 (split screen is not offered).
pub fn packet(id: u32, body: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    w.var_u32(id & 0x3ff);
    body(&mut w);
    w.buf
}

pub fn split_header(p: &[u8]) -> Res<(u32, &[u8])> {
    let mut r = Reader::new(p);
    let header = r.var_u32()?;
    Ok((header & 0x3ff, r.rest()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayStatus {
    LoginSuccess = 0,
    /// The client is older than every version the server speaks.
    ClientOutdated = 1,
    /// The client is newer than every version the server speaks.
    ServerOutdated = 2,
    PlayerSpawn = 3,
}

pub fn play_status(s: PlayStatus) -> Vec<u8> {
    packet(id::PLAY_STATUS, |w| {
        w.i32_be(s as i32);
    })
}

/// Bedrock's compression ids as NetworkSettings names them.
pub const COMPRESSION_ZLIB: u16 = 0;
/// Batches below this many bytes go uncompressed.
pub const COMPRESSION_THRESHOLD: u16 = 256;

pub fn network_settings(v: Version) -> Vec<u8> {
    packet(id::NETWORK_SETTINGS, |w| {
        w.u16_le(COMPRESSION_THRESHOLD).u16_le(COMPRESSION_ZLIB).bool(false).u8(0).f32_le(0.0);
        if v.at_least(2259) {
            w.u8(0); // SCTP recovery profile: default
        }
    })
}

pub fn server_to_client_handshake(jwt: &str) -> Vec<u8> {
    packet(id::SERVER_TO_CLIENT_HANDSHAKE, |w| {
        w.string(jwt);
    })
}

pub fn disconnect(message: &str) -> Vec<u8> {
    packet(id::DISCONNECT, |w| {
        w.var_i32(0).var_u32(0).string(message).string(message);
    })
}

/// No packs: the client keeps its own.
pub fn resource_packs_info(_v: Version) -> Vec<u8> {
    packet(id::RESOURCE_PACKS_INFO, |w| {
        w.bool(false).bool(false).bool(false).bool(false);
        w.uuid(0).string("");
        w.var_u32(0);
    })
}

pub fn resource_pack_stack(v: Version) -> Vec<u8> {
    packet(id::RESOURCE_PACK_STACK, |w| {
        w.bool(false).var_u32(0).string(v.name);
        w.u32_le(0); // experiments
        w.bool(false);
        w.u8(0); // editor packs: a bool before 2259, a bit set since
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackResponse {
    Refused,
    SendPacks,
    HaveAllPacks,
    Completed,
}

pub fn read_pack_response(body: &[u8]) -> Res<PackResponse> {
    let mut r = Reader::new(body);
    Ok(match r.var_u32()? {
        0 => PackResponse::Refused,
        1 => PackResponse::SendPacks,
        2 => PackResponse::HaveAllPacks,
        _ => PackResponse::Completed,
    })
}

pub fn read_request_network_settings(body: &[u8]) -> Res<u32> {
    Ok(Reader::new(body).i32_be()? as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_sorted_and_unique() {
        assert!(VERSIONS.windows(2).all(|w| w[0].protocol < w[1].protocol));
        assert_eq!(version(2225).unwrap().name, "1.26.60");
        assert!(version(1).is_none());
    }

    #[test]
    fn network_settings_grows_at_2259() {
        let short = network_settings(version(2225).unwrap());
        let long = network_settings(version(2259).unwrap());
        assert_eq!(long.len(), short.len() + 1);
        // id 143 is a two-byte var-int, then 2+2+1+1+4 bytes
        assert_eq!(short.len(), 2 + 10);
    }

    #[test]
    fn headers_round_trip() {
        let p = play_status(PlayStatus::LoginSuccess);
        let (id, body) = split_header(&p).unwrap();
        assert_eq!(id, id::PLAY_STATUS);
        assert_eq!(body, [0, 0, 0, 0]);
    }

    #[test]
    fn the_advertisement_names_the_newest_version() {
        let a = advertisement("Hi;there", "World", 1, 8, 42, 19132);
        assert!(a.starts_with("MCPE;Hi,there;2259;1.26.70;1;8;42;World;"));
    }

    #[test]
    fn game_builds_pick_their_codec() {
        assert_eq!(version_for_game("1.26.62").map(|v| v.protocol), Some(2225));
        assert_eq!(version_for_game("1.26.44").map(|v| v.protocol), Some(2168));
        assert_eq!(version_for_game("26.51").map(|v| v.protocol), Some(2193));
        assert_eq!(version_for_game("1.21.130"), None);
        assert_eq!(version_for_game("nonsense"), None);
    }
}
