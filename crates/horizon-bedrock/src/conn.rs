//! One Bedrock client's connection above RakNet: batches (`0xfe`), their compression and
//! encryption, and the login up to the point where the client waits for the world.
//!
//! The order, as the client expects it: RequestNetworkSettings → NetworkSettings (compression on
//! from here), Login → ServerToClientHandshake (encryption on from here) → ClientToServerHandshake
//! → PlayStatus(LoginSuccess), ResourcePacksInfo → client response → ResourcePackStack → client
//! response "completed". The world (StartGame and on) is the host's to send.

use crate::crypto::{self, Stream};
use crate::io::{Reader, Short, Writer};
use crate::login::{self, Identity};
use crate::proto::{self, PackResponse, PlayStatus, Version, id};
use p384::{PublicKey, SecretKey};

const BATCH: u8 = 0xfe;
const ALGO_ZLIB: u8 = 0x00;
const ALGO_NONE: u8 = 0xff;
/// A batch may not inflate past this.
const MAX_INFLATED: usize = 32 << 20;
const MAX_PACKETS_PER_BATCH: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Settings,
    Login,
    Handshake,
    Packs,
    /// Login done: the world comes next.
    Ready,
    Closed,
}

/// What the connection wants done after a batch came in.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Login finished: the player waits for the world.
    Joined,
    /// A game packet once [`Stage::Ready`].
    Packet(u32, Vec<u8>),
    /// Close the connection (the client was told why, where it could be).
    Close(String),
}

pub struct Conn {
    pub stage: Stage,
    pub version: Option<Version>,
    pub identity: Option<Identity>,
    compression: bool,
    rx: Option<Stream>,
    tx: Option<Stream>,
    encrypt: bool,
    /// Whether the handshake also turns AES on. NetherNet keeps the handshake but not the cipher:
    /// DTLS already encrypts its data channel (as Geyser does).
    cipher: bool,
    /// The key the transport admitted (NetherNet's offer): the login chain must carry the same.
    bound_key: Option<PublicKey>,
    /// The XUID Mojang vouched for when the transport opened, which the login must name too.
    bound_xuid: Option<String>,
    /// Batches ready to hand to RakNet.
    pub outbox: Vec<Vec<u8>>,
}

impl Conn {
    pub fn new(encrypt: bool) -> Self {
        Self { stage: Stage::Settings, version: None, identity: None, compression: false, rx: None, tx: None, encrypt, cipher: true, bound_key: None, bound_xuid: None, outbox: Vec::new() }
    }

    /// A connection over NetherNet: the encryption handshake runs, AES stays off, and the login
    /// must be signed with the key whose identity opened the transport (else anyone could replay
    /// a stranger's login over their own WebRTC session). When Mojang verified that identity, the
    /// login must also name its XUID, and the player counts as verified.
    pub fn nethernet(offer_key: PublicKey, verified_xuid: Option<String>) -> Self {
        Self { cipher: false, bound_key: Some(offer_key), bound_xuid: verified_xuid, ..Self::new(true) }
    }

    /// A NetherNet connection whose offer named no one (a LAN join without an identity line): the
    /// login stands on its own, as a RakNet one does.
    pub fn nethernet_unbound() -> Self {
        Self { cipher: false, ..Self::new(true) }
    }

    /// Sends game packets as one batch.
    pub fn send(&mut self, packets: &[Vec<u8>]) {
        let mut plain = Writer::new();
        for p in packets {
            plain.var_bytes(p);
        }
        let mut data = if self.compression {
            if plain.buf.len() >= proto::COMPRESSION_THRESHOLD as usize {
                let mut d = vec![ALGO_ZLIB];
                d.extend(miniz_oxide::deflate::compress_to_vec(&plain.buf, 6));
                d
            } else {
                let mut d = vec![ALGO_NONE];
                d.extend(plain.buf);
                d
            }
        } else {
            plain.buf
        };
        if let Some(tx) = &mut self.tx {
            tx.seal(&mut data);
        }
        let mut out = Vec::with_capacity(data.len() + 1);
        out.push(BATCH);
        out.extend(data);
        self.outbox.push(out);
    }

    pub fn kick(&mut self, message: &str) {
        if self.stage != Stage::Closed {
            self.send(&[proto::disconnect(message)]);
            self.stage = Stage::Closed;
        }
    }

    fn open(&mut self, msg: &[u8]) -> Result<Vec<(u32, Vec<u8>)>, String> {
        let Some((&BATCH, rest)) = msg.split_first() else { return Err("not a game batch".into()) };
        let mut data = rest.to_vec();
        if let Some(rx) = &mut self.rx {
            rx.open(&mut data).map_err(|e| e.to_string())?;
        }
        let plain = if self.compression {
            match data.split_first() {
                Some((&ALGO_NONE, d)) => d.to_vec(),
                Some((&ALGO_ZLIB, d)) => miniz_oxide::inflate::decompress_to_vec_with_limit(d, MAX_INFLATED)
                    .map_err(|_| "batch does not inflate".to_string())?,
                _ => return Err("unknown compression".into()),
            }
        } else {
            data
        };
        let mut r = Reader::new(&plain);
        let mut packets = Vec::new();
        while r.remaining() > 0 {
            if packets.len() >= MAX_PACKETS_PER_BATCH {
                return Err("too many packets in a batch".into());
            }
            let p = r.var_bytes().map_err(|e| e.to_string())?;
            let (pid, body) = proto::split_header(p).map_err(|e| e.to_string())?;
            packets.push((pid, body.to_vec()));
        }
        Ok(packets)
    }

    /// Takes one RakNet message.
    pub fn receive(&mut self, msg: &[u8]) -> Vec<Step> {
        let mut steps = Vec::new();
        if self.stage == Stage::Closed {
            return steps;
        }
        let packets = match self.open(msg) {
            Ok(p) => p,
            Err(e) => {
                self.stage = Stage::Closed;
                steps.push(Step::Close(e));
                return steps;
            }
        };
        for (pid, body) in packets {
            if std::env::var_os("HORIZON_BEDROCK_TRACE").is_some() {
                log::warn!("[bedrock] {:?} packet {pid} ({} bytes)", self.stage, body.len());
            }
            if let Err(e) = self.packet(pid, body, &mut steps) {
                self.kick("disconnectionScreen.badPacket");
                steps.push(Step::Close(e));
                break;
            }
            if self.stage == Stage::Closed {
                break;
            }
        }
        steps
    }

    fn packet(&mut self, pid: u32, body: Vec<u8>, steps: &mut Vec<Step>) -> Result<(), String> {
        let short = |e: Short| e.to_string();
        match (self.stage, pid) {
            (Stage::Settings, id::REQUEST_NETWORK_SETTINGS) => {
                let protocol = proto::read_request_network_settings(&body).map_err(short)?;
                self.choose(protocol, steps);
                if let Some(v) = self.version {
                    self.send(&[proto::network_settings(v)]);
                    self.compression = true;
                    self.stage = Stage::Login;
                }
            }
            (Stage::Login, id::LOGIN) => {
                let (protocol, identity) = login::read_login(&body).map_err(|e| e.0)?;
                if Some(protocol) != self.version.map(|v| v.protocol) {
                    return Err("login names another protocol than its network settings request".into());
                }
                let mut identity = identity;
                if self.bound_key.is_some_and(|k| k != identity.key) {
                    return Err("the login is signed with another key than the one that opened the transport".into());
                }
                if let Some(xuid) = &self.bound_xuid {
                    if &identity.xuid != xuid {
                        return Err("the login names another player than the one Mojang vouched for".into());
                    }
                    identity.verified = true;
                }
                // The game build outranks the protocol number (hotfixes change packets silently).
                if let Some(v) = identity.client_data.get("GameVersion").and_then(|g| g.as_str()).and_then(proto::version_for_game) {
                    self.version = Some(v);
                }
                if self.encrypt {
                    let ours: SecretKey = crypto::new_secret();
                    let salt = crypto::random_bytes::<16>();
                    let jwt = crypto::sign_jwt(&ours, &serde_json::json!({ "salt": base64_std(&salt) }));
                    let key = crypto::shared_key(&ours, &identity.key, &salt);
                    self.send(&[proto::server_to_client_handshake(&jwt)]);
                    if self.cipher {
                        self.rx = Some(Stream::new(key));
                        self.tx = Some(Stream::new(key));
                    }
                    self.stage = Stage::Handshake;
                } else {
                    self.logged_in();
                }
                self.identity = Some(identity);
            }
            (Stage::Handshake, id::CLIENT_TO_SERVER_HANDSHAKE) => self.logged_in(),
            (Stage::Packs, id::RESOURCE_PACK_CLIENT_RESPONSE) => {
                let v = self.version.unwrap();
                match proto::read_pack_response(&body).map_err(short)? {
                    PackResponse::Refused => {
                        self.kick("disconnectionScreen.noReason");
                        steps.push(Step::Close("refused the resource packs".into()));
                    }
                    PackResponse::SendPacks | PackResponse::HaveAllPacks => self.send(&[proto::resource_pack_stack(v)]),
                    PackResponse::Completed => {
                        self.stage = Stage::Ready;
                        steps.push(Step::Joined);
                    }
                }
            }
            (Stage::Ready, _) => steps.push(Step::Packet(pid, body)),
            // Anything else before the world (client cache status, violations and the like) waits for nothing.
            _ => {}
        }
        Ok(())
    }

    fn logged_in(&mut self) {
        let v = self.version.unwrap();
        self.send(&[proto::play_status(PlayStatus::LoginSuccess), proto::resource_packs_info(v)]);
        self.stage = Stage::Packs;
    }

    fn choose(&mut self, protocol: u32, steps: &mut Vec<Step>) {
        if let Some(v) = proto::version(protocol) {
            self.version = Some(v);
            return;
        }
        let status = if protocol < proto::oldest().protocol { PlayStatus::ClientOutdated } else { PlayStatus::ServerOutdated };
        self.send(&[proto::play_status(status)]);
        self.stage = Stage::Closed;
        steps.push(Step::Close(format!("Bedrock protocol {protocol} is not supported")));
    }
}

fn base64_std(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::crypto::Jwt;

    /// The client's half of a connection, enough to drive the login in tests.
    pub(crate) struct TestClient {
        pub key: SecretKey,
        compression: bool,
        tx: Option<Stream>,
        rx: Option<Stream>,
    }

    impl TestClient {
        pub(crate) fn new() -> Self {
            Self { key: crypto::new_secret(), compression: false, tx: None, rx: None }
        }

        pub(crate) fn batch(&mut self, packets: &[Vec<u8>]) -> Vec<u8> {
            let mut plain = Writer::new();
            for p in packets {
                plain.var_bytes(p);
            }
            let mut data = if self.compression {
                let mut d = vec![ALGO_ZLIB];
                d.extend(miniz_oxide::deflate::compress_to_vec(&plain.buf, 6));
                d
            } else {
                plain.buf
            };
            if let Some(tx) = &mut self.tx {
                tx.seal(&mut data);
            }
            let mut out = vec![BATCH];
            out.extend(data);
            out
        }

        pub(crate) fn read(&mut self, batch: &[u8]) -> Vec<(u32, Vec<u8>)> {
            let mut data = batch[1..].to_vec();
            if let Some(rx) = &mut self.rx {
                rx.open(&mut data).unwrap();
            }
            let plain = if self.compression {
                match data[0] {
                    ALGO_NONE => data[1..].to_vec(),
                    _ => miniz_oxide::inflate::decompress_to_vec(&data[1..]).unwrap(),
                }
            } else {
                data
            };
            let mut r = Reader::new(&plain);
            let mut out = Vec::new();
            while r.remaining() > 0 {
                let (pid, body) = proto::split_header(r.var_bytes().unwrap()).unwrap();
                out.push((pid, body.to_vec()));
            }
            out
        }

        pub(crate) fn compress_from_now(&mut self) {
            self.compression = true;
        }

        /// Takes the server's handshake JWT and turns encryption on.
        pub(crate) fn handshake(&mut self, body: &[u8]) {
            let jwt = Jwt::parse(&Reader::new(body).string().unwrap()).unwrap();
            let server = crypto::parse_key(jwt.x5u().unwrap()).unwrap();
            assert!(jwt.verify_es384(&server));
            use base64::Engine;
            let salt = base64::engine::general_purpose::STANDARD.decode(jwt.claims["salt"].as_str().unwrap()).unwrap();
            let key = crypto::shared_key(&self.key, &server, &salt);
            self.tx = Some(Stream::new(key));
            self.rx = Some(Stream::new(key));
        }
    }

    fn take(c: &mut Conn, client: &mut TestClient) -> Vec<(u32, Vec<u8>)> {
        let out = std::mem::take(&mut c.outbox);
        out.iter().flat_map(|b| client.read(b)).collect()
    }

    fn request_settings(protocol: u32) -> Vec<u8> {
        proto::packet(id::REQUEST_NETWORK_SETTINGS, |w| {
            w.i32_be(protocol as i32);
        })
    }

    #[test]
    fn nethernet_logins_bind_to_the_offer_key_and_stay_plain() {
        let login_with = |c: &mut Conn, client: &mut TestClient| {
            c.receive(&client.batch(&[request_settings(2225)]));
            take(c, client);
            client.compress_from_now();
            let login = proto::packet(id::LOGIN, |w| {
                w.bytes(&crate::login::tests::offline_login(2225, "Kent", &client.key));
            });
            c.receive(&client.batch(&[login]))
        };

        // Someone else's login over this transport is refused.
        let mut client = TestClient::new();
        let mut c = Conn::nethernet(crypto::new_secret().public_key(), None);
        assert!(matches!(login_with(&mut c, &mut client).as_slice(), [Step::Close(_)]));

        // The right player gets the handshake, and the game goes on without AES.
        let mut client = TestClient::new();
        let mut c = Conn::nethernet(client.key.public_key(), None);
        assert!(login_with(&mut c, &mut client).is_empty());
        assert_eq!(take(&mut c, &mut client)[0].0, id::SERVER_TO_CLIENT_HANDSHAKE);
        c.receive(&client.batch(&[proto::packet(id::CLIENT_TO_SERVER_HANDSHAKE, |_| {})]));
        let got = take(&mut c, &mut client);
        assert_eq!(got[0].0, id::PLAY_STATUS);
    }

    #[test]
    fn a_client_logs_in_encrypted_and_waits_for_the_world() {
        let mut c = Conn::new(true);
        let mut client = TestClient::new();
        assert!(c.receive(&client.batch(&[request_settings(2225)])).is_empty());
        let got = take(&mut c, &mut client);
        assert_eq!(got[0].0, id::NETWORK_SETTINGS);
        client.compress_from_now();

        let login = proto::packet(id::LOGIN, |w| {
            w.bytes(&crate::login::tests::offline_login(2225, "Kent", &client.key));
        });
        assert!(c.receive(&client.batch(&[login])).is_empty());
        let got = take(&mut c, &mut client);
        assert_eq!(got[0].0, id::SERVER_TO_CLIENT_HANDSHAKE);
        client.handshake(&got[0].1);

        c.receive(&client.batch(&[proto::packet(id::CLIENT_TO_SERVER_HANDSHAKE, |_| {})]));
        let got = take(&mut c, &mut client);
        assert_eq!(got.iter().map(|p| p.0).collect::<Vec<_>>(), [id::PLAY_STATUS, id::RESOURCE_PACKS_INFO]);
        assert_eq!(got[0].1, [0, 0, 0, 0]);

        let respond = |status: u32| {
            proto::packet(id::RESOURCE_PACK_CLIENT_RESPONSE, |w| {
                w.var_u32(status).string("x");
            })
        };
        c.receive(&client.batch(&[respond(2)]));
        assert_eq!(take(&mut c, &mut client)[0].0, id::RESOURCE_PACK_STACK);
        assert_eq!(c.receive(&client.batch(&[respond(3)])), vec![Step::Joined]);
        assert_eq!(c.identity.as_ref().unwrap().name, "Kent");
        assert_eq!(c.stage, Stage::Ready);

        // Big batches are compressed and still arrive.
        let big = proto::packet(9, |w| {
            w.bytes(&[7u8; 5000]);
        });
        c.send(std::slice::from_ref(&big));
        let got = take(&mut c, &mut client);
        assert_eq!(got[0].1.len(), 5000);
    }

    #[test]
    fn unknown_versions_are_told_which_side_is_old() {
        for (protocol, status) in [(100u32, 1u8), (9999, 2)] {
            let mut c = Conn::new(true);
            let mut client = TestClient::new();
            let steps = c.receive(&client.batch(&[request_settings(protocol)]));
            assert!(matches!(steps[0], Step::Close(_)));
            let got = take(&mut c, &mut client);
            assert_eq!(got[0], (id::PLAY_STATUS, vec![0, 0, 0, status]));
        }
    }

    #[test]
    fn every_listed_version_gets_through_the_login() {
        for v in proto::VERSIONS {
            let mut c = Conn::new(false);
            let mut client = TestClient::new();
            c.receive(&client.batch(&[request_settings(v.protocol)]));
            client.compress_from_now();
            let login = proto::packet(id::LOGIN, |w| {
                w.bytes(&crate::login::tests::offline_login(v.protocol, "K", &client.key));
            });
            c.receive(&client.batch(&[login]));
            assert_eq!(c.stage, Stage::Packs, "{}", v.name);
        }
    }

    #[test]
    fn a_tampered_batch_closes_the_connection() {
        let mut c = Conn::new(true);
        let steps = c.receive(&[BATCH, 1, 2, 3]);
        assert!(matches!(steps[0], Step::Close(_)));
        assert_eq!(c.stage, Stage::Closed);
    }

    #[test]
    fn a_kick_reaches_the_client() {
        let mut c = Conn::new(false);
        let mut client = TestClient::new();
        c.kick("bye");
        let got = take(&mut c, &mut client);
        assert_eq!(got[0].0, id::DISCONNECT);
    }
}
