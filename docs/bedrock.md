# Bedrock players on a Horizon world

Friends on Minecraft: Bedrock Edition (phones, consoles, Windows) join a world hosted in Horizon,
with no Java, no Geyser and no proxy: the host speaks Bedrock's protocol itself
(`crates/horizon-bedrock`). Java players keep joining as before, with their accounts.

Geyser translates Java packets into Bedrock ones. Horizon does not need to: the LAN host already
holds the world (blocks, entities, inventories), so a Bedrock player is sent the world straight
from the host's state. That is also why the bridge does not depend on the Java version.

## Stages

1. **Network and login** (done): NetherNet and RakNet, the Bedrock login with its Xbox check,
   encryption and compression, for every version in `proto::VERSIONS`. `horizon-bedrock-probe` lets a phone log
   in and shows who it is.
2. **The world** (in progress): the bridge joins the Java server as an offline Java client per
   Bedrock player (`java.rs`, on `horizon-protocol`), as Geyser does, and turns its chunks,
   block changes and teleports into Bedrock packets; the player's moves go back. Works with
   Horizon's server, a world opened to LAN, vanilla or Paper of the same Java version, in
   offline mode. Without `HORIZON_JAVA_SERVER` the probe uses a flat test world.
3. **Playing**: movement, breaking and placing, chat, players and mobs.
4. **Inventory**: Bedrock's item stack requests, containers, crafting.
5. **Skins and polish**: skins both ways, sounds, particles.

## Players

A Bedrock player gets the name and UUID Floodgate gives them on Java servers: `.` and the gamertag
(spaces become `_`, 16 characters at most) and a UUID whose low 64 bits are the XUID. Their player
data keeps across sessions and matches servers that run Floodgate.

## Login and its check

The client sends either a certificate chain or a token from Mojang's authentication service.

- **Chain**: three ES384 JWTs whose middle link Mojang's key signs; checked in `login.rs`. One
  self-signed link means an offline login: not verified.
- **Token** (current clients): its signature needs the keys Mojang's OpenID configuration
  publishes (discovery `client.discovery.minecraft-services.net`, audience
  `api://auth-minecraft-services/multiplayer`). Until that check lands, token logins read as
  *not verified*; the host decides whether to let them in (on a LAN: yes).

## A new Bedrock version

Every Bedrock update raises the protocol number, and the client refuses a server that does not
speak its number. To add one:

1. Find its number and name in CloudburstMC/Protocol (`bedrock-codec/.../v<N>/Bedrock_v<N>.java`).
2. Add a row to `proto::VERSIONS`.
3. Diff the serializers that version changed against the previous one and branch the writers
   that changed on `Version::at_least(N)`.
4. Run the tests: each one walks every version through the login.

The newest version also goes into the server list line (`proto::advertisement`).

## The world

After the login and resource packs the server sends, in this order:

1. JigsawStructureData (empty) and VoxelShapes (none). Without them the client refuses the world
   with "missing structure data" ("Boat").
2. StartGame. Block network ids are **state hashes** (`network_id` in Geyser's palettes), so the
   palette's order never matters. Positions in a palette file are not the client's runtime ids:
   using them turned air into planks.
3. The item registry: every item with its id, version and vanilla components.
4. On RequestChunkRadius: ChunkRadiusUpdated, NetworkChunkPublisherUpdate, the chunks (sub-chunk
   format 9, `x << 8 | z << 4 | y`, then 24 biome storages and a border byte), and then PlayStatus
   PlayerSpawn. The client answers SetLocalPlayerAsInitialized once it stands in the world.

1.26.70 has no Geyser data yet and uses 1.26.60's.

Java block states become Bedrock ones through `data/java_blocks.json.gz` (state id order of Java
26.3, from GeyserMC/mappings, written for Bedrock 1.26.60). For 1.26.4x and 1.26.5x a state the
version's block lacks is dropped (stair corners, fence and pane connections) and a block the
version lacks takes Geyser's fallback (concrete and wool stairs, poplar wood). Every one of the
35723 Java states resolves exactly on all three data sets (the palette test checks it).

Java names for Bedrock players are Floodgate's: a dot, then the gamertag with spaces as
underscores, 16 characters at most. Bedrock reports eye positions, Java feet: 1.62 apart.

## Transport

Current clients (1.26.6x) join servers over **NetherNet** (`nethernet.rs`), not RakNet:

1. TCP to the server port: a TLS ClientHello first, which is refused, then plain HTTP.
2. `GET /v1/join` returns the server status as JSON (name, version, players).
3. `POST /v1/join/<network id>` carries the client's SDP offer. Its `a=identity` line holds the
   player's token and a signature over the offer's DTLS fingerprints. The server answers with its
   own SDP, signed with a key it keeps (`ServerIdentity`). Clients pin that key, so it has to
   survive restarts; the probe keeps it in `nethernet-identity.key`.
4. WebRTC (ICE-lite, DTLS, SCTP) on UDP, through str0m. Bedrock batches travel on the data channel
   `ReliableDataChannel` without the `0xfe` byte. Each message starts with a byte counting the
   segments still to come.
5. The login is the same as over RakNet, with one difference: the encryption handshake still runs,
   but AES stays off, because DTLS already encrypts the channel (`Conn::nethernet`).

Clients refuse a bare IP address ("Terracotta"); use a hostname, e.g. `192-168-0-6.nip.io`.
Behind NAT or a container, set the address answers announce for the media port
(`NetherNetServer::public_ip`, `HORIZON_PUBLIC_IP` for the probe). The media port may share the
signaling port's number.

RakNet (UDP 19132) stays for older clients.

Who the player is: the offer's token is issued by Minecraft's authorization service, and
`mojang::verify_token` checks it against the service's RSA keys (`mojang::JWKS_URL`, fetched by
the host; the probe uses curl). The fingerprint signature ties the token to the WebRTC session.
`Conn::nethernet` then requires the login chain to be signed with the token's key (`cpk`) and to
name the token's XUID, so a login cannot be replayed over someone else's session. Without the
keys the server still runs, but takes offers on their word.

The codec follows the login's `GameVersion` (`proto::version_for_game`), as Geyser does:
hotfixes change packets without a new protocol number.

## In the game (Android)

The in-world options (pause menu → the world's options, beside Open to LAN) have **Open to Bedrock**.
Turning it on also opens the world to LAN: the bridge (`host.rs`, started by `game.rs` through the
`horizon_hooks::crossplay` hook) joins the LAN port over loopback, one offline Java session per
Bedrock player. An online-mode world lets each name the bridge admits in once from loopback
(`crossplay::admit`, checked in `lan/conn.rs`); the Bedrock login has already checked the player.
The chat then says where Bedrock players join: a `nip.io` name for the device's LAN address
(Bedrock refuses bare IPs) and port 19132, through Play → Servers → Add Server. Turning LAN off,
or leaving the world, closes the bridge.

The bridge reads recipes, tags, `registries.json` and the language files from the prepared game
files (`HORIZON_RESOURCES`), keeps its server key in the game folder (`nethernet-identity.key`), and
logs to `logs/latest.log` (target `horizon_bedrock`).

## Trying it

```
cargo run --release -p horizon-bedrock --bin horizon-bedrock-probe [port] [media port]
```

By default, NetherNet signaling runs on TCP `port` (19132), its media on UDP `port + 1`, and
RakNet on UDP `port`. With the same number for both ports there is no RakNet, so the probe needs
a single TCP+UDP port, for example when hosted behind a panel.

On the phone: Play → Servers → Add Server, a hostname for the computer (not an IP), port 19132. The phone logs in and is sent back with a message; the probe prints the
gamertag, XUID, version and whether Xbox vouched for it.
