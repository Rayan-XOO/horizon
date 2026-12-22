//! Bedrock's block and item registries per game version, from GeyserMC's data (MIT, see
//! `data/` and THIRD_PARTY_NOTICES.md). Blocks go by their network id, the hash of the state,
//! which StartGame tells the client to expect: then the palette's order does not matter (it is
//! not the client's).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::nbt::{self, Tag};
use crate::proto::Version;

/// One version's registries.
pub struct Registry {
    /// Name, states and network id (the state's hash, which StartGame says ids are).
    blocks: Vec<(String, Tag, u32)>,
    by_name: HashMap<String, Vec<u32>>,
    /// Java block state id (26.3) → this version's network id.
    java: Vec<u32>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub id: i16,
    pub version: i32,
    pub component_based: bool,
    /// The item's vanilla components, sent with it in the item registry.
    pub components: Option<Tag>,
}

/// Which data set a protocol uses. 1.26.70 has no Geyser palette yet and borrows 1.26.60's.
pub(crate) fn data_set(v: Version) -> usize {
    match v.protocol {
        p if p >= 2225 => 2,
        p if p >= 2193 => 1,
        _ => 0,
    }
}

static PALETTES: [&[u8]; 3] = [
    include_bytes!("../data/block_palette.26_40.nbt"),
    include_bytes!("../data/block_palette.26_50.nbt"),
    include_bytes!("../data/block_palette.26_60.nbt"),
];
static ITEMS: [&[u8]; 3] = [
    include_bytes!("../data/runtime_item_states.26_40.json.gz"),
    include_bytes!("../data/runtime_item_states.26_50.json.gz"),
    include_bytes!("../data/runtime_item_states.26_60.json.gz"),
];
static COMPONENTS: [&[u8]; 3] = [
    include_bytes!("../data/item_components.26_40.nbt"),
    include_bytes!("../data/item_components.26_50.nbt"),
    include_bytes!("../data/item_components.26_60.nbt"),
];
/// Java 26.3 block states, in state-id order: `[bedrock name, states, fallback?]`, from
/// GeyserMC/mappings (MIT), written for Bedrock 1.26.60. Older versions lack some states (stair
/// corners, connections: dropped) and some blocks (the fallback `[name, clear states]`, Geyser's).
static JAVA_BLOCKS: &[u8] = include_bytes!("../data/java_blocks.json.gz");

/// One bit per Java 26.3 block state: waterlogged (or always in water: kelp, seagrass, bubble
/// columns). Bedrock keeps that water in a second block layer.
static JAVA_WATERLOGGED: &[u8] = include_bytes!("../data/java_waterlogged.bin");

pub fn java_waterlogged(java_state: u32) -> bool {
    JAVA_WATERLOGGED.get(java_state as usize / 8).is_some_and(|b| b & (1 << (java_state % 8)) != 0)
}

/// What the bridge adds around a Java block state: a piston's arm (Bedrock draws it from a
/// block entity), or the sound a player's own click on it makes (Java leaves that sound to the
/// clicker's client; Geyser plays it when the block changes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Piston { extended: bool, sticky: bool },
    /// A LevelSoundEvent: door.open, trapdoor.close, button.click_on, ...
    Click(&'static str),
    /// A lever, now on or off (LevelEvent SOUND_CLICK).
    Lever(bool),
}

struct Specials {
    /// The lowest and highest piston state: the rest of a chunk passes without a lookup.
    pistons: (u32, u32),
    by_state: HashMap<u32, Special>,
}

fn specials() -> &'static Specials {
    static TABLE: OnceLock<Specials> = OnceLock::new();
    TABLE.get_or_init(|| {
        let rows: Vec<serde_json::Value> =
            nbt::gunzip(JAVA_BLOCKS).ok().and_then(|j| serde_json::from_slice(&j).ok()).unwrap_or_default();
        let name = |i: usize| rows.get(i).and_then(|r| r.get(0)).and_then(|n| n.as_str()).unwrap_or("");
        let bit = |i: usize, key: &str| {
            rows[i].get(1).and_then(|s| s.get(key)).is_some_and(|v| v.as_i64() == Some(1) || v.as_bool() == Some(true))
        };
        let mut by_state = HashMap::new();
        let mut pistons = (u32::MAX, 0);
        let mut i = 0;
        while i < rows.len() {
            let n = name(i);
            if n == "minecraft:piston" || n == "minecraft:sticky_piston" {
                // Java's twelve piston states: extended (true first), each in six facings.
                let run = (i..rows.len()).take_while(|&j| name(j) == n).count();
                if run == 12 {
                    for j in 0..12 {
                        let state = (i + j) as u32;
                        by_state.insert(state, Special::Piston { extended: j < 6, sticky: n == "minecraft:sticky_piston" });
                        pistons = (pistons.0.min(state), pistons.1.max(state));
                    }
                }
                i += run.max(1);
                continue;
            }
            let open = bit(i, "open_bit");
            let special = if n.contains("iron") {
                None // moved by redstone only: Java plays those to everyone
            } else if n.ends_with("trapdoor") {
                Some(Special::Click(if open { "trapdoor.open" } else { "trapdoor.close" }))
            } else if n.ends_with("_door") {
                Some(Special::Click(if open { "door.open" } else { "door.close" }))
            } else if n.ends_with("fence_gate") {
                Some(Special::Click(if open { "fence_gate.open" } else { "fence_gate.close" }))
            } else if n.ends_with("_button") {
                Some(Special::Click(if bit(i, "button_pressed_bit") { "button.click_on" } else { "button.click_off" }))
            } else if n == "minecraft:lever" {
                Some(Special::Lever(open))
            } else {
                None
            };
            if let Some(s) = special {
                by_state.insert(i as u32, s);
            }
            i += 1;
        }
        Specials { pistons, by_state }
    })
}

/// The bridge's extras for a Java block state (see [`Special`]).
pub fn java_special(java_state: u32) -> Option<Special> {
    specials().by_state.get(&java_state).copied()
}

/// Chests by Java state (chest, trapped and copper chests): 0 for any other block, else
/// 1 + facing * 3 + type, facing as Java orders it (north, south, west, east) and type single,
/// left, right. Java numbers a chest's 24 states facing first, then type, then waterlogged.
fn chests() -> &'static [u8] {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let rows: Vec<serde_json::Value> =
            nbt::gunzip(JAVA_BLOCKS).ok().and_then(|j| serde_json::from_slice(&j).ok()).unwrap_or_default();
        let name = |i: usize| rows.get(i).and_then(|r| r.get(0)).and_then(|n| n.as_str()).unwrap_or("");
        let mut table = vec![0u8; rows.len()];
        let mut i = 0;
        while i < rows.len() {
            let n = name(i);
            let run = (i..rows.len()).take_while(|&j| name(j) == n).count().max(1);
            if run == 24 && n.ends_with("chest") {
                for j in 0..24 {
                    table[i + j] = 1 + (j / 6 * 3 + j % 6 / 2) as u8;
                }
            }
            i += run;
        }
        table
    })
}

/// The Bedrock block name a Java state becomes.
pub fn java_block_name(java_state: u32) -> Option<&'static str> {
    static TABLE: OnceLock<(Vec<String>, Vec<u16>)> = OnceLock::new();
    let (names, by_state) = TABLE.get_or_init(|| {
        let rows: Vec<serde_json::Value> =
            nbt::gunzip(JAVA_BLOCKS).ok().and_then(|j| serde_json::from_slice(&j).ok()).unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        let mut index: HashMap<String, u16> = HashMap::new();
        let by_state = rows
            .iter()
            .map(|r| {
                let n = r.get(0).and_then(|n| n.as_str()).unwrap_or("minecraft:air");
                *index.entry(n.to_owned()).or_insert_with(|| {
                    names.push(n.to_owned());
                    names.len() as u16 - 1
                })
            })
            .collect();
        (names, by_state)
    });
    by_state.get(java_state as usize).map(|&i| names[i as usize].as_str())
}

/// Whether a Bedrock block keeps a block entity (text, items, a pattern...): a fake
/// container's block does not go there, the bridge could not put it back whole.
pub fn keeps_block_entity(name: &str) -> bool {
    const KINDS: [&str; 36] = [
        "sign", "banner", "chest", "shulker", "barrel", "furnace", "smoker", "hopper", "dispenser", "dropper", "beacon",
        "bed", "skull", "head", "spawner", "lectern", "campfire", "bee", "brewing", "enchanting", "jukebox", "piston",
        "conduit", "bell", "command", "structure", "jigsaw", "comparator", "daylight", "sculk", "pot", "crafter", "vault",
        "bookshelf", "end_", "frame",
    ];
    KINDS.iter().any(|k| name.contains(k))
}

/// A Java note block state's note (0-24). Java numbers its 1350 states instrument first, then
/// note, then powered.
pub fn java_note(java_state: u32) -> Option<i32> {
    static FIRST: OnceLock<u32> = OnceLock::new();
    let first = *FIRST.get_or_init(|| {
        let rows: Vec<serde_json::Value> =
            nbt::gunzip(JAVA_BLOCKS).ok().and_then(|j| serde_json::from_slice(&j).ok()).unwrap_or_default();
        rows.iter().position(|r| r.get(0).and_then(|n| n.as_str()) == Some("minecraft:noteblock")).map_or(u32::MAX, |i| i as u32)
    });
    let j = java_state.checked_sub(first)?;
    (j < 1350).then_some((j / 2 % 25) as i32)
}

/// A Java lectern state: whether it holds a book. Java numbers its 16 states facing first,
/// then has_book (true first), then powered.
pub fn java_lectern(java_state: u32) -> Option<bool> {
    static FIRST: OnceLock<u32> = OnceLock::new();
    let first = *FIRST.get_or_init(|| {
        let rows: Vec<serde_json::Value> =
            nbt::gunzip(JAVA_BLOCKS).ok().and_then(|j| serde_json::from_slice(&j).ok()).unwrap_or_default();
        rows.iter().position(|r| r.get(0).and_then(|n| n.as_str()) == Some("minecraft:lectern")).map_or(u32::MAX, |i| i as u32)
    });
    let j = java_state.checked_sub(first)?;
    (j < 16).then_some(j / 2 % 2 == 0)
}

/// A Java chest state: facing (0 north, 1 south, 2 west, 3 east) and type (0 single, 1 left,
/// 2 right).
pub fn java_chest(java_state: u32) -> Option<(u8, u8)> {
    match chests().get(java_state as usize).copied() {
        Some(v @ 1..) => Some(((v - 1) / 3, (v - 1) % 3)),
        _ => None,
    }
}

/// The other half of a double chest at `pos` (Java's `ChestBlock.getConnectedDirection`: a
/// left half's neighbour is clockwise of its facing, a right half's counterclockwise).
pub fn chest_pair(pos: [i32; 3], facing: u8, kind: u8) -> Option<[i32; 3]> {
    let left = match kind {
        1 => true,
        2 => false,
        _ => return None,
    };
    let [x, y, z] = pos;
    let step = if left { 1 } else { -1 };
    Some(match facing {
        0 => [x + step, y, z], // north: clockwise is east
        1 => [x - step, y, z], // south: clockwise is west
        2 => [x, y, z - step], // west: clockwise is north
        _ => [x, y, z + step], // east: clockwise is south
    })
}

/// A Java piston state: (extended, sticky).
pub fn java_piston(java_state: u32) -> Option<(bool, bool)> {
    let t = specials();
    if java_state < t.pistons.0 || java_state > t.pistons.1 {
        return None;
    }
    match t.by_state.get(&java_state)? {
        Special::Piston { extended, sticky } => Some((*extended, *sticky)),
        _ => None,
    }
}

static LOADED: [OnceLock<Registry>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];

pub fn for_version(v: Version) -> &'static Registry {
    let i = data_set(v);
    LOADED[i].get_or_init(|| Registry::load(PALETTES[i], ITEMS[i], COMPONENTS[i]).expect("bundled Bedrock data loads"))
}

/// A state's value as text, whatever NBT number type the palette used.
fn canonical(t: &Tag) -> String {
    match t {
        Tag::Byte(v) => v.to_string(),
        Tag::Short(v) => v.to_string(),
        Tag::Int(v) => v.to_string(),
        Tag::Long(v) => v.to_string(),
        Tag::String(s) => s.clone(),
        _ => String::new(),
    }
}

/// `name[k=v,...]` with the states sorted by key.
fn state_key(name: &str, states: impl Iterator<Item = (String, String)>) -> String {
    let mut pairs: Vec<_> = states.collect();
    pairs.sort();
    let mut key = name.to_string();
    key.push('[');
    for (k, v) in pairs {
        key.push_str(&k);
        key.push('=');
        key.push_str(&v);
        key.push(',');
    }
    key.push(']');
    key
}

impl Registry {
    fn load(palette: &[u8], items: &[u8], components: &[u8]) -> Result<Self, &'static str> {
        let components = nbt::read_be(&nbt::gunzip(components)?).map_err(|e| e.0)?;
        let root = nbt::read_be(&nbt::gunzip(palette)?).map_err(|e| e.0)?;
        let mut blocks = Vec::new();
        let mut by_name: HashMap<String, Vec<u32>> = HashMap::new();
        for b in root.get("blocks").and_then(Tag::as_list).ok_or("palette has no blocks")? {
            let name = b.get("name").and_then(Tag::as_str).ok_or("block without a name")?.to_string();
            let states = b.get("states").cloned().unwrap_or(Tag::Compound(Default::default()));
            let Some(Tag::Int(network_id)) = b.get("network_id") else { return Err("block without a network id") };
            by_name.entry(name.clone()).or_default().push(blocks.len() as u32);
            blocks.push((name, states, *network_id as u32));
        }
        let json: serde_json::Value = serde_json::from_slice(&nbt::gunzip(items)?).map_err(|_| "items are not JSON")?;
        let items = json
            .as_array()
            .ok_or("items are not a list")?
            .iter()
            .filter_map(|i| {
                Some(Item {
                    name: i.get("name")?.as_str()?.to_string(),
                    id: i16::try_from(i.get("id")?.as_i64()?).ok()?,
                    version: i.get("version").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    component_based: i.get("componentBased").and_then(|c| c.as_bool()).unwrap_or(false),
                    components: components.get(i.get("name")?.as_str()?).cloned(),
                })
            })
            .collect();
        let mut by_state = HashMap::with_capacity(blocks.len());
        for (name, states, id) in &blocks {
            let Tag::Compound(states) = states else { continue };
            let pairs = states.iter().map(|(k, v)| (k.clone(), canonical(v)));
            by_state.entry(state_key(name, pairs)).or_insert(*id);
        }
        let air = by_state.get(&state_key("minecraft:air", std::iter::empty())).copied().unwrap_or(0);
        let rows: Vec<serde_json::Value> =
            serde_json::from_slice(&nbt::gunzip(JAVA_BLOCKS)?).map_err(|_| "java blocks are not JSON")?;
        let mut java = Vec::with_capacity(rows.len());
        for row in &rows {
            java.push(Self::java_state(row, &blocks, &by_name, &by_state).unwrap_or(air));
        }
        Ok(Self { blocks, by_name, java, items })
    }

    fn java_state(
        row: &serde_json::Value,
        blocks: &[(String, Tag, u32)],
        by_name: &HashMap<String, Vec<u32>>,
        by_state: &HashMap<String, u32>,
    ) -> Option<u32> {
        let mut name = row.get(0)?.as_str()?;
        let mut states = row.get(1)?.as_object();
        if !by_name.contains_key(name) {
            let fallback = row.get(2)?;
            name = fallback.get(0)?.as_str()?;
            if fallback.get(1)?.as_bool()? {
                states = None;
            }
        }
        let first = *by_name.get(name)?.first()?;
        let Tag::Compound(known) = &blocks[first as usize].1 else { return None };
        let pairs = states.into_iter().flatten().filter(|(k, _)| known.contains_key(*k)).map(|(k, v)| {
            let v = match v {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Bool(b) => i64::from(*b).to_string(),
                other => other.to_string(),
            };
            (k.clone(), v)
        });
        by_state.get(&state_key(name, pairs)).copied()
    }

    /// The network id for a Java block state id (air for unknown ids).
    pub fn java_block(&self, java_state: u32) -> u32 {
        self.java.get(java_state as usize).copied().unwrap_or_else(|| self.java[0])
    }

    /// Still water and air: the second layer's two blocks.
    pub fn water(&self) -> u32 {
        self.block("minecraft:water", &[("liquid_depth", Tag::Int(0))]).unwrap_or(0)
    }

    pub fn air(&self) -> u32 {
        self.java_block(0)
    }

    pub fn java_state_count(&self) -> usize {
        self.java.len()
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// The network id (state hash) of `name` with at least the given states (the others as the
    /// palette has them first).
    pub fn block(&self, name: &str, states: &[(&str, Tag)]) -> Option<u32> {
        let i = self.by_name.get(name)?.iter().copied().find(|&i| {
            let s = &self.blocks[i as usize].1;
            states.iter().all(|(k, v)| s.get(k) == Some(v))
        })?;
        Some(self.blocks[i as usize].2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto;

    #[test]
    fn every_java_state_has_its_own_bedrock_block() {
        for v in proto::VERSIONS {
            let r = for_version(*v);
            assert_eq!(r.java_state_count(), 35723);
            let air = r.block("minecraft:air", &[]).unwrap();
            assert_eq!(r.java_block(0), air);
            // Only air, cave air and void air become air.
            let unresolved = (0..35723u32).filter(|&i| r.java_block(i) == air).count();
            assert!(unresolved <= 3, "{unresolved} Java states fell back to air on {}", v.name);
            // Java state 9 is grass_block[snowy=false].
            assert_ne!(r.water(), 0);
            assert!(java_waterlogged(r.java_state_count() as u32 - 1) || !java_waterlogged(0));
            assert_eq!(r.java_block(9), r.block("minecraft:grass_block", &[]).unwrap());
        }
    }

    #[test]
    fn every_version_has_the_basic_blocks_and_items() {
        for v in proto::VERSIONS {
            let r = for_version(*v);
            for b in ["minecraft:air", "minecraft:bedrock", "minecraft:dirt", "minecraft:grass_block"] {
                assert!(r.block(b, &[]).is_some(), "{} lacks {b}", v.name);
            }
            assert!(r.items.len() > 1000, "{} has {} items", v.name, r.items.len());
        }
    }
}

#[cfg(test)]
mod special_tests {
    use super::*;

    #[test]
    fn pistons_and_clicked_blocks_are_known_by_their_java_states() {
        // Java 26.3: sticky pistons from 2350, pistons from 2373, extended first.
        assert_eq!(java_piston(2350), Some((true, true)));
        assert_eq!(java_piston(2361), Some((false, true)));
        assert_eq!(java_piston(2373), Some((true, false)));
        assert_eq!(java_piston(2384), Some((false, false)));
        assert_eq!(java_piston(2385), None); // the piston's head
        assert_eq!(java_piston(1), None);
        assert_eq!(java_special(9168), Some(Special::Click("trapdoor.open")));
        assert_eq!(java_special(7243), Some(Special::Click("door.open")));
        assert_eq!(java_special(10380), Some(Special::Click("fence_gate.open")));
        assert_eq!(java_special(8565), Some(Special::Click("button.click_on")));
        assert_eq!(java_special(8439), Some(Special::Lever(true)));
        // Iron doors and trapdoors move by redstone: no click sound of their own.
        assert_eq!(java_special(8465), None);
        assert_eq!(java_special(14414), None);
    }

    #[test]
    fn chests_know_their_facing_and_half() {
        // Java 26.3: chest from 5543, facing north/south/west/east, then single/left/right,
        // then waterlogged true/false.
        assert_eq!(java_chest(5543), Some((0, 0)));
        assert_eq!(java_chest(5545), Some((0, 1)));
        assert_eq!(java_chest(5548), Some((0, 2)));
        assert_eq!(java_chest(5549), Some((1, 0)));
        assert_eq!(java_chest(5566), Some((3, 2)));
        assert_eq!(java_chest(5567), None);
        assert_eq!(java_chest(12974 + 8), Some((1, 1))); // trapped chest
        assert_eq!(java_chest(33093 + 23), Some((3, 2))); // waxed oxidized copper chest
        assert_eq!(java_chest(11317), None); // the ender chest never pairs
        // A left half's neighbour is clockwise of its facing, a right half's the other way.
        assert_eq!(chest_pair([0, 64, 0], 0, 1), Some([1, 64, 0]));
        assert_eq!(chest_pair([0, 64, 0], 0, 2), Some([-1, 64, 0]));
        assert_eq!(chest_pair([0, 64, 0], 1, 1), Some([-1, 64, 0]));
        assert_eq!(chest_pair([0, 64, 0], 2, 1), Some([0, 64, -1]));
        assert_eq!(chest_pair([0, 64, 0], 3, 1), Some([0, 64, 1]));
        assert_eq!(chest_pair([0, 64, 0], 3, 0), None);
    }
}
