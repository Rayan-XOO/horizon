//! The packets that put a Bedrock player into a world: StartGame, the item registry, chunks and
//! the chunk radius. Layouts follow CloudburstMC/Protocol's serializers for the same protocols.

use crate::io::{Reader, Res, Writer};
use crate::nbt::{self, Tag};
use crate::palette::Registry;
use crate::proto::{self, Version};

pub mod id {
    pub const START_GAME: u32 = 11;
    pub const MOVE_PLAYER: u32 = 19;
    pub const ANIMATE: u32 = 44;
    pub const LEVEL_CHUNK: u32 = 58;
    pub const REQUEST_CHUNK_RADIUS: u32 = 69;
    pub const CHUNK_RADIUS_UPDATED: u32 = 70;
    pub const SET_LOCAL_PLAYER_AS_INITIALIZED: u32 = 113;
    pub const NETWORK_CHUNK_PUBLISHER_UPDATE: u32 = 121;
    pub const PLAYER_AUTH_INPUT: u32 = 144;
    pub const ITEM_REGISTRY: u32 = 162;
    pub const JIGSAW_STRUCTURE_DATA: u32 = 313;
    pub const VOXEL_SHAPES: u32 = 337;
}

/// What the client needs before StartGame or it refuses the world ("missing structure data"):
/// empty jigsaw structure data and no custom voxel shapes, as Geyser sends.
pub fn before_start_game() -> Vec<Vec<u8>> {
    let empty = || Tag::List(Vec::new());
    let jigsaw = Tag::compound([
        ("processors", empty()),
        ("template_pools", empty()),
        ("jigsaws", empty()),
        ("structure_sets", empty()),
    ]);
    vec![
        proto::packet(id::JIGSAW_STRUCTURE_DATA, |w| nbt::write_network(w, &jigsaw)),
        proto::packet(id::VOXEL_SHAPES, |w| {
            w.var_u32(0).var_u32(0).u16_le(0);
        }),
    ]
}

/// Overworld height in Bedrock: Y -64 to 319, 24 sub-chunks.
pub const MIN_Y: i32 = -64;
pub const SUB_CHUNKS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival = 0,
    Creative = 1,
    Adventure = 2,
}

pub struct Spawn {
    pub entity_id: i64,
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub mode: GameMode,
    pub world_name: String,
    /// Bedrock dimension: 0 overworld, 1 nether, 2 end.
    pub dimension: i32,
}

/// The Bedrock dimension for a Java dimension name (custom ones look like the overworld).
pub fn bedrock_dimension(java: &str) -> i32 {
    match java {
        "minecraft:the_nether" => 1,
        "minecraft:the_end" => 2,
        _ => 0,
    }
}

/// A Bedrock dimension's lowest sub-chunk and sub-chunk count: the nether is 128 high.
pub fn dimension_layout(dimension: i32) -> (i32, usize) {
    match dimension {
        1 => (0, 8),
        2 => (0, 16),
        _ => (MIN_Y / 16, SUB_CHUNKS),
    }
}

pub const CHANGE_DIMENSION: u32 = 61;
pub const PLAYER_ACTION: u32 = 36;

/// Into another dimension, as Geyser does it: ChangeDimension far above the world (respawn),
/// the DIMENSION_CHANGE_SUCCESS the client waits for, and empty chunks to land in, before the
/// real ones and the server's Respawn come.
pub fn change_dimension(v: Version, dimension: i32, runtime_id: u64) -> Vec<Vec<u8>> {
    let mut out = vec![
        proto::packet(CHANGE_DIMENSION, |w| {
            w.var_i32(dimension).f32_le(0.0).f32_le(32767.0).f32_le(0.0).bool(true);
            w.bool(false); // loading screen id
        }),
        proto::packet(PLAYER_ACTION, |w| {
            w.var_u64(runtime_id).var_i32(14); // DIMENSION_CHANGE_SUCCESS
            w.var_i32(0).var_u32(0).var_i32(0);
            w.var_i32(0).var_u32(0).var_i32(0);
            w.var_i32(0);
        }),
    ];
    for x in -3..=3 {
        for z in -3..=3 {
            out.push(level_chunk_in(v, dimension, x, z, &[], &[]));
        }
    }
    out
}

pub fn start_game(v: Version, s: &Spawn) -> Vec<u8> {
    proto::packet(id::START_GAME, |w| {
        w.var_i64(s.entity_id);
        w.var_u64(s.entity_id as u64);
        w.var_i32(s.mode as i32);
        for c in s.position {
            w.f32_le(c);
        }
        w.f32_le(s.pitch).f32_le(s.yaw);
        level_settings(w, v, s);
        w.string("horizon").string(&s.world_name).string("00000000-0000-0000-0000-000000000000");
        w.bool(false); // trial
        // As Geyser: block breaking and inventories are the server's. With either off the client
        // keeps them to itself (inventory moves never reach the server at all).
        w.var_i32(0).bool(true); // rewind history, server-authoritative block breaking
        w.i64_le(0); // current tick
        w.var_i32(0); // enchantment seed
        w.var_u32(0); // custom block properties
        w.string(""); // multiplayer correlation id
        w.bool(true); // server-authoritative inventories
        w.string("Horizon");
        nbt::write_network(w, &Tag::Compound(Default::default())); // player properties
        w.i64_le(0); // block registry checksum
        w.uuid(0); // world template id
        w.bool(false); // client-side generation
        w.bool(true); // block network ids are state hashes
        w.bool(false); // server-authoritative sounds
        w.bool(false); // server configuration join info
        w.string("").string("").string("").string(""); // server, scenario, world, owner ids
    })
}

fn level_settings(w: &mut Writer, v: Version, s: &Spawn) {
    w.i64_le(0); // seed
    w.u16_le(0); // spawn biome type: default
    w.string(""); // custom biome
    w.var_i32(s.dimension);
    w.var_i32(2); // generator: flat
    w.var_i32(s.mode as i32);
    w.bool(false); // hardcore
    w.var_i32(1); // difficulty
    w.var_i32(s.position[0] as i32).var_i32(s.position[1] as i32).var_i32(s.position[2] as i32); // spawn block, y signed
    w.bool(true); // achievements disabled
    w.var_i32(0).bool(false).bool(false); // editor world type, created in / exported from editor
    if v.at_least(2225) {
        w.u8(0); // editor level migration version
    }
    w.var_i32(0); // day cycle stop time
    w.var_u32(0).bool(false).string(""); // education offers, features, product id
    w.f32_le(0.0).f32_le(0.0); // rain, lightning
    w.bool(false); // platform locked content confirmed
    w.bool(true).bool(true); // multiplayer, broadcast to LAN
    w.var_i32(4).var_i32(4); // Xbox Live and platform broadcast: public
    w.bool(true); // commands enabled
    w.bool(false); // texture packs required
    w.var_u32(0); // game rules
    w.u32_le(0); // experiments
    w.bool(false).bool(false).bool(false); // experiments toggled before, bonus chest, start with map
    w.u8(1); // default permission: member
    w.u32_le(4); // server chunk tick range
    for _ in 0..10 {
        // pack locks, world templates, v1 villagers, personas, custom skins, emote chat
        w.bool(false);
    }
    w.string("*"); // vanilla version
    w.u32_le(0).u32_le(0); // limited world width, height
    w.bool(false); // nether type
    w.string("").string(""); // education shared resource
    w.bool(false); // forced experimental gameplay: absent
    w.u8(0); // chat restriction
    w.bool(false); // player interactions disabled
    w.var_i32(0); // editor connection policy
    w.bool(false); // anonymous block drops in editor worlds
}

/// Every item the client knows, with its runtime id and vanilla components.
pub fn item_registry(r: &Registry) -> Vec<u8> {
    let empty = Tag::Compound(Default::default());
    proto::packet(id::ITEM_REGISTRY, |w| {
        w.var_u32(r.items.len() as u32);
        for i in &r.items {
            w.string(&i.name);
            w.u16_le(i.id as u16);
            w.bool(i.component_based);
            w.var_i32(i.version);
            nbt::write_network(w, i.components.as_ref().unwrap_or(&empty));
        }
    })
}

/// A 16×16×16 section's blocks, by network id (state hash), indexed `x << 8 | z << 4 | y`.
pub struct Section {
    pub blocks: Box<[u32; 4096]>,
    /// The second layer (water in waterlogged blocks), when there is any.
    pub liquid: Option<Box<[u32; 4096]>>,
}

impl Section {
    pub fn filled(id: u32) -> Self {
        Self { blocks: Box::new([id; 4096]), liquid: None }
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, id: u32) {
        self.blocks[(x << 8) | (z << 4) | y] = id;
    }

    /// Network form, sub-chunk version 9 with one block layer.
    fn write(&self, w: &mut Writer, index: i8) {
        w.u8(9).u8(if self.liquid.is_some() { 2 } else { 1 }).u8(index as u8);
        write_storage(w, &self.blocks[..]);
        if let Some(l) = &self.liquid {
            write_storage(w, &l[..]);
        }
    }
}

/// A paletted storage: header, packed words, palette (zig-zag var-ints).
fn write_storage(w: &mut Writer, values: &[u32]) {
    let mut palette: Vec<u32> = Vec::new();
    let mut indices = Vec::with_capacity(values.len());
    for &v in values {
        let i = palette.iter().position(|&p| p == v).unwrap_or_else(|| {
            palette.push(v);
            palette.len() - 1
        });
        indices.push(i as u32);
    }
    if palette.len() == 1 {
        w.u8(1); // zero bits per entry, runtime ids
        w.var_i32(palette[0] as i32);
        return;
    }
    let bits = [1u32, 2, 3, 4, 5, 6, 8, 16].into_iter().find(|&b| palette.len() <= 1 << b).unwrap_or(16);
    let per_word = 32 / bits;
    w.u8(((bits as u8) << 1) | 1);
    for chunk in indices.chunks(per_word as usize) {
        let mut word = 0u32;
        for (k, &i) in chunk.iter().enumerate() {
            word |= i << (k as u32 * bits);
        }
        w.u32_le(word);
    }
    w.var_i32(palette.len() as i32);
    for p in palette {
        w.var_i32(p as i32);
    }
}

/// A full-height chunk: `sections[0]` is Y -64..-49. Sections after the last given are air.
/// One biome per sub-chunk; past the last given, "same as below".
pub fn level_chunk(v: Version, x: i32, z: i32, sections: &[Section], biomes: &[u32]) -> Vec<u8> {
    level_chunk_in(v, 0, x, z, sections, biomes)
}

/// A column in `dimension`: sections from its lowest, as many as it has (the nether's top half,
/// above Bedrock's roof at 128, is left out).
pub fn level_chunk_in(v: Version, dimension: i32, x: i32, z: i32, sections: &[Section], biomes: &[u32]) -> Vec<u8> {
    let (min_section, count) = dimension_layout(dimension);
    let sections = &sections[..sections.len().min(count)];
    let mut data = Writer::new();
    for (i, s) in sections.iter().enumerate() {
        s.write(&mut data, (min_section + i as i32) as i8);
    }
    for i in 0..count {
        match biomes.get(i) {
            Some(&b) => {
                data.u8(1).var_i32(b as i32);
            }
            None if i == 0 => {
                data.u8(1).var_i32(1); // plains
            }
            None => {
                data.u8((127 << 1) | 1);
            }
        }
    }
    data.u8(0); // border blocks (Education Edition)
    proto::packet(id::LEVEL_CHUNK, |w| {
        w.var_i32(x).var_i32(z).var_i32(dimension);
        w.var_u32(sections.len() as u32);
        w.bool(false); // no sub-chunk requests
        w.bool(false); // no blob cache
        w.var_u32(0);
        w.var_bytes(&data.buf);
        if v.at_least(2225) {
            w.bool(false); // client biome update
        }
    })
}

pub const UPDATE_BLOCK: u32 = 21;
pub const UPDATE_ABILITIES: u32 = 187;

/// Bedrock ability bits (Protocol's v534/v776 type map).
mod ability {
    pub const BUILD: u32 = 1 << 0;
    pub const MINE: u32 = 1 << 1;
    pub const DOORS_AND_SWITCHES: u32 = 1 << 2;
    pub const OPEN_CONTAINERS: u32 = 1 << 3;
    pub const ATTACK_PLAYERS: u32 = 1 << 4;
    pub const ATTACK_MOBS: u32 = 1 << 5;
    pub const INVULNERABLE: u32 = 1 << 8;
    pub const FLYING: u32 = 1 << 9;
    pub const MAY_FLY: u32 = 1 << 10;
    pub const INSTABUILD: u32 = 1 << 11;
    pub const FLY_SPEED: u32 = 1 << 13;
    pub const WALK_SPEED: u32 = 1 << 14;
    pub const NO_CLIP: u32 = 1 << 17;
    pub const VERTICAL_FLY_SPEED: u32 = 1 << 19;
}

/// The player's abilities from Java's (flags: invulnerable 1, flying 2, may fly 4, instabuild 8),
/// on the base layer, with Java's fly and walk speeds as Geyser sends them.
/// A spectator gets BDS's spectator layer over it (flying through blocks, as Geyser).
pub fn update_abilities(entity_id: i64, java_flags: u8, fly_speed: f32, walk_speed: f32, spectator: bool) -> Vec<u8> {
    use ability::*;
    let set = BUILD | MINE | DOORS_AND_SWITCHES | OPEN_CONTAINERS | ATTACK_PLAYERS | ATTACK_MOBS
        | INVULNERABLE | FLYING | MAY_FLY | INSTABUILD | FLY_SPEED | WALK_SPEED | VERTICAL_FLY_SPEED;
    let mut values = BUILD | MINE | DOORS_AND_SWITCHES | OPEN_CONTAINERS | ATTACK_PLAYERS | ATTACK_MOBS;
    for (java, bedrock) in [(1, INVULNERABLE), (2, FLYING), (4, MAY_FLY), (8, INSTABUILD)] {
        if java_flags & java != 0 {
            values |= bedrock;
        }
    }
    proto::packet(UPDATE_ABILITIES, |w| {
        w.i64_le(entity_id);
        w.u8(1); // player permission: member
        w.u8(0); // command permission: any
        w.var_u32(1 + spectator as u32); // layers
        if spectator {
            w.u16_le(2); // spectator layer
            w.u32_le(BUILD | MINE | DOORS_AND_SWITCHES | OPEN_CONTAINERS | ATTACK_PLAYERS | ATTACK_MOBS | INVULNERABLE | FLYING | MAY_FLY | INSTABUILD | NO_CLIP);
            w.u32_le(INVULNERABLE | FLYING | NO_CLIP);
            w.f32_le(fly_speed).f32_le(1.0).f32_le(walk_speed);
        }
        w.u16_le(1); // base layer
        w.u32_le(set).u32_le(values | if spectator { FLYING | MAY_FLY } else { 0 });
        w.f32_le(fly_speed).f32_le(1.0).f32_le(walk_speed.max(0.01)); // fly, vertical fly, walk
    })
}

/// One block, by network id, on layer 0, with neighbour updates and a network flag (as Geyser).
pub fn update_block(pos: [i32; 3], block: u32) -> Vec<u8> {
    update_block_layer(pos, block, 0)
}

pub fn update_block_layer(pos: [i32; 3], block: u32, layer: u32) -> Vec<u8> {
    proto::packet(UPDATE_BLOCK, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]); // y is signed since 1.21.70 (944)
        w.var_u32(block);
        w.var_u32(0b11); // neighbours | network
        w.var_u32(layer);
    })
}

/// A Java block change: the block, and the water layer (water if waterlogged, else air).
pub fn java_block_update(r: &Registry, pos: [i32; 3], java_state: u32) -> [Vec<u8>; 2] {
    let liquid = if crate::palette::java_waterlogged(java_state) { r.water() } else { r.air() };
    [update_block(pos, r.java_block(java_state)), update_block_layer(pos, liquid, 1)]
}

/// The player's own position (MovePlayer, mode teleport). `eyes` is Bedrock's player position.
pub fn move_player(runtime_id: u64, eyes: [f32; 3], pitch: f32, yaw: f32) -> Vec<u8> {
    move_player_mode(runtime_id, eyes, pitch, yaw, yaw, true, false)
}

/// Another player's move: Bedrock moves players with MovePlayer (mode normal), as Geyser does;
/// it ignores MoveEntityAbsolute for them.
pub fn move_other_player(runtime_id: u64, eyes: [f32; 3], pitch: f32, yaw: f32, head_yaw: f32, on_ground: bool) -> Vec<u8> {
    move_player_mode(runtime_id, eyes, pitch, yaw, head_yaw, false, on_ground)
}

fn move_player_mode(runtime_id: u64, eyes: [f32; 3], pitch: f32, yaw: f32, head_yaw: f32, teleport: bool, on_ground: bool) -> Vec<u8> {
    proto::packet(id::MOVE_PLAYER, |w| {
        w.var_u64(runtime_id);
        for c in eyes {
            w.f32_le(c);
        }
        w.f32_le(pitch).f32_le(yaw).f32_le(head_yaw);
        w.u8(if teleport { 2 } else { 0 }); // mode: teleport or normal
        w.bool(on_ground);
        w.var_u64(0); // riding
        // Since 26.40 the teleport's details are optional: present, then cause and entity type.
        if teleport {
            w.bool(true).u32_le(0).u32_le(0);
        } else {
            w.bool(false);
        }
        w.var_u64(0); // tick
    })
}

/// A Java chunk column, already in Bedrock's block order but still Java state ids.
pub fn java_sections(r: &Registry, blocks: &[Box<[u32; 4096]>]) -> Vec<Section> {
    blocks
        .iter()
        .map(|b| {
            let mut s = Section::filled(0);
            let (water, air) = (r.water(), r.air());
            for (i, &java) in b.iter().enumerate() {
                s.blocks[i] = r.java_block(java);
                if crate::palette::java_waterlogged(java) {
                    s.liquid.get_or_insert_with(|| Box::new([air; 4096]))[i] = water;
                }
            }
            s
        })
        .collect()
}

/// The position a PlayerAuthInput reports (Bedrock's eye position) and the look (pitch, yaw).
pub fn read_auth_input(body: &[u8]) -> Res<([f32; 3], f32, f32)> {
    let mut r = Reader::new(body);
    let pitch = r.f32_le()?;
    let yaw = r.f32_le()?;
    let pos = [r.f32_le()?, r.f32_le()?, r.f32_le()?];
    Ok((pos, pitch, yaw))
}

/// Everything the bridge reads from PlayerAuthInput (26.40+): where the player is, which input
/// flags are on (PlayerAuthInputData indices), and the block actions of server-authoritative
/// breaking, which is how 26.x clients break blocks (no InventoryTransaction).
#[derive(Debug, Default)]
pub struct AuthInput {
    pub eyes: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
    pub flags: [u64; 3],
    pub item_use: Option<ItemUse>,
    /// PlayerActionType ordinal, block, face.
    pub block_actions: Vec<(i32, [i32; 3], i32)>,
    /// The client's movement this tick (blocks): its sign says if it fell onto the ground.
    pub delta: [f32; 3],
    /// Pitch and yaw of the vehicle the client drives (it predicts boats itself).
    pub vehicle_rotation: Option<[f32; 2]>,
    /// An inventory move (26.60 sends the inventory screen's moves here).
    pub stack_request: Option<crate::items::Request>,
    /// The client's tick: server data about the player itself is dated with it.
    pub tick: u64,
}

pub mod input {
    pub const JUMPING: u32 = 6;
    pub const VERTICAL_COLLISION: u32 = 50;
    pub const IN_CLIENT_PREDICTED_VEHICLE: u32 = 45;
    pub const PADDLE_LEFT: u32 = 46;
    pub const PADDLE_RIGHT: u32 = 47;
    pub const SNEAKING: u32 = 8;
    pub const START_SWIMMING: u32 = 29;
    pub const STOP_SWIMMING: u32 = 30;
    pub const START_CRAWLING: u32 = 40;
    pub const STOP_CRAWLING: u32 = 41;
    pub const SPRINTING: u32 = 20;
    pub const START_SPRINTING: u32 = 25;
    pub const STOP_SPRINTING: u32 = 26;
    pub const PERFORM_ITEM_INTERACTION: u32 = 34;
    pub const HANDLE_TELEPORT: u32 = 37;
    pub const START_FLYING: u32 = 42;
    pub const STOP_FLYING: u32 = 43;
    pub const PERFORM_BLOCK_ACTIONS: u32 = 35;
    pub const PERFORM_ITEM_STACK_REQUEST: u32 = 36;
}

/// PlayerActionType ordinals the bridge acts on.
pub mod action {
    pub const START_BREAK: i32 = 0;
    pub const ABORT_BREAK: i32 = 1;
    pub const STOP_BREAK: i32 = 2;
    pub const CREATIVE_DESTROY_BLOCK: i32 = 13;
    pub const CONTINUE_BREAK: i32 = 18;
    pub const BLOCK_PREDICT_DESTROY: i32 = 26;
    pub const BLOCK_CONTINUE_DESTROY: i32 = 27;
}

impl AuthInput {
    pub fn has(&self, flag: u32) -> bool {
        self.flags.get(flag as usize / 64).is_some_and(|w| w & (1 << (flag % 64)) != 0)
    }
}

/// A network item stack descriptor (26.x), skipped.
fn skip_item(r: &mut Reader) -> Res<()> {
    read_item(r).map(drop)
}

/// A network item stack descriptor (26.x): its Bedrock item id and count.
fn read_item(r: &mut Reader) -> Res<(u16, u16)> {
    let id = r.u16_le()?; // air too carries every field
    let count = r.u16_le()?;
    r.var_u32()?; // aux
    if r.bool()? {
        r.var_i32()?; // net id
    }
    r.var_u32()?; // block runtime id
    r.var_bytes()?; // user data
    Ok((id, count))
}

/// Reads PlayerAuthInput as 26.40 (2168/2169) and 26.50+ (2193+) write it. Stops early (keeping
/// what it has) at an item stack request, whose encoding the bridge does not read yet.
pub fn read_auth_input_full(v: Version, body: &[u8]) -> Res<AuthInput> {
    let mut r = Reader::new(body);
    let mut a = AuthInput { pitch: r.f32_le()?, yaw: r.f32_le()?, ..Default::default() };
    a.eyes = [r.f32_le()?, r.f32_le()?, r.f32_le()?];
    r.f32_le()?;
    r.f32_le()?; // motion
    r.f32_le()?; // head yaw
    let newer = v.at_least(2193);
    // Present flag (26.40 only), then the flags on, by index.
    if newer || r.bool()? {
        for _ in 0..r.var_u32()?.min(256) {
            let i = r.var_i32()?;
            if (0..192).contains(&i) {
                a.flags[i as usize / 64] |= 1 << (i % 64);
            }
        }
    }
    r.var_u32()?; // input mode
    r.var_u32()?; // play mode
    r.var_i32()?; // interaction model
    r.f32_le()?;
    r.f32_le()?; // interact rotation
    a.tick = r.var_u64()?;
    a.delta = [r.f32_le()?, r.f32_le()?, r.f32_le()?];
    // Optionals: 26.40 writes two bools (present, and present again), 26.50+ one.
    let present = |r: &mut Reader| -> Res<bool> { Ok(if newer { r.bool()? } else { r.bool()? && r.bool()? }) };
    if present(&mut r)? {
        let legacy = r.var_i32()?;
        if r.bool()? && legacy < -1 && legacy & 1 == 0 {
            for _ in 0..r.var_u32()? {
                r.u8()?;
                r.var_bytes()?;
            }
        }
        if newer || (r.bool()? && r.bool()?) {
            // A placed block or used item comes with the slot changes the client predicted.
            skip_inventory_actions(&mut r, !newer)?;
        }
        let action = r.var_i32()?;
        let _trigger = r.u8()?;
        let pos = [r.var_i32()?, r.var_i32()?, r.var_i32()?]; // y signed since 944
        let face = r.u8()?;
        let hotbar_slot = r.var_i32()?;
        if newer {
            r.u8()?; // hand
        }
        skip_item(&mut r)?;
        for _ in 0..3 {
            r.f32_le()?; // player position
        }
        // Where on the block face the click landed (Geyser's bounds for odd values).
        let click = [r.f32_le()?, r.f32_le()?, r.f32_le()?].map(|v| if v <= -0.5 { -0.25 } else if v >= 2.0 { 1.25 } else { v });
        r.var_u32()?; // block
        r.u8()?; // prediction
        r.u8()?; // cooldown
        a.item_use = Some(ItemUse { action, pos, face, hotbar_slot, click });
    }
    if present(&mut r)? {
        let (req, whole) = crate::items::read_request(v, &mut r)?;
        a.stack_request = Some(req);
        if !whole {
            return Ok(a);
        }
    }
    if present(&mut r)? {
        for _ in 0..r.var_u32()?.min(100) {
            let action = r.var_i32()?;
            let pos = [r.var_i32()?, r.var_i32()?, r.var_i32()?];
            let face = r.var_i32()?;
            a.block_actions.push((action, pos, face));
        }
    }
    let mut vehicle = || -> Res<Option<[f32; 2]>> { Ok(if present(&mut r)? { Some([r.f32_le()?, r.f32_le()?]) } else { None }) };
    a.vehicle_rotation = vehicle().ok().flatten();
    Ok(a)
}

pub const ADD_ENTITY: u32 = 13;
pub const ADD_ITEM_ENTITY: u32 = 15;

/// Java 26.3 entity type id → Bedrock identifier ("" where Bedrock has none), after Geyser's
/// VanillaEntities (MIT) and checked against Bedrock's entity list.
static JAVA_ENTITIES: &str = include_str!("../data/java_entities.json");

pub fn bedrock_entity(java_kind: i32) -> Option<&'static str> {
    static TABLE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| serde_json::from_str(JAVA_ENTITIES).unwrap_or_default());
    let id = t.get(java_kind as usize)?;
    // A painting sent as AddEntity crashes the client: it goes as AddPainting (motive and
    // facing) once its variant comes (`add_painting`).
    let skip = id.is_empty() || id == "minecraft:painting";
    // Bedrock identifiers live as long as the table.
    (!skip).then(|| {
        let s: &'static str = id.as_str();
        s
    })
}

/// A mob or object, at its feet, with no entity data (Bedrock's defaults).
#[test]
fn paintings_are_left_out() {
    assert_eq!(bedrock_entity(94), None);
    assert_eq!(bedrock_entity(90), Some("minecraft:boat"));
}

pub fn add_entity(v: Version, runtime_id: u64, identifier: &str, feet: [f32; 3], pitch: f32, yaw: f32, head_yaw: f32) -> Vec<u8> {
    proto::packet(ADD_ENTITY, |w| {
        w.var_i64(runtime_id as i64).var_u64(runtime_id).string(identifier);
        for c in feet {
            w.f32_le(c);
        }
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0); // motion
        w.f32_le(pitch).f32_le(yaw).f32_le(head_yaw).f32_le(yaw);
        w.var_u32(0); // attributes
        write_entity_data(w, flag::BASE, None);
        w.var_u32(0).var_u32(0); // properties
        w.var_u32(0); // links
        if v.at_least(2225) {
            w.bool(false); // passenger-of-block arguments
        }
    })
}

/// The entity a Bedrock trading screen belongs to (as Geyser's): an invisible villager of no
/// size under the player, without gravity, for as long as the screen is open.
pub fn add_trader(v: Version, runtime_id: u64, feet: [f32; 3]) -> Vec<u8> {
    proto::packet(ADD_ENTITY, |w| {
        w.var_i64(runtime_id as i64).var_u64(runtime_id).string("minecraft:villager_v2");
        w.f32_le(feet[0]).f32_le(feet[1] - 3.0).f32_le(feet[2]);
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0); // motion
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0).f32_le(0.0);
        w.var_u32(0); // attributes
        w.var_u32(3);
        w.var_u32(0).var_u32(7).u8(7).var_i64(flag::INVISIBLE | flag::BREATHING); // FLAGS, long
        w.var_u32(53).var_u32(3).u8(3).f32_le(0.0); // WIDTH, float
        w.var_u32(54).var_u32(3).u8(3).f32_le(0.0); // HEIGHT, float
        w.var_u32(0).var_u32(0); // properties
        w.var_u32(0); // links
        if v.at_least(2225) {
            w.bool(false); // passenger-of-block arguments
        }
    })
}

/// A dropped item. `stack` writes the item (a network stack descriptor).
pub fn add_item_entity(runtime_id: u64, feet: [f32; 3], stack: impl FnOnce(&mut Writer)) -> Vec<u8> {
    proto::packet(ADD_ITEM_ENTITY, |w| {
        w.var_i64(runtime_id as i64).var_u64(runtime_id);
        stack(w);
        for c in feet {
            w.f32_le(c);
        }
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0);
        w.var_u32(0); // entity data
        w.bool(false); // from fishing
    })
}

pub const SET_TIME: u32 = 10;
pub const UPDATE_ATTRIBUTES: u32 = 29;
pub const RESPAWN: u32 = 45;

/// The player's attributes: (name, min, max, value, default).
/// The player's own attributes (health, speed...), dated with the client's tick: dated 0, a
/// client predicting its own movement ignores them (and does not die at 0 health).
pub fn update_attributes(runtime_id: u64, attributes: &[(&str, f32, f32, f32, f32)], tick: u64) -> Vec<u8> {
    proto::packet(UPDATE_ATTRIBUTES, |w| {
        w.var_u64(runtime_id);
        w.var_u32(attributes.len() as u32);
        for &(name, min, max, value, default) in attributes {
            w.f32_le(min).f32_le(max).f32_le(value);
            w.f32_le(min).f32_le(max).f32_le(default);
            w.string(name);
            w.var_u32(0); // modifiers
        }
        w.var_u64(tick);
    })
}

/// Respawn, state 1 (server ready): where the player comes back to (eyes).
pub fn respawn(eyes: [f32; 3]) -> Vec<u8> {
    respawn_state(eyes, 1)
}

/// Respawn in `state`: 0 the server is looking for a spawn point, 1 it is ready. A dead client
/// lets the player press respawn only once the server is ready.
pub fn respawn_state(eyes: [f32; 3], state: u8) -> Vec<u8> {
    proto::packet(RESPAWN, |w| {
        for c in eyes {
            w.f32_le(c);
        }
        w.u8(state).var_u64(0);
    })
}

/// The state of a Respawn the client sent (2: ready to respawn).
pub fn read_respawn_state(body: &[u8]) -> Option<u8> {
    let mut r = Reader::new(body);
    r.skip(12).ok()?;
    r.u8().ok()
}
pub const MOB_ARMOR_EQUIPMENT: u32 = 32;

pub fn set_time(ticks: i64) -> Vec<u8> {
    proto::packet(SET_TIME, |w| {
        w.var_i32(ticks.rem_euclid(24000 * 8) as i32);
    })
}

/// What another entity holds: `stack` writes the item; container 0 main hand, 119 offhand.
pub fn mob_equipment(runtime_id: u64, container: u8, stack: impl FnOnce(&mut Writer)) -> Vec<u8> {
    proto::packet(crate::items::MOB_EQUIPMENT, |w| {
        w.var_u64(runtime_id);
        stack(w);
        w.u8(0).u8(0).u8(container);
    })
}

/// What another entity wears: `stack(w, i)` writes head, chest, legs, feet, body (i = 0..5).
pub fn mob_armor(runtime_id: u64, mut stack: impl FnMut(&mut Writer, usize)) -> Vec<u8> {
    proto::packet(MOB_ARMOR_EQUIPMENT, |w| {
        w.var_u64(runtime_id);
        for i in 0..5 {
            stack(w, i);
        }
    })
}

pub const TEXT: u32 = 9;
pub const COMMAND_REQUEST: u32 = 77;
pub const SET_PLAYER_GAME_TYPE: u32 = 62;

/// A plain line in the chat (Text, RAW). The same in 26.40–26.70.
pub fn text(message: &str, tip: bool) -> Vec<u8> {
    let message = if message.is_empty() { " " } else { message };
    proto::packet(TEXT, |w| {
        w.bool(false); // needs translation
        w.u8(0); // message only
        w.u8(if tip { 5 } else { 0 }); // TIP or RAW
        w.string(message);
        w.string("").string(""); // XUID, platform chat id
        w.bool(false); // filtered message
    })
}

/// What the player typed in the chat (Text of type CHAT).
pub fn read_chat(body: &[u8]) -> Option<String> {
    let mut r = Reader::new(body);
    r.bool().ok()?;
    if r.u8().ok()? != 1 || r.u8().ok()? != 1 {
        return None; // not author-and-message, not CHAT
    }
    r.string().ok()?; // the author, as the client names itself
    r.string().ok()
}

/// A command the player ran ("/..."), from CommandRequest.
pub fn read_command(body: &[u8]) -> Option<String> {
    Reader::new(body).string().ok()
}

/// Another player swings its arm (Animate SWING_ARM).
pub fn swing(v: Version, runtime_id: u64) -> Vec<u8> {
    proto::packet(id::ANIMATE, |w| {
        w.u8(1).var_u64(runtime_id).f32_le(0.0);
        w.bool(false); // swing source
        if v.at_least(2225) {
            w.u8(0); // main hand
        }
    })
}

pub fn set_game_type(mode: i32) -> Vec<u8> {
    proto::packet(SET_PLAYER_GAME_TYPE, |w| {
        w.var_i32(mode);
    })
}

pub const INVENTORY_TRANSACTION: u32 = 30;
pub const ADD_PLAYER: u32 = 12;
pub const REMOVE_ENTITY: u32 = 14;
pub const MOVE_ENTITY_ABSOLUTE: u32 = 18;
pub const PLAYER_LIST: u32 = 63;

/// BuildPlatform.UNKNOWN: 0 is no platform, and the client refuses it ("invalid enum value").
const BUILD_PLATFORM_UNKNOWN: i32 = -1;

fn uuid(w: &mut Writer, u: u128) {
    w.i64_le((u >> 64) as i64).i64_le(u as i64);
}

/// A plain 64×64 skin in Steve's colours (skin, hair, shirt, trousers), drawn here: for players
/// with no skin of their own (offline names), and until a Java player's skin is fetched.
pub fn default_skin() -> Vec<u8> {
    const SKIN: [u8; 4] = [0xb4, 0x84, 0x6c, 0xff];
    const SKIN_DARK: [u8; 4] = [0x9a, 0x6a, 0x52, 0xff];
    const HAIR: [u8; 4] = [0x3b, 0x26, 0x1b, 0xff];
    const HAIR_DARK: [u8; 4] = [0x2c, 0x1c, 0x13, 0xff];
    const WHITE: [u8; 4] = [0xf0, 0xf0, 0xf0, 0xff];
    const EYE: [u8; 4] = [0x49, 0x3c, 0x9a, 0xff];
    const MOUTH: [u8; 4] = [0x6a, 0x40, 0x30, 0xff];
    const SHIRT: [u8; 4] = [0x00, 0xa8, 0xa8, 0xff];
    const SHIRT_DARK: [u8; 4] = [0x00, 0x8a, 0x8a, 0xff];
    const LEGS: [u8; 4] = [0x3c, 0x3c, 0xa5, 0xff];
    const LEGS_DARK: [u8; 4] = [0x30, 0x30, 0x88, 0xff];
    const SHOE: [u8; 4] = [0x5a, 0x5a, 0x5a, 0xff];
    const NONE: [u8; 4] = [0; 4];
    let mut img = vec![0u8; 64 * 64 * 4];
    for y in 0..64usize {
        for x in 0..64usize {
            // A little noise so the big flat areas do not look like plastic.
            let shade = (x * 7 + y * 13) % 5 == 0;
            let pick = |a: [u8; 4], b: [u8; 4]| if shade { b } else { a };
            let c = match (x, y) {
                (8..=15, 0..=7) | (16..=23, 0..=7) => pick(HAIR, HAIR_DARK), // top, bottom
                (0..=31, 8..=9) => pick(HAIR, HAIR_DARK),                   // hair band all round
                (0..=7, 10..=11) | (24..=31, 10..=11) => HAIR,               // sideburns, back of head
                (24..=31, 12..=15) => pick(HAIR, HAIR_DARK),
                // The face (front of the head, x 8..16, y 8..16).
                (9, 12) | (14, 12) => WHITE,
                (10, 12) | (13, 12) => EYE,
                (11..=12, 13) => SKIN_DARK, // nose
                (10..=13, 14) => MOUTH,
                (0..=31, 10..=15) => pick(SKIN, SKIN_DARK),
                (0..=15, 16..=19) | (16..=31, 48..=51) => pick(LEGS, LEGS_DARK), // leg tops
                (0..=15, 28..=31) | (16..=31, 60..=63) => SHOE,
                (0..=15, 20..=27) | (16..=31, 52..=59) => pick(LEGS, LEGS_DARK),
                (16..=39, 16..=31) => pick(SHIRT, SHIRT_DARK),             // body
                (40..=55, 16..=23) | (32..=47, 48..=55) => pick(SHIRT, SHIRT_DARK), // sleeves
                (40..=55, 24..=31) | (32..=47, 56..=63) => pick(SKIN, SKIN_DARK),   // arms
                _ => NONE,
            };
            img[(y * 64 + x) * 4..][..4].copy_from_slice(&c);
        }
    }
    img
}

/// A Bedrock player's own skin, written back as their client sent it.
fn bedrock_skin(w: &mut Writer, v: Version, id: &str, b: &crate::skins::BedrockSkin) {
    let image = |w: &mut Writer, (width, height, data): &crate::skins::Image| {
        w.u32_le(*width).u32_le(*height).var_bytes(data);
    };
    w.string(id);
    if !v.at_least(2225) {
        w.string(""); // PlayFab id
    }
    w.string(&b.resource_patch);
    image(w, &b.image);
    w.var_u32(b.animations.len() as u32);
    for (img, kind, frames, expression) in &b.animations {
        image(w, img);
        w.var_u32(*kind).f32_le(*frames).var_u32(*expression);
    }
    image(w, &b.cape);
    w.string(&b.geometry);
    w.string(if b.geometry_engine.is_empty() { v.name } else { &b.geometry_engine });
    w.string(&b.animation_data);
    w.string(&b.cape_id);
    w.string(id); // full skin id
    w.u8(u8::from(!b.slim));
    w.u32_le(b.color);
    w.var_u32(b.pieces.len() as u32);
    for (piece, kind, pack, default, product) in &b.pieces {
        w.string(piece).u32_le(*kind);
        uuid(w, *pack);
        w.bool(*default).string(product);
    }
    w.var_u32(b.tints.len() as u32);
    for (kind, colours) in &b.tints {
        w.string(kind);
        for c in colours {
            w.u32_le(*c);
        }
    }
    w.bool(b.premium).bool(b.persona).bool(b.cape_on_classic).bool(false); // primary user
    w.bool(true); // overrides the player's appearance
    w.string("true"); // trusted
    w.string(""); // profile hash
}

fn skin(w: &mut Writer, v: Version, id: &str, image: &[u8], slim: bool, bedrock: Option<&crate::skins::BedrockSkin>) {
    if let Some(b) = bedrock {
        return bedrock_skin(w, v, id, b);
    }
    w.string(id);
    if !v.at_least(2225) {
        w.string(""); // PlayFab id (in the entry from 26.60)
    }
    // Both geometries are in skin_geometry.json (Geyser's).
    w.string(if slim {
        r#"{"geometry":{"default":"geometry.humanoid.customSlim"}}"#
    } else {
        r#"{"geometry":{"default":"geometry.humanoid.custom"}}"#
    });
    w.u32_le(64).u32_le(64).var_bytes(image);
    w.var_u32(0); // animations
    w.u32_le(0).u32_le(0).var_bytes(&[]); // cape
    // Geometry data is parsed as JSON: Geyser's humanoid geometry (MIT), as Geyser sends it.
    w.string(include_str!("../data/skin_geometry.json"));
    w.string(v.name); // geometry engine version: the client's own
    w.string(""); // animation data
    w.string("no-cape"); // cape id (Geyser's empty cape)
    w.string(id); // full skin id
    w.u8(u8::from(!slim)); // arm size: 1 wide, 0 slim
    w.u32_le(0); // skin colour
    w.var_u32(0).var_u32(0); // persona pieces, tints
    w.bool(true).bool(false).bool(false).bool(false); // premium, persona, cape on classic, primary user
    w.bool(true); // overrides the player's appearance
    w.string("true"); // trusted
    w.string(""); // profile hash
}

/// Adds a player to the client's player list: AddPlayer needs one, for the skin (the player's
/// own once fetched, else Steve's colours).
pub fn player_list_add(v: Version, uuid_: u128, entity_id: i64, name: &str, own: Option<&crate::skins::Skin>) -> Vec<u8> {
    let default = default_skin();
    let (image, slim) = own.map_or((&default[..], false), |s| (&s.image[..], s.slim));
    proto::packet(PLAYER_LIST, |w| {
        w.var_u32(1);
        w.var_u32(1).u8(0); // add
        uuid(w, uuid_);
        w.var_i64(entity_id);
        w.string(name);
        w.string(""); // XUID
        if v.at_least(2225) {
            w.string(""); // PlayFab id
        }
        w.string(""); // platform chat id
        w.u32_le(BUILD_PLATFORM_UNKNOWN as u32);
        skin(w, v, &skin_id(uuid_, own.is_some()), image, slim, own.and_then(|s| s.bedrock.as_deref()));
        w.bool(false).bool(false).bool(false); // teacher, host, sub-client
        w.u32_le(0xffff_ffff); // colour
    })
}

/// A skin's id: a new one when the player's own replaces the default, so the client takes it.
fn skin_id(uuid_: u128, own: bool) -> String {
    format!("Horizon_{uuid_:032x}{}", if own { "_skin" } else { "" })
}

pub const PLAYER_SKIN: u32 = 93;

/// PlayerSkin (v2168 layout: no trusted flag): a listed player's skin, once fetched.
pub fn player_skin(v: Version, uuid_: u128, s: &crate::skins::Skin) -> Vec<u8> {
    proto::packet(PLAYER_SKIN, |w| {
        uuid(w, uuid_);
        skin(w, v, &skin_id(uuid_, true), &s.image, s.slim, s.bedrock.as_deref());
        w.string(""); // new skin name
        w.string(""); // old skin name
    })
}

pub const LOCATOR_BAR: u32 = 341;

/// One locator-bar waypoint, as LocatorBarPacket (v975 layout, 26.x) carries it.
#[derive(Clone, Debug, PartialEq)]
pub struct LocatorWaypoint {
    /// WaypointUpdateFlags: what changed (1 position, 2 visible, 4 texture, 8 size, 16 colour,
    /// 32 position authority); 63 for a new one, 0 to take it away.
    pub flags: u32,
    pub position: [f32; 3],
    pub dimension: i32,
    pub texture: &'static str,
    pub size: [f32; 2],
    /// ARGB.
    pub color: u32,
    /// The entity it follows (the client then places it itself), if in view.
    pub entity: Option<i64>,
}

pub mod locator_action {
    pub const ADD: u8 = 1;
    pub const REMOVE: u8 = 2;
    pub const UPDATE: u8 = 3;
}

/// LocatorBar with one waypoint of the group `group` (a player's UUID).
pub fn locator_bar(group: u128, wp: &LocatorWaypoint, action: u8) -> Vec<u8> {
    proto::packet(LOCATOR_BAR, |w| {
        w.var_u32(1);
        uuid(w, group);
        w.u32_le(wp.flags);
        w.bool(true).bool(true); // visible
        w.bool(true);
        for c in wp.position {
            w.f32_le(c);
        }
        w.var_i32(wp.dimension);
        w.bool(true).string(wp.texture);
        w.bool(true).f32_le(wp.size[0]).f32_le(wp.size[1]);
        w.bool(true).u32_le(wp.color);
        w.bool(true).bool(wp.entity.is_some());
        match wp.entity {
            Some(id) => {
                w.bool(true).var_i64(id);
            }
            None => {
                w.bool(false);
            }
        }
        w.u8(action);
    })
}

pub fn player_list_remove(uuid_: u128) -> Vec<u8> {
    proto::packet(PLAYER_LIST, |w| {
        w.var_u32(1);
        w.var_u32(0).u8(1);
        uuid(w, uuid_);
    })
}

/// Another player, at its eyes (`eyes`), empty-handed, with no entity data yet.
pub fn add_player(v: Version, uuid_: u128, name: &str, runtime_id: u64, eyes: [f32; 3], pitch: f32, yaw: f32, head_yaw: f32) -> Vec<u8> {
    proto::packet(ADD_PLAYER, |w| {
        uuid(w, uuid_);
        w.string(name);
        w.var_u64(runtime_id);
        w.string(""); // platform chat id
        for c in eyes {
            w.f32_le(c);
        }
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0); // motion
        w.f32_le(pitch).f32_le(yaw).f32_le(head_yaw);
        // Held item: air (id, count, damage, no net id, no block, no user data).
        w.u16_le(0).u16_le(0).var_u32(0).bool(false).var_u32(0).var_u32(0);
        w.var_i32(0); // game type: survival
        name_tag_data(w, name);
        w.var_u32(0).var_u32(0); // int and float properties
        w.i64_le(runtime_id as i64).u8(1).u8(0).var_u32(0); // abilities: unique id, member, no layers
        w.var_u32(0); // entity links
        if v.at_least(2225) {
            w.bool(false); // passenger-of-block arguments
        }
        w.string(""); // device id
        w.u32_le(BUILD_PLATFORM_UNKNOWN as u32);
    })
}

/// Bedrock entity flag bits (Protocol's ENTITY_FLAGS; 1.19.0 (560) put CAN_DASH at 46 and moved
/// every later flag up by one).
pub mod flag {
    pub const ON_FIRE: i64 = 1 << 0;
    pub const SNEAKING: i64 = 1 << 1;
    pub const RIDING: i64 = 1 << 2;
    pub const SPRINTING: i64 = 1 << 3;
    pub const INVISIBLE: i64 = 1 << 5;
    pub const CAN_SHOW_NAME: i64 = 1 << 14;
    pub const ALWAYS_SHOW_NAME: i64 = 1 << 15;
    pub const CAN_CLIMB: i64 = 1 << 19;
    pub const GLIDING: i64 = 1 << 32;
    pub const BREATHING: i64 = 1 << 35;
    pub const HAS_COLLISION: i64 = 1 << 48;
    pub const HAS_GRAVITY: i64 = 1 << 49;
    pub const SWIMMING: i64 = 1 << 57;
    /// Flags 64 and up live in FLAGS_2 (data 91): this is bit 72 - 64 of that one. A raised
    /// shield (71 before the shift at protocol 560).
    pub const BLOCKING_2: i64 = 1 << (72 - 64);
    /// The shield on its way up (73). Not sent for the own player: Geyser sends BLOCKING alone.
    pub const TRANSITION_BLOCKING_2: i64 = 1 << (73 - 64);
    /// Crawling (flag 114, FLAGS_2).
    pub const CRAWLING_2: i64 = 1 << (114 - 64);
    /// What every living thing has: without gravity and collision the client floats.
    pub const BASE: i64 = CAN_CLIMB | BREATHING | HAS_COLLISION | HAS_GRAVITY;
}

/// Bedrock flags for a Java entity's shared flags (data 0) and pose (data 6).
pub fn java_flags(shared: u8, pose: i32) -> i64 {
    let mut f = 0;
    for (java, bedrock) in [(0x01, flag::ON_FIRE), (0x02, flag::SNEAKING), (0x08, flag::SPRINTING), (0x10, flag::SWIMMING), (0x20, flag::INVISIBLE), (0x80, flag::GLIDING)] {
        if shared & java != 0 {
            f |= bedrock;
        }
    }
    match pose {
        1 => f |= flag::GLIDING,
        3 => f |= flag::SWIMMING, // swimming, or crawling under a block
        5 => f |= flag::SNEAKING,
        _ => {}
    }
    f
}

/// Entity data with the flags and, for players, the name shown over the head. 26.40+ writes
/// each value's type twice: as a var-int, then as a byte.
pub fn write_entity_data(w: &mut Writer, flags: i64, name: Option<&str>) {
    w.var_u32(if name.is_some() { 3 } else { 1 });
    w.var_u32(0).var_u32(7).u8(7).var_i64(flags); // FLAGS, long
    if let Some(name) = name {
        w.var_u32(4).var_u32(4).u8(4).string(name); // NAME, string
        w.var_u32(81).var_u32(0).u8(0).u8(1); // NAMETAG_ALWAYS_SHOW, byte
    }
}

fn name_tag_data(w: &mut Writer, name: &str) {
    write_entity_data(w, flag::BASE | flag::CAN_SHOW_NAME | flag::ALWAYS_SHOW_NAME, Some(name));
}

pub const SET_ENTITY_DATA: u32 = 39;
pub const LEVEL_EVENT: u32 = 25;
pub const LEVEL_SOUND_EVENT: u32 = 123;
pub const PLAY_SOUND: u32 = 86;
pub const MOB_EFFECT: u32 = 28;
pub const BLOCK_ENTITY_DATA: u32 = 56;
pub const UPDATE_SOUND_DATA: u32 = 348;
pub const RECORD_STARTED: u32 = 352;

/// A Java sound (26.3 id) as Bedrock plays it: PlaySound by name (with Geyser's pitch
/// adjustment), or a level sound event. None: Bedrock has no such sound.
pub fn java_sound(v: Version, sound: i32, at: [f32; 3], volume: f32, pitch: f32) -> Option<Vec<u8>> {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<Option<(String, f32)>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let rows: Vec<Option<Vec<serde_json::Value>>> = serde_json::from_str(include_str!("../data/java_sounds.json")).expect("java_sounds.json");
        rows.into_iter()
            .map(|r| {
                let r = r?;
                Some((r.first()?.as_str()?.to_owned(), r.get(1).and_then(|p| p.as_f64()).unwrap_or(1.0) as f32))
            })
            .collect()
    });
    let (name, adjust) = table.get(usize::try_from(sound).ok()?)?.as_ref()?;
    if let Some(level) = name.strip_prefix('!') {
        return Some(level_sound(level, at, -1));
    }
    Some(play_sound(v, name, at, volume, pitch * adjust))
}

pub fn play_sound(v: Version, name: &str, at: [f32; 3], volume: f32, pitch: f32) -> Vec<u8> {
    play_sound_kept(v, name, at, volume, pitch, None)
}

/// PlaySound under a server sound handle: the client keeps the sound by it, to stop it later
/// (a jukebox's record).
pub fn play_sound_kept(v: Version, name: &str, at: [f32; 3], volume: f32, pitch: f32, handle: Option<i64>) -> Vec<u8> {
    proto::packet(PLAY_SOUND, |w| {
        w.string(name);
        w.var_i32((at[0] * 8.0) as i32).var_i32((at[1] * 8.0) as i32).var_i32((at[2] * 8.0) as i32);
        w.f32_le(volume).f32_le(pitch);
        if v.at_least(2193) {
            w.var_i32(0).bool(false); // loop count, bypass listener range check
        } else {
            w.var_u32(0); // loop count
        }
        match handle {
            Some(h) => {
                w.bool(true).i64_le(h);
            }
            None => {
                w.bool(false);
            }
        }
        if v.at_least(2193) {
            w.bool(false); // playback position
        }
        if v.at_least(2259) {
            w.bool(false).bool(false); // start delay, attach options
        }
    })
}

/// A record starts in the jukebox at `pos` (`sound`: record.cat): from 26.50 a kept PlaySound
/// tied to the jukebox by RecordStarted, before that the record's level sound (as Geyser).
pub fn start_record(v: Version, sound: &str, pos: [i32; 3], handle: i64) -> Vec<Vec<u8>> {
    let at = [pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32 + 0.5];
    if !v.at_least(2193) {
        return vec![level_sound(sound, at, -1)];
    }
    vec![
        play_sound_kept(v, sound, at, 4.0, 1.0, Some(handle)),
        proto::packet(RECORD_STARTED, |w| {
            w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]).i64_le(handle);
        }),
    ]
}

/// The record started under `handle` in the jukebox at `pos` stops.
pub fn stop_record(v: Version, pos: [i32; 3], handle: i64) -> Vec<u8> {
    if v.at_least(2225) {
        proto::packet(UPDATE_SOUND_DATA, |w| {
            w.i64_le(handle).var_u32(0).u8(0); // stop
        })
    } else if v.at_least(2193) {
        proto::packet(UPDATE_SOUND_DATA, |w| {
            w.i64_le(handle).string("stop");
        })
    } else {
        level_sound("record.null", [pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32 + 0.5], -1)
    }
}

/// Bedrock's id for a Java (26.3) mob effect, as Geyser's table; None: Bedrock has no such
/// effect (glowing, luck, bad luck, dolphin's grace).
pub fn bedrock_effect(java: i32) -> Option<i32> {
    const IDS: [i32; 40] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 0, 24, 0, 0, 27, 26, 0, 28, 29, 30, 31,
        36, 32, 33, 34, 35, 37,
    ];
    IDS.get(usize::try_from(java).ok()?).copied().filter(|&id| id != 0)
}

/// MobEffect events.
pub mod effect_event {
    pub const ADD: u8 = 1;
    pub const REMOVE: u8 = 3;
}

/// MobEffect: an effect on the player, dated by the client's own tick.
#[allow(clippy::too_many_arguments)]
pub fn mob_effect(runtime_id: u64, event: u8, effect: i32, amplifier: i32, particles: bool, duration: i32, ambient: bool, tick: u64) -> Vec<u8> {
    proto::packet(MOB_EFFECT, |w| {
        w.var_u64(runtime_id);
        w.u8(event).var_i32(effect).var_i32(amplifier).bool(particles).var_i32(duration);
        w.var_u64(tick);
        w.bool(ambient);
    })
}

/// A piston's arm, still (Geyser's static piston tag): Bedrock draws the arm from this block
/// entity, so without it an extended piston shows none.
pub fn piston_arm(pos: [i32; 3], extended: bool, sticky: bool) -> Vec<u8> {
    use crate::nbt::Tag;
    let (progress, state) = if extended { (1.0, 2) } else { (0.0, 0) };
    let tag = Tag::compound([
        ("id", Tag::String("PistonArm".into())),
        ("isMovable", Tag::Byte(0)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
        ("AttachedBlocks", Tag::IntArray(Vec::new())),
        ("Progress", Tag::Float(progress)),
        ("LastProgress", Tag::Float(progress)),
        ("State", Tag::Byte(state)),
        ("NewState", Tag::Byte(state)),
        ("Sticky", Tag::Byte(i8::from(sticky))),
    ]);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]); // y signed since 944
        crate::nbt::write_network(w, &tag);
    })
}

/// Arms for the extended pistons in a Java chunk's sections (as java.rs gives them: bottom up
/// from the dimension's lowest section, each in Bedrock's x, z, y order).
pub fn piston_arms(dimension: i32, cx: i32, cz: i32, blocks: &[Box<[u32; 4096]>]) -> Vec<Vec<u8>> {
    let base = dimension_layout(dimension).0;
    let mut out = Vec::new();
    for (s, section) in blocks.iter().enumerate() {
        for (i, &state) in section.iter().enumerate() {
            if let Some((true, sticky)) = crate::palette::java_piston(state) {
                let pos = [cx * 16 + (i >> 8) as i32, (base + s as i32) * 16 + (i & 15) as i32, cz * 16 + ((i >> 4) & 15) as i32];
                out.push(piston_arm(pos, true, sticky));
            }
        }
    }
    out
}

/// A chest's block entity: a double chest's half names the other (Geyser's
/// `DoubleChestBlockEntityTranslator`), so the client draws one chest and opens one screen of 54
/// slots; a single chest names none, which also parts a pair the client still keeps.
pub fn chest_entity(pos: [i32; 3], facing: u8, kind: u8) -> Vec<u8> {
    use crate::nbt::Tag;
    let mut fields = vec![
        ("id", Tag::String("Chest".into())),
        ("isMovable", Tag::Byte(1)),
        ("Findable", Tag::Byte(0)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
    ];
    if let Some(pair) = crate::palette::chest_pair(pos, facing, kind) {
        fields.push(("pairx", Tag::Int(pair[0])));
        fields.push(("pairz", Tag::Int(pair[2])));
        if kind == 2 {
            fields.push(("pairlead", Tag::Int(1)));
        }
    }
    let tag = Tag::compound(fields);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

/// A beacon's block entity with its powers (Bedrock effect ids, 0: none): the screen shows them.
pub fn beacon_entity(pos: [i32; 3], primary: i32, secondary: i32) -> Vec<u8> {
    use crate::nbt::Tag;
    let tag = Tag::compound([
        ("id", Tag::String("Beacon".into())),
        ("isMovable", Tag::Byte(1)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
        ("primary", Tag::Int(primary.max(0))),
        ("secondary", Tag::Int(secondary.max(0))),
    ]);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

pub const BOSS_EVENT: u32 = 74;
pub const SET_TITLE: u32 = 88;
pub const SPAWN_PARTICLE_EFFECT: u32 = 118;

pub const BLOCK_EVENT: u32 = 26;

/// BlockEvent: a chest's lid (type 1, 1 open), a note block's note (type 0, the note).
pub fn block_event(pos: [i32; 3], kind: i32, data: i32) -> Vec<u8> {
    proto::packet(BLOCK_EVENT, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        w.var_i32(kind).var_i32(data);
    })
}

/// A bell ringing toward a side (Java's direction: 2 north, 3 south, 4 west, 5 east), as its
/// block entity (Geyser's).
pub fn bell_ringing(pos: [i32; 3], java_direction: u8) -> Vec<u8> {
    use crate::nbt::Tag;
    let direction = match java_direction {
        3 => 0,
        4 => 1,
        2 => 2,
        _ => 3,
    };
    let tag = Tag::compound([
        ("id", Tag::String("Bell".into())),
        ("isMovable", Tag::Byte(1)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
        ("Direction", Tag::Int(direction)),
        ("Ringing", Tag::Byte(1)),
        ("Ticks", Tag::Int(0)),
    ]);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

/// SetTitle: 0 clear, 1 reset, 2 title, 3 subtitle, 4 action bar, 5 the times (ticks).
pub fn set_title(kind: i32, text: &str, times: [i32; 3]) -> Vec<u8> {
    proto::packet(SET_TITLE, |w| {
        w.var_i32(kind).string(text);
        w.var_i32(times[0]).var_i32(times[1]).var_i32(times[2]);
        w.string("").string(""); // XUID, platform id
        w.string(""); // filtered text
    })
}

/// BossEvent (every field since 1.21.80; the player's id before 26.50): 0 create, 2 remove,
/// 4 progress, 5 name, 7 style. `boss` is the entity the bar hangs on.
pub fn boss_event(v: Version, boss: i64, action: u8, title: &str, progress: f32, color: u8, overlay: u8) -> Vec<u8> {
    proto::packet(BOSS_EVENT, |w| {
        w.var_i64(boss);
        if !v.at_least(2193) {
            w.var_i64(0);
        }
        w.u8(action).string(title).string("");
        w.f32_le(progress).u8(color).u8(overlay);
    })
}

/// The entity a boss bar hangs on (Bedrock shows none without one): an invisible creeper of
/// no size ten blocks under the player, as Geyser adds it.
pub fn add_boss_holder(v: Version, runtime_id: u64, feet: [f32; 3]) -> Vec<u8> {
    proto::packet(ADD_ENTITY, |w| {
        w.var_i64(runtime_id as i64).var_u64(runtime_id).string("minecraft:creeper");
        w.f32_le(feet[0]).f32_le(feet[1] - 10.0).f32_le(feet[2]);
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0); // motion
        w.f32_le(0.0).f32_le(0.0).f32_le(0.0).f32_le(0.0);
        w.var_u32(0); // attributes
        w.var_u32(4);
        w.var_u32(0).var_u32(7).u8(7).var_i64(flag::INVISIBLE | flag::BREATHING); // FLAGS, long
        w.var_u32(38).var_u32(3).u8(3).f32_le(0.0); // SCALE, float
        w.var_u32(53).var_u32(3).u8(3).f32_le(0.0); // WIDTH, float
        w.var_u32(54).var_u32(3).u8(3).f32_le(0.0); // HEIGHT, float
        w.var_u32(0).var_u32(0); // properties
        w.var_u32(0); // links
        if v.at_least(2225) {
            w.bool(false); // passenger-of-block arguments
        }
    })
}

/// The Bedrock particle a Java particle type (26.3 id) shows as (Geyser's mappings; none for
/// the ones Geyser draws itself or from its optional pack).
pub fn java_particle(id: i32) -> Option<&'static str> {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<String>> = OnceLock::new();
    let table = TABLE.get_or_init(|| serde_json::from_str(include_str!("../data/java_particles.json")).expect("java_particles.json"));
    table.get(usize::try_from(id).ok()?).map(String::as_str).filter(|s| !s.is_empty())
}

/// Java's particles at a point as Bedrock emitters: one for each Java asks for (at most
/// `MAX_PARTICLES`), spread as Java spreads them (gaussian, `dist` on each axis), as Geyser
/// sends them.
pub fn java_particles(dimension: i32, identifier: &str, at: [f64; 3], dist: [f32; 3], count: i32, seed: &mut u64) -> Vec<Vec<u8>> {
    const MAX_PARTICLES: i32 = 16;
    let mut gauss = || {
        // Box-Muller from two uniform numbers of a xorshift.
        let mut next = || {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            (*seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (u, v) = (next().max(1e-12), next());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    };
    if count <= 0 {
        return vec![spawn_particle(dimension, [at[0] as f32, at[1] as f32, at[2] as f32], identifier)];
    }
    (0..count.min(MAX_PARTICLES))
        .map(|_| {
            let p = [0, 1, 2].map(|i| (at[i] + gauss() * f64::from(dist[i])) as f32);
            spawn_particle(dimension, p, identifier)
        })
        .collect()
}

pub const ADD_PAINTING: u32 = 22;

/// Java's paintings (their variant names) as Bedrock's motives with their size in blocks
/// (Geyser's `PaintingType`).
const PAINTINGS: [(&str, &str, u8, u8); 51] = [
    ("kebab", "Kebab", 1, 1),
    ("aztec", "Aztec", 1, 1),
    ("alban", "Alban", 1, 1),
    ("aztec2", "Aztec2", 1, 1),
    ("bomb", "Bomb", 1, 1),
    ("plant", "Plant", 1, 1),
    ("wasteland", "Wasteland", 1, 1),
    ("wanderer", "Wanderer", 1, 2),
    ("graham", "Graham", 1, 2),
    ("pool", "Pool", 2, 1),
    ("courbet", "Courbet", 2, 1),
    ("sunset", "Sunset", 2, 1),
    ("sea", "Sea", 2, 1),
    ("creebet", "Creebet", 2, 1),
    ("match", "Match", 2, 2),
    ("bust", "Bust", 2, 2),
    ("stage", "Stage", 2, 2),
    ("void", "Void", 2, 2),
    ("skull_and_roses", "SkullAndRoses", 2, 2),
    ("wither", "Wither", 2, 2),
    ("fighters", "Fighters", 4, 2),
    ("skeleton", "Skeleton", 4, 3),
    ("donkey_kong", "DonkeyKong", 4, 3),
    ("pointer", "Pointer", 4, 4),
    ("pigscene", "Pigscene", 4, 4),
    ("burning_skull", "BurningSkull", 4, 4),
    ("earth", "Earth", 2, 2),
    ("wind", "Wind", 2, 2),
    ("water", "Water", 2, 2),
    ("fire", "Fire", 2, 2),
    ("meditative", "meditative", 1, 1),
    ("prairie_ride", "prairie_ride", 1, 2),
    ("baroque", "baroque", 2, 2),
    ("humble", "humble", 2, 2),
    ("unpacked", "unpacked", 4, 4),
    ("backyard", "backyard", 3, 4),
    ("bouquet", "bouquet", 3, 3),
    ("cavebird", "cavebird", 3, 3),
    ("changing", "changing", 4, 2),
    ("cotan", "cotan", 3, 3),
    ("endboss", "endboss", 3, 3),
    ("fern", "fern", 3, 3),
    ("finding", "finding", 4, 2),
    ("lowmist", "lowmist", 4, 2),
    ("orb", "orb", 4, 4),
    ("owlemons", "owlemons", 3, 3),
    ("passage", "passage", 4, 2),
    ("pond", "pond", 3, 4),
    ("sunflowers", "sunflowers", 3, 3),
    ("tides", "tides", 3, 3),
    ("dennis", "dennis", 3, 3),
];

/// AddPainting for a Java painting: its variant (`minecraft:kebab`), Java's facing (2 north,
/// 3 south, 4 west, 5 east) and position, moved where Bedrock hangs it (Geyser's offsets).
/// None for a variant Bedrock lacks.
pub fn add_painting(runtime_id: u64, variant: &str, facing: i32, at: [f64; 3]) -> Option<Vec<u8>> {
    let name = variant.strip_prefix("minecraft:")?;
    let &(_, motive, width, height) = PAINTINGS.iter().find(|p| p.0 == name)?;
    const BIG: f64 = 31.0 / 32.0;
    const LITTLE: f64 = 1.0 / 32.0;
    let (south_west, north_east) = if width % 2 == 0 { (1.0, 0.0) } else { (0.5, 0.5) };
    let up = if height % 2 == 0 { 1.0 } else { 0.5 };
    let (offset, direction) = match facing {
        2 => ([north_east, up, BIG], 2),
        4 => ([BIG, up, south_west], 1),
        5 => ([LITTLE, up, north_east], 3),
        _ => ([south_west, up, LITTLE], 0),
    };
    Some(proto::packet(ADD_PAINTING, |w| {
        w.var_i64(runtime_id as i64).var_u64(runtime_id);
        for i in 0..3 {
            w.f32_le((at[i] + offset[i]) as f32);
        }
        w.var_i32(direction).string(motive);
    }))
}

/// SpawnParticleEffect: one of Bedrock's particles (by identifier) at a point.
pub fn spawn_particle(dimension: i32, at: [f32; 3], identifier: &str) -> Vec<u8> {
    proto::packet(SPAWN_PARTICLE_EFFECT, |w| {
        w.u8(dimension as u8).var_i64(-1);
        w.f32_le(at[0]).f32_le(at[1]).f32_le(at[2]);
        w.string(identifier);
        w.bool(false); // molang variables
    })
}

/// One side of a sign as Java has it: its four lines (plain text), dye colour and glow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignSide {
    pub lines: [String; 4],
    pub color: String,
    pub glowing: bool,
}

/// A sign's text (a hanging sign's too) and whether it is waxed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignText {
    pub hanging: bool,
    pub front: SignSide,
    pub back: SignSide,
    pub waxed: bool,
}

pub const OPEN_SIGN: u32 = 303;

/// The width of a character in Minecraft's font, as Geyser's `SignUtils` counts it.
pub fn char_width(c: char) -> u32 {
    match c {
        '!' | ',' | '.' | ':' | ';' | 'i' | '|' | '\u{a1}' => 2,
        '\'' | 'l' | '\u{ec}' | '\u{ed}' => 3,
        ' ' | 'I' | '[' | ']' | 't' | '\u{d7}' | '\u{ef}' => 4,
        '"' | '(' | ')' | '*' | '<' | '>' | 'f' | 'k' | '{' | '}' => 5,
        '@' | '~' | '\u{ae}' => 7,
        _ => 6,
    }
}

/// How wide a sign's line may be: hanging signs are narrower.
fn sign_width(hanging: bool) -> u32 {
    if hanging { 60 } else { 90 }
}

/// A sign dye's colour as Bedrock takes it (ARGB; Geyser's table, black as 0).
fn sign_color(dye: &str) -> i32 {
    let rgb = match dye {
        "white" => 16383998,
        "orange" => 16351261,
        "magenta" => 13061821,
        "light_blue" => 3847130,
        "yellow" => 16701501,
        "lime" => 8439583,
        "pink" => 15961002,
        "gray" => 4673362,
        "light_gray" => 10329495,
        "cyan" => 1481884,
        "purple" => 8991416,
        "blue" => 3949738,
        "brown" => 8606770,
        "green" => 6192150,
        "red" => 11546150,
        _ => 0,
    };
    (rgb as u32 | 0xff00_0000) as i32
}

/// A sign's block entity: each side's lines as one text, cut where Java's sign ends (Bedrock
/// would wrap what Java hides), with its colour and glow.
pub fn sign_entity(pos: [i32; 3], s: &SignText) -> Vec<u8> {
    use crate::nbt::Tag;
    let side = |side: &SignSide| {
        let lines: Vec<String> = side
            .lines
            .iter()
            .map(|line| {
                let mut width = 0;
                let mut formatting = false;
                let mut out = String::new();
                for c in line.chars() {
                    if c == '\u{a7}' {
                        formatting = true;
                    } else if formatting {
                        formatting = false;
                    } else {
                        width += char_width(c);
                    }
                    if width >= sign_width(s.hanging) {
                        break;
                    }
                    out.push(c);
                }
                out
            })
            .collect();
        let text = lines.join("\n").trim_end_matches('\n').to_owned();
        Tag::compound([
            ("Text", Tag::String(text)),
            ("SignTextColor", Tag::Int(sign_color(&side.color))),
            ("IgnoreLighting", Tag::Byte(i8::from(side.glowing))),
        ])
    };
    let tag = Tag::compound([
        ("id", Tag::String(if s.hanging { "HangingSign" } else { "Sign" }.into())),
        ("isMovable", Tag::Byte(1)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
        ("FrontText", side(&s.front)),
        ("BackText", side(&s.back)),
        ("IsWaxed", Tag::Byte(i8::from(s.waxed))),
    ]);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

/// OpenSign: the client opens its sign editor on a side.
pub fn open_sign(pos: [i32; 3], front: bool) -> Vec<u8> {
    proto::packet(OPEN_SIGN, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        w.bool(front);
    })
}

/// A BlockEntityData from the client (a sign it wrote on): position and tag.
pub fn read_block_entity(body: &[u8]) -> Res<([i32; 3], crate::nbt::Tag)> {
    let mut r = Reader::new(body);
    let pos = [r.var_i32()?, r.var_i32()?, r.var_i32()?];
    Ok((pos, crate::nbt::read_network(&mut r)?))
}

/// A sign's text as the client wrote it, as Java's four lines: a new line or a line too wide
/// for the sign starts the next (the last word moving with it), as Geyser splits it.
pub fn sign_lines(text: &str, hanging: bool) -> [String; 4] {
    let max = sign_width(hanging);
    let mut lines: [String; 4] = Default::default();
    let (mut line, mut width, mut current) = (0, 0, String::new());
    for c in text.chars() {
        width += char_width(c);
        if c == '\n' || width > max {
            let over = c != '\n';
            width = 0;
            let mut word = None;
            if over && line < 3 && let Some(i) = current.rfind(' ') {
                word = Some(current[i + 1..].to_owned());
                current.truncate(i);
            }
            lines[line] = std::mem::take(&mut current);
            line += 1;
            if line > 3 {
                return lines;
            }
            if over {
                if let Some(word) = word {
                    width += word.chars().map(char_width).sum::<u32>();
                    current.push_str(&word);
                }
                current.push(c);
                width += char_width(c);
            }
        } else {
            current.push(c);
        }
    }
    lines[line] = current;
    lines
}

/// The book Bedrock draws on a lectern whose book it has not been shown (Geyser's).
pub fn closed_book() -> crate::nbt::Tag {
    use crate::nbt::Tag;
    Tag::compound([("Name", Tag::String("minecraft:writable_book".into())), ("Count", Tag::Byte(1)), ("Damage", Tag::Short(0))])
}

/// A lectern's block entity: with a book (its item NBT), the page shown (Bedrock's: two of
/// Java's) and the book's pages, or none. Bedrock opens the book from this, and an empty one
/// sent while the book is open closes it.
pub fn lectern_entity(pos: [i32; 3], book: Option<crate::nbt::Tag>, page: i32, total: i32) -> Vec<u8> {
    use crate::nbt::Tag;
    let mut fields = vec![
        ("id", Tag::String("Lectern".into())),
        ("isMovable", Tag::Byte(1)),
        ("x", Tag::Int(pos[0])),
        ("y", Tag::Int(pos[1])),
        ("z", Tag::Int(pos[2])),
    ];
    if let Some(book) = book {
        fields.push(("book", book));
        fields.push(("hasBook", Tag::Byte(1)));
        fields.push(("page", Tag::Int(page)));
        fields.push(("totalPages", Tag::Int(total)));
    }
    let tag = Tag::compound(fields);
    proto::packet(BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

/// Block entities for the lecterns holding a book in a Java chunk's sections (laid out as for
/// [`piston_arms`]): Bedrock draws the book from them.
pub fn lecterns(dimension: i32, cx: i32, cz: i32, blocks: &[Box<[u32; 4096]>]) -> Vec<Vec<u8>> {
    let base = dimension_layout(dimension).0;
    let mut out = Vec::new();
    for (s, section) in blocks.iter().enumerate() {
        for (i, &state) in section.iter().enumerate() {
            if crate::palette::java_lectern(state) == Some(true) {
                let pos = [cx * 16 + (i >> 8) as i32, (base + s as i32) * 16 + (i & 15) as i32, cz * 16 + ((i >> 4) & 15) as i32];
                out.push(lectern_entity(pos, Some(closed_book()), 0, 0));
            }
        }
    }
    out
}

/// Block entities for the double chests in a Java chunk's sections (laid out as for
/// [`piston_arms`]).
pub fn chest_pairs(dimension: i32, cx: i32, cz: i32, blocks: &[Box<[u32; 4096]>]) -> Vec<Vec<u8>> {
    let base = dimension_layout(dimension).0;
    let mut out = Vec::new();
    for (s, section) in blocks.iter().enumerate() {
        for (i, &state) in section.iter().enumerate() {
            if let Some((facing, kind @ 1..)) = crate::palette::java_chest(state) {
                let pos = [cx * 16 + (i >> 8) as i32, (base + s as i32) * 16 + (i & 15) as i32, cz * 16 + ((i >> 4) & 15) as i32];
                out.push(chest_entity(pos, facing, kind));
            }
        }
    }
    out
}

/// The block next to `pos` on `face` (Bedrock's faces: down, up, north, south, west, east).
pub fn face_offset(pos: [i32; 3], face: u8) -> [i32; 3] {
    let [x, y, z] = pos;
    match face {
        0 => [x, y - 1, z],
        1 => [x, y + 1, z],
        2 => [x, y, z - 1],
        3 => [x, y, z + 1],
        4 => [x - 1, y, z],
        5 => [x + 1, y, z],
        _ => pos,
    }
}

/// A PlayerAction's action (Cloudburst's PlayerActionType: 6 stop sleeping, 7 respawn, ...).
pub fn read_player_action(body: &[u8]) -> Option<i32> {
    let mut r = Reader::new(body);
    r.var_u64().ok()?;
    r.var_i32().ok()
}

/// Bedrock level events used here.
pub mod level_event {
    pub const PARTICLE_DESTROY_BLOCK: i32 = 2001;
    pub const BLOCK_START_BREAK: i32 = 3600;
    pub const BLOCK_STOP_BREAK: i32 = 3601;
    pub const BLOCK_UPDATE_BREAK: i32 = 3602;
}

pub fn level_event(kind: i32, at: [f32; 3], data: i32) -> Vec<u8> {
    proto::packet(LEVEL_EVENT, |w| {
        w.var_i32(kind).f32_le(at[0]).f32_le(at[1]).f32_le(at[2]).var_i32(data);
    })
}

/// A sound by Bedrock's sound-event name (since 1.21.120 the name is on the wire), with extra
/// data (the block for "break" and "place").
pub fn level_sound(name: &str, at: [f32; 3], extra: i32) -> Vec<u8> {
    proto::packet(LEVEL_SOUND_EVENT, |w| {
        w.string(name).f32_le(at[0]).f32_le(at[1]).f32_le(at[2]).var_i32(extra);
        w.string(""); // entity identifier
        w.bool(false).bool(false); // baby, relative volume disabled
        w.i64_le(-1); // entity unique id
        w.bool(false); // fire-at position
    })
}
pub const ENTITY_EVENT: u32 = 27;

/// New flags for an entity (the player's own one too).
/// Both flag words: FLAGS (0) and FLAGS_2 (91, flags 64 and up), dated `tick` (the client's
/// own tick for its own player: with 0 it takes them as long out of date).
pub fn set_entity_flags_2(runtime_id: u64, flags: i64, flags_2: i64, tick: u64) -> Vec<u8> {
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        w.var_u32(2);
        w.var_u32(0).var_u32(7).u8(7).var_i64(flags); // FLAGS, long
        w.var_u32(91).var_u32(7).u8(7).var_i64(flags_2); // FLAGS_2, long
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(tick);
    })
}

/// The own player's flags with its box (WIDTH 53, HEIGHT 54: floats): crawling under a
/// ceiling needs the low box, or the client stands up into the block above.
pub fn set_own_flags(runtime_id: u64, flags: i64, flags_2: i64, height: f32, tick: u64) -> Vec<u8> {
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        w.var_u32(4);
        w.var_u32(0).var_u32(7).u8(7).var_i64(flags); // FLAGS, long
        w.var_u32(91).var_u32(7).u8(7).var_i64(flags_2); // FLAGS_2, long
        w.var_u32(53).var_u32(3).u8(3).f32_le(0.6); // WIDTH, float
        w.var_u32(54).var_u32(3).u8(3).f32_le(height); // HEIGHT, float
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(tick);
    })
}

pub fn set_entity_flags(runtime_id: u64, flags: i64) -> Vec<u8> {
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        write_entity_data(w, flags, None);
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(0); // tick
    })
}

pub const SET_ENTITY_MOTION: u32 = 40;

/// Pushes the entity (the player itself: knockback) by `motion` blocks per tick.
pub fn set_entity_motion(runtime_id: u64, motion: [f32; 3], tick: u64) -> Vec<u8> {
    proto::packet(SET_ENTITY_MOTION, |w| {
        w.var_u64(runtime_id);
        for c in motion {
            w.f32_le(c);
        }
        w.var_u64(tick);
    })
}

/// A rider's flags and seat: where it sits on its vehicle and, in a boat, its body turned
/// with the boat (Geyser's updateMountOffset and updateRiderRotationLock).
pub fn rider_data(runtime_id: u64, flags: i64, seat: Option<[f32; 3]>, boat: bool) -> Vec<u8> {
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        w.var_u32(6);
        w.var_u32(0).var_u32(7).u8(7).var_i64(flags); // FLAGS, long
        let at = seat.unwrap_or([0.0; 3]);
        w.var_u32(56).var_u32(8).u8(8); // SEAT_OFFSET, vector
        for c in at {
            w.f32_le(c);
        }
        let locked = seat.is_some() && boat;
        w.var_u32(57).var_u32(0).u8(0).u8(locked as u8); // SEAT_LOCK_RIDER_ROTATION
        w.var_u32(58).var_u32(3).u8(3).f32_le(if locked { 90.0 } else { 0.0 }); // ..._DEGREES
        w.var_u32(59).var_u32(0).u8(0).u8(locked as u8); // SEAT_HAS_ROTATION
        w.var_u32(60).var_u32(3).u8(3).f32_le(if locked { -90.0 } else { 0.0 }); // SEAT_ROTATION_OFFSET_DEGREES
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(0); // tick
    })
}

/// Where a player sits in a boat (Geyser: mounted offset -0.1, player -0.35, Java's eye height
/// 1.62, half the boat's 0.5625 height down; two riders side by side).
pub fn boat_seat(chest: bool, driver: bool, riders: usize) -> [f32; 3] {
    let x = if chest {
        0.15
    } else if riders > 1 {
        if driver { 0.2 } else { -0.6 }
    } else {
        0.0
    };
    [x, -0.1 - 0.35 + 1.62001 - 0.5625 * 0.5, 0.0]
}

/// The button a touch screen shows for the entity the player looks at ("" none), as Geyser's
/// interactive tags: the player's INTERACT_TEXT.
pub fn interact_text(runtime_id: u64, text: &str) -> Vec<u8> {
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        w.var_u32(1);
        w.var_u32(99).var_u32(4).u8(4).string(text); // INTERACT_TEXT, string
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(0); // tick
    })
}

pub const SET_ENTITY_LINK: u32 = 41;

/// `rider` gets on `vehicle` (kind 1 the driver, 2 a passenger) or off it (kind 0).
pub fn set_entity_link(vehicle: i64, rider: i64, kind: u8) -> Vec<u8> {
    proto::packet(SET_ENTITY_LINK, |w| {
        w.var_i64(vehicle).var_i64(rider).u8(kind);
        w.bool(false).bool(false); // immediate, rider initiated
        w.f32_le(0.0); // vehicle angular velocity
    })
}

/// A boat floats on water by itself on Bedrock (its client moves boats), as Geyser sets up.
pub fn boat_data(runtime_id: u64) -> Vec<u8> {
    const BUOYANCY: &str = "{\"apply_gravity\":true,\"base_buoyancy\":1.0,\"big_wave_probability\":0.02999999932944775,\"big_wave_speed\":10.0,\"drag_down_on_buoyancy_removed\":0.0,\"liquid_blocks\":[\"minecraft:water\",\"minecraft:flowing_water\"],\"simulate_waves\":false}";
    proto::packet(SET_ENTITY_DATA, |w| {
        w.var_u64(runtime_id);
        w.var_u32(2);
        w.var_u32(118).var_u32(0).u8(0).u8(1); // IS_BUOYANT, byte
        w.var_u32(119).var_u32(4).u8(4).string(BUOYANCY); // BUOYANCY_DATA, string
        w.var_u32(0).var_u32(0); // properties
        w.var_u64(0); // tick
    })
}

/// An entity event (2: hurt, 3: death).
pub fn entity_event(runtime_id: u64, event: u8) -> Vec<u8> {
    proto::packet(ENTITY_EVENT, |w| {
        w.var_u64(runtime_id).u8(event).var_i32(0);
        w.bool(false); // fire-at position
    })
}

/// Moves another entity to `eyes` (a player's position is its eyes in Bedrock).
pub fn move_entity(runtime_id: u64, eyes: [f32; 3], pitch: f32, yaw: f32, head_yaw: f32, on_ground: bool) -> Vec<u8> {
    let byte = |a: f32| ((a / (360.0 / 256.0)) as i32) as u8;
    proto::packet(MOVE_ENTITY_ABSOLUTE, |w| {
        w.var_u64(runtime_id);
        w.u8(u8::from(on_ground));
        for c in eyes {
            w.f32_le(c);
        }
        w.u8(byte(pitch)).u8(byte(yaw)).u8(byte(head_yaw));
    })
}

pub fn remove_entity(unique_id: i64) -> Vec<u8> {
    proto::packet(REMOVE_ENTITY, |w| {
        w.var_i64(unique_id);
    })
}
pub const PACKET_VIOLATION_WARNING: u32 = 156;

/// An InventoryTransaction of the item-use kind: what was done to which block face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemUse {
    /// 0 click a block (place, use), 1 click the air, 2 break a block.
    pub action: i32,
    pub pos: [i32; 3],
    pub face: u8,
    pub hotbar_slot: i32,
    /// Where on the face (0..1 within the block).
    pub click: [f32; 3],
}

/// The item-use part of an InventoryTransaction, up to the hotbar slot (what follows starts with
/// an item descriptor). `None` for other transactions and for ones with legacy slots or
/// inventory actions, which the bridge does not handle yet.
pub fn read_item_use(v: Version, body: &[u8]) -> Option<ItemUse> {
    let (kind, mut r) = transaction(v, body)?;
    if kind != 2 {
        return None;
    }
    let action = r.var_i32().ok()?;
    let _trigger = r.u8().ok()?;
    let pos = [r.var_i32().ok()?, r.var_i32().ok()?, r.var_i32().ok()?]; // y signed since 944
    let face = r.u8().ok()?;
    let hotbar_slot = r.var_i32().ok()?;
    // Where on the face: after the hand (26.50+), the held item and the player's position.
    let mut click = || {
        if v.at_least(2193) {
            r.u8().ok()?;
        }
        skip_item(&mut r).ok()?;
        for _ in 0..3 {
            r.f32_le().ok()?;
        }
        let c = [r.f32_le().ok()?, r.f32_le().ok()?, r.f32_le().ok()?];
        Some(c.map(|c| if c <= -0.5 { -0.25 } else if c >= 2.0 { 1.25 } else { c }))
    };
    let click = click().unwrap_or([0.5; 3]);
    Some(ItemUse { action, pos, face, hotbar_slot, click })
}

/// A click on an entity in an InventoryTransaction: its runtime id, the action (0 interact,
/// 1 attack) and the hotbar slot.
pub fn read_entity_use(v: Version, body: &[u8]) -> Option<(u64, i32, i32)> {
    let (kind, mut r) = transaction(v, body)?;
    if kind != 3 {
        return None;
    }
    Some((r.var_u64().ok()?, r.var_i32().ok()?, r.var_i32().ok()?))
}

/// An InventoryTransaction's type and a reader at its data, for transactions without legacy
/// slots or inventory actions.
fn transaction(v: Version, body: &[u8]) -> Option<(u32, Reader<'_>)> {
    let mut r = Reader::new(body);
    let legacy = r.var_i32().ok()?;
    // Legacy slots: present, and only read for an even request id below -1 (Cloudburst).
    if r.bool().ok()? && legacy < -1 && legacy & 1 == 0 {
        for _ in 0..r.var_u32().ok()?.min(64) {
            r.u8().ok()?;
            r.var_bytes().ok()?;
        }
    }
    let older = !v.at_least(2193);
    if older && !r.bool().ok()? {
        return None;
    }
    let kind = r.var_u32().ok()?;
    if older && !r.bool().ok()? {
        return None;
    }
    skip_inventory_actions(&mut r, older).ok()?;
    Some((kind, r))
}

/// The inventory actions a client predicted (armour put on, a block placed from the hand): Java
/// works those out itself, so they are skipped. 26.40 doubles each optional's flag.
fn skip_inventory_actions(r: &mut Reader, older: bool) -> Res<()> {
    read_inventory_actions(r, older).map(drop)
}

/// One predicted slot change: its source (0 container, 2 world interaction), the container or
/// flag (world: 0 drop), the slot, and how many items the slot holds after.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InventoryAction {
    pub source: u32,
    pub container: Option<u8>,
    pub flag: Option<u32>,
    pub slot: u32,
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub to_count: u16,
}

fn read_inventory_actions(r: &mut Reader, older: bool) -> Res<Vec<InventoryAction>> {
    let present = |r: &mut Reader| -> Res<bool> { Ok(if older { r.bool()? && r.bool()? } else { r.bool()? }) };
    let mut out = Vec::new();
    for _ in 0..r.var_u32()?.min(64) {
        let source = r.var_u32()?;
        let container = if present(r)? { Some(r.u8()?) } else { None };
        let flag = if present(r)? { Some(r.var_u32()?) } else { None };
        let slot = r.var_u32()?;
        let from = read_item(r)?;
        let to = read_item(r)?;
        out.push(InventoryAction { source, container, flag, slot, from, to, to_count: to.1 });
    }
    Ok(out)
}

/// A NORMAL InventoryTransaction that throws items from the hotbar: (hotbar slot, everything).
/// As Geyser reads it: a world-interaction drop with the count thrown, then the slot it left.
/// Any InventoryTransaction: its kind and the slot changes it carries (for the log, and the
/// NORMAL moves of a client whose inventory is not server-authoritative).
pub fn read_transaction(v: Version, body: &[u8]) -> Option<(u32, Vec<InventoryAction>)> {
    let mut r = Reader::new(body);
    let legacy = r.var_i32().ok()?;
    if r.bool().ok()? && legacy < -1 && legacy & 1 == 0 {
        for _ in 0..r.var_u32().ok()?.min(64) {
            r.u8().ok()?;
            r.var_bytes().ok()?;
        }
    }
    let older = !v.at_least(2193);
    if older && !r.bool().ok()? {
        return None;
    }
    let kind = r.var_u32().ok()?;
    if older && !r.bool().ok()? {
        return None;
    }
    Some((kind, read_inventory_actions(&mut r, older).ok()?))
}

pub fn read_drop(v: Version, body: &[u8]) -> Option<(u32, bool)> {
    let mut r = Reader::new(body);
    let legacy = r.var_i32().ok()?;
    if r.bool().ok()? && legacy < -1 && legacy & 1 == 0 {
        for _ in 0..r.var_u32().ok()?.min(64) {
            r.u8().ok()?;
            r.var_bytes().ok()?;
        }
    }
    let older = !v.at_least(2193);
    if older && !r.bool().ok()? {
        return None;
    }
    if r.var_u32().ok()? != 0 {
        return None; // not NORMAL
    }
    if older && !r.bool().ok()? {
        return None;
    }
    let actions = read_inventory_actions(&mut r, older).ok()?;
    let world = actions.iter().find(|a| a.source == 2 && a.flag == Some(0))?;
    let from = actions.iter().find(|a| a.source == 0)?;
    Some((from.slot, world.to_count > 1))
}

#[test]
fn drops_read() {
    let v = proto::VERSIONS[2];
    let item = |w: &mut Writer, id: u16, count: u16| {
        w.u16_le(id).u16_le(count).var_u32(0).u8(0).var_u32(0).var_bytes(&[]);
    };
    let mut w = Writer::new();
    w.var_i32(0).u8(0).var_u32(0).var_u32(2);
    w.var_u32(2).u8(0).u8(1).var_u32(0).var_u32(0); // world interaction, flag drop
    item(&mut w, 0, 0);
    item(&mut w, 355, 1);
    w.var_u32(0).u8(1).u8(0).u8(0).var_u32(3); // container 0 (inventory), slot 3
    item(&mut w, 355, 1);
    item(&mut w, 0, 0);
    assert_eq!(read_drop(v, &w.buf), Some((3, false)));
}

/// What a PacketViolationWarning says: the packet id it is about and the client's words.
pub fn read_violation(body: &[u8]) -> Option<(i32, String)> {
    let mut r = Reader::new(body);
    let _kind = r.var_i32().ok()?;
    let _severity = r.var_i32().ok()?;
    let packet = r.var_i32().ok()?;
    Some((packet, r.string().ok()?))
}

pub fn chunk_radius_updated(radius: i32) -> Vec<u8> {
    proto::packet(id::CHUNK_RADIUS_UPDATED, |w| {
        w.var_i32(radius);
    })
}

/// Tells the client which chunks to keep around `block` (x, y, z), within `radius` blocks.
pub fn chunk_publisher(block: [i32; 3], radius: u32) -> Vec<u8> {
    proto::packet(id::NETWORK_CHUNK_PUBLISHER_UPDATE, |w| {
        w.var_i32(block[0]).var_i32(block[1]).var_i32(block[2]);
        w.var_u32(radius);
        w.u32_le(0); // saved chunks
    })
}

/// The radius the client asks for (in chunks).
pub fn read_request_chunk_radius(body: &[u8]) -> Res<i32> {
    Reader::new(body).var_i32()
}

/// A flat test world's sections: bedrock, two dirt, grass on top, at Y -64..-61.
pub fn flat_sections(r: &Registry) -> Vec<Section> {
    let air = r.block("minecraft:air", &[]).unwrap_or(0);
    let bedrock = r.block("minecraft:bedrock", &[]).unwrap_or(air);
    let dirt = r.block("minecraft:dirt", &[]).unwrap_or(air);
    let grass = r.block("minecraft:grass_block", &[]).unwrap_or(air);
    let mut s = Section::filled(air);
    for x in 0..16 {
        for z in 0..16 {
            s.set(x, 0, z, bedrock);
            s.set(x, 1, z, dirt);
            s.set(x, 2, z, dirt);
            s.set(x, 3, z, grass);
        }
    }
    vec![s]
}

#[cfg(test)]
mod tests {
    #[test]
    fn java_sounds_load() {
        let v = proto::version(2225).unwrap();
        // 7 is ambient.cave in 26.3, which Bedrock plays by name.
        let packet = java_sound(v, 7, [0.0; 3], 1.0, 1.0).expect("a Bedrock sound");
        assert!(packet.windows(12).any(|w| w == b"ambient.cave"));
        assert!(java_sound(v, 1_000_000, [0.0; 3], 1.0, 1.0).is_none());
    }

    use super::*;
    use crate::palette;

    /// A Bedrock player's own skin, from client data to a PlayerSkin another client reads in
    /// the protocol's order (Cloudburst's readSkin): persona pieces, tints and an animation.
    #[test]
    fn bedrock_skins_go_out_as_they_came() {
        use base64::Engine;
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let data = serde_json::json!({
            "SkinId": "x", "SkinImageWidth": 128, "SkinImageHeight": 128, "SkinData": b64(&vec![7u8; 128 * 128 * 4]),
            "SkinResourcePatch": b64(br#"{"geometry":{"default":"geometry.persona_1"}}"#),
            "SkinGeometryData": b64(b"{}"), "SkinGeometryDataEngineVersion": b64(b"1.26.62"),
            "ArmSize": "slim", "SkinColor": "#ffb37b62", "PersonaSkin": true, "PremiumSkin": false,
            "CapeImageWidth": 0, "CapeImageHeight": 0, "CapeData": "", "CapeId": "",
            "AnimatedImageData": [{"Frames": 2.0, "Image": b64(&vec![1u8; 32 * 64 * 4]), "ImageWidth": 32, "ImageHeight": 64, "Type": 1, "AnimationExpression": 1}],
            "PersonaPieces": [{"IsDefault": true, "PackId": "8ac8a0cd-0eef-4f6b-a7cb-5f4d8e8e4f2a", "PieceId": "eyes1", "PieceType": "persona_eyes", "ProductId": ""}],
            "PieceTintColors": [{"Colors": ["#ff000000", "#ff111111", "#ff222222", "#ff333333"], "PieceType": "persona_eyes"}]
        });
        let b = crate::skins::from_client_data(&data).expect("a skin");
        assert!(b.slim && b.persona && b.color == 0xffb3_7b62);
        assert_eq!(b.pieces, vec![("eyes1".to_owned(), 13, 0x8ac8a0cd_0eef_4f6b_a7cb_5f4d8e8e4f2a, true, String::new())]);
        assert_eq!(b.tints[0].1[3], 0xff33_3333);
        let skin = crate::skins::Skin { image: Default::default(), slim: true, bedrock: Some(std::sync::Arc::new(b)) };
        for v in proto::VERSIONS {
            let packet = player_skin(*v, 5, &skin);
            let mut r = Reader::new(&packet);
            assert_eq!(r.var_u32().unwrap(), PLAYER_SKIN);
            r.i64_be().unwrap(); // 8 bytes of UUID
            r.i64_be().unwrap(); // 8 bytes of UUID
            assert_eq!(r.string().unwrap(), skin_id(5, true));
            if !v.at_least(2225) {
                r.string().unwrap();
            }
            assert!(r.string().unwrap().contains("persona_1"));
            assert_eq!((r.u32_le().unwrap(), r.u32_le().unwrap(), r.var_bytes().unwrap().len()), (128, 128, 128 * 128 * 4));
            assert_eq!(r.var_u32().unwrap(), 1);
            assert_eq!((r.u32_le().unwrap(), r.u32_le().unwrap(), r.var_bytes().unwrap().len()), (32, 64, 32 * 64 * 4));
            assert_eq!((r.var_u32().unwrap(), r.f32_le().unwrap(), r.var_u32().unwrap()), (1, 2.0, 1));
            assert_eq!((r.u32_le().unwrap(), r.u32_le().unwrap(), r.var_bytes().unwrap().len()), (0, 0, 0));
            assert_eq!(r.string().unwrap(), "{}");
            assert_eq!(r.string().unwrap(), "1.26.62");
            r.string().unwrap(); // animation data
            r.string().unwrap(); // cape id
            r.string().unwrap(); // full skin id
            assert_eq!(r.u8().unwrap(), 0, "slim");
            assert_eq!(r.u32_le().unwrap(), 0xffb3_7b62);
            assert_eq!(r.var_u32().unwrap(), 1);
            assert_eq!(r.string().unwrap(), "eyes1");
            assert_eq!(r.u32_le().unwrap(), 13);
            r.i64_be().unwrap(); // 8 bytes of UUID
            r.i64_be().unwrap(); // 8 bytes of UUID
            assert!(r.bool().unwrap());
            r.string().unwrap();
            assert_eq!(r.var_u32().unwrap(), 1);
            assert_eq!(r.string().unwrap(), "persona_eyes");
            for _ in 0..4 {
                r.u32_le().unwrap();
            }
            assert_eq!([r.bool().unwrap(), r.bool().unwrap(), r.bool().unwrap(), r.bool().unwrap(), r.bool().unwrap()], [false, true, false, false, true]);
            assert_eq!(r.string().unwrap(), "true");
            r.string().unwrap(); // profile hash
            assert_eq!(r.string().unwrap(), ""); // new skin name
            assert_eq!(r.string().unwrap(), ""); // old skin name
            assert_eq!(r.remaining(), 0, "bytes left over");
        }
        // A skin whose image does not add up is not taken.
        let mut bad = data.clone();
        bad["SkinImageWidth"] = 64.into();
        assert!(crate::skins::from_client_data(&bad).is_none());
    }

    #[test]
    fn world_packets_build_for_every_version() {
        for v in proto::VERSIONS {
            let r = palette::for_version(*v);
            let spawn = Spawn { entity_id: 1, position: [0.5, -59.0, 0.5], yaw: 0.0, pitch: 0.0, mode: GameMode::Creative, world_name: "t".into(), dimension: 0 };
            assert!(start_game(*v, &spawn).len() > 100);
            assert!(item_registry(r).len() > 10_000);
            let chunk = level_chunk(*v, 0, 0, &flat_sections(r), &[1]);
            assert!(chunk.len() > 100);
        }
    }

    /// A 26.50 PlayerAuthInput with a creative break, written as the client does.
    #[test]
    fn auth_input_block_actions() {
        for (v, newer) in [(2168, false), (2193, true)] {
            let mut w = Writer::new();
            w.f32_le(10.0).f32_le(90.0); // pitch, yaw
            w.f32_le(1.0).f32_le(66.62).f32_le(3.0);
            w.f32_le(0.0).f32_le(0.0).f32_le(90.0);
            if !newer {
                w.bool(true);
            }
            w.var_u32(2).var_i32(input::SNEAKING as i32).var_i32(input::PERFORM_BLOCK_ACTIONS as i32);
            w.var_u32(1).var_u32(0).var_i32(0).f32_le(0.0).f32_le(0.0).var_u64(77);
            w.f32_le(0.0).f32_le(0.0).f32_le(0.0);
            let absent = |w: &mut Writer| {
                w.bool(false);
            };
            absent(&mut w); // item use
            absent(&mut w); // stack request
            w.bool(true);
            if !newer {
                w.bool(true);
            }
            w.var_u32(1).var_i32(action::START_BREAK).var_i32(5).var_i32(64).var_i32(-7).var_i32(1);
            absent(&mut w);
            absent(&mut w);
            w.f32_le(0.0).f32_le(0.0);
            let version = crate::proto::version(v).unwrap();
            let a = read_auth_input_full(version, &w.buf).unwrap();
            assert_eq!(a.eyes, [1.0, 66.62, 3.0]);
            assert!(a.has(input::SNEAKING) && a.has(input::PERFORM_BLOCK_ACTIONS) && !a.has(input::SPRINTING));
            assert_eq!(a.block_actions, vec![(action::START_BREAK, [5, 64, -7], 1)]);
        }
    }

    /// A break with a tool: the client puts its MINE_BLOCK request (the tool's predicted wear) in
    /// the same PlayerAuthInput as BLOCK_PREDICT_DESTROY. The break must still be read.
    #[test]
    fn a_tool_break_keeps_its_block_action_behind_mine_block() {
        for (v, newer) in [(2168, false), (2193, true), (2225, true)] {
            let present = |w: &mut Writer, on: bool| {
                w.bool(on);
                if on && !newer {
                    w.bool(true);
                }
            };
            let mut w = Writer::new();
            w.f32_le(10.0).f32_le(90.0);
            w.f32_le(1.0).f32_le(66.62).f32_le(3.0);
            w.f32_le(0.0).f32_le(0.0).f32_le(90.0);
            if !newer {
                w.bool(true);
            }
            w.var_u32(1).var_i32(input::PERFORM_BLOCK_ACTIONS as i32);
            w.var_u32(1).var_u32(0).var_i32(0).f32_le(0.0).f32_le(0.0).var_u64(77);
            w.f32_le(0.0).f32_le(0.0).f32_le(0.0);
            present(&mut w, false); // item use
            present(&mut w, true); // stack request: MINE_BLOCK
            w.var_i32(-3).var_u32(1).var_u32(9).u8(9).var_i32(2).var_i32(58).u32_le(1234);
            w.var_u32(0).u32_le(0);
            present(&mut w, true);
            w.var_u32(1).var_i32(action::BLOCK_PREDICT_DESTROY).var_i32(5).var_i32(64).var_i32(-7).var_i32(1);
            present(&mut w, false);
            present(&mut w, false);
            w.f32_le(0.0).f32_le(0.0);
            let version = crate::proto::version(v).unwrap();
            let a = read_auth_input_full(version, &w.buf).unwrap();
            assert_eq!(a.block_actions, vec![(action::BLOCK_PREDICT_DESTROY, [5, 64, -7], 1)], "protocol {v}");
            let req = a.stack_request.unwrap();
            assert_eq!(req.actions, vec![crate::items::ReqAction::MineBlock { hotbar: 2, durability: 58 }]);
        }
    }

    /// LocatorBar as Cloudburst's LocatorBarSerializer_v975 reads it (26.x).
    #[test]
    fn locator_bar_is_laid_out_as_the_client_reads_it() {
        let wp = LocatorWaypoint { flags: 63, position: [10.0, 64.0, -5.0], dimension: 0, texture: "textures/ui/locator_bar_dot_0", size: [1.0, 1.0], color: 0xff12_3456, entity: Some(7) };
        let p = locator_bar(0x0102, &wp, locator_action::ADD);
        let mut r = Reader::new(&p);
        assert_eq!(r.var_u32().unwrap(), LOCATOR_BAR);
        assert_eq!(r.var_u32().unwrap(), 1);
        for _ in 0..16 {
            r.u8().unwrap();
        }
        assert_eq!(r.u32_le().unwrap(), 63);
        assert!(r.bool().unwrap() && r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!([r.f32_le().unwrap(), r.f32_le().unwrap(), r.f32_le().unwrap()], [10.0, 64.0, -5.0]);
        assert_eq!(r.var_i32().unwrap(), 0);
        assert!(r.bool().unwrap());
        assert_eq!(r.string().unwrap(), "textures/ui/locator_bar_dot_0");
        assert!(r.bool().unwrap());
        assert_eq!([r.f32_le().unwrap(), r.f32_le().unwrap()], [1.0, 1.0]);
        assert!(r.bool().unwrap());
        assert_eq!(r.u32_le().unwrap(), 0xff12_3456);
        assert!(r.bool().unwrap() && r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(r.var_i64().unwrap(), 7);
        assert_eq!(r.u8().unwrap(), locator_action::ADD);
        assert!(r.u8().is_err(), "nothing after the action");
    }

    #[test]
    fn move_player_has_the_teleport_details_and_the_tick() {
        let p = move_player(5, [1.0, 2.0, 3.0], 0.0, 90.0);
        // id, runtime id, 6 floats, mode, on ground, riding, present, 2 ints, tick.
        assert_eq!(p.len(), 1 + 1 + 24 + 1 + 1 + 1 + 1 + 8 + 1);
    }

    #[test]
    fn item_use_reads_the_block_and_face() {
        let mut w = Writer::new();
        w.var_i32(0).u8(0).var_u32(2).var_u32(0); // request, no legacy slots, item use, no actions
        w.var_i32(2).u8(1); // break, trigger
        w.var_i32(-5).var_i32(-70).var_i32(9).u8(1).var_i32(3);
        let got = read_item_use(proto::VERSIONS[2], &w.buf).unwrap();
        assert_eq!(got, ItemUse { action: 2, pos: [-5, -70, 9], face: 1, hotbar_slot: 3, click: [0.5; 3] });
        let mut w = Writer::new();
        w.var_i32(0).u8(0).var_u32(3).var_u32(0); // an entity use
        w.var_u64(42).var_i32(1).var_i32(4);
        assert_eq!(read_entity_use(proto::VERSIONS[2], &w.buf), Some((42, 1, 4)));
        assert_eq!(read_item_use(proto::VERSIONS[2], &w.buf), None);
        // Putting armour on: a click on nothing that carries the predicted slot changes.
        let mut w = Writer::new();
        w.var_i32(-3).u8(1).var_u32(2).var_u32(1); // odd legacy id: no slots; item use; 1 action
        w.var_u32(0).u8(1).u8(119).u8(0).var_u32(4); // container source (armour 119), slot 4
        let item = |w: &mut Writer, id: u16| {
            w.u16_le(id).u16_le(1).var_u32(0).u8(0).var_u32(0).var_bytes(&[]);
        };
        item(&mut w, 0);
        item(&mut w, 312);
        w.var_i32(1).u8(0); // click on nothing, trigger
        w.var_i32(0).var_i32(0).var_i32(0).u8(255).var_i32(2);
        let got = read_item_use(proto::VERSIONS[2], &w.buf).unwrap();
        assert_eq!((got.action, got.hotbar_slot), (1, 2));
    }

    #[test]
    fn storage_packs_indices_into_words() {
        let mut w = Writer::new();
        let mut v = vec![7u32; 4096];
        v[1] = 9;
        write_storage(&mut w, &v);
        // 1 bit per block: header 3, 128 words, palette of two.
        assert_eq!(w.buf[0], 3);
        assert_eq!(u32::from_le_bytes(w.buf[1..5].try_into().unwrap()), 0b10);
        assert_eq!(w.buf.len(), 1 + 128 * 4 + 1 + 1 + 1);
    }
}
