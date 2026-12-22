//! The bridge's front door: a RakNet server whose clients go through [`Conn`]'s login. The host
//! polls it from its server thread, gets [`GateEvent`]s and sends game packets back.

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::time::Instant;

use crate::conn::{Conn, Stage, Step};
use crate::login::Identity;
use crate::proto::{self, Version};
use crate::raknet::{RakEvent, RakServer};

/// Bedrock's default port; the server list's LAN entry and "Add server" both start from it.
pub const DEFAULT_PORT: u16 = 19132;

#[derive(Debug)]
pub enum GateEvent {
    /// A player finished logging in and waits for the world.
    Joined { addr: SocketAddr, version: Version, identity: Identity },
    /// A game packet from a joined player.
    Packet { addr: SocketAddr, id: u32, body: Vec<u8> },
    /// A joined player is gone.
    Left { addr: SocketAddr },
    /// A connection ended before or during the login; the reason is for the host's log.
    Refused { addr: SocketAddr, reason: String },
}

pub struct Gate {
    rak: RakServer,
    conns: HashMap<SocketAddr, Conn>,
    encrypt: bool,
    motd: String,
    world: String,
    max_players: usize,
}

impl Gate {
    pub fn bind(addr: SocketAddr) -> io::Result<Self> {
        let guid = u64::from_le_bytes(crate::crypto::random_bytes::<8>());
        let rak = RakServer::bind(addr, guid)?;
        let mut g = Self { rak, conns: HashMap::new(), encrypt: true, motd: "Horizon".into(), world: "Horizon".into(), max_players: 8 };
        g.advertise();
        Ok(g)
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.rak.local_addr()
    }

    /// What the Bedrock server list shows.
    pub fn set_listing(&mut self, motd: &str, world: &str, max_players: usize) {
        self.motd = motd.to_string();
        self.world = world.to_string();
        self.max_players = max_players;
        self.advertise();
    }

    /// Encryption is on unless a test turns it off.
    pub fn set_encryption(&mut self, on: bool) {
        self.encrypt = on;
    }

    pub fn players(&self) -> usize {
        self.conns.values().filter(|c| c.stage == Stage::Ready).count()
    }

    fn advertise(&mut self) {
        let port = self.rak.local_addr().map(|a| a.port()).unwrap_or(DEFAULT_PORT);
        let line = proto::advertisement(&self.motd, &self.world, self.players(), self.max_players, self.rak.guid(), port);
        self.rak.set_advertisement(&line);
    }

    pub fn send(&mut self, addr: SocketAddr, packets: &[Vec<u8>]) {
        if let Some(c) = self.conns.get_mut(&addr) {
            c.send(packets);
            for b in c.outbox.drain(..) {
                self.rak.send(addr, &b);
            }
        }
    }

    /// Shows `message` on the player's disconnect screen and closes the connection.
    pub fn kick(&mut self, addr: SocketAddr, message: &str) {
        if let Some(mut c) = self.conns.remove(&addr) {
            c.kick(message);
            for b in c.outbox.drain(..) {
                self.rak.send(addr, &b);
            }
            self.rak.poll(Instant::now(), &mut Vec::new());
            self.rak.disconnect(addr);
        }
    }

    pub fn poll(&mut self, now: Instant) -> Vec<GateEvent> {
        let mut raw = Vec::new();
        self.rak.poll(now, &mut raw);
        let mut out = Vec::new();
        let mut closed = Vec::new();
        for ev in raw {
            match ev {
                RakEvent::Connected(addr) => {
                    self.conns.insert(addr, Conn::new(self.encrypt));
                }
                RakEvent::Message(addr, msg) => {
                    let Some(c) = self.conns.get_mut(&addr) else { continue };
                    for step in c.receive(&msg) {
                        match step {
                            Step::Joined => out.push(GateEvent::Joined {
                                addr,
                                version: c.version.unwrap(),
                                identity: c.identity.clone().unwrap(),
                            }),
                            Step::Packet(id, body) => out.push(GateEvent::Packet { addr, id, body }),
                            Step::Close(reason) => {
                                out.push(GateEvent::Refused { addr, reason });
                                closed.push(addr);
                            }
                        }
                    }
                    for b in c.outbox.drain(..) {
                        self.rak.send(addr, &b);
                    }
                }
                RakEvent::Disconnected(addr) => {
                    if self.conns.remove(&addr).is_some_and(|c| c.stage == Stage::Ready) {
                        out.push(GateEvent::Left { addr });
                    }
                }
            }
        }
        if !closed.is_empty() {
            self.rak.poll(now, &mut Vec::new());
            for addr in closed {
                self.conns.remove(&addr);
                self.rak.disconnect(addr);
            }
        }
        self.advertise();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn::tests::TestClient;
    use crate::io::{Reader, Writer};
    use crate::proto::id;
    use crate::raknet::{Frame, MAGIC, write_address};
    use std::collections::BTreeMap;
    use std::net::UdpSocket;
    use std::time::Duration;

    /// Just enough of a RakNet client to log in over a real socket.
    struct RakClient {
        sock: UdpSocket,
        server: SocketAddr,
        seq: u32,
        message: u32,
        order: u32,
        splits: BTreeMap<u16, Vec<Option<Vec<u8>>>>,
        inbox: Vec<Vec<u8>>,
    }

    impl RakClient {
        fn new(server: SocketAddr) -> Self {
            let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
            sock.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
            Self { sock, server, seq: 0, message: 0, order: 0, splits: BTreeMap::new(), inbox: Vec::new() }
        }

        fn raw(&self, w: &Writer) {
            self.sock.send_to(&w.buf, self.server).unwrap();
        }

        fn recv_raw(&self) -> Option<Vec<u8>> {
            let mut b = [0u8; 2048];
            self.sock.recv(&mut b).ok().map(|n| b[..n].to_vec())
        }

        fn send(&mut self, body: &[u8]) {
            let f = Frame {
                reliability: 3,
                message_index: self.message,
                sequence_index: 0,
                order_index: self.order,
                channel: 0,
                split: None,
                body: body.to_vec(),
            };
            self.message += 1;
            self.order += 1;
            let mut w = Writer::with(0x84);
            w.u24_le(self.seq);
            self.seq += 1;
            f.write(&mut w);
            self.raw(&w);
        }

        /// Pumps the server and collects whole messages.
        fn pump(&mut self, gate: &mut Gate, events: &mut Vec<GateEvent>) {
            for _ in 0..20 {
                events.extend(gate.poll(Instant::now()));
                while let Some(d) = self.recv_raw() {
                    if d[0] & 0x40 != 0 || d[0] & 0x20 != 0 {
                        continue;
                    }
                    let mut r = Reader::new(&d[1..]);
                    let seq = r.u24_le().unwrap();
                    let mut ack = Writer::with(0xc0);
                    ack.u16_be(1).u8(1).u24_le(seq);
                    self.raw(&ack);
                    while r.remaining() > 0 {
                        let f = Frame::read(&mut r).unwrap();
                        match f.split {
                            None => self.inbox.push(f.body),
                            Some((count, sid, index)) => {
                                let parts = self.splits.entry(sid).or_insert_with(|| vec![None; count as usize]);
                                parts[index as usize] = Some(f.body);
                                if parts.iter().all(Option::is_some) {
                                    let parts = self.splits.remove(&sid).unwrap();
                                    self.inbox.push(parts.into_iter().flatten().flatten().collect());
                                }
                            }
                        }
                    }
                }
            }
        }

        fn take_game(&mut self, tc: &mut TestClient) -> Vec<(u32, Vec<u8>)> {
            let msgs: Vec<Vec<u8>> = self.inbox.drain(..).filter(|m| m[0] == 0xfe).collect();
            msgs.iter().flat_map(|m| tc.read(m)).collect()
        }
    }

    #[test]
    fn a_client_finds_the_server_and_logs_in_over_udp() {
        let mut gate = Gate::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        gate.set_listing("Test", "World", 4);
        let server = gate.local_addr().unwrap();
        let mut c = RakClient::new(server);
        let mut events = Vec::new();

        // The server list's ping.
        let mut ping = Writer::with(0x01);
        ping.i64_be(1).bytes(&MAGIC).i64_be(99);
        c.raw(&ping);
        gate.poll(Instant::now());
        let pong = c.recv_raw().unwrap();
        assert_eq!(pong[0], 0x1c);
        let text = String::from_utf8_lossy(&pong[35..]).to_string();
        assert!(text.starts_with("MCPE;Test;"), "{text}");

        // Open connection 1 and 2.
        let mut r1 = Writer::with(0x05);
        r1.bytes(&MAGIC).u8(11).bytes(&[0u8; 1000]);
        c.raw(&r1);
        gate.poll(Instant::now());
        let reply1 = c.recv_raw().unwrap();
        assert_eq!(reply1[0], 0x06);
        let mtu = u16::from_be_bytes([reply1[26], reply1[27]]);
        assert_eq!(mtu as usize, 1 + 16 + 1 + 1000 + 28);
        let mut r2 = Writer::with(0x07);
        r2.bytes(&MAGIC);
        write_address(&mut r2, server);
        r2.u16_be(mtu).i64_be(7);
        c.raw(&r2);
        gate.poll(Instant::now());
        assert_eq!(c.recv_raw().unwrap()[0], 0x08);

        // Connected handshake.
        let mut req = Writer::with(0x09);
        req.i64_be(7).i64_be(5).bool(false);
        c.send(&req.buf);
        c.pump(&mut gate, &mut events);
        assert!(c.inbox.iter().any(|m| m[0] == 0x10), "no connection accepted");
        c.inbox.clear();
        let mut nic = Writer::with(0x13);
        write_address(&mut nic, server);
        c.send(&nic.buf);
        c.pump(&mut gate, &mut events);

        // The Bedrock login, encrypted, as in conn's test.
        let mut tc = TestClient::new();
        let settings = crate::proto::packet(id::REQUEST_NETWORK_SETTINGS, |w| {
            w.i32_be(2225);
        });
        let b = tc.batch(&[settings]);
        c.send(&b);
        c.pump(&mut gate, &mut events);
        assert_eq!(c.take_game(&mut tc)[0].0, id::NETWORK_SETTINGS);
        tc.compress_from_now();
        let login = crate::proto::packet(id::LOGIN, |w| {
            w.bytes(&crate::login::tests::offline_login(2225, "Kent", &tc.key));
        });
        let b = tc.batch(&[login]);
        c.send(&b);
        c.pump(&mut gate, &mut events);
        let got = c.take_game(&mut tc);
        assert_eq!(got[0].0, id::SERVER_TO_CLIENT_HANDSHAKE);
        tc.handshake(&got[0].1);
        let b = tc.batch(&[crate::proto::packet(id::CLIENT_TO_SERVER_HANDSHAKE, |_| {})]);
        c.send(&b);
        c.pump(&mut gate, &mut events);
        assert_eq!(c.take_game(&mut tc)[0].0, id::PLAY_STATUS);
        for status in [2u32, 3] {
            let p = crate::proto::packet(id::RESOURCE_PACK_CLIENT_RESPONSE, |w| {
                w.var_u32(status).string("x");
            });
            let b = tc.batch(&[p]);
            c.send(&b);
            c.pump(&mut gate, &mut events);
        }
        let joined = events.iter().find_map(|e| match e {
            GateEvent::Joined { identity, version, .. } => Some((identity.name.clone(), version.protocol)),
            _ => None,
        });
        assert_eq!(joined, Some(("Kent".to_string(), 2225)));
        assert_eq!(gate.players(), 1);

        // A world-sized batch crosses as split frames.
        let addr = c.sock.local_addr().unwrap();
        let big: Vec<u8> = (0..20000u32).map(|i| (i * 7) as u8).collect();
        let p = crate::proto::packet(58, |w| {
            w.bytes(&big);
        });
        c.take_game(&mut tc);
        gate.send(addr, &[p]);
        c.pump(&mut gate, &mut events);
        let got = c.take_game(&mut tc);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, big);
    }
}
