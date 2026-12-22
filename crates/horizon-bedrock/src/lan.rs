//! NetherNet's LAN discovery: how a Bedrock client finds worlds on its network ("Friends → LAN
//! Games") and joins one without HTTP or a host name. Everything travels on UDP 7551:
//!
//! - The client broadcasts a request; a world answers with its server data (name, level, players,
//!   version), once per data version, and shows up in the list.
//! - Joining, the client sends `CONNECTREQUEST <connection id> <SDP offer>` in a message; the world
//!   answers `CONNECTRESPONSE <connection id> <SDP answer>`, and both trickle
//!   `CANDIDATEADD <connection id> <candidate>`. WebRTC then runs as with HTTP signaling.
//!
//! Each packet is AES-256-ECB (PKCS#7) under SHA-256 of the application id, behind an HMAC-SHA256
//! of the plain text with the same key. Reference: CloudburstMC/Network's `nethernet` branch
//! (`NetherNetDiscovery`, `NetherNetConstants`, `ServerData`), Apache 2.0.

use aes::Aes256;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use sha2::{Digest, Sha256};

pub const PORT: u16 = 7551;
const APPLICATION_ID: u64 = 0xDEAD_BEEF;
pub const REQUEST: u16 = 0;
pub const RESPONSE: u16 = 1;
pub const MESSAGE: u16 = 2;
/// The longest a signal is declared; a longer one runs on to the end of the packet.
const MAX_DECLARED_SIGNAL: usize = 1140;
/// The longest a packet is declared, as clients and BDS do.
const MAX_DECLARED_PACKET: usize = 1172;

fn key() -> [u8; 32] {
    Sha256::digest(APPLICATION_ID.to_le_bytes()).into()
}

fn hmac(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut inner = [0x36u8; 64];
    let mut outer = [0x5cu8; 64];
    for (i, k) in key.iter().enumerate() {
        inner[i] ^= k;
        outer[i] ^= k;
    }
    let h = Sha256::new().chain_update(inner).chain_update(data).finalize();
    Sha256::new().chain_update(outer).chain_update(h).finalize().into()
}

/// A packet (id, sender, padding, body) as it goes on the wire.
pub fn seal(packet: &[u8]) -> Vec<u8> {
    let key = key();
    let mut plain = Vec::with_capacity(packet.len() + 2);
    plain.extend_from_slice(&((packet.len() + 2).min(MAX_DECLARED_PACKET) as u16).to_le_bytes());
    plain.extend_from_slice(packet);
    let mac = hmac(&key, &plain);
    let pad = 16 - plain.len() % 16;
    plain.extend(std::iter::repeat_n(pad as u8, pad));
    let aes = Aes256::new(GenericArray::from_slice(&key));
    for block in plain.chunks_mut(16) {
        aes.encrypt_block(GenericArray::from_mut_slice(block));
    }
    let mut out = mac.to_vec();
    out.extend(plain);
    out
}

/// The packet inside `datagram` (after its length prefix), if its HMAC holds.
pub fn open(datagram: &[u8]) -> Option<Vec<u8>> {
    if datagram.len() < 32 + 16 || !(datagram.len() - 32).is_multiple_of(16) {
        return None;
    }
    let key = key();
    let (mac, data) = datagram.split_at(32);
    let mut plain = data.to_vec();
    let aes = Aes256::new(GenericArray::from_slice(&key));
    for block in plain.chunks_mut(16) {
        aes.decrypt_block(GenericArray::from_mut_slice(block));
    }
    let pad = *plain.last()? as usize;
    if pad == 0 || pad > 16 || pad > plain.len() || !plain[plain.len() - pad..].iter().all(|&b| b as usize == pad) {
        return None;
    }
    plain.truncate(plain.len() - pad);
    if hmac(&key, &plain) != *<&[u8; 32]>::try_from(mac).ok()? || plain.len() < 2 {
        return None;
    }
    Some(plain.split_off(2))
}

/// A discovery packet read: its kind and who sent it.
#[derive(Debug, PartialEq, Eq)]
pub enum Packet {
    Request { sender: u64 },
    Response { sender: u64 },
    /// A signal for `recipient` (0: anyone).
    Message { sender: u64, recipient: u64, text: String },
}

pub fn parse(packet: &[u8]) -> Option<Packet> {
    let id = u16::from_le_bytes(packet.get(0..2)?.try_into().ok()?);
    let sender = u64::from_le_bytes(packet.get(2..10)?.try_into().ok()?);
    let body = packet.get(18..)?;
    Some(match id {
        REQUEST => Packet::Request { sender },
        RESPONSE => Packet::Response { sender },
        MESSAGE => {
            let recipient = u64::from_le_bytes(body.get(0..8)?.try_into().ok()?);
            let len = u32::from_le_bytes(body.get(8..12)?.try_into().ok()?) as usize;
            let rest = body.get(12..)?;
            if rest.len() < len {
                return None;
            }
            let len = if len < MAX_DECLARED_SIGNAL { len } else { rest.len() };
            Packet::Message { sender, recipient, text: String::from_utf8_lossy(&rest[..len]).into_owned() }
        }
        _ => return None,
    })
}

fn header(id: u16, sender: u64) -> Vec<u8> {
    let mut p = Vec::with_capacity(64);
    p.extend_from_slice(&id.to_le_bytes());
    p.extend_from_slice(&sender.to_le_bytes());
    p.extend_from_slice(&[0; 8]);
    p
}

/// A signal to `recipient`, sealed.
pub fn message(sender: u64, recipient: u64, text: &str) -> Vec<u8> {
    let mut p = header(MESSAGE, sender);
    p.extend_from_slice(&recipient.to_le_bytes());
    p.extend_from_slice(&(text.len().min(MAX_DECLARED_SIGNAL) as u32).to_le_bytes());
    p.extend_from_slice(text.as_bytes());
    seal(&p)
}

/// What the LAN list shows of a world.
#[derive(Clone, Debug)]
pub struct ServerData {
    pub server_name: String,
    pub level_name: String,
    pub protocol: u32,
    pub version: String,
    pub game_type: i32,
    pub players: usize,
    pub max_players: usize,
}

/// The answers to a request, sealed: data version 6 (1.26.40–1.26.45), then 7 (1.26.50 on).
pub fn responses(sender: u64, data: &ServerData) -> Vec<Vec<u8>> {
    [6u8, 7].iter().map(|&v| seal(&[header(RESPONSE, sender), server_data(data, v)].concat())).collect()
}

fn var_u32(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn zigzag(out: &mut Vec<u8>, v: i32) {
    var_u32(out, ((v << 1) ^ (v >> 31)) as u32);
}

fn string(out: &mut Vec<u8>, s: &str) {
    var_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

/// The server data of `version`, hex-encoded behind its length, as `ServerData.encode`.
fn server_data(d: &ServerData, version: u8) -> Vec<u8> {
    let nonce = format!("{:016x}", u64::from_le_bytes(crate::crypto::random_bytes::<8>()));
    let mut b = vec![version];
    if version == 6 {
        string(&mut b, &d.server_name);
        string(&mut b, &d.level_name);
        zigzag(&mut b, d.game_type);
        b.extend_from_slice(&(d.players as i32).to_le_bytes());
        b.extend_from_slice(&(d.max_players as i32).to_le_bytes());
        b.extend_from_slice(&[0, 0, 1, 0]); // editor, hardcore, online auth, self-signed auth
        string(&mut b, &nonce);
        zigzag(&mut b, 2); // transport: NetherNet
        zigzag(&mut b, 4); // connection: LAN WebRTC signaling
    } else {
        string(&mut b, &d.server_name);
        zigzag(&mut b, d.protocol as i32);
        string(&mut b, &d.version);
        string(&mut b, &d.level_name);
        zigzag(&mut b, d.players as i32);
        zigzag(&mut b, d.max_players as i32);
        zigzag(&mut b, d.game_type);
        b.extend_from_slice(&[0, 0, 1, 0]);
        string(&mut b, &nonce);
        zigzag(&mut b, 4);
    }
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let mut out = (hex.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(hex.as_bytes());
    out
}

/// A signal's parts: its type, its connection id and the rest.
pub fn split_signal(text: &str) -> Option<(&str, &str, &str)> {
    let mut parts = text.splitn(3, ' ');
    let kind = parts.next()?;
    let id = parts.next().filter(|id| !id.is_empty() && id.bytes().all(|b| (b'!'..=b'~').contains(&b)))?;
    Some((kind, id, parts.next().unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_seal_and_open() {
        let p = message(7, 9, "CONNECTREQUEST 123 v=0");
        let plain = open(&p).unwrap();
        assert_eq!(parse(&plain), Some(Packet::Message { sender: 7, recipient: 9, text: "CONNECTREQUEST 123 v=0".into() }));
        let mut bad = p.clone();
        bad[40] ^= 1;
        assert_eq!(open(&bad), None);
        assert_eq!(open(&p[..20]), None);
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        // RFC 4231 test case 2 has a short key; ours is always 32 bytes, so check case 1's shape
        // against a key padded the way HMAC pads it.
        let mut key = [0u8; 32];
        key[..20].copy_from_slice(&[0x0b; 20]);
        let mac = hmac(&key, b"Hi There");
        let hex: String = mac.iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(hex, "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
    }

    #[test]
    fn requests_get_two_responses_a_client_can_read() {
        let req = seal(&header(REQUEST, 42));
        assert_eq!(parse(&open(&req).unwrap()), Some(Packet::Request { sender: 42 }));
        let data = ServerData { server_name: "Мир".into(), level_name: "World".into(), protocol: 2225, version: "1.26.60".into(), game_type: 0, players: 1, max_players: 8 };
        let r = responses(5, &data);
        assert_eq!(r.len(), 2);
        let plain = open(&r[1]).unwrap();
        assert_eq!(parse(&plain), Some(Packet::Response { sender: 5 }));
        let body = &plain[18..];
        let len = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
        let hex = std::str::from_utf8(&body[4..4 + len]).unwrap();
        assert!(hex.starts_with("07"));
        // The name: its length (6 bytes of UTF-8), then the bytes.
        assert!(hex[2..].starts_with("06d09cd0b8d180"));
    }

    #[test]
    fn signals_split() {
        assert_eq!(split_signal("CANDIDATEADD 77 candidate:1 1 udp"), Some(("CANDIDATEADD", "77", "candidate:1 1 udp")));
        assert_eq!(split_signal("CONNECTERROR 77"), Some(("CONNECTERROR", "77", "")));
        assert_eq!(split_signal("Ping"), None);
    }
}
