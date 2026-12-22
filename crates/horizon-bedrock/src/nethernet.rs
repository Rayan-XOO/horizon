//! NetherNet, the transport current Bedrock clients join servers over (RakNet is the old one):
//! HTTP signaling on a TCP port, then WebRTC (ICE, DTLS, SCTP data channels) on a UDP port.
//!
//! The client asks `GET /v1/join` for the server's status, then posts its SDP offer to
//! `POST /v1/join/<network id>`. The offer carries an `a=identity` line: a token and a detached
//! signature over the offer's DTLS fingerprints. The answer carries the server's own, signed with a
//! key the server keeps ([`ServerIdentity`]). Bedrock batches then travel on the data channel
//! `ReliableDataChannel`, each message led by a byte counting the segments still to come.
//!
//! Reference: CloudburstMC/Network's `nethernet` branch (Apache 2.0), which Geyser runs on.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use p384::SecretKey;
use str0m::change::SdpOffer;
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig};

use crate::crypto::{self, Jwt};
use crate::proto;

pub const RELIABLE_CHANNEL: &str = "ReliableDataChannel";
/// The client's second channel: packets it can lose (LevelSoundEvent), in the same segments.
pub const UNRELIABLE_CHANNEL: &str = "UnreliableDataChannel";
/// The largest SCTP message NetherNet sends, its segment byte included.
const MAX_MESSAGE: usize = 10_000;
const MAX_SEGMENTS: usize = 256;
const MAX_ASSEMBLED: usize = 8 << 20;
const MAX_REQUEST: usize = 64 << 10;
const MAX_HTTP_CONNS: usize = 32;
const MAX_PEERS: usize = 32;
const HTTP_IDLE: Duration = Duration::from_secs(15);

pub type PeerId = u64;

/// The key a server signs its SDP answers with, and its token. Clients may pin it, so a host keeps
/// one per world ([`ServerIdentity::from_secret_bytes`]).
pub struct ServerIdentity {
    key: SecretKey,
    token: String,
}

impl ServerIdentity {
    pub fn generate() -> Self {
        Self::from_key(crypto::new_secret())
    }

    pub fn from_secret_bytes(bytes: &[u8]) -> Option<Self> {
        SecretKey::from_slice(bytes).ok().map(Self::from_key)
    }

    pub fn secret_bytes(&self) -> Vec<u8> {
        self.key.to_bytes().to_vec()
    }

    fn from_key(key: SecretKey) -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let claims = serde_json::json!({
            "cpk": crypto::encode_key(&key.public_key()),
            "iat": now,
            "iss": "self",
        });
        let token = crypto::sign_jws(&key, &claims.to_string());
        Self { key, token }
    }

    /// `sdp` with this server's `a=identity` line ahead of its first media line.
    pub fn with_assertion(&self, sdp: &str) -> String {
        let detached = crypto::sign_jws(&self.key, &canonical_fingerprints(sdp));
        let mut parts = detached.split('.');
        let (h, _, s) = (parts.next().unwrap(), parts.next(), parts.next().unwrap());
        let assertion = serde_json::json!({ "token": self.token, "fingerprints": format!("{h}..{s}") }).to_string();
        let identity = serde_json::json!({ "idp": { "domain": "self", "protocol": "default" }, "assertion": assertion });
        let line = format!("a=identity:{}", STANDARD.encode(identity.to_string()));
        let eol = if sdp.contains("\r\n") { "\r\n" } else { "\n" };
        let mut out = Vec::new();
        let mut inserted = false;
        for l in sdp.split(eol) {
            if !inserted && l.starts_with("m=") {
                out.push(line.as_str());
                inserted = true;
            }
            out.push(l);
        }
        if !inserted {
            out.push(&line);
        }
        out.join(eol)
    }
}

/// The JSON NetherNet signs a description's DTLS fingerprints as.
pub fn canonical_fingerprints(sdp: &str) -> String {
    let entries: Vec<String> = sdp
        .split('\n')
        .filter_map(|l| l.strip_prefix("a=fingerprint:"))
        .filter_map(|l| {
            let mut p = l.trim().split(' ');
            Some(format!(r#"{{"algorithm":"{}","digest":"{}"}}"#, p.next()?, p.next()?))
        })
        .collect();
    format!(r#"{{"fingerprint":[{}]}}"#, entries.join(","))
}

/// Who the offer says the player is: its identity token's claims. The token's signature (Mojang's
/// authentication service) is not checked here; the Bedrock login that follows names the player
/// again and binds them to their key.
#[derive(Debug, Clone, Default)]
pub struct OfferIdentity {
    pub name: Option<String>,
    pub xuid: Option<String>,
    /// The token's `cpk`: the key the player's login chain must be signed with.
    pub key: Option<p384::PublicKey>,
    /// The fingerprint signature verified with the token's key.
    pub fingerprints_signed: bool,
    /// Mojang's authorization service signed the token ([`crate::mojang`]); set by the server.
    pub verified: bool,
    pub token: String,
}

pub fn offer_identity(sdp: &str) -> Option<OfferIdentity> {
    let value = sdp.split('\n').find_map(|l| l.strip_prefix("a=identity:"))?.trim();
    let outer: serde_json::Value = serde_json::from_slice(&STANDARD.decode(value).ok()?).ok()?;
    let assertion: serde_json::Value = serde_json::from_str(outer.get("assertion")?.as_str()?).ok()?;
    let raw = assertion.get("token")?.as_str()?.to_string();
    let token = Jwt::parse(&raw).ok()?;
    let s = |k: &str| token.claims.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let key = s("cpk").and_then(|k| crypto::parse_key(&k).ok());
    let mut id = OfferIdentity { name: s("xname"), xuid: s("xid"), key, fingerprints_signed: false, verified: false, token: raw };
    let detached = assertion.get("fingerprints").and_then(|f| f.as_str()).and_then(|d| d.split_once(".."));
    if let (Some(key), Some((h, sig))) = (id.key, detached) {
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(canonical_fingerprints(sdp));
        if let Ok(jws) = Jwt::parse(&format!("{h}.{payload}.{sig}")) {
            id.fingerprints_signed = jws.verify_es384(&key);
        }
    }
    Some(id)
}

/// The status `GET /v1/join` answers with.
#[derive(Debug, Clone)]
pub struct Status {
    pub name: String,
    pub level: String,
    pub players: usize,
    pub max_players: usize,
}

fn status_json(s: &Status, protocol: u32, version: &str) -> String {
    serde_json::json!({
        "dataVersion": 7,
        "name": s.name,
        "protocol": protocol,
        "version": version,
        "level": s.level,
        "players": s.players,
        "maxPlayers": s.max_players,
        "gameType": 0,
        "editor": false,
        "hardcore": false,
        "onlineAuth": true,
        "selfSignedAuth": false,
        "nonce": format!("{:016x}", u64::from_le_bytes(crypto::random_bytes::<8>())),
        "transportLayer": 2,
        "connection": 4,
    })
    .to_string()
}

#[derive(Debug, PartialEq, Eq)]
pub enum NetEvent {
    /// The reliable channel opened: Bedrock packets may flow.
    Connected(PeerId),
    /// One whole Bedrock batch (no `0xfe` in front, NetherNet has none).
    Message(PeerId, Vec<u8>),
    Closed(PeerId),
}

struct HttpConn {
    stream: TcpStream,
    buf: Vec<u8>,
    out: Vec<u8>,
    last: Instant,
    peer: SocketAddr,
    local: SocketAddr,
    closing: bool,
}

/// Pipes a Java client's connection to `backend`, starting with the bytes already read, on two
/// threads of its own.
fn forward_java(client: TcpStream, first: Vec<u8>, backend: SocketAddr) {
    std::thread::spawn(move || {
        let _ = client.set_nonblocking(false);
        let Ok(mut server) = TcpStream::connect_timeout(&backend, std::time::Duration::from_secs(5)) else { return };
        let _ = server.set_nodelay(true);
        let _ = client.set_nodelay(true);
        if server.write_all(&first).is_err() {
            return;
        }
        let (Ok(mut client_r), Ok(mut server_w)) = (client.try_clone(), server.try_clone()) else { return };
        let up = std::thread::spawn(move || {
            let _ = io::copy(&mut client_r, &mut server_w);
            let _ = server_w.shutdown(std::net::Shutdown::Write);
        });
        let mut client_w = client;
        let _ = io::copy(&mut server, &mut client_w);
        let _ = client_w.shutdown(std::net::Shutdown::Both);
        let _ = up.join();
    });
}

/// How much the data channel may hold unacknowledged: chunks come in bursts of megabytes.
const SCTP_BUFFER: usize = 1 << 20;

struct Peer {
    rtc: Rtc,
    offer: OfferIdentity,
    host: SocketAddr,
    reliable: Option<ChannelId>,
    assembly: Vec<u8>,
    expected: Option<u8>,
    /// The unreliable channel and its own segments in assembly.
    unreliable: Option<ChannelId>,
    loose: Vec<u8>,
    loose_expected: Option<u8>,
    outbox: Vec<Vec<u8>>,
    /// Segments the data channel did not take yet (its buffer was full), in order.
    queued: std::collections::VecDeque<Vec<u8>>,
    open: bool,
}

pub struct NetherNetServer {
    tcp: TcpListener,
    udp: UdpSocket,
    identity: ServerIdentity,
    http: Vec<HttpConn>,
    peers: HashMap<PeerId, Peer>,
    next_peer: PeerId,
    pub status: Status,
    /// Mojang's token keys. With them, offers whose token they do not verify are refused; without,
    /// offers are taken on their word (only the fingerprint signature is checked).
    pub jwks: Option<crate::mojang::Jwks>,
    /// The address answers name for the media port, when the server sits behind a forward (NAT,
    /// a container) and the address the signaling reached is not one the client can send to.
    pub public_ip: Option<IpAddr>,
    trace: bool,
    /// A Java Edition server for Java clients that come to the signaling port: the same address
    /// then serves both editions.
    pub java_forward: Option<SocketAddr>,
    /// LAN discovery on UDP 7551 ([`crate::lan`]), once [`NetherNetServer::enable_lan`] opened it.
    lan: Option<UdpSocket>,
    /// This server's network id on the LAN.
    lan_id: u64,
    /// LAN joins by connection id: the peer, its answer, and who asked (clients repeat a request
    /// until it is answered).
    lan_joins: HashMap<String, (PeerId, String, u64)>,
}

impl NetherNetServer {
    /// Signaling on TCP `signaling`, media on UDP `media`. The answer names the media port, so it
    /// need not be the signaling one (RakNet may hold that UDP port).
    pub fn bind(signaling: SocketAddr, media: SocketAddr, identity: ServerIdentity, status: Status) -> io::Result<Self> {
        let tcp = TcpListener::bind(signaling)?;
        tcp.set_nonblocking(true)?;
        let udp = UdpSocket::bind(media)?;
        udp.set_nonblocking(true)?;
        Ok(Self {
            tcp,
            udp,
            identity,
            http: Vec::new(),
            peers: HashMap::new(),
            next_peer: 1,
            status,
            public_ip: None,
            jwks: None,
            trace: std::env::var_os("HORIZON_BEDROCK_TRACE").is_some(),
            java_forward: None,
            lan: None,
            lan_id: u64::from_le_bytes(crypto::random_bytes::<8>()) | 1,
            lan_joins: HashMap::new(),
        })
    }

    /// Answers LAN discovery: the world shows in Bedrock's LAN list and is joined from there, with
    /// no host name and no internet.
    pub fn enable_lan(&mut self) -> io::Result<()> {
        self.enable_lan_on(SocketAddr::from(([0, 0, 0, 0], crate::lan::PORT)))
    }

    fn enable_lan_on(&mut self, addr: SocketAddr) -> io::Result<()> {
        let sock = UdpSocket::bind(addr)?;
        sock.set_broadcast(true)?;
        sock.set_nonblocking(true)?;
        self.lan = Some(sock);
        Ok(())
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.tcp.local_addr()
    }

    /// Sends one Bedrock batch (its leading `0xfe`, if any, dropped).
    pub fn send(&mut self, peer: PeerId, batch: &[u8]) {
        let batch = batch.strip_prefix(&[0xfe]).unwrap_or(batch);
        if let Some(p) = self.peers.get_mut(&peer) {
            p.outbox.push(batch.to_vec());
        }
    }

    /// Who the peer's offer said it was (its key binds the Bedrock login to the transport).
    pub fn offer(&self, peer: PeerId) -> Option<&OfferIdentity> {
        self.peers.get(&peer).map(|p| &p.offer)
    }

    pub fn close(&mut self, peer: PeerId) {
        if let Some(mut p) = self.peers.remove(&peer) {
            Self::flush_outbox(&mut p);
            let _ = Self::drive(&self.udp, &mut p, Instant::now());
            p.rtc.disconnect();
        }
    }

    pub fn poll(&mut self, now: Instant) -> Vec<NetEvent> {
        let mut events = Vec::new();
        self.accept_http(now);
        self.serve_http(now);
        self.receive_udp(now);
        self.receive_lan();
        let peers = &self.peers;
        self.lan_joins.retain(|_, (peer, ..)| peers.contains_key(peer));
        let ids: Vec<PeerId> = self.peers.keys().copied().collect();
        for id in ids {
            let mut p = self.peers.remove(&id).unwrap();
            Self::flush_outbox(&mut p);
            let mut why = "WebRTC stopped";
            let alive = Self::drive(&self.udp, &mut p, now).map(|evs| {
                for ev in evs {
                    match ev {
                        Event::ChannelOpen(cid, label) if label == RELIABLE_CHANNEL => {
                            p.reliable = Some(cid);
                            if !p.open {
                                p.open = true;
                                events.push(NetEvent::Connected(id));
                            }
                        }
                        Event::ChannelData(d) if Some(d.id) == p.reliable => {
                            if let Some(msg) = Self::assemble(&mut p, &d.data) {
                                events.push(NetEvent::Message(id, msg));
                            }
                        }
                        // The client's sounds come this way: dropped, it played none.
                        Event::ChannelOpen(cid, label) if label == UNRELIABLE_CHANNEL => p.unreliable = Some(cid),
                        Event::ChannelData(d) if Some(d.id) == p.unreliable => {
                            if let Some(msg) = Self::assemble_parts(&mut p.loose, &mut p.loose_expected, &d.data) {
                                events.push(NetEvent::Message(id, msg));
                            }
                        }
                        Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                            why = "ICE disconnected (no consent checks from the client)";
                            return false;
                        }
                        Event::ChannelClose(cid) if Some(cid) == p.reliable => why = "the client closed the data channel",
                        _ => {}
                    }
                }
                p.rtc.is_alive()
            });
            match alive {
                Ok(true) => {
                    self.peers.insert(id, p);
                }
                other => {
                    if p.open {
                        match other {
                            Err(e) => log::warn!("[nethernet] peer {id} closed: {e}"),
                            _ => log::warn!("[nethernet] peer {id} closed: {why}, {} segments still queued", p.queued.len()),
                        }
                        events.push(NetEvent::Closed(id));
                    }
                }
            }
        }
        events
    }

    /// Joins a message's segments: the first byte counts those still to come.
    fn assemble(p: &mut Peer, data: &[u8]) -> Option<Vec<u8>> {
        Self::assemble_parts(&mut p.assembly, &mut p.expected, data)
    }

    /// One channel's segments: the first byte counts those still to come.
    fn assemble_parts(assembly: &mut Vec<u8>, expected: &mut Option<u8>, data: &[u8]) -> Option<Vec<u8>> {
        let (&remaining, body) = data.split_first()?;
        if expected.is_some_and(|e| e != remaining) {
            assembly.clear();
            *expected = None;
            return None;
        }
        if assembly.len() + body.len() > MAX_ASSEMBLED {
            assembly.clear();
            *expected = None;
            return None;
        }
        assembly.extend_from_slice(body);
        if remaining == 0 {
            *expected = None;
            Some(std::mem::take(assembly))
        } else {
            *expected = Some(remaining - 1);
            None
        }
    }

    /// Cuts the outbox into segments and writes as many as the channel takes: a full SCTP buffer
    /// refuses writes, and what it refused waits for the next poll (dropping it lost chunks).
    fn flush_outbox(p: &mut Peer) {
        let Some(cid) = p.reliable else { return };
        for batch in p.outbox.drain(..) {
            let chunks: Vec<&[u8]> = batch.chunks(MAX_MESSAGE - 1).collect();
            if chunks.len() > MAX_SEGMENTS {
                continue;
            }
            for (i, chunk) in chunks.iter().enumerate() {
                let mut m = Vec::with_capacity(chunk.len() + 1);
                m.push((chunks.len() - 1 - i) as u8);
                m.extend_from_slice(chunk);
                p.queued.push_back(m);
            }
        }
        let Some(mut ch) = p.rtc.channel(cid) else { return };
        while let Some(m) = p.queued.front() {
            match ch.write(true, m) {
                Ok(true) => {
                    p.queued.pop_front();
                }
                _ => break,
            }
        }
    }

    /// Runs one peer's WebRTC until it waits: sends what it wants sent, returns its events.
    fn drive(udp: &UdpSocket, p: &mut Peer, now: Instant) -> Result<Vec<Event>, str0m::RtcError> {
        let mut events = Vec::new();
        p.rtc.handle_input(Input::Timeout(now))?;
        loop {
            match p.rtc.poll_output()? {
                Output::Timeout(_) => return Ok(events),
                Output::Transmit(t) => {
                    let _ = udp.send_to(&t.contents, t.destination);
                }
                Output::Event(e) => events.push(e),
            }
        }
    }

    fn receive_udp(&mut self, now: Instant) {
        let mut buf = [0u8; 2048];
        loop {
            let (n, source) = match self.udp.recv_from(&mut buf) {
                Ok(r) => r,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
                Err(_) => return,
            };
            for p in self.peers.values_mut() {
                // The socket listens on every address; ICE knows it by the host candidate it was
                // given, so that is the destination each peer is asked about.
                let Ok(contents) = buf[..n].try_into() else { break };
                let input = Input::Receive(now, Receive { proto: Protocol::Udp, source, destination: p.host, contents });
                if p.rtc.accepts(&input) {
                    let _ = p.rtc.handle_input(input);
                    break;
                }
            }
        }
    }

    fn accept_http(&mut self, now: Instant) {
        loop {
            match self.tcp.accept() {
                Ok((stream, peer)) => {
                    if self.http.len() >= MAX_HTTP_CONNS || stream.set_nonblocking(true).is_err() {
                        continue;
                    }
                    let local = stream.local_addr().unwrap_or_else(|_| self.tcp.local_addr().unwrap());
                    self.http.push(HttpConn { stream, buf: Vec::new(), out: Vec::new(), last: now, peer, local, closing: false });
                }
                Err(_) => return,
            }
        }
    }

    fn serve_http(&mut self, now: Instant) {
        let mut conns = std::mem::take(&mut self.http);
        conns.retain_mut(|c| self.serve_one(c, now));
        self.http = conns;
    }

    /// `false` once the connection is done with.
    fn serve_one(&mut self, c: &mut HttpConn, now: Instant) -> bool {
        let mut chunk = [0u8; 8192];
        loop {
            match c.stream.read(&mut chunk) {
                Ok(0) => {
                    if self.trace && !c.buf.is_empty() {
                        log::warn!("[nethernet] {} closed with {} unparsed bytes: {:?}", c.peer, c.buf.len(), String::from_utf8_lossy(&c.buf[..c.buf.len().min(200)]));
                    } else if self.trace {
                        log::warn!("[nethernet] {} closed the connection", c.peer);
                    }
                    return false;
                }
                Ok(n) => {
                    c.last = now;
                    c.buf.extend_from_slice(&chunk[..n]);
                    if c.buf.len() > MAX_REQUEST {
                        return false;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => return false,
            }
        }
        // The client tries TLS first and falls back to plain HTTP when the connection closes.
        if c.buf.first() == Some(&0x16) {
            if self.trace {
                log::warn!("[nethernet] {} opened with TLS ({} bytes): refused, plain HTTP expected next", c.peer, c.buf.len());
            }
            return false;
        }
        // A Java client on the same port: its handshake is a length then packet 0 (or the legacy
        // ping, 0xfe), never an HTTP method. Handed to the Java server whole.
        if let Some(backend) = self.java_forward
            && (c.buf.first() == Some(&0xfe) || (c.buf.len() >= 2 && c.buf[1] == 0 && c.buf[0] < 0x80))
        {
            if self.trace {
                log::warn!("[nethernet] {} is a Java client: forwarded to {backend}", c.peer);
            }
            if let Ok(stream) = c.stream.try_clone() {
                forward_java(stream, std::mem::take(&mut c.buf), backend);
            }
            return false;
        }
        while let Some((request, used)) = parse_request(&c.buf) {
            if self.trace {
                let head = String::from_utf8_lossy(&c.buf[..used - request.body.len()]);
                log::warn!("[nethernet] {} request:\n{}", c.peer, head.trim_end());
            }
            c.buf.drain(..used);
            let response = self.respond(&request, c.peer, c.local);
            if self.trace {
                log::warn!("[nethernet] {} {} {} -> {}", c.peer, request.method, request.path, response.lines().next().unwrap_or(""));
            }
            c.out.extend_from_slice(response.as_bytes());
            if request.close {
                c.closing = true;
            }
        }
        if !c.out.is_empty() {
            match c.stream.write(&c.out) {
                Ok(n) => {
                    c.out.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => return false,
            }
        }
        if c.closing && c.out.is_empty() {
            return false;
        }
        now.duration_since(c.last) < HTTP_IDLE
    }

    fn respond(&mut self, r: &Request, peer: SocketAddr, local: SocketAddr) -> String {
        if r.path == "/v1/join" {
            if r.method != "GET" {
                return http(405, "text/plain", "");
            }
            let wanted = query(&r.query, "protocol").and_then(|p| p.parse().ok()).and_then(proto::version);
            let v = wanted.unwrap_or_else(proto::newest);
            return http(200, "application/json", &status_json(&self.status, v.protocol, v.name));
        }
        let Some(network_id) = r.path.strip_prefix("/v1/join/").filter(|id| !id.is_empty() && !id.contains('/')) else {
            return http(404, "text/plain", "");
        };
        if r.method != "POST" {
            return http(405, "text/plain", "");
        }
        if self.peers.len() >= MAX_PEERS {
            return http(503, "text/plain", "");
        }
        let offer_text = String::from_utf8_lossy(&r.body).to_string();
        if self.trace {
            let who = offer_identity(&offer_text).map(|w| (w.name, w.xuid));
            log::warn!("[nethernet] offer from {peer} (network id {network_id}): {who:?}");
        }
        let Some(mut who) = offer_identity(&offer_text).filter(|w| w.fingerprints_signed && w.key.is_some()) else {
            // As Cloudburst: an offer must carry an identity whose key signed its fingerprints.
            if self.trace {
                log::warn!("[nethernet] {peer}: offer without a signed identity, refused");
            }
            return http(403, "text/plain", "");
        };
        if let Some(jwks) = &self.jwks {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            match crate::mojang::verify_token(&who.token, jwks, now) {
                Ok(_) => who.verified = true,
                Err(e) => {
                    if self.trace {
                        log::warn!("[nethernet] {peer}: token refused: {e}");
                    }
                    return http(403, "text/plain", "");
                }
            }
        }
        match self.answer(&offer_text, local, who) {
            Ok(answer) => http(200, "application/sdp", &answer),
            Err(e) => {
                if self.trace {
                    log::warn!("[nethernet] cannot answer {peer}: {e}");
                }
                http(400, "text/plain", "")
            }
        }
    }

    fn answer(&mut self, offer: &str, local: SocketAddr, who: OfferIdentity) -> Result<String, String> {
        let offer = SdpOffer::from_sdp_string(offer).map_err(|e| e.to_string())?;
        let mut rtc = RtcConfig::new()
            .set_crypto_provider(std::sync::Arc::new(str0m::crypto::from_feature_flags()))
            .set_ice_lite(true)
            .set_sctp_max_buffered_amount(SCTP_BUFFER)
            .build(Instant::now());
        let udp_port = self.udp.local_addr().map_err(|e| e.to_string())?.port();
        // The address the client reached us on is one it can send to.
        let host = SocketAddr::new(unmap(local.ip()), udp_port);
        let announced = SocketAddr::new(self.public_ip.unwrap_or(host.ip()), udp_port);
        rtc.add_local_candidate(Candidate::host(announced, "udp").map_err(|e| e.to_string())?);
        let answer = rtc.sdp_api().accept_offer(offer).map_err(|e| e.to_string())?;
        let id = self.next_peer;
        self.next_peer += 1;
        self.peers.insert(id, Peer { rtc, offer: who, host: announced, reliable: None, assembly: Vec::new(), expected: None, unreliable: None, loose: Vec::new(), loose_expected: None, outbox: Vec::new(), queued: Default::default(), open: false });
        Ok(self.identity.with_assertion(&answer.to_sdp_string()))
    }
}

impl NetherNetServer {
    fn receive_lan(&mut self) {
        let Some(sock) = self.lan.as_ref() else { return };
        let mut buf = [0u8; 8192];
        let mut got = Vec::new();
        while got.len() < 64 {
            match sock.recv_from(&mut buf) {
                Ok((n, from)) => got.push((buf[..n].to_vec(), from)),
                Err(_) => break,
            }
        }
        for (datagram, from) in got {
            self.lan_packet(&datagram, from);
        }
    }

    fn lan_send(&self, to: SocketAddr, datagram: &[u8]) {
        if let Some(sock) = &self.lan {
            let _ = sock.send_to(datagram, to);
        }
    }

    fn lan_packet(&mut self, datagram: &[u8], from: SocketAddr) {
        use crate::lan::{self, Packet};
        let Some(plain) = lan::open(datagram) else { return };
        match lan::parse(&plain) {
            Some(Packet::Request { sender }) if sender != self.lan_id => {
                let v = proto::newest();
                let data = lan::ServerData {
                    server_name: self.status.name.clone(),
                    level_name: self.status.level.clone(),
                    protocol: v.protocol,
                    version: v.name.to_owned(),
                    game_type: 0,
                    players: self.status.players,
                    max_players: self.status.max_players,
                };
                for response in lan::responses(self.lan_id, &data) {
                    self.lan_send(from, &response);
                }
            }
            Some(Packet::Message { sender, recipient, text }) if sender != self.lan_id && (recipient == self.lan_id || recipient == 0) => {
                let Some((kind, conn, payload)) = lan::split_signal(&text) else { return };
                match kind {
                    "CONNECTREQUEST" => self.lan_offer(sender, conn, payload, from),
                    "CANDIDATEADD" => {
                        let peer = self.lan_joins.get(conn).map(|j| j.0);
                        let candidate = Candidate::from_sdp_string(payload.trim().trim_start_matches("a="));
                        if let (Some(p), Ok(c)) = (peer.and_then(|id| self.peers.get_mut(&id)), candidate) {
                            p.rtc.add_remote_candidate(c);
                        }
                    }
                    "CONNECTERROR" => {
                        if let Some((peer, ..)) = self.lan_joins.remove(conn) {
                            log::warn!("[nethernet] LAN join {conn} failed on the client");
                            self.close(peer);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A LAN join's offer: answered as an HTTP one is, through messages.
    fn lan_offer(&mut self, sender: u64, conn: &str, sdp: &str, from: SocketAddr) {
        if let Some((_, answer, _)) = self.lan_joins.get(conn) {
            // The client repeats its request until the answer arrives.
            let answer = answer.clone();
            self.lan_answer(sender, conn, &answer, from);
            return;
        }
        if self.peers.len() >= MAX_PEERS {
            return;
        }
        // An identity line, when there is one, must hold as over HTTP; a LAN offer may have none,
        // and then the Bedrock login stands on its own.
        let mut who = OfferIdentity::default();
        if sdp.contains("a=identity:") {
            let Some(w) = offer_identity(sdp).filter(|w| w.fingerprints_signed && w.key.is_some()) else {
                log::warn!("[nethernet] LAN offer from {from} with a broken identity, refused");
                return;
            };
            who = w;
            if let Some(jwks) = &self.jwks {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                match crate::mojang::verify_token(&who.token, jwks, now) {
                    Ok(_) => who.verified = true,
                    Err(e) => {
                        log::warn!("[nethernet] LAN offer from {from}: token refused: {e}");
                        return;
                    }
                }
            }
        }
        let local = local_towards(from).unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)));
        match self.answer(sdp, local, who) {
            Ok(answer) => {
                let peer = self.next_peer - 1;
                log::info!("[nethernet] LAN join {conn} from {from}: peer {peer}");
                self.lan_joins.insert(conn.to_owned(), (peer, answer.clone(), sender));
                self.lan_answer(sender, conn, &answer, from);
            }
            Err(e) => log::warn!("[nethernet] cannot answer the LAN offer from {from}: {e}"),
        }
    }

    /// The answer, then its candidates trickled, as Cloudburst's discovery signaling sends them.
    fn lan_answer(&self, recipient: u64, conn: &str, answer: &str, to: SocketAddr) {
        self.lan_send(to, &crate::lan::message(self.lan_id, recipient, &format!("CONNECTRESPONSE {conn} {answer}")));
        for line in answer.lines().filter_map(|l| l.trim().strip_prefix("a=")).filter(|l| l.starts_with("candidate:")) {
            self.lan_send(to, &crate::lan::message(self.lan_id, recipient, &format!("CANDIDATEADD {conn} {line}")));
        }
    }
}

/// This device's address on the route to `peer` (no packet is sent).
fn local_towards(peer: SocketAddr) -> Option<SocketAddr> {
    let sock = UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], 0))).ok()?;
    sock.connect(peer).ok()?;
    sock.local_addr().ok()
}

fn unmap(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    body: Vec<u8>,
    close: bool,
}

fn parse_request(buf: &[u8]) -> Option<(Request, usize)> {
    let end = buf.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let head = std::str::from_utf8(&buf[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut length = 0usize;
    let mut close = false;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        match k.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = v.trim().parse().ok()?,
            "connection" => close = v.trim().eq_ignore_ascii_case("close"),
            _ => {}
        }
    }
    if length > MAX_REQUEST || buf.len() < end + length {
        return None;
    }
    let body = buf[end..end + length].to_vec();
    Some((Request { method, path: path.to_string(), query: query.to_string(), body, close }, end + length))
}

fn query<'a>(q: &'a str, name: &str) -> Option<&'a str> {
    q.split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='))
}

fn http(code: u16, content_type: &str, body: &str) -> String {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Service Unavailable",
    };
    format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFER_LINES: &str = "v=0\r\na=fingerprint:sha-256 AA:BB\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";

    #[test]
    fn fingerprints_canonicalise_like_cloudburst() {
        assert_eq!(canonical_fingerprints(OFFER_LINES), r#"{"fingerprint":[{"algorithm":"sha-256","digest":"AA:BB"}]}"#);
    }

    #[test]
    fn the_assertion_goes_before_the_media_and_verifies() {
        let id = ServerIdentity::generate();
        let sdp = id.with_assertion(OFFER_LINES);
        let lines: Vec<&str> = sdp.split("\r\n").collect();
        let at = lines.iter().position(|l| l.starts_with("a=identity:")).unwrap();
        assert!(lines[at + 1].starts_with("m="));
        let who = offer_identity(&sdp).unwrap();
        assert!(who.fingerprints_signed);
        // A changed fingerprint no longer matches the signature.
        let forged = sdp.replace("AA:BB", "AA:BC");
        assert!(!offer_identity(&forged).unwrap().fingerprints_signed);
    }

    #[test]
    fn requests_parse_with_and_without_bodies() {
        let get = b"GET /v1/join?protocol=2225&version=1.26.62 HTTP/1.1\r\nHost: x\r\n\r\n";
        let (r, used) = parse_request(get).unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str(), used), ("GET", "/v1/join", get.len()));
        assert_eq!(query(&r.query, "protocol"), Some("2225"));
        let post = b"POST /v1/join/123 HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc";
        assert_eq!(parse_request(&post[..post.len() - 1]).map(|r| r.1), None);
        assert_eq!(parse_request(post).unwrap().0.body, b"abc");
    }

    #[test]
    fn java_clients_on_the_signaling_port_reach_the_java_server() {
        let java = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut nn = NetherNetServer::bind("127.0.0.1:0".parse().unwrap(), "127.0.0.1:0".parse().unwrap(), ServerIdentity::generate(), Status { name: "t".into(), level: "t".into(), players: 0, max_players: 1 }).unwrap();
        nn.java_forward = Some(java.local_addr().unwrap());
        let mut client = TcpStream::connect(nn.local_addr().unwrap()).unwrap();
        // A handshake's start: length 16, packet 0, protocol...
        client.write_all(&[16, 0, 0x89, 6, 1, 2, 3]).unwrap();
        let (mut server_side, _) = loop {
            nn.poll(Instant::now());
            java.set_nonblocking(true).unwrap();
            if let Ok(s) = java.accept() {
                break s;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        server_side.set_nonblocking(false).unwrap();
        let mut got = [0u8; 7];
        server_side.read_exact(&mut got).unwrap();
        assert_eq!(got, [16, 0, 0x89, 6, 1, 2, 3]);
        server_side.write_all(b"pong").unwrap();
        let mut back = [0u8; 4];
        client.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"pong");
    }

    #[test]
    fn segments_join_and_gaps_are_dropped() {
        let mut p = Peer {
            rtc: RtcConfig::new().set_crypto_provider(std::sync::Arc::new(str0m::crypto::from_feature_flags())).build(Instant::now()),
            offer: OfferIdentity::default(),
            host: "127.0.0.1:1".parse().unwrap(),
            reliable: None,
            assembly: Vec::new(),
            expected: None,
            unreliable: None,
            loose: Vec::new(),
            loose_expected: None,
            outbox: Vec::new(),
            queued: Default::default(),
            open: false,
        };
        assert_eq!(NetherNetServer::assemble(&mut p, &[1, b'a']), None);
        assert_eq!(NetherNetServer::assemble(&mut p, &[0, b'b']), Some(b"ab".to_vec()));
        assert_eq!(NetherNetServer::assemble(&mut p, &[2, b'x']), None);
        assert_eq!(NetherNetServer::assemble(&mut p, &[0, b'y']), None);
        assert_eq!(NetherNetServer::assemble(&mut p, &[0, b'z']), Some(b"z".to_vec()));
    }
    /// A WebRTC client (str0m) joins over HTTP signaling and a batch goes each way on the
    /// reliable channel, split into segments both ways.
    #[test]
    fn a_webrtc_client_joins_and_messages_cross() {
        use str0m::change::SdpAnswer;
        let status = Status { name: "t".into(), level: "t".into(), players: 0, max_players: 1 };
        let mut server = NetherNetServer::bind("127.0.0.1:0".parse().unwrap(), "127.0.0.1:0".parse().unwrap(), ServerIdentity::generate(), status).unwrap();
        let signaling = server.local_addr().unwrap();

        let provider = std::sync::Arc::new(str0m::crypto::from_feature_flags());
        let mut client = RtcConfig::new().set_crypto_provider(provider).build(Instant::now());
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_nonblocking(true).unwrap();
        let caddr = sock.local_addr().unwrap();
        client.add_local_candidate(Candidate::host(caddr, "udp").unwrap());
        let mut api = client.sdp_api();
        let cid = api.add_channel(RELIABLE_CHANNEL.into());
        let (offer, pending) = api.apply().unwrap();
        // The player's identity line, as a real client's (their token's key signs the fingerprints).
        let body = ServerIdentity::generate().with_assertion(&offer.to_sdp_string());

        let mut tcp = TcpStream::connect(signaling).unwrap();
        write!(tcp, "POST /v1/join/42 HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        tcp.set_nonblocking(true).unwrap();
        let mut reply = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let answer = loop {
            server.poll(Instant::now());
            let mut b = [0u8; 8192];
            if let Ok(n) = tcp.read(&mut b) {
                reply.extend_from_slice(&b[..n]);
            }
            let text = String::from_utf8_lossy(&reply).to_string();
            if let Some((head, sdp)) = text.split_once("\r\n\r\n") {
                let len: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
                if sdp.len() >= len {
                    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
                    break sdp.to_string();
                }
            }
            assert!(Instant::now() < deadline, "no answer");
        };
        assert!(offer_identity(&answer).unwrap().fingerprints_signed);
        let mut bare = TcpStream::connect(signaling).unwrap();
        let unsigned = offer.to_sdp_string();
        write!(bare, "POST /v1/join/43 HTTP/1.1\r\nContent-Length: {}\r\n\r\n{unsigned}", unsigned.len()).unwrap();
        bare.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let mut refused = Vec::new();
        while !String::from_utf8_lossy(&refused).contains("\r\n\r\n") {
            server.poll(Instant::now());
            let mut b = [0u8; 512];
            if let Ok(n) = bare.read(&mut b) {
                refused.extend_from_slice(&b[..n]);
            }
        }
        assert!(refused.starts_with(b"HTTP/1.1 403"), "an offer without an identity is refused");
        client.sdp_api().accept_answer(pending, SdpAnswer::from_sdp_string(&answer).unwrap()).unwrap();

        let big: Vec<u8> = (0..25_000u32).map(|i| i as u8).collect();
        let mut peer = None;
        let mut client_got = None;
        let mut sent = false;
        let deadline = Instant::now() + Duration::from_secs(10);
        while client_got.is_none() {
            assert!(Instant::now() < deadline, "no exchange (peer {peer:?})");
            let now = Instant::now();
            for ev in server.poll(now) {
                match ev {
                    NetEvent::Connected(id) => peer = Some(id),
                    NetEvent::Message(id, m) => {
                        assert_eq!(m, big);
                        server.send(id, &[&[0xfe][..], b"pong"].concat());
                    }
                    NetEvent::Closed(_) => panic!("closed"),
                }
            }
            client.handle_input(Input::Timeout(now)).unwrap();
            loop {
                match client.poll_output().unwrap() {
                    Output::Timeout(_) => break,
                    Output::Transmit(t) => {
                        sock.send_to(&t.contents, t.destination).unwrap();
                    }
                    Output::Event(Event::ChannelOpen(..)) => {}
                    Output::Event(Event::ChannelData(d)) => client_got = Some(d.data),
                    Output::Event(_) => {}
                }
            }
            if peer.is_some()
                && !sent
                && let Some(mut ch) = client.channel(cid)
            {
                let parts: Vec<&[u8]> = big.chunks(MAX_MESSAGE - 1).collect();
                for (i, part) in parts.iter().enumerate() {
                    ch.write(true, &[&[(parts.len() - 1 - i) as u8][..], part].concat()).unwrap();
                }
                sent = true;
            }
            let mut b = [0u8; 2048];
            while let Ok((n, source)) = sock.recv_from(&mut b) {
                let input = Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: caddr, contents: b[..n].try_into().unwrap() });
                client.handle_input(input).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(client_got.unwrap(), [&[0u8][..], b"pong"].concat());
    }

    #[test]
    fn a_lan_client_finds_the_world_and_joins_without_http() {
        use crate::lan::{self, Packet};
        use str0m::change::SdpAnswer;
        let status = Status { name: "Мир".into(), level: "Horizon".into(), players: 0, max_players: 8 };
        let mut server = NetherNetServer::bind("127.0.0.1:0".parse().unwrap(), "127.0.0.1:0".parse().unwrap(), ServerIdentity::generate(), status).unwrap();
        server.enable_lan_on("127.0.0.1:0".parse().unwrap()).unwrap();
        let lan_addr = server.lan.as_ref().unwrap().local_addr().unwrap();
        let disc = UdpSocket::bind("127.0.0.1:0").unwrap();
        disc.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        let me = 0x1234_5678_u64;
        let recv = |server: &mut NetherNetServer| -> Vec<Packet> {
            let mut out = Vec::new();
            for _ in 0..20 {
                server.poll(Instant::now());
                let mut b = [0u8; 8192];
                while let Ok((n, _)) = disc.recv_from(&mut b) {
                    out.extend(lan::open(&b[..n]).and_then(|p| lan::parse(&p)));
                }
            }
            out
        };

        let mut req = Vec::new();
        req.extend_from_slice(&lan::REQUEST.to_le_bytes());
        req.extend_from_slice(&me.to_le_bytes());
        req.extend_from_slice(&[0; 8]);
        disc.send_to(&lan::seal(&req), lan_addr).unwrap();
        let found = recv(&mut server);
        assert_eq!(found.len(), 2, "{found:?}");
        let world = match found[0] {
            Packet::Response { sender } => sender,
            ref p => panic!("{p:?}"),
        };

        let provider = std::sync::Arc::new(str0m::crypto::from_feature_flags());
        let mut client = RtcConfig::new().set_crypto_provider(provider).build(Instant::now());
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_nonblocking(true).unwrap();
        let caddr = sock.local_addr().unwrap();
        let mut api = client.sdp_api();
        api.add_channel(RELIABLE_CHANNEL.into());
        let (offer, pending) = api.apply().unwrap();
        // No identity line and no candidate in the offer: the candidate is trickled after it.
        let request = lan::message(me, world, &format!("CONNECTREQUEST 99 {}", offer.to_sdp_string()));
        disc.send_to(&request, lan_addr).unwrap();
        let candidate = Candidate::host(caddr, "udp").unwrap();
        disc.send_to(&lan::message(me, world, &format!("CANDIDATEADD 99 {}", candidate.to_sdp_string())), lan_addr).unwrap();
        // The client repeats its request: the same answer again, no second peer.
        disc.send_to(&request, lan_addr).unwrap();
        let signals: Vec<String> = recv(&mut server)
            .into_iter()
            .filter_map(|p| match p {
                Packet::Message { sender, recipient, text } if sender == world && recipient == me => Some(text),
                _ => None,
            })
            .collect();
        let answers: Vec<&String> = signals.iter().filter(|s| s.starts_with("CONNECTRESPONSE 99 ")).collect();
        assert_eq!(answers.len(), 2, "{signals:?}");
        assert_eq!(answers[0], answers[1]);
        assert!(signals.iter().any(|s| s.starts_with("CANDIDATEADD 99 candidate:")), "{signals:?}");
        assert_eq!(server.peers.len(), 1);
        let answer = answers[0].trim_start_matches("CONNECTRESPONSE 99 ");
        client.add_local_candidate(candidate);
        client.sdp_api().accept_answer(pending, SdpAnswer::from_sdp_string(answer).unwrap()).unwrap();

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut connected = false;
        while !connected {
            assert!(Instant::now() < deadline, "the LAN join never opened its channel");
            let now = Instant::now();
            connected |= server.poll(now).iter().any(|e| matches!(e, NetEvent::Connected(_)));
            client.handle_input(Input::Timeout(now)).unwrap();
            loop {
                match client.poll_output().unwrap() {
                    Output::Timeout(_) => break,
                    Output::Transmit(t) => {
                        sock.send_to(&t.contents, t.destination).unwrap();
                    }
                    Output::Event(_) => {}
                }
            }
            let mut b = [0u8; 2048];
            while let Ok((n, source)) = sock.recv_from(&mut b) {
                let input = Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: caddr, contents: b[..n].try_into().unwrap() });
                client.handle_input(input).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
