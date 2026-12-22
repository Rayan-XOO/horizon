//! Items between Java 26.3 and Bedrock: the item table (GeyserMC/mappings `items.json`, MIT,
//! keyed by Java's item registry order), the creative menu (Geyser's `creative_items`), the
//! player's inventory as the bridge keeps it, and the inventory packets of 26.40–26.70.
//!
//! Bedrock 26.x is server-authoritative for inventories: every move in the inventory screen is
//! an ItemStackRequest the server must answer, or the client puts the items back. The bridge
//! answers for a creative player (whose Java client would send SetCreativeModeSlot for each
//! changed slot, which the bridge does in its place).

use std::collections::HashMap;
use std::sync::OnceLock;

use base64::Engine;

use crate::io::{Reader, Res, Short, Writer};
use crate::nbt::{self, Tag};
use crate::palette::{self, Registry};
use crate::proto::{self, Version};

pub const INVENTORY_CONTENT: u32 = 49;
pub const INVENTORY_SLOT: u32 = 50;
pub const MOB_EQUIPMENT: u32 = 31;
pub const PLAYER_HOTBAR: u32 = 48;
pub const INTERACT: u32 = 33;
pub const CONTAINER_OPEN: u32 = 46;
pub const CONTAINER_CLOSE: u32 = 47;
pub const CONTAINER_SET_DATA: u32 = 51;
pub const UPDATE_TRADE: u32 = 80;
pub const UPDATE_EQUIP: u32 = 81;
pub const BOOK_EDIT: u32 = 97;
pub const LECTERN_UPDATE: u32 = 125;
pub const TOGGLE_CRAFTER_SLOT: u32 = 306;

/// A ToggleCrafterSlotRequest: the crafter's grid slot (0-8) and whether it is now disabled.
pub fn read_crafter_toggle(body: &[u8]) -> Res<(u8, bool)> {
    match body.get(12..14) {
        Some(&[slot @ 0..=8, disabled]) => Ok((slot, disabled != 0)),
        _ => Err(Short("a crafter toggle out of the grid")),
    }
}

/// The Bedrock block a container screen of this kind opens on when Java opened it with no block
/// clicked (a command, a plugin's menu, a chest minecart): the bridge puts one there for the
/// screen, as Geyser does. None: a screen that needs no block (or none the bridge fakes).
pub fn screen_block(kind: u8) -> Option<&'static str> {
    Some(match kind {
        kind::CONTAINER => "minecraft:chest",
        kind::WORKBENCH => "minecraft:crafting_table",
        kind::FURNACE => "minecraft:furnace",
        kind::ENCHANTMENT => "minecraft:enchanting_table",
        kind::BREWING_STAND => "minecraft:brewing_stand",
        kind::ANVIL => "minecraft:anvil",
        kind::DISPENSER => "minecraft:dispenser",
        kind::HOPPER => "minecraft:hopper",
        kind::BEACON => "minecraft:beacon",
        kind::LOOM => "minecraft:loom",
        kind::GRINDSTONE => "minecraft:grindstone",
        kind::BLAST_FURNACE => "minecraft:blast_furnace",
        kind::SMOKER => "minecraft:smoker",
        kind::STONECUTTER => "minecraft:stonecutter_block",
        kind::CARTOGRAPHY => "minecraft:cartography_table",
        kind::SMITHING => "minecraft:smithing_table",
        kind::CRAFTER => "minecraft:crafter",
        _ => return None,
    })
}

/// Whether a block (Bedrock's name) the player clicked can hold a screen of this kind.
pub fn screen_fits(kind: u8, name: &str) -> bool {
    let keys: &[&str] = match kind {
        kind::CONTAINER => &["chest", "barrel", "shulker"],
        kind::FURNACE => &[":furnace", ":lit_furnace"],
        kind::BLAST_FURNACE => &["blast_furnace"],
        kind::SMOKER => &["smoker"],
        kind::ANVIL => &["anvil"],
        kind::DISPENSER => &["dispenser", "dropper"],
        _ => match screen_block(kind) {
            Some(block) => return name == block,
            None => return true,
        },
    };
    keys.iter().any(|k| name.contains(k))
}

/// A crafter's block entity as BDS sends it (no id or position): the slots disabled (Java's
/// data 0-8, 1: disabled) and whether it is crafting (data 9), which the screen shows.
pub fn crafter_entity(pos: [i32; 3], data: &[i32]) -> Vec<u8> {
    use crate::nbt::Tag;
    let disabled = (0..9).filter(|&i| data.get(i) == Some(&1)).fold(0i16, |m, i| m | (1 << i));
    let triggered = data.get(9) == Some(&1);
    let tag = Tag::compound([
        ("crafting_ticks_remaining", Tag::Int(if triggered { 10_000 } else { 0 })),
        ("disabled_slots", Tag::Short(disabled)),
    ]);
    proto::packet(crate::world::BLOCK_ENTITY_DATA, |w| {
        w.var_i32(pos[0]).var_i32(pos[1]).var_i32(pos[2]);
        crate::nbt::write_network(w, &tag);
    })
}

/// A LecternUpdate from the client: the page it turned to (Bedrock's; the same one: it closed
/// the book).
pub fn read_lectern_update(body: &[u8]) -> Res<i32> {
    Ok(i32::from(Reader::new(body).u8()?))
}

/// A book's page count (a book and quill's or a written book's).
pub fn book_page_count(extra: u32) -> i32 {
    use horizon_protocol::item::{Component, component};
    let Some(s) = patch::get(extra) else { return 0 };
    match (s.component(component::WRITTEN_BOOK_CONTENT), s.component(component::WRITABLE_BOOK_CONTENT)) {
        (Some(Component::WrittenBook(b)), _) => b.pages.len() as i32,
        (_, Some(Component::WritableBook { pages, .. })) => pages.len() as i32,
        _ => 0,
    }
}

/// An item's NBT as Bedrock writes one into a block entity: name, aux value, count, tag.
pub fn item_nbt(items: &Items, reg: &crate::palette::Registry, item: JavaItem) -> crate::nbt::Tag {
    let names: HashMap<i16, &str> = reg.items.iter().map(|i| (i.id, i.name.as_str())).collect();
    trade_item(items, &names, Some(item), item.1)
}

/// Java's book and quill (26.3), the one book a player writes in.
pub const WRITABLE_BOOK: i32 = 1371;

/// A BookEdit from the client: a change to the book and quill in its hand.
#[derive(Clone, Debug, PartialEq)]
pub enum BookEdit {
    Replace { page: i32, text: String },
    Add { page: i32, text: String },
    Delete { page: i32 },
    Swap { page: i32, other: i32 },
    Sign { title: String },
}

/// Reads a BookEdit (since 1.26: var ints and the action as a var u32).
pub fn read_book_edit(body: &[u8]) -> Res<BookEdit> {
    let mut r = Reader::new(body);
    r.var_i32()?; // the inventory slot: the held one, which the bridge knows
    Ok(match r.var_u32()? {
        action @ (0 | 1) => {
            let (page, text) = (r.var_i32()?, r.string()?);
            r.string()?; // a photo's name: Education Edition's
            if action == 0 { BookEdit::Replace { page, text } } else { BookEdit::Add { page, text } }
        }
        2 => BookEdit::Delete { page: r.var_i32()? },
        3 => BookEdit::Swap { page: r.var_i32()?, other: r.var_i32()? },
        4 => BookEdit::Sign { title: r.string()? },
        _ => return Err(Short("an unknown book edit")),
    })
}

/// The pages after an edit, as Geyser keeps them (Java's limits: 100 pages of 1024 characters,
/// a title of 32; empty pages at the end dropped). None: one Java would refuse.
pub fn edit_book(mut pages: Vec<String>, edit: &BookEdit) -> Option<Vec<String>> {
    let fits = |page: i32| (0..100).contains(&page);
    match edit {
        BookEdit::Replace { page, text } | BookEdit::Add { page, text } => {
            if !fits(*page) || text.chars().count() > 1024 {
                return None;
            }
            let i = *page as usize;
            if pages.len() < i {
                pages.resize(i, String::new());
            }
            if matches!(edit, BookEdit::Replace { .. }) && i < pages.len() {
                pages[i] = text.clone();
            } else {
                pages.insert(i, text.clone());
            }
        }
        BookEdit::Delete { page } => {
            if fits(*page) && (*page as usize) < pages.len() {
                pages.remove(*page as usize);
            }
        }
        BookEdit::Swap { page, other } => {
            let (a, b) = (*page as usize, *other as usize);
            if fits(*page) && fits(*other) && a < pages.len() && b < pages.len() {
                pages.swap(a, b);
            }
        }
        BookEdit::Sign { title } => {
            if title.trim().is_empty() || title.chars().count() > 32 {
                return None;
            }
        }
    }
    while pages.last().is_some_and(|p| p.is_empty()) {
        pages.pop();
    }
    (pages.len() <= 100).then_some(pages)
}

/// A book and quill's pages, from its components.
pub fn book_pages(extra: u32) -> Vec<String> {
    use horizon_protocol::item::{Component, component};
    match patch::get(extra).as_deref().and_then(|s| s.component(component::WRITABLE_BOOK_CONTENT)) {
        Some(Component::WritableBook { pages, .. }) => pages.clone(),
        _ => Vec::new(),
    }
}

/// The components of a book and quill with these pages.
pub fn with_pages(extra: u32, pages: &[String]) -> u32 {
    use horizon_protocol::item::{Component, component};
    let mut s = patch::stack(WRITABLE_BOOK, 1, extra);
    s.added.retain(|(k, _)| *k != component::WRITABLE_BOOK_CONTENT);
    s.removed.retain(|k| *k != component::WRITABLE_BOOK_CONTENT);
    if !pages.is_empty() {
        s.added.push((component::WRITABLE_BOOK_CONTENT, Component::WritableBook { pages: pages.to_vec(), filtered: Vec::new() }));
    }
    s.wire = Default::default();
    patch::intern(&s)
}

/// The Java entity types (26.3) whose inventory a mount screen shows, as Geyser sorts them.
pub mod mount {
    pub const CAMEL: i32 = 19;
    pub const CAMEL_HUSK: i32 = 20;
    pub const DONKEY: i32 = 37;
    pub const LLAMA: i32 = 79;
    pub const MULE: i32 = 88;
    pub const NAUTILUS: i32 = 89;
    pub const SKELETON_HORSE: i32 = 119;
    pub const TRADER_LLAMA: i32 = 138;
    pub const ZOMBIE_NAUTILUS: i32 = 156;
}

/// A mount's screen: the window's layout and UpdateEquip, which opens it on Bedrock (there is no
/// ContainerOpen for it). Java's menu: saddle 0, body armour 1, then the chest's columns × 3.
/// Bedrock shows one equipment slot for chested animals (a donkey's saddle, a llama's carpet)
/// and their chest after it; Java's other slot, always empty, is kept out of the client's reach.
pub fn mount_window(container: i32, columns: i32, entity: i64, kind: i32) -> (Window, Vec<u8>) {
    use crate::nbt::Tag;
    use slot_type::{HORSE_EQUIP, LEVEL_ENTITY};
    let chest = (columns.clamp(0, 5) * 3) as u8;
    let accepted = |slot: i32, names: &[&str]| {
        let item = |name: &str| Tag::compound([("Aux", Tag::Short(i16::MAX)), ("Name", Tag::String(name.to_owned()))]);
        Tag::compound([
            ("acceptedItems", Tag::List(names.iter().map(|n| Tag::compound([("slotItem", item(n))])).collect())),
            ("item", item(names[0])),
            ("slotNumber", Tag::Int(slot)),
        ])
    };
    let saddle = accepted(0, &["minecraft:saddle"]);
    let (layout, slots): (Vec<(&'static [u8], u8)>, Vec<Tag>) = match kind {
        mount::LLAMA | mount::TRADER_LLAMA => {
            let mut l: Vec<(&'static [u8], u8)> = vec![(&[], chest + 1), (&[HORSE_EQUIP], 0)];
            l.extend((0..chest).map(|i| (&[LEVEL_ENTITY][..], i + 1)));
            const CARPETS: [&str; 17] = [
                "minecraft:white_carpet",
                "minecraft:orange_carpet",
                "minecraft:magenta_carpet",
                "minecraft:light_blue_carpet",
                "minecraft:yellow_carpet",
                "minecraft:lime_carpet",
                "minecraft:pink_carpet",
                "minecraft:gray_carpet",
                "minecraft:light_gray_carpet",
                "minecraft:cyan_carpet",
                "minecraft:purple_carpet",
                "minecraft:blue_carpet",
                "minecraft:brown_carpet",
                "minecraft:green_carpet",
                "minecraft:red_carpet",
                "minecraft:black_carpet",
                "minecraft:carpet",
            ];
            (l, vec![accepted(1, &CARPETS)])
        }
        mount::DONKEY | mount::MULE | mount::CAMEL | mount::CAMEL_HUSK => {
            let mut l: Vec<(&'static [u8], u8)> = vec![(&[HORSE_EQUIP], 0), (&[], chest + 1)];
            l.extend((0..chest).map(|i| (&[LEVEL_ENTITY][..], i + 1)));
            (l, vec![saddle])
        }
        _ => {
            let armour: &[&str] = if matches!(kind, mount::NAUTILUS | mount::ZOMBIE_NAUTILUS) {
                &["minecraft:iron_nautilus_armor", "minecraft:copper_nautilus_armor", "minecraft:golden_nautilus_armor", "minecraft:diamond_nautilus_armor", "minecraft:netherite_nautilus_armor"]
            } else {
                &["minecraft:iron_horse_armor", "minecraft:leather_horse_armor", "minecraft:golden_horse_armor", "minecraft:diamond_horse_armor", "minecraft:copper_horse_armor", "minecraft:netherite_horse_armor"]
            };
            let slots = if kind == mount::SKELETON_HORSE { vec![saddle] } else { vec![saddle, accepted(1, armour)] };
            (vec![(&[HORSE_EQUIP][..], 0), (&[HORSE_EQUIP][..], 1)], slots)
        }
    };
    let window = Window::new(container, kind::HORSE, layout);
    let packet = proto::packet(UPDATE_EQUIP, |w| {
        w.u8(container as u8).u8(kind::HORSE);
        w.var_i32(0); // size
        w.var_i64(entity);
        crate::nbt::write_network(w, &Tag::compound([("slots", Tag::List(slots))]));
    });
    (window, packet)
}
pub const CREATIVE_CONTENT: u32 = 145;
pub const ITEM_STACK_REQUEST: u32 = 147;
pub const ITEM_STACK_RESPONSE: u32 = 148;
pub const PLAYER_ENCHANT_OPTIONS: u32 = 146;

/// Bedrock container ids.
pub mod container {
    pub const INVENTORY: u32 = 0;
    pub const OFFHAND: u32 = 119;
    pub const ARMOR: u32 = 120;
    pub const UI: u32 = 124;
}

/// ContainerSlotType ids (since 1.19.30's shift) that a player inventory request names.
pub mod slot_type {
    pub const ARMOR: u8 = 6;
    pub const HOTBAR_AND_INVENTORY: u8 = 12;
    pub const HOTBAR: u8 = 28;
    pub const INVENTORY: u8 = 29;
    pub const OFFHAND: u8 = 34;
    pub const CURSOR: u8 = 59;
    pub const LEVEL_ENTITY: u8 = 7;
    pub const FURNACE_FUEL: u8 = 24;
    pub const FURNACE_INGREDIENT: u8 = 25;
    pub const FURNACE_RESULT: u8 = 26;
    pub const SHULKER_BOX: u8 = 30;
    pub const BLAST_FURNACE_INGREDIENT: u8 = 45;
    pub const SMOKER_INGREDIENT: u8 = 46;
    pub const BARREL: u8 = 58;
    pub const CRAFTING_INPUT: u8 = 13;
    pub const CREATED_OUTPUT: u8 = 60;
    pub const ANVIL_INPUT: u8 = 0;
    pub const ANVIL_MATERIAL: u8 = 1;
    pub const ANVIL_RESULT: u8 = 2;
    pub const ENCHANTING_INPUT: u8 = 22;
    pub const ENCHANTING_MATERIAL: u8 = 23;
    pub const BEACON_PAYMENT: u8 = 8;
    pub const HORSE_EQUIP: u8 = 27;
    pub const TRADE2_INGREDIENT_1: u8 = 47;
    pub const TRADE2_INGREDIENT_2: u8 = 48;
    pub const TRADE2_RESULT: u8 = 49;
    pub const BREWING_INPUT: u8 = 9;
    pub const BREWING_RESULT: u8 = 10;
    pub const BREWING_FUEL: u8 = 11;
    pub const SMITHING_INPUT: u8 = 3;
    pub const SMITHING_MATERIAL: u8 = 4;
    pub const SMITHING_RESULT: u8 = 5;
    pub const SMITHING_TEMPLATE: u8 = 61;
    pub const LOOM_INPUT: u8 = 41;
    pub const LOOM_DYE: u8 = 42;
    pub const LOOM_MATERIAL: u8 = 43;
    pub const LOOM_RESULT: u8 = 44;
    pub const GRINDSTONE_INPUT: u8 = 50;
    pub const GRINDSTONE_ADDITIONAL: u8 = 51;
    pub const GRINDSTONE_RESULT: u8 = 52;
    pub const STONECUTTER_INPUT: u8 = 53;
    pub const STONECUTTER_RESULT: u8 = 54;
    pub const CARTOGRAPHY_INPUT: u8 = 55;
    pub const CARTOGRAPHY_ADDITIONAL: u8 = 56;
    pub const CARTOGRAPHY_RESULT: u8 = 57;
}

/// Bedrock container types the bridge opens besides chests and furnaces.
pub mod kind {
    pub const CONTAINER: u8 = 0;
    pub const WORKBENCH: u8 = 1;
    pub const ENCHANTMENT: u8 = 3;
    pub const FURNACE: u8 = 2;
    pub const BREWING_STAND: u8 = 4;
    pub const ANVIL: u8 = 5;
    pub const BLAST_FURNACE: u8 = 27;
    pub const SMOKER: u8 = 28;
    pub const DISPENSER: u8 = 6;
    pub const HOPPER: u8 = 8;
    pub const HORSE: u8 = 12;
    pub const BEACON: u8 = 13;
    pub const TRADE: u8 = 15;
    pub const LECTERN: u8 = 25;
    pub const CRAFTER: u8 = 36;
    pub const LOOM: u8 = 24;
    pub const GRINDSTONE: u8 = 26;
    pub const STONECUTTER: u8 = 29;
    pub const CARTOGRAPHY: u8 = 30;
    pub const SMITHING: u8 = 33;
}

/// One Bedrock item kind: runtime id, damage (aux), block network id for block items, and NBT
/// (little-endian, as Geyser keeps it) for the few creative items that carry some.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Kind {
    pub id: i16,
    pub damage: u32,
    pub block: u32,
    pub nbt: Option<Vec<u8>>,
}

pub struct Items {
    /// By Java item id (26.3).
    java: Vec<Option<Kind>>,
    to_java: HashMap<(i16, u32), i32>,
    to_java_any: HashMap<i16, i32>,
    /// The creative menu: item and group, in order (creative net id = index + 1).
    pub creative: Vec<(Kind, u32)>,
    /// Category (1 construction, 2 nature, 3 equipment, 4 items), name, icon.
    pub groups: Vec<(u8, String, Kind)>,
    shield: i16,
    /// Potion, splash and lingering potion: their aux value is the potion.
    potions: [i16; 3],
    /// The arrow: tipped ones carry their potion + 1 as aux value.
    arrow: i16,
    /// The enchanted book: its enchantments are Java's stored ones.
    book: i16,
}

static JAVA_ITEMS: &[u8] = include_bytes!("../data/java_items.json.gz");
static CREATIVE: [&[u8]; 3] = [
    include_bytes!("../data/creative_items.26_40.json.gz"),
    include_bytes!("../data/creative_items.26_50.json.gz"),
    include_bytes!("../data/creative_items.26_60.json.gz"),
];
static LOADED: [OnceLock<Items>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];

pub fn for_version(v: Version) -> &'static Items {
    let i = palette::data_set(v);
    LOADED[i].get_or_init(|| Items::load(palette::for_version(v), CREATIVE[i]).expect("bundled item data loads"))
}

fn block_of(r: &Registry, b64: Option<&str>) -> u32 {
    let Some(b64) = b64 else { return 0 };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else { return 0 };
    match nbt::read_le(&bytes).ok().and_then(|t| t.get("network_id").cloned()) {
        Some(Tag::Int(v)) => v as u32,
        _ => {
            let _ = r;
            0
        }
    }
}

impl Items {
    fn load(r: &Registry, creative: &[u8]) -> Result<Self, &'static str> {
        let ids: HashMap<&str, i16> = r.items.iter().map(|i| (i.name.as_str(), i.id)).collect();
        let parse = |data: &[u8]| -> Result<serde_json::Value, &'static str> {
            serde_json::from_slice(&nbt::gunzip(data)?).map_err(|_| "item data is not JSON")
        };
        let kind = |v: &serde_json::Value| -> Option<Kind> {
            let id = *ids.get(v["id"].as_str()?)?;
            let nbt = v["nbt_b64"].as_str().and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok());
            Some(Kind { id, damage: v["damage"].as_u64().unwrap_or(0) as u32, block: block_of(r, v["block_state_b64"].as_str()), nbt })
        };
        let c = parse(creative)?;
        let groups = c["groups"]
            .as_array()
            .ok_or("no creative groups")?
            .iter()
            .map(|g| {
                let category = match g["category"].as_str() {
                    Some("construction") => 1,
                    Some("nature") => 2,
                    Some("equipment") => 3,
                    _ => 4,
                };
                (category, g["name"].as_str().unwrap_or("").to_string(), kind(&g["icon"]).unwrap_or_default())
            })
            .collect();
        let creative: Vec<(Kind, u32)> =
            c["items"].as_array().ok_or("no creative items")?.iter().filter_map(|i| Some((kind(i)?, i["groupId"].as_u64()? as u32))).collect();
        let mut blocks: HashMap<(i16, u32), u32> = HashMap::new();
        for (k, _) in &creative {
            if k.block != 0 {
                blocks.entry((k.id, k.damage)).or_insert(k.block);
            }
        }
        let rows = parse(JAVA_ITEMS)?;
        let mut java = Vec::new();
        let mut to_java = HashMap::new();
        let mut to_java_any = HashMap::new();
        for (java_id, row) in rows.as_array().ok_or("no Java items")?.iter().enumerate() {
            let k = row[0].as_str().and_then(|name| ids.get(name)).map(|&id| {
                let damage = row[1].as_u64().unwrap_or(0) as u32;
                let block = blocks.get(&(id, damage)).copied().unwrap_or_else(|| match row[2].as_i64() {
                    Some(s) if s >= 0 => r.java_block(s as u32),
                    _ => 0,
                });
                Kind { id, damage, block, nbt: None }
            });
            if let Some(k) = &k
                && java_id != 0
            {
                to_java.entry((k.id, k.damage)).or_insert(java_id as i32);
                to_java_any.entry(k.id).or_insert(java_id as i32);
            }
            java.push(k);
        }
        let id_of = |name: &str| ids.get(name).copied().unwrap_or(i16::MIN);
        Ok(Self {
            java,
            to_java,
            to_java_any,
            creative,
            groups,
            shield: id_of("minecraft:shield"),
            potions: [id_of("minecraft:potion"), id_of("minecraft:splash_potion"), id_of("minecraft:lingering_potion")],
            arrow: id_of("minecraft:arrow"),
            book: id_of("minecraft:enchanted_book"),
        })
    }

    /// The Bedrock kind of a Java item, if Bedrock has one.
    pub fn bedrock(&self, java_item: i32) -> Option<&Kind> {
        self.java.get(java_item as usize)?.as_ref().filter(|k| k.id != 0)
    }

    /// The Java item for a Bedrock kind (exact damage first, then any of that id).
    pub fn java(&self, k: &Kind) -> Option<i32> {
        self.to_java.get(&(k.id, k.damage)).or_else(|| self.to_java_any.get(&k.id)).copied()
    }

    /// The aux value and NBT a Java stack shows with on Bedrock (Geyser's
    /// translateComponentsToBedrock): a potion's kind, the wear, enchantments, name and lore.
    pub fn bedrock_look(&self, k: &Kind, extra: u32) -> (u32, Option<Vec<u8>>) {
        use horizon_protocol::item::{Component, component};
        let Some(s) = patch::get(extra) else { return (k.damage, k.nbt.clone()) };
        let mut aux = k.damage;
        if let Some(Component::Potion { potion: Some(p), .. }) = s.component(component::POTION_CONTENTS)
            && let Some(&b) = usize::try_from(*p).ok().and_then(|p| BEDROCK_POTIONS.get(p))
        {
            if self.potions.contains(&k.id) {
                aux = b;
            } else if k.id == self.arrow {
                aux = b + 1;
            }
        }
        let mut tag = std::collections::BTreeMap::new();
        if let Some(Component::Int(d)) = s.component(component::DAMAGE)
            && *d != 0
        {
            tag.insert("Damage".to_string(), Tag::Int(*d));
        }
        let mut ench = Vec::new();
        for c in [component::ENCHANTMENTS, component::STORED_ENCHANTMENTS] {
            if let Some(Component::Enchantments(list)) = s.component(c) {
                for &(id, level) in list {
                    let Some(b) = java_enchantment_name(id).and_then(|n| BEDROCK_ENCHANTMENTS.iter().position(|e| *e == n)) else { continue };
                    ench.push(Tag::compound([("id", Tag::Short(b as i16)), ("lvl", Tag::Short(level.clamp(0, i16::MAX.into()) as i16))]));
                }
            }
        }
        if !ench.is_empty() {
            tag.insert("ench".to_string(), Tag::List(ench));
        }
        // A book's pages (and a written one's title and author): Bedrock reads them from here.
        let page = |text: String| Tag::compound([("photoname", Tag::String(String::new())), ("text", Tag::String(text))]);
        if let Some(Component::WritableBook { pages, .. }) = s.component(component::WRITABLE_BOOK_CONTENT) {
            tag.insert("pages".to_string(), Tag::List(pages.iter().cloned().map(page).collect()));
        }
        if let Some(Component::WrittenBook(b)) = s.component(component::WRITTEN_BOOK_CONTENT) {
            let pages = crate::java::book_text(b).into_iter().map(page).collect();
            tag.insert("pages".to_string(), Tag::List(pages));
            tag.insert("title".to_string(), Tag::String(b.title.clone()));
            tag.insert("author".to_string(), Tag::String(b.author.clone()));
            tag.insert("generation".to_string(), Tag::Int(b.generation));
        }
        let mut display = std::collections::BTreeMap::new();
        let name = crate::java::stack_text(&s, component::CUSTOM_NAME);
        let name = if name.is_empty() { crate::java::stack_text(&s, component::ITEM_NAME) } else { name };
        if let Some(name) = name.into_iter().next() {
            display.insert("Name".to_string(), Tag::String(name));
        }
        let lore = crate::java::stack_text(&s, component::LORE);
        if !lore.is_empty() {
            display.insert("Lore".to_string(), Tag::List(lore.into_iter().map(Tag::String).collect()));
        }
        if !display.is_empty() {
            tag.insert("display".to_string(), Tag::Compound(display));
        }
        // Java gives every item a repair cost of 0; Bedrock's crafting trips on one (Geyser #5220).
        if let Some(Component::Int(cost)) = s.component(component::REPAIR_COST)
            && *cost != 0
        {
            tag.insert("RepairCost".to_string(), Tag::Int(*cost));
        }
        if s.component(component::UNBREAKABLE).is_some() {
            tag.insert("Unbreakable".to_string(), Tag::Byte(1));
        }
        if let Some(Component::Int(rgb)) = s.component(component::DYED_COLOR) {
            tag.insert("customColor".to_string(), Tag::Int(*rgb));
        }
        if tag.is_empty() {
            return (aux, k.nbt.clone());
        }
        (aux, Some(nbt::write_le(&Tag::Compound(tag))))
    }

    /// The Java item and components of a Bedrock kind (a creative menu entry): a potion's from
    /// its aux value, an enchanted book's from its NBT.
    pub fn java_stack_of(&self, k: &Kind) -> Option<(i32, u32)> {
        use horizon_protocol::item::{Component, Stack as JavaStack, component};
        let java = self.java(k)?;
        let mut added = Vec::new();
        if self.potions.contains(&k.id)
            && let Some(p) = BEDROCK_POTIONS.iter().position(|&b| b == k.damage)
        {
            added.push((component::POTION_CONTENTS, Component::Potion { potion: Some(p as i32), color: None, rest: Vec::new() }));
        }
        let tag = k.nbt.as_deref().and_then(|b| nbt::read_le(b).ok());
        let ench: Vec<(i32, i32)> = tag
            .as_ref()
            .and_then(|t| t.get("ench"))
            .and_then(Tag::as_list)
            .unwrap_or_default()
            .iter()
            .filter_map(|e| {
                let number = |t: &Tag| match t {
                    Tag::Short(v) => Some(i32::from(*v)),
                    Tag::Int(v) => Some(*v),
                    _ => None,
                };
                let id = usize::try_from(number(e.get("id")?)?).ok()?;
                let level = e.get("lvl").and_then(number).unwrap_or(1);
                Some((java_enchantment_id(BEDROCK_ENCHANTMENTS.get(id)?)?, level))
            })
            .collect();
        if !ench.is_empty() {
            let kind = if k.id == self.book { component::STORED_ENCHANTMENTS } else { component::ENCHANTMENTS };
            added.push((kind, Component::Enchantments(ench)));
        }
        if added.is_empty() {
            return Some((java, 0));
        }
        Some((java, patch::intern(&JavaStack { added, ..JavaStack::new(java, 1) })))
    }

    /// A stack descriptor for a Java stack: its kind with the components' look.
    pub fn write_java(&self, w: &mut Writer, k: &Kind, count: u16, net: i32, extra: u32) {
        let (damage, nbt) = self.bedrock_look(k, extra);
        let look = Kind { id: k.id, damage, block: k.block, nbt };
        self.write_stack(w, Some((&look, count, net)));
    }

    fn user_data(&self, k: &Kind) -> Vec<u8> {
        let mut w = Writer::new();
        match &k.nbt {
            Some(nbt) => {
                w.u16_le(0xffff).u8(1).bytes(nbt);
            }
            None => {
                w.u16_le(0);
            }
        }
        w.u32_le(0).u32_le(0); // can place on, can destroy
        if k.id == self.shield {
            w.bytes(&[0; 8]); // blocking ticks
        }
        w.buf
    }

    /// A network item stack descriptor (26.x): the form inventories use.
    pub fn write_stack(&self, w: &mut Writer, item: Option<(&Kind, u16, i32)>) {
        match item {
            None => {
                w.u16_le(0).u16_le(0).var_u32(0).bool(false).var_u32(0).var_u32(0);
            }
            Some((k, count, net)) => {
                w.u16_le(k.id as u16).u16_le(count).var_u32(k.damage);
                w.bool(net > 0);
                if net > 0 {
                    w.var_i32(net);
                }
                w.var_u32(k.block).var_bytes(&self.user_data(k));
            }
        }
    }

    /// A network item instance descriptor: the form the creative menu uses.
    /// An item instance (creative menu, recipe outputs) with a count.
    pub fn write_instance_count(&self, w: &mut Writer, k: &Kind, count: u16) {
        if k.id == 0 {
            w.var_i32(0).u16_le(0).var_u32(0).var_i32(0).var_u32(0);
            return;
        }
        w.var_i32(k.id as i32).u16_le(count).var_u32(k.damage).var_i32(k.block as i32).var_bytes(&self.user_data(k));
    }

    fn write_instance(&self, w: &mut Writer, k: &Kind) {
        if k.id == 0 {
            w.var_i32(0).u16_le(0).var_u32(0).var_i32(0).var_u32(0);
            return;
        }
        w.var_i32(k.id as i32).u16_le(1).var_u32(k.damage).var_i32(k.block as i32).var_bytes(&self.user_data(k));
    }

    pub fn creative_content(&self) -> Vec<u8> {
        proto::packet(CREATIVE_CONTENT, |w| {
            w.var_u32(self.groups.len() as u32);
            for (category, name, icon) in &self.groups {
                w.u8(*category).string(name);
                self.write_instance(w, icon);
            }
            w.var_u32(self.creative.len() as u32);
            for (i, (k, group)) in self.creative.iter().enumerate() {
                w.var_u32(i as u32 + 1);
                self.write_instance(w, k);
                w.var_u32(*group);
            }
        })
    }
}

/// A stack the bridge keeps: the Java item, its count, the Bedrock stack network id, and its
/// Java components (a [`patch`] id; 0: the item's defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub java: i32,
    pub count: u8,
    pub net: i32,
    pub extra: u32,
}

impl Stack {
    /// The same item with the same components (Java's isSameItemSameComponents): only those
    /// stack together.
    pub fn same_kind(&self, other: &Stack) -> bool {
        self.java == other.java && self.extra == other.extra
    }
}

/// A Java stack as the bridge passes it on: item, count and its components' [`patch`] id.
pub type JavaItem = (i32, i32, u32);

/// The Java components of the stacks the bridge keeps (wear, enchantments, a potion's contents,
/// a name), each different set once: a [`Stack`] stays a small value, and two stacks hold the
/// same components exactly when their ids are equal.
pub mod patch {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use horizon_protocol::item::Stack as JavaStack;

    #[derive(Default)]
    struct Table {
        ids: HashMap<String, u32>,
        stacks: Vec<Arc<JavaStack>>,
    }

    static TABLE: Mutex<Option<Table>> = Mutex::new(None);
    /// More sets than a session meets (every wear of every tool is one): past it, new ones go
    /// as the item's defaults.
    const MAX: usize = 1 << 16;

    /// The id of a Java stack's components; 0 when it has none of its own.
    pub fn intern(s: &JavaStack) -> u32 {
        if s.added.is_empty() && s.removed.is_empty() {
            return 0;
        }
        let key = format!("{} {:?} {:?}", s.item, s.added, s.removed);
        let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        let t = table.get_or_insert_with(Table::default);
        if let Some(&id) = t.ids.get(&key) {
            return id;
        }
        if t.stacks.len() >= MAX {
            return 0;
        }
        t.stacks.push(Arc::new(JavaStack { count: 1, ..s.clone() }));
        let id = t.stacks.len() as u32;
        t.ids.insert(key, id);
        id
    }

    /// The components behind an id (None for 0).
    pub fn get(id: u32) -> Option<Arc<JavaStack>> {
        let i = (id as usize).checked_sub(1)?;
        TABLE.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.stacks.get(i).cloned()
    }

    /// `item` × `count` with the components of `id`.
    pub fn stack(item: i32, count: i32, id: u32) -> JavaStack {
        match get(id) {
            Some(s) if s.item == item => JavaStack { count, ..(*s).clone() },
            _ => JavaStack::new(item, count),
        }
    }
}

/// A stack's Java wear (0: none).
pub fn damage_of(extra: u32) -> i32 {
    patch::get(extra).map_or(0, |s| s.damage())
}

/// Bedrock's potion ids (aux values), by Java's `minecraft:potion` registry id (Geyser's Potion).
const BEDROCK_POTIONS: [u32; 46] =
    [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 42, 37, 38, 39, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 2, 40, 41, 43, 44, 45, 46];

/// Bedrock's enchantments in its id order (Geyser's BedrockEnchantment). Java numbers them as
/// its `minecraft:enchantment` registry, which the server sends while configuring.
const BEDROCK_ENCHANTMENTS: [&str; 42] = [
    "protection", "fire_protection", "feather_falling", "blast_protection", "projectile_protection", "thorns", "respiration",
    "depth_strider", "aqua_affinity", "sharpness", "smite", "bane_of_arthropods", "knockback", "fire_aspect", "looting",
    "efficiency", "silk_touch", "unbreaking", "fortune", "power", "punch", "flame", "infinity", "luck_of_the_sea", "lure",
    "frost_walker", "mending", "binding_curse", "vanishing_curse", "impaling", "riptide", "loyalty", "channeling", "multishot",
    "piercing", "quick_charge", "soul_speed", "swift_sneak", "wind_burst", "density", "breach", "lunge",
];

static JAVA_ENCHANTMENTS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// The Java server's enchantment registry, in id order (its configuration sends it).
pub fn set_java_enchantments(names: Vec<String>) {
    *JAVA_ENCHANTMENTS.write().unwrap_or_else(|e| e.into_inner()) = names;
}

/// Java's enchantments in id order, without the namespace: the server's, or vanilla's (its
/// data pack registers them alphabetically).
fn java_enchantments() -> Vec<String> {
    let names = JAVA_ENCHANTMENTS.read().unwrap_or_else(|e| e.into_inner());
    if !names.is_empty() {
        return names.iter().map(|n| n.strip_prefix("minecraft:").unwrap_or(n).to_owned()).collect();
    }
    let mut vanilla: Vec<String> = BEDROCK_ENCHANTMENTS.iter().chain(&["sweeping_edge"]).map(|s| s.to_string()).collect();
    vanilla.sort_unstable();
    vanilla
}

fn java_enchantment_name(id: i32) -> Option<String> {
    java_enchantments().into_iter().nth(usize::try_from(id).ok()?)
}

fn java_enchantment_id(name: &str) -> Option<i32> {
    java_enchantments().iter().position(|n| n == name).map(|i| i as i32)
}

/// Bedrock's id and name for a Java enchantment id.
pub fn bedrock_enchantment(java_id: i32) -> Option<(u32, &'static str)> {
    let name = java_enchantment_name(java_id)?;
    let i = BEDROCK_ENCHANTMENTS.iter().position(|e| *e == name)?;
    Some((i as u32, BEDROCK_ENCHANTMENTS[i]))
}

/// Where a stack sits, in Bedrock's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// Hotbar 0–8, then the main inventory 9–35.
    Inv(u8),
    /// Head, chest, legs, feet.
    Armor(u8),
    Offhand,
    Cursor,
    /// A slot of the open container (its Java menu index).
    Win(u8),
    /// The inventory's 2x2 crafting grid.
    Grid(u8),
    /// The crafting result (Java slot 0 of the inventory or crafting menu).
    Result,
}

/// Bedrock's UI container slots: the 2x2 grid from 28, the 3x3 one from 32, the result at 50.
pub const UI_GRID_2X2: u8 = 28;
pub const UI_GRID_3X3: u8 = 32;
pub const UI_RESULT: u8 = 50;

/// A villager's offer (Java's MerchantOffer).
#[derive(Clone, Debug, PartialEq)]
pub struct Trade {
    pub buy_a: Option<JavaItem>,
    pub buy_b: Option<JavaItem>,
    pub sell: JavaItem,
    pub out_of_stock: bool,
    pub uses: i32,
    pub max_uses: i32,
    pub xp: i32,
    pub special_price: i32,
    pub multiplier: f32,
    pub demand: i32,
}

/// An open Java container menu, shown as a Bedrock container.
#[derive(Clone, Debug)]
pub struct Window {
    pub java_id: i32,
    /// Bedrock window id (Java's, which stays in 1..=100).
    pub bedrock_id: u8,
    /// Bedrock container type (0 chest, 2 furnace, 6 dispenser, 8 hopper ...).
    pub kind: u8,
    /// For each container slot: the Bedrock slot types the client may call it by, and its
    /// Bedrock slot number.
    pub layout: Vec<(&'static [u8], u8)>,
    pub slots: Vec<Option<Stack>>,
    /// The menu's state id, which clicks must name.
    pub state: i32,
    /// The menu's data slots (ContainerSetData): an enchanting table's costs, hints and levels.
    pub data: [i32; 10],
    /// The network ids of the enchanting options the client was offered (0: none).
    pub enchants: [u32; 3],
    /// A villager's offers: Bedrock names one by its place + 1.
    pub trades: Vec<Trade>,
}

impl Window {
    pub fn new(java_id: i32, kind: u8, layout: Vec<(&'static [u8], u8)>) -> Self {
        let slots = vec![None; layout.len()];
        Self { java_id, bedrock_id: java_id as u8, kind, layout, slots, state: 0, data: [0; 10], enchants: [0; 3], trades: Vec::new() }
    }

    /// Screens whose slots live in Bedrock's UI container (crafting table, anvil, enchanting
    /// table), not in a container of their own.
    pub fn in_ui(&self) -> bool {
        matches!(self.kind, kind::WORKBENCH | kind::ENCHANTMENT | kind::BEACON) || self.java_result()
    }

    /// Screens whose result Java works out from what is in them (anvil, grindstone,
    /// stonecutter, smithing table, loom, cartography table): taking it is a click on Java's
    /// result slot.
    pub fn java_result(&self) -> bool {
        matches!(self.kind, kind::ANVIL | kind::GRINDSTONE | kind::STONECUTTER | kind::SMITHING | kind::LOOM | kind::CARTOGRAPHY | kind::TRADE)
    }

    /// The Java slot of the screen's result, which the client works out itself: a crafting
    /// table's 0, an anvil's 2.
    fn result_slot(&self) -> Option<i16> {
        match self.kind {
            kind::WORKBENCH => Some(0),
            kind::STONECUTTER => Some(1),
            kind::ANVIL | kind::GRINDSTONE | kind::CARTOGRAPHY | kind::TRADE => Some(2),
            kind::SMITHING | kind::LOOM => Some(3),
            _ => None,
        }
    }

    /// PlayerEnchantOptions for an enchanting table: the three choices Java offers (its data
    /// slots 0-2 costs, 4-6 hinted enchantments, 7-9 their levels), each under a new network
    /// id the client names when it picks one. None until Java has sent them all.
    pub fn enchant_options(&mut self, next_net: &mut dyn FnMut() -> u32) -> Option<Vec<u8>> {
        if self.kind != kind::ENCHANTMENT {
            return None;
        }
        let mut options = Vec::new();
        for i in 0..3 {
            let (cost, hint, level) = (self.data[i], self.data[4 + i], self.data[7 + i]);
            if cost <= 0 || level <= 0 {
                self.enchants[i] = 0;
                continue;
            }
            let net = next_net();
            self.enchants[i] = net;
            options.push((i, cost, bedrock_enchantment(hint), level, net));
        }
        Some(proto::packet(PLAYER_ENCHANT_OPTIONS, |w| {
            w.var_u32(options.len() as u32);
            for &(i, cost, enchant, level, net) in &options {
                w.u8(cost.clamp(0, 255) as u8); // a byte since protocol 975
                w.u32_le(i as u32 + 16); // the slot, as Geyser numbers it
                w.var_u32(0);
                match enchant {
                    Some((id, _)) => {
                        w.var_u32(1).var_u32(id).u8(level.clamp(0, 255) as u8);
                    }
                    None => {
                        w.var_u32(0);
                    }
                }
                w.var_u32(0);
                w.string(enchant.map_or("enchant", |(_, name)| name));
                w.var_u32(net);
            }
        }))
    }

    /// ContainerSetData for a Java data slot of a furnace or brewing stand (their progress
    /// arrows and flames), as Geyser maps them.
    pub fn progress(&self, key: i16, value: i32) -> Vec<Vec<u8>> {
        let set = |property: i32, value: i32| {
            proto::packet(CONTAINER_SET_DATA, |w| {
                w.u8(self.bedrock_id).var_i32(property).var_i32(value);
            })
        };
        match (self.kind, key) {
            // Java: burn time left, burn time of the fuel, cooking progress (and its total).
            (kind::FURNACE | kind::BLAST_FURNACE | kind::SMOKER, 0) => vec![set(1, value)],
            (kind::FURNACE | kind::BLAST_FURNACE | kind::SMOKER, 1) => vec![set(2, value)],
            (kind::FURNACE | kind::BLAST_FURNACE | kind::SMOKER, 2) => vec![set(0, value)],
            // Java: brewing time left, fuel left (of 20).
            (kind::BREWING_STAND, 0) => vec![set(0, value)],
            (kind::BREWING_STAND, 1) => vec![set(1, value), set(2, 20)],
            _ => Vec::new(),
        }
    }

    /// A beacon's powers as Java takes them (its MobEffect ids), from Bedrock's effect ids (one
    /// more than Java's; 0: none). None: Java would refuse them for the beacon's levels (data
    /// slot 0), as `BeaconBlockEntity` checks (Geyser's `validEffects`).
    pub fn beacon_powers(&self, primary: i32, secondary: i32) -> Option<(Option<i32>, Option<i32>)> {
        let java = |b: i32| (b > 0).then_some(b - 1);
        let (p, s) = (java(primary), java(secondary));
        // speed and haste 1, resistance and jump boost 2, strength 3, regeneration 4
        let needs = |e: Option<i32>| match e {
            None => 0,
            Some(0 | 2) => 1,
            Some(10 | 7) => 2,
            Some(4) => 3,
            Some(9) => 4,
            Some(_) => i32::MAX,
        };
        let levels = self.data[0];
        let (np, ns) = (needs(p), needs(s));
        if self.kind != kind::BEACON || p.is_none() || (s.is_some() && levels < 4) || np > levels || ns > levels || np >= 4 {
            return None;
        }
        (ns == 0 || ns >= 4 || p == s).then_some((p, s))
    }

    /// Which option (Java's button 0-2) a network id names.
    pub fn enchant_button(&self, net: u32) -> Option<i32> {
        (net != 0).then(|| self.enchants.iter().position(|&n| n == net).map(|i| i as i32)).flatten()
    }
}

/// What a Java menu type (vanilla's MenuType order: generic_9x1..9x6 0-5, generic_3x3 6, crafter 7, anvil 8,
/// beacon 9, blast_furnace 10, brewing 11, crafting 12, enchantment 13, furnace 14, grindstone 15,
/// hopper 16, lectern 17, loom 18, merchant 19, shulker_box 20, smithing 21, smoker 22 ...) becomes: Bedrock container type and layout.
pub fn window_for_menu(menu: i32) -> Option<(u8, Vec<(&'static [u8], u8)>)> {
    use slot_type::*;
    const CHEST: &[u8] = &[LEVEL_ENTITY, SHULKER_BOX, BARREL];
    let plain = |kind: u8, n: u8| Some((kind, (0..n).map(|i| (CHEST, i)).collect()));
    let furnace = |kind: u8, ingredient: &'static [u8]| Some((kind, vec![(ingredient, 0), (&[FURNACE_FUEL][..], 1), (&[FURNACE_RESULT][..], 2)]));
    match menu {
        12 => {
            // crafting: result, then the 3x3 grid, all in Bedrock's UI container
            let mut layout: Vec<(&'static [u8], u8)> = vec![(&[CREATED_OUTPUT][..], UI_RESULT)];
            layout.extend((0..9).map(|i| (&[CRAFTING_INPUT][..], UI_GRID_3X3 + i)));
            Some((1, layout))
        }
        2 | 20 => plain(0, 27),      // generic_9x3 (chest, barrel, ender chest), shulker_box
        0 => plain(0, 9),            // generic_9x1..9x5: menus of plugins and commands, in a
        1 => plain(0, 18),           // chest (or a double one) the bridge fakes; the slots
        3 => plain(0, 36),           // past Java's stay empty and refuse items
        4 => plain(0, 45),
        5 => plain(0, 54),           // generic_9x6: a double chest (the client knows the pair)
        // anvil: input, material and the result the client works out itself, in the UI container
        8 => Some((kind::ANVIL, vec![(&[ANVIL_INPUT][..], 1), (&[ANVIL_MATERIAL][..], 2), (&[ANVIL_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        // enchantment: the item and the lapis, in the UI container
        13 => Some((kind::ENCHANTMENT, vec![(&[ENCHANTING_INPUT][..], 14), (&[ENCHANTING_MATERIAL][..], 15)])),
        // The other work blocks, with Geyser's UI slots: Java's slots in order, the result last.
        15 => Some((kind::GRINDSTONE, vec![(&[GRINDSTONE_INPUT][..], 16), (&[GRINDSTONE_ADDITIONAL][..], 17), (&[GRINDSTONE_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        18 => Some((kind::LOOM, vec![(&[LOOM_INPUT][..], 9), (&[LOOM_DYE][..], 10), (&[LOOM_MATERIAL][..], 11), (&[LOOM_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        21 => Some((
            kind::SMITHING,
            vec![(&[SMITHING_TEMPLATE][..], 53), (&[SMITHING_INPUT][..], 51), (&[SMITHING_MATERIAL][..], 52), (&[SMITHING_RESULT, CREATED_OUTPUT][..], UI_RESULT)],
        )),
        23 => Some((kind::CARTOGRAPHY, vec![(&[CARTOGRAPHY_INPUT][..], 12), (&[CARTOGRAPHY_ADDITIONAL][..], 13), (&[CARTOGRAPHY_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        // lectern: its book, which Bedrock is shown in the lectern's block entity
        17 => Some((kind::LECTERN, vec![(&[][..], 0)])),
        // crafter: its grid (the result Java works out stays off the screen)
        7 => Some((kind::CRAFTER, (0..9).map(|i| (&[LEVEL_ENTITY][..], i)).collect())),
        // beacon: the payment, in the UI container
        9 => Some((kind::BEACON, vec![(&[BEACON_PAYMENT][..], 27)])),
        // merchant: the two payments and the result, in the UI container (Geyser's slots)
        19 => Some((kind::TRADE, vec![(&[TRADE2_INGREDIENT_1][..], 4), (&[TRADE2_INGREDIENT_2][..], 5), (&[TRADE2_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        24 => Some((kind::STONECUTTER, vec![(&[STONECUTTER_INPUT][..], 3), (&[STONECUTTER_RESULT, CREATED_OUTPUT][..], UI_RESULT)])),
        6 => plain(6, 9),            // generic_3x3: dispenser, dropper
        // brewing stand: the three bottles (Bedrock's 1-3), the ingredient (0), blaze powder (4)
        11 => Some((
            kind::BREWING_STAND,
            vec![(&[BREWING_RESULT][..], 1), (&[BREWING_RESULT][..], 2), (&[BREWING_RESULT][..], 3), (&[BREWING_INPUT][..], 0), (&[BREWING_FUEL][..], 4)],
        )),
        16 => plain(8, 5),           // hopper
        14 => furnace(2, &[FURNACE_INGREDIENT]),
        10 => furnace(27, &[BLAST_FURNACE_INGREDIENT, FURNACE_INGREDIENT]),
        22 => furnace(28, &[SMOKER_INGREDIENT, FURNACE_INGREDIENT]),
        _ => None,
    }
}

impl Place {
    /// The Java player inventory menu slot (window 0).
    pub fn java_slot(self) -> Option<i16> {
        match self {
            Place::Inv(i @ 0..=8) => Some(36 + i as i16),
            Place::Inv(i @ 9..=35) => Some(i as i16),
            Place::Armor(i @ 0..=3) => Some(5 + i as i16),
            Place::Offhand => Some(45),
            _ => None,
        }
    }

    pub fn from_java_slot(slot: i16) -> Option<Place> {
        match slot {
            36..=44 => Some(Place::Inv((slot - 36) as u8)),
            9..=35 => Some(Place::Inv(slot as u8)),
            5..=8 => Some(Place::Armor((slot - 5) as u8)),
            45 => Some(Place::Offhand),
            _ => None,
        }
    }

    /// The container and slot an InventorySlot packet names.
    fn container_slot(self) -> (u32, u32) {
        match self {
            Place::Inv(i) => (container::INVENTORY, i as u32),
            Place::Armor(i) => (container::ARMOR, i as u32),
            Place::Offhand => (container::OFFHAND, 0),
            Place::Cursor => (container::UI, 0),
            Place::Win(i) => (0, i as u32), // replaced by the window's id
            Place::Grid(i) => (container::UI, (UI_GRID_2X2 + i) as u32),
            Place::Result => (container::UI, UI_RESULT as u32),
        }
    }

    fn from_request(slot_type: u8, slot: u8) -> Option<Place> {
        match slot_type {
            slot_type::HOTBAR | slot_type::INVENTORY | slot_type::HOTBAR_AND_INVENTORY if slot < 36 => Some(Place::Inv(slot)),
            slot_type::ARMOR if slot < 4 => Some(Place::Armor(slot)),
            slot_type::OFFHAND => Some(Place::Offhand),
            slot_type::CURSOR => Some(Place::Cursor),
            _ => None,
        }
    }
}

/// The player's inventory, as the bridge last told the client.
#[derive(Clone)]
pub struct Inventory {
    pub inv: [Option<Stack>; 36],
    pub armor: [Option<Stack>; 4],
    pub offhand: Option<Stack>,
    pub cursor: Option<Stack>,
    next_net: i32,
    pub window: Option<Window>,
    pub grid: [Option<Stack>; 4],
}

impl Default for Inventory {
    fn default() -> Self {
        Self { inv: [None; 36], armor: [None; 4], offhand: None, cursor: None, next_net: 0, window: None, grid: [None; 4] }
    }
}

/// One slot of an ItemStackRequest: slot type, slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReqSlot {
    pub slot_type: u8,
    pub slot: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReqAction {
    Take { count: u8, from: ReqSlot, to: ReqSlot },
    Place { count: u8, from: ReqSlot, to: ReqSlot },
    Swap { a: ReqSlot, b: ReqSlot },
    Drop { count: u8, from: ReqSlot },
    Destroy { count: u8, from: ReqSlot },
    CraftCreative { net: u32, count: u8 },
    CraftResults,
    /// Craft a recipe (by network id) this many times.
    CraftRecipe { net: u32, times: u8 },
    /// Ingredients used up by a craft.
    Consume { count: u8, from: ReqSlot },
    /// Server-authoritative block breaking with a tool: the client's word on the durability it
    /// predicts. It rides in the same PlayerAuthInput as the break itself; Java wears the tool
    /// on its own, so it is only acknowledged (as Geyser does).
    MineBlock { hotbar: i32, durability: i32 },
    /// An anvil's result (CRAFT_RECIPE_OPTIONAL): the recipe, and which of the request's
    /// filter strings holds the name the player typed.
    CraftOptional { net: u32, filter: u32 },
    /// The recipe book filled the grid (CRAFT_RECIPE_AUTO): the Consume actions after it name
    /// the inventory slots the ingredients come from.
    CraftAuto { net: u32, times: u8 },
    /// A grindstone's result (CRAFT_REPAIR_AND_DISENCHANT).
    Grindstone,
    /// A loom's pattern, by Bedrock id (CRAFT_LOOM).
    Loom { pattern: String },
    /// A beacon's powers, by Bedrock effect id (BEACON_PAYMENT).
    Beacon { primary: i32, secondary: i32 },
    /// One the bridge does not do: the request is refused.
    Other(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: i32,
    pub actions: Vec<ReqAction>,
    /// The texts the request carries (an anvil's new name).
    pub filters: Vec<String>,
}

impl Request {
    /// Whether this request crafts or touches a crafting grid (which only clicks can do).
    pub fn crafts(&self) -> bool {
        self.actions.iter().any(|a| match a {
            ReqAction::CraftRecipe { .. } | ReqAction::CraftAuto { .. } | ReqAction::Consume { .. } => true,
            ReqAction::Take { from, to, .. } | ReqAction::Place { from, to, .. } => from.slot_type == slot_type::CRAFTING_INPUT || to.slot_type == slot_type::CRAFTING_INPUT,
            ReqAction::Swap { a, b } => a.slot_type == slot_type::CRAFTING_INPUT || b.slot_type == slot_type::CRAFTING_INPUT,
            _ => false,
        })
    }
}

/// What a request changed: the places, and the Java slots to set (slot, stack) or drop.
#[derive(Default, Debug)]
pub struct Applied {
    pub places: Vec<Place>,
    pub dropped: Vec<Stack>,
}

/// One click on Java's inventory menu (ContainerClick, window 0), with what the bridge expects
/// it to leave: the slot's new stack and the cursor's (item, count).
#[derive(Clone, Debug, PartialEq)]
pub struct JavaClick {
    /// Window slot, or -999 outside the window.
    pub slot: i16,
    pub button: i8,
    /// 0 pickup, 4 throw.
    pub input: i32,
    pub changed: Vec<(i16, Option<JavaItem>)>,
    pub carried: Option<JavaItem>,
    /// The Java menu clicked (0: the player's inventory).
    pub container: i32,
}

/// The most a stack holds, for the bridge's guesses (the server corrects the rest).
const MAX_STACK: u8 = 64;

impl Inventory {
    pub fn get(&self, p: Place) -> Option<Stack> {
        match p {
            Place::Inv(i) => self.inv.get(i as usize).copied().flatten(),
            Place::Armor(i) => self.armor.get(i as usize).copied().flatten(),
            Place::Offhand => self.offhand,
            Place::Cursor => self.cursor,
            Place::Win(i) => self.window.as_ref().and_then(|w| w.slots.get(i as usize).copied().flatten()),
            Place::Grid(i) => self.grid.get(i as usize).copied().flatten(),
            Place::Result => None,
        }
    }

    /// Whether the open screen crafts (the inventory, or a crafting table).
    fn crafting_window(&self) -> bool {
        self.window.as_ref().is_none_or(|w| w.kind == 1)
    }

    /// The crafting grid's places, whichever screen is open.
    fn grid_places(&self) -> Vec<Place> {
        match &self.window {
            None => (0..4).map(Place::Grid).collect(),
            Some(w) if w.kind == 1 => (1..10).map(Place::Win).collect(),
            Some(_) => Vec::new(),
        }
    }

    /// The menu slot clicks name for `p`: window 0's, or the open container's (its slots,
    /// then the main inventory, then the hotbar).
    pub fn java_slot(&self, p: Place) -> Option<i16> {
        let Some(w) = &self.window else {
            return match p {
                Place::Grid(i @ 0..=3) => Some(1 + i as i16),
                Place::Result => Some(0),
                _ => p.java_slot(),
            };
        };
        let n = w.slots.len() as i16;
        match p {
            Place::Result => w.result_slot(),
            Place::Win(i) if (i as i16) < n => Some(i as i16),
            Place::Inv(i @ 0..=8) => Some(n + 27 + i as i16),
            Place::Inv(i @ 9..=35) => Some(n + i as i16 - 9),
            _ => None,
        }
    }

    /// The place a Java slot of menu `container` is.
    pub fn from_java(&self, container: i32, slot: i16) -> Option<Place> {
        if container == 0 {
            return match slot {
                1..=4 => Some(Place::Grid((slot - 1) as u8)),
                _ => Place::from_java_slot(slot),
            };
        }
        let w = self.window.as_ref().filter(|w| w.java_id == container)?;
        let n = w.slots.len() as i16;
        match slot {
            s if Some(s) == w.result_slot() => None, // the result: Bedrock works it out itself
            s if (0..n).contains(&s) => Some(Place::Win(s as u8)),
            s if (n..n + 27).contains(&s) => Some(Place::Inv((s - n + 9) as u8)),
            s if (n + 27..n + 36).contains(&s) => Some(Place::Inv((s - n - 27) as u8)),
            _ => None,
        }
    }

    /// The place a request slot names: the player's own, or the open container's.
    pub fn place(&self, s: ReqSlot) -> Option<Place> {
        if let Some(w) = &self.window
            && let Some(i) = w.layout.iter().position(|(types, slot)| types.contains(&s.slot_type) && *slot == s.slot)
        {
            return Some(Place::Win(i as u8));
        }
        if s.slot_type == slot_type::CRAFTING_INPUT && self.window.is_none() && (UI_GRID_2X2..UI_GRID_2X2 + 4).contains(&s.slot) {
            return Some(Place::Grid(s.slot - UI_GRID_2X2));
        }
        Place::from_request(s.slot_type, s.slot)
    }

    /// The (slot type, slot) the client calls a place by.
    fn bedrock_slot(&self, p: Place) -> Option<(u8, u8)> {
        Some(match p {
            Place::Inv(i) if i < 9 => (slot_type::HOTBAR, i),
            Place::Inv(i) => (slot_type::INVENTORY, i),
            Place::Armor(i) => (slot_type::ARMOR, i),
            // The client calls the offhand slot 1 of its slot type (Geyser answers so too);
            // told slot 0, it drops the item from its own inventory.
            Place::Offhand => (slot_type::OFFHAND, 1),
            Place::Cursor => (slot_type::CURSOR, 0),
            Place::Win(i) => {
                let (types, slot) = self.window.as_ref()?.layout.get(i as usize)?;
                (types[0], *slot)
            }
            Place::Grid(i) => (slot_type::CRAFTING_INPUT, UI_GRID_2X2 + i),
            Place::Result => (slot_type::CREATED_OUTPUT, UI_RESULT),
        })
    }

    fn slot_mut(&mut self, p: Place) -> &mut Option<Stack> {
        match p {
            Place::Inv(i) => &mut self.inv[i as usize],
            Place::Armor(i) => &mut self.armor[i as usize],
            Place::Offhand => &mut self.offhand,
            Place::Cursor => &mut self.cursor,
            Place::Win(i) => &mut self.window.as_mut().expect("a window slot with no window").slots[i as usize],
            Place::Grid(i) => &mut self.grid[i as usize],
            Place::Result => unreachable!("the result slot is never stored"),
        }
    }

    fn net(&mut self) -> i32 {
        self.next_net += 1;
        self.next_net
    }

    /// The last network id handed out (stacks and enchanting options share the count).
    pub fn next_net_id(&self) -> i32 {
        self.next_net
    }

    pub fn set_next_net_id(&mut self, last: i32) {
        self.next_net = self.next_net.max(last);
    }

    /// Java set a slot to an item without components of its own.
    pub fn set_from_java(&mut self, p: Place, item: Option<(i32, i32)>) -> bool {
        self.set_java(p, item.map(|(id, count)| (id, count, 0)))
    }

    /// Java set a slot. Returns false when nothing changed (no packet needed): a new wear or
    /// enchantment is a change.
    pub fn set_java(&mut self, p: Place, item: Option<JavaItem>) -> bool {
        let new = item.filter(|&(id, count, _)| id != 0 && count > 0);
        let old = self.get(p);
        if old.map(|s| (s.java, s.count as i32, s.extra)) == new {
            return false;
        }
        let stack = new.map(|(java, count, extra)| Stack {
            java,
            count: count.clamp(1, 255) as u8,
            net: match old {
                Some(o) if o.java == java => o.net,
                _ => self.net(),
            },
            extra,
        });
        *self.slot_mut(p) = stack;
        true
    }

    /// Plays a creative player's request on the inventory. `creative_java` resolves a creative
    /// net id to its Java item. None: refuse (the client puts everything back).
    pub fn apply(&mut self, req: &Request, creative_java: impl Fn(u32) -> Option<(i32, u32)>) -> Option<Applied> {
        let mut out = Applied::default();
        let mut created: Option<(i32, u32)> = None;
        let touch = |out: &mut Applied, p: Place| {
            if !out.places.contains(&p) {
                out.places.push(p);
            }
        };
        for a in &req.actions {
            match *a {
                ReqAction::CraftCreative { net, .. } => created = Some(creative_java(net)?),
                ReqAction::CraftResults => {}
                ReqAction::Take { count, from, to } | ReqAction::Place { count, from, to } => {
                    let dst = Place::from_request(to.slot_type, to.slot)?;
                    let ((java, extra), src) = if from.slot_type == slot_type::CREATED_OUTPUT {
                        (created?, None)
                    } else {
                        let src = Place::from_request(from.slot_type, from.slot)?;
                        let s = self.get(src)?;
                        if s.count < count {
                            return None;
                        }
                        ((s.java, s.extra), Some(src))
                    };
                    match self.get(dst) {
                        None => {
                            let net = self.net();
                            *self.slot_mut(dst) = Some(Stack { java, count, net, extra });
                        }
                        Some(d) if d.java == java && d.extra == extra => self.slot_mut(dst).as_mut()?.count = d.count.saturating_add(count),
                        Some(_) => return None,
                    }
                    touch(&mut out, dst);
                    if let Some(src) = src {
                        let s = self.slot_mut(src);
                        let left = s.map(|s| s.count - count).unwrap_or(0);
                        if left == 0 {
                            *s = None;
                        } else if let Some(s) = s.as_mut() {
                            s.count = left;
                        }
                        touch(&mut out, src);
                    }
                }
                ReqAction::Swap { a, b } => {
                    let (pa, pb) = (Place::from_request(a.slot_type, a.slot)?, Place::from_request(b.slot_type, b.slot)?);
                    let (sa, sb) = (self.get(pa), self.get(pb));
                    *self.slot_mut(pa) = sb;
                    *self.slot_mut(pb) = sa;
                    touch(&mut out, pa);
                    touch(&mut out, pb);
                }
                ReqAction::Drop { count, from } | ReqAction::Destroy { count, from } => {
                    let p = Place::from_request(from.slot_type, from.slot)?;
                    let s = self.get(p)?;
                    let count = count.min(s.count);
                    if matches!(a, ReqAction::Drop { .. }) {
                        out.dropped.push(Stack { count, ..s });
                    }
                    let s = self.slot_mut(p);
                    if let Some(st) = s.as_mut() {
                        st.count -= count;
                        if st.count == 0 {
                            *s = None;
                        }
                    }
                    touch(&mut out, p);
                }
                ReqAction::Other(_)
                | ReqAction::CraftRecipe { .. }
                | ReqAction::CraftOptional { .. }
                | ReqAction::CraftAuto { .. }
                | ReqAction::Grindstone
                | ReqAction::Loom { .. }
                | ReqAction::Beacon { .. }
                | ReqAction::Consume { .. }
                | ReqAction::MineBlock { .. } => return None,
            }
        }
        Some(out)
    }

    fn as_item(s: Option<Stack>) -> Option<JavaItem> {
        s.map(|s| (s.java, s.count as i32, s.extra))
    }

    /// Java's PICKUP click on `p` (None: outside the window), left or right, played here.
    fn pickup(&mut self, p: Option<Place>, right: bool, out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        if let Some(p) = p {
            self.java_slot(p)?;
        }
        let cursor = self.cursor;
        match p {
            None => {
                let c = cursor?;
                let n = if right { 1 } else { c.count };
                out.dropped.push(Stack { count: n, ..c });
                self.cursor = (c.count > n).then_some(Stack { count: c.count - n, ..c });
            }
            Some(p) => {
                let s = self.get(p);
                match (s, cursor) {
                    (Some(s), None) => {
                        let n = if right { s.count.div_ceil(2) } else { s.count };
                        let net = self.net();
                        self.cursor = Some(Stack { count: n, net, ..s });
                        *self.slot_mut(p) = (s.count > n).then_some(Stack { count: s.count - n, ..s });
                    }
                    (None, Some(c)) => {
                        let n = if right { 1 } else { c.count };
                        let net = if n == c.count { c.net } else { self.net() };
                        *self.slot_mut(p) = Some(Stack { count: n, net, ..c });
                        self.cursor = (c.count > n).then_some(Stack { count: c.count - n, ..c });
                    }
                    (Some(s), Some(c)) if s.same_kind(&c) => {
                        let n = if right { 1 } else { c.count.min(MAX_STACK.saturating_sub(s.count)) };
                        *self.slot_mut(p) = Some(Stack { count: s.count + n, ..s });
                        self.cursor = (c.count > n).then_some(Stack { count: c.count - n, ..c });
                    }
                    (Some(s), Some(c)) => {
                        *self.slot_mut(p) = Some(c);
                        self.cursor = Some(s);
                    }
                    (None, None) => return None,
                }
                if !out.places.contains(&p) {
                    out.places.push(p);
                }
            }
        }
        if !out.places.contains(&Place::Cursor) {
            out.places.push(Place::Cursor);
        }
        let slot = match p {
            Some(p) => self.java_slot(p)?,
            None => -999,
        };
        let changed = p.map(|p| vec![(slot, Self::as_item(self.get(p)))]).unwrap_or_default();
        let container = self.window.as_ref().map_or(0, |w| w.java_id);
        clicks.push(JavaClick { slot, button: i8::from(right), input: 0, changed, carried: Self::as_item(self.cursor), container });
        Some(())
    }

    /// Java's THROW click: one item, or the whole stack.
    fn throw(&mut self, p: Place, all: bool, out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        self.java_slot(p)?;
        let s = self.get(p)?;
        let n = if all { s.count } else { 1 };
        out.dropped.push(Stack { count: n, ..s });
        *self.slot_mut(p) = (s.count > n).then_some(Stack { count: s.count - n, ..s });
        if !out.places.contains(&p) {
            out.places.push(p);
        }
        let slot = self.java_slot(p)?;
        let container = self.window.as_ref().map_or(0, |w| w.java_id);
        clicks.push(JavaClick { slot, button: i8::from(all), input: 4, changed: vec![(slot, Self::as_item(self.get(p)))], carried: Self::as_item(self.cursor), container });
        Some(())
    }

    /// Moves `count` from `from` into the cursor (whose item must match, or be empty).
    fn take_to_cursor(&mut self, from: Place, count: u8, out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        let s = self.get(from)?;
        let c = self.cursor;
        if count > s.count || c.is_some_and(|c| !c.same_kind(&s)) {
            return None;
        }
        let have = c.map_or(0, |c| c.count);
        if have == 0 && count == s.count {
            return self.pickup(Some(from), false, out, clicks);
        }
        if have == 0 && count == s.count.div_ceil(2) {
            return self.pickup(Some(from), true, out, clicks);
        }
        if have > 0 {
            if s.count + have > MAX_STACK {
                return None;
            }
            self.pickup(Some(from), false, out, clicks)?; // the cursor joins the slot
        }
        self.pickup(Some(from), false, out, clicks)?; // all of it in the cursor
        for _ in 0..(s.count - count) {
            self.pickup(Some(from), true, out, clicks)?; // and back, one by one
        }
        Some(())
    }

    /// Moves `count` from the cursor into `to` (empty, or of the same item).
    fn cursor_to(&mut self, to: Place, count: u8, out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        let c = self.cursor?;
        if count > c.count || self.get(to).is_some_and(|d| !d.same_kind(&c)) {
            return None;
        }
        if count == c.count && self.get(to).map_or(0, |d| d.count) + count <= MAX_STACK {
            return self.pickup(Some(to), false, out, clicks);
        }
        for _ in 0..count {
            self.pickup(Some(to), true, out, clicks)?;
        }
        Some(())
    }

    /// A left click on the crafting result: the output joins the cursor and every filled grid
    /// cell gives one item.
    fn craft_click(&mut self, output: (i32, u8), out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        let slot = self.java_slot(Place::Result)?;
        let (item, count) = output;
        let cursor = match self.cursor {
            None => Stack { java: item, count, net: self.net(), extra: 0 },
            Some(c) if c.java == item && c.extra == 0 && c.count + count <= MAX_STACK => Stack { count: c.count + count, ..c },
            Some(_) => return None,
        };
        self.cursor = Some(cursor);
        let mut changed = vec![(slot, None)];
        for p in self.grid_places() {
            if let Some(s) = self.get(p) {
                *self.slot_mut(p) = (s.count > 1).then_some(Stack { count: s.count - 1, ..s });
                changed.push((self.java_slot(p)?, Self::as_item(self.get(p))));
                if !out.places.contains(&p) {
                    out.places.push(p);
                }
            }
        }
        if !out.places.contains(&Place::Cursor) {
            out.places.push(Place::Cursor);
        }
        let container = self.window.as_ref().map_or(0, |w| w.java_id);
        clicks.push(JavaClick { slot, button: 0, input: 0, changed, carried: Self::as_item(self.cursor), container });
        Some(())
    }

    /// Takes the result of a screen Java works it out for (`Window::java_result`): Java's
    /// result slot onto the free cursor, or with `all` (a stonecutter's many at once) a shift
    /// click into the inventory. The bridge guesses the result (the recipe's output, else the
    /// item worked on) and what the inputs give up; Java corrects both.
    fn result_click(&mut self, output: Option<(i32, u8)>, times: u8, out: &mut Applied, clicks: &mut Vec<JavaClick>) -> Option<()> {
        let all = times > 1;
        if self.cursor.is_some() {
            return None;
        }
        let w = self.window.as_ref().filter(|w| w.java_result())?;
        let (container, slot, kind) = (w.java_id, w.result_slot()?, w.kind);
        // The item worked on: a smithing table's base, otherwise the first input.
        let worked = if kind == kind::SMITHING { 1 } else { 0 };
        let input = w.slots.get(worked).copied().flatten().or_else(|| w.slots.iter().take(slot as usize).flatten().next().copied())?;
        // What each input gives up: everything (anvil and grindstone: the item itself), or one.
        let used: &[(u8, bool)] = match kind {
            kind::ANVIL => &[(0, true)],
            kind::GRINDSTONE => &[(0, true), (1, true)],
            kind::STONECUTTER => &[(0, false)],
            kind::SMITHING => &[(0, false), (1, false), (2, false)],
            kind::TRADE => &[], // what the payments give up: Java says
            _ => &[(0, false), (1, false)], // loom (the pattern item stays), cartography table
        };
        let mut changed = vec![(slot, None)];
        for &(i, whole) in used {
            let p = Place::Win(i);
            if let Some(s) = self.get(p) {
                *self.slot_mut(p) = (!whole && s.count > times).then_some(Stack { count: s.count - times, ..s });
                changed.push((i as i16, Self::as_item(self.get(p))));
                if !out.places.contains(&p) {
                    out.places.push(p);
                }
            }
        }
        let net = self.net();
        let result = match output.filter(|o| o.0 != 0) {
            Some((java, count)) => Stack { java, count, net, extra: 0 },
            None if kind == kind::ANVIL => Stack { net, ..input },
            None => Stack { count: 1, net, ..input },
        };
        if all {
            // Java fills the inventory itself; the client's own placement stands till then.
            clicks.push(JavaClick { slot, button: 0, input: 1, changed: Vec::new(), carried: None, container });
            return Some(());
        }
        self.cursor = Some(result);
        if !out.places.contains(&Place::Cursor) {
            out.places.push(Place::Cursor);
        }
        clicks.push(JavaClick { slot, button: 0, input: 0, changed, carried: Self::as_item(self.cursor), container });
        Some(())
    }

    /// The grid cell a recipe book's ingredient goes to: shaped recipes keep their layout from
    /// the top left corner, shapeless ones fill the cells in order.
    fn auto_cell(&self, shape: Option<(u8, u8)>, index: usize) -> Option<Place> {
        let dim = if self.window.is_some() { 3 } else { 2 };
        let cell = match shape {
            Some((w, h)) => {
                let (row, col) = (index / w.max(1) as usize, index % w.max(1) as usize);
                if w as usize > dim || h as usize > dim {
                    return None;
                }
                row * dim + col
            }
            None => index,
        };
        self.grid_places().get(cell).copied()
    }

    /// Plays a survival player's request as Java clicks. None: refuse (crafting, the creative
    /// menu, or moves the bridge cannot make with clicks).
    pub fn survival(&mut self, req: &Request) -> Option<(Applied, Vec<JavaClick>)> {
        self.survival_crafting(req, &|_| None)
    }

    /// As `survival`, with crafting: `recipe` gives a recipe by its network id.
    pub fn survival_crafting<'r>(&mut self, req: &Request, recipe: &dyn Fn(u32) -> Option<&'r crate::recipes::Recipe>) -> Option<(Applied, Vec<JavaClick>)> {
        let mut out = Applied::default();
        let mut clicks = Vec::new();
        let mut crafted: Option<((i32, u8), u8)> = None;
        let mut quick_moved = false;
        let java_result = self.window.as_ref().filter(|w| w.java_result()).map(|w| (w.java_id, w.result_slot()));
        // The recipe book's recipe, how many times, and the ingredient being filled in and how
        // many of it are still to come.
        let mut auto: Option<(&'r crate::recipes::Recipe, u8, Option<usize>, u8)> = None;
        let place = |inv: &Inventory, s: ReqSlot| inv.place(s);
        for a in &req.actions {
            match *a {
                // A trade: the offer (Bedrock's net id is its place + 1) went to Java first
                // (host.rs); it tells the bridge's guess at the result.
                ReqAction::CraftRecipe { net, times } | ReqAction::CraftAuto { net, times } if self.window.as_ref().is_some_and(|w| w.kind == kind::TRADE) => {
                    let sell = self.window.as_ref().and_then(|w| w.trades.get((net as usize).checked_sub(1)?)).map(|t| (t.sell.0, t.sell.1.clamp(1, 64) as u8));
                    crafted = Some((sell.unwrap_or((0, 1)), times.max(1)));
                }
                // A work block's: the recipe only tells the bridge's guess at the result
                // (Java's button for it went first, in host.rs).
                ReqAction::CraftRecipe { net, times } if java_result.is_some() => {
                    crafted = Some((recipe(net).map_or((0, 1), |r| r.output), times.max(1)));
                }
                ReqAction::CraftRecipe { net, times } => {
                    if !self.crafting_window() {
                        return None;
                    }
                    crafted = Some((recipe(net)?.output, times.max(1)));
                }
                ReqAction::CraftAuto { net, times } => {
                    // Into an empty grid, with a free cursor (as Geyser).
                    if !self.crafting_window() || self.cursor.is_some() || self.grid_places().iter().any(|&p| self.get(p).is_some()) {
                        return None;
                    }
                    let r = recipe(net)?;
                    let times = times.max(1);
                    crafted = Some((r.output, times));
                    auto = Some((r, times, None, 0));
                }
                // The recipe book's ingredients: from where the client says into their cells.
                ReqAction::Consume { count, from } if auto.is_some() => {
                    let (r, times, index, left) = auto.as_mut()?;
                    if *left == 0 {
                        let next = index.map_or(0, |i| i + 1);
                        *index = Some((next..r.inputs.len()).find(|&i| r.inputs[i].is_some())?);
                        *left = *times;
                    }
                    *left = left.checked_sub(count)?;
                    let (shape, i) = (r.shape, (*index)?);
                    let from = place(self, from)?;
                    let cell = self.auto_cell(shape, i)?;
                    if !matches!(from, Place::Inv(_)) {
                        return None;
                    }
                    self.take_to_cursor(from, count, &mut out, &mut clicks)?;
                    self.cursor_to(cell, count, &mut out, &mut clicks)?;
                }
                ReqAction::Consume { .. } | ReqAction::CraftResults | ReqAction::MineBlock { .. } => {} // Java uses them up itself
                // The anvil's name and the loom's pattern went to Java before the clicks
                // (host.rs); taking the result below picks them up.
                ReqAction::CraftOptional { .. } | ReqAction::Grindstone | ReqAction::Loom { .. } if java_result.is_some() => {}
                ReqAction::Take { count, from, to } | ReqAction::Place { count, from, to }
                    if java_result.is_some_and(|(_, r)| from.slot_type == slot_type::CREATED_OUTPUT || r.is_some_and(|r| place(self, from) == Some(Place::Win(r as u8)))) =>
                {
                    let to = place(self, to)?;
                    let (output, times) = crafted.unzip();
                    let times = times.unwrap_or(1);
                    if !quick_moved {
                        self.result_click(output, times, &mut out, &mut clicks)?;
                        quick_moved = true;
                    }
                    if times > 1 {
                        // Many at once: the client's own placement stands until Java's.
                        let (java, _) = output.filter(|o| o.0 != 0)?;
                        let have = self.get(to).filter(|h| h.java == java && h.extra == 0);
                        let net = match have { Some(h) => h.net, _ => self.net() };
                        *self.slot_mut(to) = Some(Stack { java, count: have.map_or(0, |h| h.count) + count, net, extra: 0 });
                        if !out.places.contains(&to) {
                            out.places.push(to);
                        }
                    } else if to != Place::Cursor {
                        self.cursor_to(to, count, &mut out, &mut clicks)?;
                    }
                }
                ReqAction::Take { count, from, to } | ReqAction::Place { count, from, to } if from.slot_type == slot_type::CREATED_OUTPUT => {
                    let (output, times) = crafted?;
                    let to = place(self, to)?;
                    if times == 1 {
                        if !quick_moved {
                            self.craft_click(output, &mut out, &mut clicks)?;
                            quick_moved = true;
                        }
                        if to != Place::Cursor {
                            self.cursor_to(to, count, &mut out, &mut clicks)?;
                        }
                    } else {
                        // Many at once: Java's shift-click on the result crafts all it can into
                        // the inventory. The client's own placement stands until Java corrects it.
                        if !quick_moved {
                            let slot = self.java_slot(Place::Result)?;
                            for p in self.grid_places() {
                                if let Some(s) = self.get(p) {
                                    *self.slot_mut(p) = (s.count > times).then_some(Stack { count: s.count - times, ..s });
                                    if !out.places.contains(&p) {
                                        out.places.push(p);
                                    }
                                }
                            }
                            let container = self.window.as_ref().map_or(0, |w| w.java_id);
                            clicks.push(JavaClick { slot, button: 0, input: 1, changed: Vec::new(), carried: Self::as_item(self.cursor), container });
                            quick_moved = true;
                        }
                        let have = self.get(to);
                        let have = have.filter(|h| h.java == output.0 && h.extra == 0);
                        let n = have.map_or(0, |h| h.count) + count;
                        let net = match have { Some(h) => h.net, _ => self.net() };
                        *self.slot_mut(to) = Some(Stack { java: output.0, count: n, net, extra: 0 });
                        if !out.places.contains(&to) {
                            out.places.push(to);
                        }
                    }
                }
                ReqAction::Take { count, from, to } | ReqAction::Place { count, from, to } => {
                    let (from, to) = (place(self, from)?, place(self, to)?);
                    match (from, to) {
                        (Place::Cursor, Place::Cursor) => return None,
                        (from, Place::Cursor) => self.take_to_cursor(from, count, &mut out, &mut clicks)?,
                        (Place::Cursor, to) => self.cursor_to(to, count, &mut out, &mut clicks)?,
                        (from, to) => {
                            // Through the cursor, which must be free.
                            if self.cursor.is_some() {
                                return None;
                            }
                            self.take_to_cursor(from, count, &mut out, &mut clicks)?;
                            self.cursor_to(to, count, &mut out, &mut clicks)?;
                        }
                    }
                }
                ReqAction::Swap { a, b } => {
                    let (pa, pb) = (place(self, a)?, place(self, b)?);
                    if pa == Place::Cursor || pb == Place::Cursor || self.cursor.is_some() {
                        return None;
                    }
                    self.pickup(Some(pa), false, &mut out, &mut clicks)?;
                    self.pickup(Some(pb), false, &mut out, &mut clicks)?;
                    if self.cursor.is_some() {
                        self.pickup(Some(pa), false, &mut out, &mut clicks)?;
                    }
                }
                ReqAction::Drop { count, from } => {
                    let p = place(self, from)?;
                    let s = self.get(p)?;
                    let count = count.min(s.count);
                    if p == Place::Cursor {
                        if count == s.count {
                            self.pickup(None, false, &mut out, &mut clicks)?;
                        } else {
                            for _ in 0..count {
                                self.pickup(None, true, &mut out, &mut clicks)?;
                            }
                        }
                    } else if count == s.count {
                        self.throw(p, true, &mut out, &mut clicks)?;
                    } else {
                        for _ in 0..count {
                            self.throw(p, false, &mut out, &mut clicks)?;
                        }
                    }
                }
                _ => return None,
            }
        }
        Some((out, clicks))
    }

    /// InventoryContent for the open container, by Bedrock slot number (none for a crafting
    /// table, whose grid lives in the UI container).
    pub fn window_content(&self, items: &Items) -> Option<Vec<u8>> {
        let w = self.window.as_ref().filter(|w| !w.in_ui())?;
        let n = w.layout.iter().map(|l| l.1 as usize + 1).max().unwrap_or(0);
        let mut slots = vec![None; n];
        for (i, (_, slot)) in w.layout.iter().enumerate() {
            slots[*slot as usize] = w.slots.get(i).copied().flatten();
        }
        Some(inventory_content(items, w.bedrock_id as u32, &slots))
    }

    /// The open screen's slots: one InventoryContent, or for a screen in the UI container a
    /// slot each (all but the result, which the client works out).
    pub fn window_packets(&self, items: &Items) -> Vec<Vec<u8>> {
        let Some(w) = &self.window else { return Vec::new() };
        if !w.in_ui() {
            return self.window_content(items).into_iter().collect();
        }
        (0..w.slots.len() as u8)
            .filter(|&i| w.result_slot() != Some(i as i16))
            .map(|i| self.slot_packet(items, Place::Win(i)))
            .collect()
    }

    /// InventoryContent for the main inventory, the armor and the offhand.
    pub fn contents(&self, items: &Items) -> Vec<Vec<u8>> {
        let inv: Vec<Option<Stack>> = self.inv.to_vec();
        let armor: Vec<Option<Stack>> = self.armor.to_vec();
        vec![
            inventory_content(items, container::INVENTORY, &inv),
            inventory_content(items, container::ARMOR, &armor),
            inventory_content(items, container::OFFHAND, &[self.offhand]),
        ]
    }

    /// InventorySlot for one place.
    pub fn slot_packet(&self, items: &Items, p: Place) -> Vec<u8> {
        let (c, slot) = match (p, &self.window) {
            (Place::Win(i), Some(w)) if w.in_ui() => (container::UI, w.layout.get(i as usize).map_or(i, |l| l.1) as u32),
            (Place::Win(i), Some(w)) => (w.bedrock_id as u32, w.layout.get(i as usize).map_or(i, |l| l.1) as u32),
            _ => p.container_slot(),
        };
        let s = self.get(p);
        proto::packet(INVENTORY_SLOT, |w| {
            w.var_u32(c).var_u32(slot);
            w.bool(false); // container name
            w.bool(false); // storage item
            write_slot(items, w, s);
        })
    }
}

/// An item as a trade's NBT names it: Bedrock's name, aux value, count and the item's own tag.
fn trade_item(items: &Items, names: &HashMap<i16, &str>, item: Option<JavaItem>, count: i32) -> crate::nbt::Tag {
    use crate::nbt::Tag;
    let Some((k, (_, _, extra))) = item.and_then(|i| Some((items.bedrock(i.0)?, i))) else { return Tag::Compound(Default::default()) };
    let Some(name) = names.get(&k.id) else { return Tag::Compound(Default::default()) };
    let (damage, nbt) = items.bedrock_look(k, extra);
    let mut fields = vec![("Count", Tag::Byte(count.clamp(1, 64) as i8)), ("Damage", Tag::Short(damage as i16)), ("Name", Tag::String((*name).to_owned()))];
    if let Some(tag) = nbt.and_then(|b| crate::nbt::read_le(&b).ok()) {
        fields.push(("tag", tag));
    }
    Tag::compound(fields)
}

/// UpdateTrade: opens Bedrock's trading screen with a villager's offers (as Geyser builds it).
/// `trader` is the entity the screen belongs to, `player` the client's own.
#[allow(clippy::too_many_arguments)]
pub fn update_trade(items: &Items, reg: &crate::palette::Registry, container: u8, trader: i64, player: i64, title: &str, trades: &[Trade], level: i32) -> Vec<u8> {
    use crate::nbt::Tag;
    let names: HashMap<i16, &str> = reg.items.iter().map(|i| (i.id, i.name.as_str())).collect();
    let recipes: Vec<Tag> = trades
        .iter()
        .enumerate()
        .map(|(i, t)| {
            // Bedrock takes the price with demand and discounts already in the count.
            let base = t.buy_a.map_or(0, |b| b.1);
            let price = base + ((base as f32 * t.demand as f32 * t.multiplier).floor() as i32).max(0) + t.special_price;
            Tag::compound([
                ("netId", Tag::Int(i as i32 + 1)),
                ("maxUses", Tag::Int(if t.out_of_stock { 0 } else { t.max_uses })),
                ("traderExp", Tag::Int(t.xp)),
                ("priceMultiplierA", Tag::Float(t.multiplier)),
                ("priceMultiplierB", Tag::Float(0.0)),
                ("sell", trade_item(items, &names, Some(t.sell), t.sell.1)),
                ("buyCountA", Tag::Int(base.max(0))),
                ("buyCountB", Tag::Int(t.buy_b.map_or(0, |b| b.1.max(0)))),
                ("demand", Tag::Int(t.demand)),
                // Java sends only the offers the villager has unlocked.
                ("tier", Tag::Int(0)),
                ("buyA", trade_item(items, &names, t.buy_a, price)),
                ("buyB", trade_item(items, &names, t.buy_b, t.buy_b.map_or(0, |b| b.1))),
                ("uses", Tag::Int(t.uses)),
                ("rewardExp", Tag::Byte(1)),
            ])
        })
        .collect();
    let tiers = [0, 10, 70, 150, 250].iter().enumerate().map(|(i, &xp)| Tag::Compound([(i.to_string(), Tag::Int(xp))].into_iter().collect())).collect();
    let offers = Tag::compound([("Recipes", Tag::List(recipes)), ("TierExpRequirements", Tag::List(tiers))]);
    proto::packet(UPDATE_TRADE, |w| {
        w.u8(container).u8(kind::TRADE);
        w.var_i32(0); // size
        w.var_i32((level - 1).max(0));
        w.var_i64(trader).var_i64(player);
        w.string(title);
        w.bool(true).bool(true); // the new trading screen, economy trades
        crate::nbt::write_network(w, &offers);
    })
}

/// Empties Bedrock's UI container (cursor, both crafting grids, result) after a screen closes.
/// Java hands the grid back to the inventory itself, but the client keeps what it last saw in
/// the UI slots: the next crafting table or inventory showed those items again, unusable.
pub fn clear_ui(items: &Items) -> Vec<Vec<u8>> {
    // Cursor, anvil input and material, stonecutter, loom, cartography table, enchanting
    // table, grindstone and smithing table slots, the grids, the result.
    let slots = [0u8, 1, 2, 3, 4, 5, 9, 10, 11, 12, 13, 14, 15, 16, 17, 51, 52, 53]
        .into_iter()
        .chain(UI_GRID_2X2..UI_GRID_2X2 + 4)
        .chain(UI_GRID_3X3..UI_GRID_3X3 + 9)
        .chain(std::iter::once(UI_RESULT));
    slots
        .map(|slot| {
            proto::packet(INVENTORY_SLOT, |w| {
                w.var_u32(container::UI).var_u32(slot as u32);
                w.bool(false); // container name
                w.bool(false); // storage item
                write_slot(items, w, None);
            })
        })
        .collect()
}

fn write_slot(items: &Items, w: &mut Writer, s: Option<Stack>) {
    match s.and_then(|s| Some((items.bedrock(s.java)?, s))) {
        Some((k, s)) => items.write_java(w, k, s.count as u16, s.net, s.extra),
        None => items.write_stack(w, None),
    }
}

fn inventory_content(items: &Items, c: u32, slots: &[Option<Stack>]) -> Vec<u8> {
    proto::packet(INVENTORY_CONTENT, |w| {
        w.var_u32(c).var_u32(slots.len() as u32);
        for s in slots {
            write_slot(items, w, *s);
        }
        w.u8(0).bool(false); // container name: ANVIL_INPUT, no dynamic id (as Geyser leaves it)
        items.write_stack(w, None); // storage item
    })
}

fn read_req_slot(r: &mut Reader) -> Res<ReqSlot> {
    let slot_type = r.u8()?;
    if r.bool()? {
        r.u32_le()?; // dynamic container id
    }
    let slot = r.u8()?;
    r.u32_le()?; // stack network id
    Ok(ReqSlot { slot_type, slot })
}

/// ItemStackRequest (26.40–26.70): the requests in one packet.
pub fn read_requests(v: Version, body: &[u8]) -> Res<Vec<Request>> {
    let mut r = Reader::new(body);
    let mut out = Vec::new();
    for _ in 0..r.var_u32()?.min(64) {
        let (req, whole) = read_request(v, &mut r)?;
        out.push(req);
        if !whole {
            break;
        }
    }
    Ok(out)
}

/// One request (in ItemStackRequest, or the one PlayerAuthInput carries since 26.60: moves in
/// the inventory screen come that way). `false`: an action the bridge cannot read ended it,
/// and the rest of the packet is lost.
pub fn read_request(v: Version, r: &mut Reader) -> Res<(Request, bool)> {
    let (results, non_implemented) = if v.at_least(2225) { (18, 17) } else { (17, 16) };
    let r = &mut *r;
    {
        let id = r.var_i32()?;
        let mut actions = Vec::new();
        for _ in 0..r.var_u32()?.min(64) {
            let kind = r.var_u32()?;
            r.u8()?; // the type again, as a byte
            let a = match kind {
                0 | 1 => {
                    let count = r.u8()?;
                    let (from, to) = (read_req_slot(r)?, read_req_slot(r)?);
                    if kind == 0 { ReqAction::Take { count, from, to } } else { ReqAction::Place { count, from, to } }
                }
                2 => ReqAction::Swap { a: read_req_slot(r)?, b: read_req_slot(r)? },
                3 => {
                    let count = r.u8()?;
                    let from = read_req_slot(r)?;
                    r.bool()?; // randomly
                    ReqAction::Drop { count, from }
                }
                4 | 5 => {
                    let count = r.u8()?;
                    let from = read_req_slot(r)?;
                    if kind == 4 { ReqAction::Destroy { count, from } } else { ReqAction::Consume { count, from } }
                }
                6 => {
                    r.u8()?; // CREATE: the result slot
                    ReqAction::Other(kind)
                }
                7 => ReqAction::Other(kind), // LAB_TABLE_COMBINE
                8 => ReqAction::Beacon { primary: r.var_i32()?, secondary: r.var_i32()? },
                // Before this was read, the whole PlayerAuthInput after it was dropped with it:
                // the BLOCK_PREDICT_DESTROY of every block dug with a tool never reached Java.
                9 => {
                    let hotbar = r.var_i32()?;
                    let durability = r.var_i32()?;
                    r.u32_le()?; // stack network id
                    ReqAction::MineBlock { hotbar, durability }
                }
                10 => ReqAction::CraftRecipe { net: r.var_u32()?, times: r.u8()? },
                11 => {
                    let (net, times) = (r.var_u32()?, r.u8()?);
                    // The ingredients the client means (each: descriptor, count): the Consume
                    // actions that follow say where they come from.
                    for _ in 0..r.var_u32()?.min(64) {
                        let descriptor = r.var_u32()?;
                        r.u8()?;
                        match descriptor {
                            0 => {}
                            1 => {
                                r.string()?;
                                r.var_i32()?;
                            }
                            2 => {
                                r.string()?;
                                r.u16_le()?;
                            }
                            3 => {
                                r.string()?;
                            }
                            k => {
                                actions.push(ReqAction::Other(k));
                                return Ok((Request { id, actions, filters: Vec::new() }, false));
                            }
                        }
                        r.u16_le()?;
                    }
                    ReqAction::CraftAuto { net, times }
                }
                12 => ReqAction::CraftCreative { net: r.var_u32()?, count: r.u8()? },
                13 => ReqAction::CraftOptional { net: r.var_u32()?, filter: r.u32_le()? },
                14 => {
                    r.u32_le()?; // CRAFT_REPAIR_AND_DISENCHANT: recipe, times, cost
                    r.u8()?;
                    r.var_i32()?;
                    ReqAction::Grindstone
                }
                15 => {
                    let pattern = r.string()?; // CRAFT_LOOM: pattern, times
                    r.u8()?;
                    ReqAction::Loom { pattern }
                }
                16 if v.at_least(2225) => {
                    r.string()?; // CRAFT_DISC_PRESS
                    r.u8()?;
                    ReqAction::Other(kind)
                }
                k if k == results => {
                    for _ in 0..r.var_u32()?.min(64) {
                        let descriptor = r.var_u32()?;
                        r.u8()?;
                        if descriptor != 0 {
                            r.string()?;
                            r.var_i32()?;
                        }
                        r.u16_le()?;
                        r.var_u32()?;
                        r.var_bytes()?;
                    }
                    r.u8()?;
                    ReqAction::CraftResults
                }
                k if k == non_implemented => ReqAction::Other(k),
                // Anything else: the rest of this request cannot be read; refuse it whole.
                k => {
                    actions.push(ReqAction::Other(k));
                    return Ok((Request { id, actions, filters: Vec::new() }, false));
                }
            };
            actions.push(a);
        }
        let mut filters = Vec::new();
        for _ in 0..r.var_u32()?.min(64) {
            filters.push(r.string()?);
        }
        r.u32_le()?; // text processing origin
        Ok((Request { id, actions, filters }, true))
    }
}

/// The answer to one request: refused, or done with the new state of the places it changed.
pub fn stack_response(v: Version, items: &Items, inv: &Inventory, id: i32, applied: Option<&Applied>) -> Vec<u8> {
    proto::packet(ITEM_STACK_RESPONSE, |w| {
        w.var_u32(1);
        w.u8(if applied.is_some() { 0 } else { 1 });
        w.var_i32(id);
        let older = !v.at_least(2193);
        let Some(applied) = applied else {
            if older {
                w.bool(true);
            }
            w.bool(false);
            return;
        };
        if older {
            w.bool(true);
        }
        // Group the places by the slot type the client calls them.
        let mut groups: Vec<(u8, Vec<(u8, Option<Stack>)>)> = Vec::new();
        for &p in &applied.places {
            let Some((t, slot)) = inv.bedrock_slot(p) else { continue };
            match groups.iter_mut().find(|g| g.0 == t) {
                Some(g) => g.1.push((slot, inv.get(p))),
                None => groups.push((t, vec![(slot, inv.get(p))])),
            }
        }
        w.bool(!groups.is_empty());
        if groups.is_empty() {
            return;
        }
        w.var_u32(groups.len() as u32);
        for (t, slots) in groups {
            w.u8(t).bool(false); // container name, no dynamic id
            w.var_u32(slots.len() as u32);
            for (slot, s) in slots {
                let s = s.filter(|s| items.bedrock(s.java).is_some());
                w.u8(slot).u8(slot).u8(s.map_or(0, |s| s.count));
                if older {
                    w.bool(true);
                }
                let net = s.map_or(0, |s| s.net);
                w.bool(net > 0);
                if net > 0 {
                    w.var_i32(net);
                }
                w.string(""); // custom name
                w.bool(false); // filtered custom name
                // The wear the client should show (Geyser: 0 reads as undamaged).
                w.var_i32(s.map_or(0, |s| damage_of(s.extra)));
            }
        }
    })
}

/// MobEquipment from the client: the hotbar slot it selected.
pub fn read_mob_equipment(body: &[u8]) -> Res<u8> {
    let mut r = Reader::new(body);
    r.var_u64()?;
    r.u16_le()?;
    r.u16_le()?;
    r.var_u32()?;
    if r.bool()? {
        r.var_i32()?;
    }
    r.var_u32()?;
    r.var_bytes()?;
    let _inventory_slot = r.u8()?;
    let hotbar = r.u8()?;
    let container = r.u8()?;
    if container != 0 {
        return Err(Short("not the inventory"));
    }
    Ok(hotbar)
}

/// Interact: the action (6 opens the inventory).
pub fn read_interact(body: &[u8]) -> Res<u8> {
    Reader::new(body).u8()
}

/// The entity an Interact is about (its runtime id; 0: none).
pub fn read_interact_target(body: &[u8]) -> Res<u64> {
    let mut r = Reader::new(body);
    r.u8()?;
    r.var_u64()
}

/// The inventory screen, which the client opens only when the server says so.
pub fn open_inventory(at: [i32; 3]) -> Vec<u8> {
    proto::packet(CONTAINER_OPEN, |w| {
        w.u8(0).u8(0xff); // window 0, type INVENTORY (-1)
        w.var_i32(at[0]).var_i32(at[1]).var_i32(at[2]); // y is signed since 1.21.70
        w.var_i64(-1);
    })
}

/// Opens a container screen on the block at `at`.
pub fn open_container(id: u8, kind: u8, at: [i32; 3]) -> Vec<u8> {
    proto::packet(CONTAINER_OPEN, |w| {
        w.u8(id).u8(kind);
        w.var_i32(at[0]).var_i32(at[1]).var_i32(at[2]);
        w.var_i64(-1);
    })
}

/// The server closed a container.
pub fn server_close(id: u8, kind: u8) -> Vec<u8> {
    proto::packet(CONTAINER_CLOSE, |w| {
        w.u8(id).u8(kind).bool(true);
    })
}

/// ContainerClose from the client: its window id.
pub fn closed_window(body: &[u8]) -> Res<u8> {
    Reader::new(body).u8()
}

/// ContainerClose from the client: window id and type, answered with the same.
pub fn close_container(body: &[u8]) -> Res<Vec<u8>> {
    let mut r = Reader::new(body);
    let (id, kind) = (r.u8()?, r.u8()?);
    Ok(proto::packet(CONTAINER_CLOSE, |w| {
        w.u8(id).u8(kind).bool(false);
    }))
}

pub fn select_hotbar(slot: u8) -> Vec<u8> {
    proto::packet(PLAYER_HOTBAR, |w| {
        w.var_u32(slot as u32).u8(0).bool(true);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_load_for_every_version() {
        for v in proto::VERSIONS {
            let items = for_version(*v);
            assert!(items.creative.len() > 1500, "{} creative items", items.creative.len());
            // Java 1 is stone: a block item with its block.
            let stone = items.bedrock(1).expect("stone");
            assert_ne!(stone.block, 0);
            assert_eq!(items.java(stone), Some(1));
            let p = items.creative_content();
            assert!(p.len() > 10_000);
            // Most creative items come back to a Java item.
            let back = items.creative.iter().filter(|(k, _)| items.java(k).is_some()).count();
            assert!(back * 10 > items.creative.len() * 9, "{back} of {}", items.creative.len());
        }
    }

    fn slot(t: u8, s: u8) -> ReqSlot {
        ReqSlot { slot_type: t, slot: s }
    }

    #[test]
    fn creative_take_then_place() {
        let mut inv = Inventory::default();
        let take = Request {
            filters: Vec::new(),
            id: 1,
            actions: vec![
                ReqAction::CraftCreative { net: 5, count: 1 },
                ReqAction::CraftResults,
                ReqAction::Take { count: 64, from: slot(slot_type::CREATED_OUTPUT, 50), to: slot(slot_type::CURSOR, 0) },
            ],
        };
        let a = inv.apply(&take, |n| (n == 5).then_some((1, 0))).unwrap();
        assert_eq!(a.places, vec![Place::Cursor]);
        assert_eq!(inv.cursor.map(|s| (s.java, s.count)), Some((1, 64)));
        let place = Request { filters: Vec::new(), id: 2, actions: vec![ReqAction::Place { count: 64, from: slot(slot_type::CURSOR, 0), to: slot(slot_type::HOTBAR, 3) }] };
        let a = inv.apply(&place, |_| None).unwrap();
        assert_eq!(a.places, vec![Place::Inv(3), Place::Cursor]);
        assert!(inv.cursor.is_none());
        assert_eq!(Place::Inv(3).java_slot(), Some(39));
        let v = proto::VERSIONS[0];
        let items = for_version(v);
        assert!(stack_response(v, items, &inv, 2, Some(&a)).len() > 10);
        assert!(stack_response(v, items, &inv, 3, None).len() > 2);
    }

    #[test]
    fn survival_moves_become_clicks() {
        let mut inv = Inventory::default();
        inv.set_from_java(Place::Inv(0), Some((1, 10)));
        // Take 3 of 10 into the cursor: pick all up, put 7 back one by one.
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 3, from: slot(slot_type::HOTBAR, 0), to: slot(slot_type::CURSOR, 0) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.len(), 8);
        assert_eq!(clicks[0], JavaClick { slot: 36, button: 0, input: 0, changed: vec![(36, None)], carried: Some((1, 10, 0)), container: 0 });
        assert_eq!(inv.cursor.map(|s| s.count), Some(3));
        assert_eq!(inv.get(Place::Inv(0)).map(|s| s.count), Some(7));
        // All 3 into an empty main slot: one left click.
        let req = Request { filters: Vec::new(), id: 2, actions: vec![ReqAction::Place { count: 3, from: slot(slot_type::CURSOR, 0), to: slot(slot_type::INVENTORY, 9) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.len(), 1);
        assert_eq!(clicks[0].slot, 9);
        assert!(inv.cursor.is_none());
        // Swap hotbar 0 (7 of item 1) and main 9 (now 3 of item 2).
        inv.set_from_java(Place::Inv(9), Some((2, 3)));
        let req = Request { filters: Vec::new(), id: 3, actions: vec![ReqAction::Swap { a: slot(slot_type::HOTBAR, 0), b: slot(slot_type::INVENTORY, 9) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.iter().map(|c| c.slot).collect::<Vec<_>>(), vec![36, 9, 36]);
        assert_eq!(inv.get(Place::Inv(0)).map(|s| s.count), Some(3));
        assert_eq!(inv.get(Place::Inv(9)).map(|s| s.count), Some(7));
        // Creative menu in survival: refused.
        let req = Request { filters: Vec::new(), id: 4, actions: vec![ReqAction::CraftCreative { net: 1, count: 1 }] };
        assert!(inv.survival(&req).is_none());
    }

    #[test]
    fn chest_clicks_use_its_menu() {
        let mut inv = Inventory::default();
        inv.set_from_java(Place::Inv(0), Some((1, 5)));
        let (kind, layout) = window_for_menu(2).unwrap();
        inv.window = Some(Window { slots: vec![None; 27], ..Window::new(3, kind, layout) });
        assert_eq!(inv.java_slot(Place::Inv(0)), Some(54));
        assert_eq!(inv.java_slot(Place::Inv(9)), Some(27));
        assert_eq!(inv.from_java(3, 54), Some(Place::Inv(0)));
        // Hotbar 0 into chest slot 4: pick up, put down.
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 5, from: slot(slot_type::HOTBAR, 0), to: slot(slot_type::CURSOR, 0) }, ReqAction::Place { count: 5, from: slot(slot_type::CURSOR, 0), to: slot(slot_type::LEVEL_ENTITY, 4) }] };
        let (applied, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.iter().map(|c| (c.container, c.slot)).collect::<Vec<_>>(), vec![(3, 54), (3, 4)]);
        assert_eq!(inv.get(Place::Win(4)).map(|s| s.count), Some(5));
        assert!(applied.places.contains(&Place::Win(4)));
        // Armour is not in a chest menu: refused.
        let req = Request { filters: Vec::new(), id: 2, actions: vec![ReqAction::Take { count: 1, from: slot(slot_type::ARMOR, 0), to: slot(slot_type::CURSOR, 0) }] };
        assert!(inv.survival(&req).is_none());
    }

    #[test]
    fn a_double_chest_is_one_screen_of_54_slots() {
        let (kind, layout) = window_for_menu(5).unwrap();
        assert_eq!((kind, layout.len()), (0, 54));
        let inv = Inventory { window: Some(Window::new(4, kind, layout)), ..Default::default() };
        assert_eq!(inv.from_java(4, 53), Some(Place::Win(53)));
        assert_eq!(inv.from_java(4, 54), Some(Place::Inv(9)));
        assert_eq!(inv.java_slot(Place::Inv(0)), Some(81));
        assert_eq!(inv.place(slot(slot_type::LEVEL_ENTITY, 40)), Some(Place::Win(40)));
    }

    #[test]
    fn an_anvil_result_is_picked_up_from_java_slot_2() {
        const SWORD: i32 = 900;
        let (kind, layout) = window_for_menu(8).unwrap();
        assert_eq!(kind, kind::ANVIL);
        let mut inv = Inventory { window: Some(Window::new(6, kind, layout)), ..Default::default() };
        assert!(inv.window.as_ref().unwrap().in_ui());
        assert_eq!(inv.from_java(6, 0), Some(Place::Win(0)));
        assert_eq!(inv.from_java(6, 2), None); // the result: the client works it out
        assert_eq!(inv.from_java(6, 3), Some(Place::Inv(9)));
        inv.set_from_java(Place::Win(0), Some((SWORD, 1)));
        assert_eq!(inv.place(slot(slot_type::ANVIL_INPUT, 1)), Some(Place::Win(0)));
        // Renamed, then taken into hotbar 3: the result onto the cursor, then down.
        let req = Request {
            filters: vec!["Blade".into()],
            id: 7,
            actions: vec![
                ReqAction::CraftOptional { net: 1, filter: 0 },
                ReqAction::Consume { count: 1, from: slot(slot_type::ANVIL_INPUT, 1) },
                ReqAction::Take { count: 1, from: slot(slot_type::CREATED_OUTPUT, UI_RESULT), to: slot(slot_type::HOTBAR, 3) },
            ],
        };
        let (applied, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.iter().map(|c| (c.container, c.slot)).collect::<Vec<_>>(), vec![(6, 2), (6, 33)]);
        assert_eq!(inv.get(Place::Inv(3)).map(|s| s.java), Some(SWORD));
        assert_eq!(inv.get(Place::Win(0)), None);
        assert!(applied.places.contains(&Place::Inv(3)));
        // Its slots are sent into the UI container, not as InventoryContent.
        assert!(inv.window_content(for_version(proto::VERSIONS[0])).is_none());
        assert_eq!(inv.window_packets(for_version(proto::VERSIONS[0])).len(), 2);
    }

    #[test]
    fn enchanting_options_follow_javas_data_and_map_back_to_buttons() {
        let (kind, layout) = window_for_menu(13).unwrap();
        assert_eq!((kind, layout.len()), (kind::ENCHANTMENT, 2));
        let mut w = Window::new(9, kind, layout);
        // Costs 3 and 9 (the middle option missing), hints and levels.
        w.data = [3, 0, 9, 0, 1, -1, 2, 1, 0, 3];
        let mut next = 100;
        let packet = w.enchant_options(&mut || {
            next += 1;
            next
        });
        assert!(packet.is_some());
        assert_eq!(w.enchants, [101, 0, 102]);
        assert_eq!(w.enchant_button(102), Some(2));
        assert_eq!(w.enchant_button(101), Some(0));
        assert_eq!(w.enchant_button(0), None);
        assert_eq!(w.enchant_button(55), None);
        // A chest has no options.
        let (kind, layout) = window_for_menu(2).unwrap();
        assert!(Window::new(1, kind, layout).enchant_options(&mut || 1).is_none());
    }

    #[test]
    fn crafting_in_the_inventory_grid() {
        let mut inv = Inventory::default();
        inv.set_from_java(Place::Inv(0), Some((10, 1))); // one log
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        // The log into the grid's first cell.
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 1, from: s(slot_type::HOTBAR, 0), to: s(slot_type::CURSOR, 0) }, ReqAction::Place { count: 1, from: s(slot_type::CURSOR, 0), to: s(slot_type::CRAFTING_INPUT, 28) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.last().unwrap().slot, 1);
        assert_eq!(inv.get(Place::Grid(0)).map(|s| s.count), Some(1));
        // Craft 4 planks into hotbar 0: click the result, then the slot.
        let req = Request { filters: Vec::new(), id: 2, actions: vec![ReqAction::CraftRecipe { net: 7, times: 1 }, ReqAction::CraftResults, ReqAction::Consume { count: 1, from: s(slot_type::CRAFTING_INPUT, 28) }, ReqAction::Take { count: 4, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 0) }] };
        let planks = crate::recipes::Recipe { net: 7, id: "planks".into(), shape: None, inputs: vec![Some(10)], output: (20, 4), station: Default::default() };
        let (applied, clicks) = inv.survival_crafting(&req, &|net| (net == 7).then_some(&planks)).unwrap();
        assert_eq!(clicks.iter().map(|c| c.slot).collect::<Vec<_>>(), vec![0, 36]);
        assert_eq!(inv.get(Place::Inv(0)).map(|s| (s.java, s.count)), Some((20, 4)));
        assert!(inv.get(Place::Grid(0)).is_none());
        assert!(applied.places.contains(&Place::Grid(0)));
        // An unknown recipe is refused.
        let req = Request { filters: Vec::new(), id: 3, actions: vec![ReqAction::CraftRecipe { net: 99, times: 1 }, ReqAction::Take { count: 4, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::CURSOR, 0) }] };
        assert!(inv.survival_crafting(&req, &|_| None).is_none());
    }

    /// The recipe book: a crafting table's recipe filled into the inventory grid from where the
    /// client says, then crafted into the hotbar.
    #[test]
    fn recipe_book_fills_the_grid() {
        let mut inv = Inventory::default();
        inv.set_from_java(Place::Inv(3), Some((20, 4))); // four planks
        let table = crate::recipes::Recipe { net: 7, id: "table".into(), shape: Some((2, 2)), inputs: vec![Some(20); 4], output: (30, 1), station: Default::default() };
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let mut actions = vec![ReqAction::CraftAuto { net: 7, times: 1 }, ReqAction::CraftResults];
        actions.extend((0..4).map(|_| ReqAction::Consume { count: 1, from: s(slot_type::HOTBAR, 3) }));
        actions.push(ReqAction::Take { count: 1, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 4) });
        let req = Request { filters: Vec::new(), id: 1, actions };
        let (applied, clicks) = inv.survival_crafting(&req, &|net| (net == 7).then_some(&table)).unwrap();
        // Each plank into its cell (Java slots 1-4), then the result (0) into hotbar 4 (40).
        let into: Vec<i16> = clicks.iter().filter(|c| (1..=4).contains(&c.slot) && c.carried.is_none()).map(|c| c.slot).collect();
        assert_eq!(into, vec![1, 2, 3, 4]);
        assert_eq!(clicks.iter().rev().take(2).map(|c| c.slot).collect::<Vec<_>>(), vec![40, 0]);
        assert_eq!(inv.get(Place::Inv(4)).map(|s| (s.java, s.count)), Some((30, 1)));
        assert!(inv.get(Place::Inv(3)).is_none() && inv.cursor.is_none());
        assert!((0..4).all(|i| inv.get(Place::Grid(i)).is_none()));
        assert!(applied.places.contains(&Place::Inv(3)));
        // Not into a grid that holds something.
        inv.set_from_java(Place::Inv(3), Some((20, 4)));
        inv.set_from_java(Place::Grid(0), Some((20, 1)));
        assert!(inv.survival_crafting(&req, &|net| (net == 7).then_some(&table)).is_none());
    }

    /// The stonecutter, grindstone, smithing table, loom and cartography table: Java's slots in
    /// order, and taking the result clicks Java's result slot.
    #[test]
    fn work_blocks_take_their_result_from_java() {
        for (menu, kind, n, result) in [(15, kind::GRINDSTONE, 3, 2), (18, kind::LOOM, 4, 3), (21, kind::SMITHING, 4, 3), (23, kind::CARTOGRAPHY, 3, 2), (24, kind::STONECUTTER, 2, 1)] {
            let (k, layout) = window_for_menu(menu).unwrap();
            assert_eq!((k, layout.len()), (kind, n), "menu {menu}");
            let w = Window::new(5, k, layout);
            assert!(w.in_ui() && w.java_result());
            assert_eq!(w.result_slot(), Some(result));
        }
        let (k, layout) = window_for_menu(24).unwrap();
        let mut inv = Inventory { window: Some(Window::new(5, k, layout)), ..Default::default() };
        inv.set_from_java(Place::Win(0), Some((1, 3))); // three stone
        let slab = crate::recipes::Recipe { net: 3, id: "slab".into(), shape: None, inputs: vec![Some(1)], output: (40, 2), station: crate::recipes::Station::Stonecutter(0) };
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let req = Request {
            filters: Vec::new(),
            id: 1,
            actions: vec![
                ReqAction::CraftRecipe { net: 3, times: 1 },
                ReqAction::CraftResults,
                ReqAction::Consume { count: 1, from: s(slot_type::STONECUTTER_INPUT, 3) },
                ReqAction::Take { count: 2, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 0) },
            ],
        };
        let (_, clicks) = inv.survival_crafting(&req, &|net| (net == 3).then_some(&slab)).unwrap();
        // The result (1), then hotbar 0: after the stonecutter's 2 slots and 27 inventory ones.
        assert_eq!(clicks.iter().map(|c| c.slot).collect::<Vec<_>>(), vec![1, 29]);
        assert_eq!(inv.get(Place::Inv(0)).map(|s| (s.java, s.count)), Some((40, 2)));
        assert_eq!(inv.get(Place::Win(0)).map(|s| s.count), Some(2));
        // The grindstone: no recipe; the item comes back (Java takes the enchantments off).
        let (k, layout) = window_for_menu(15).unwrap();
        let mut inv = Inventory { window: Some(Window::new(6, k, layout)), ..Default::default() };
        inv.set_from_java(Place::Win(0), Some((1045, 1)));
        let req = Request {
            filters: Vec::new(),
            id: 2,
            actions: vec![ReqAction::Grindstone, ReqAction::CraftResults, ReqAction::Take { count: 1, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::CURSOR, 0) }],
        };
        let (_, clicks) = inv.survival(&req).unwrap();
        assert_eq!(clicks.iter().map(|c| c.slot).collect::<Vec<_>>(), vec![2]);
        assert_eq!(inv.cursor.map(|s| s.java), Some(1045));
        assert!(inv.get(Place::Win(0)).is_none());
    }

    /// A beacon's powers go to Java only as Java would take them for its levels.
    #[test]
    fn beacon_powers_follow_the_levels() {
        let (k, layout) = window_for_menu(9).unwrap();
        let mut w = Window::new(3, k, layout);
        assert!(w.in_ui());
        w.data[0] = 1;
        assert_eq!(w.beacon_powers(1, 0), Some((Some(0), None)), "speed at level 1");
        assert_eq!(w.beacon_powers(5, 0), None, "strength needs 3");
        assert_eq!(w.beacon_powers(0, 0), None, "no primary");
        w.data[0] = 4;
        assert_eq!(w.beacon_powers(5, 10), Some((Some(4), Some(9))), "strength and regeneration");
        assert_eq!(w.beacon_powers(10, 0), None, "regeneration is no primary");
        assert_eq!(w.beacon_powers(1, 3), None, "a secondary of another level");
        assert_eq!(w.beacon_powers(1, 1), Some((Some(0), Some(0))), "speed II");
    }

    /// Mount screens: a horse's saddle and armour, a donkey's saddle and chest (its hidden
    /// armour slot out of reach), a llama's carpet.
    #[test]
    fn mount_screens_follow_the_animal() {
        let (w, open) = mount_window(4, 0, 99, 67);
        assert_eq!(w.layout, vec![(&[slot_type::HORSE_EQUIP][..], 0), (&[slot_type::HORSE_EQUIP][..], 1)]);
        assert!(!w.in_ui() && open.len() > 50);
        let (w, _) = mount_window(4, 5, 99, mount::DONKEY);
        assert_eq!(w.layout.len(), 17);
        assert_eq!(w.layout[1].0, &[] as &[u8]);
        assert_eq!(w.layout[2], (&[slot_type::LEVEL_ENTITY][..], 1));
        let mut inv = Inventory { window: Some(w), ..Default::default() };
        assert_eq!(inv.place(ReqSlot { slot_type: slot_type::LEVEL_ENTITY, slot: 1 }), Some(Place::Win(2)));
        assert_eq!(inv.place(ReqSlot { slot_type: slot_type::HORSE_EQUIP, slot: 0 }), Some(Place::Win(0)));
        inv.set_from_java(Place::Win(2), Some((1, 5)));
        let content = inv.window_content(for_version(proto::version(2225).unwrap())).unwrap();
        assert!(content.len() > 17);
        let (w, _) = mount_window(4, 3, 99, mount::LLAMA);
        assert_eq!(w.layout[1], (&[slot_type::HORSE_EQUIP][..], 0));
        assert_eq!(w.layout.len(), 11);
    }

    /// Book edits as Geyser applies them, read from the wire.
    #[test]
    fn books_take_their_edits() {
        let pages = edit_book(Vec::new(), &BookEdit::Replace { page: 2, text: "three".into() }).unwrap();
        assert_eq!(pages, ["", "", "three"]);
        let pages = edit_book(pages, &BookEdit::Add { page: 0, text: "one".into() }).unwrap();
        assert_eq!(pages, ["one", "", "", "three"]);
        let pages = edit_book(pages, &BookEdit::Swap { page: 0, other: 3 }).unwrap();
        assert_eq!(pages, ["three", "", "", "one"]);
        let pages = edit_book(pages, &BookEdit::Delete { page: 3 }).unwrap();
        assert_eq!(pages, ["three"], "empty pages at the end go");
        assert!(edit_book(pages.clone(), &BookEdit::Sign { title: "x".repeat(33) }).is_none());
        assert!(edit_book(pages, &BookEdit::Replace { page: 100, text: String::new() }).is_none());
        let body = proto::packet(BOOK_EDIT, |w| {
            w.var_i32(0).var_u32(1).var_i32(4).string("hi").string("");
        });
        let mut r = Reader::new(&body);
        r.var_u32().unwrap();
        assert_eq!(read_book_edit(r.rest()).unwrap(), BookEdit::Add { page: 4, text: "hi".into() });
        let extra = with_pages(0, &["a".into(), "b".into()]);
        assert_eq!(book_pages(extra), ["a", "b"]);
        assert_eq!(with_pages(extra, &[]), 0);
    }

    /// Lecterns: Java's has_book from the state, and a block entity carrying the book.
    #[test]
    fn lecterns_hold_their_books() {
        let first = (0..40000).find(|&s| crate::palette::java_lectern(s).is_some()).expect("lectern states");
        let books: Vec<bool> = (first..first + 16).map(|s| crate::palette::java_lectern(s).unwrap()).collect();
        assert_eq!(&books[..4], &[true, true, false, false]);
        assert_eq!(crate::palette::java_lectern(first + 16), None);
        let open = crate::world::lectern_entity([1, -2, 3], Some(crate::world::closed_book()), 1, 3);
        let closed = crate::world::lectern_entity([1, -2, 3], None, 0, 0);
        assert!(open.len() > closed.len() + 40);
        assert_eq!(read_lectern_update(&[2, 6, 1, 2, 3]).unwrap(), 2);
    }

    /// A crafter's toggle as the client sends it, and its disabled slots as a mask.
    #[test]
    fn crafter_slots_toggle() {
        let mut body = vec![0u8; 12];
        body.extend([3, 1]);
        assert_eq!(read_crafter_toggle(&body).unwrap(), (3, true));
        body[12] = 9;
        assert!(read_crafter_toggle(&body).is_err());
        let (k, layout) = window_for_menu(7).unwrap();
        assert_eq!((k, layout.len()), (kind::CRAFTER, 9));
        let off = crafter_entity([0, 0, 0], &[1, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        let on = crafter_entity([0, 0, 0], &[0; 10]);
        assert_eq!(off.len(), on.len());
        assert_ne!(off, on);
    }

    /// Every screen the bridge fakes a block for has that block in each palette, the chest
    /// facing north (the pair runs along x), and a clicked block holds only its own screens.
    #[test]
    fn fake_screen_blocks_exist() {
        let north = [("minecraft:cardinal_direction", Tag::String("north".into()))];
        for v in [2168, 2193, 2225] {
            let r = crate::palette::for_version(proto::version(v).unwrap());
            for kind in 0..40 {
                if let Some(block) = screen_block(kind) {
                    assert!(r.block(block, &[]).is_some(), "{block} on {v}");
                }
            }
            assert!(r.block("minecraft:chest", &north).is_some(), "a north chest on {v}");
        }
        assert!(screen_fits(kind::CONTAINER, "minecraft:trapped_chest"));
        assert!(screen_fits(kind::CONTAINER, "minecraft:red_shulker_box"));
        assert!(!screen_fits(kind::CONTAINER, "minecraft:oak_sign"));
        assert!(screen_fits(kind::FURNACE, "minecraft:lit_furnace"));
        assert!(!screen_fits(kind::FURNACE, "minecraft:blast_furnace"));
        assert!(screen_fits(kind::ANVIL, "minecraft:damaged_anvil"));
        assert!(screen_fits(kind::WORKBENCH, "minecraft:crafting_table"));
        assert!(!screen_fits(kind::WORKBENCH, "minecraft:stone"));
        assert!(crate::palette::keeps_block_entity("minecraft:oak_hanging_sign"));
        assert!(!crate::palette::keeps_block_entity("minecraft:air"));
        assert_eq!(crate::palette::java_block_name(0), Some("minecraft:air"));
    }

    /// Signs: Bedrock's text split into Java's lines as Geyser does, network NBT read back, and
    /// a sign's block entity with its lines cut to the sign's width.
    #[test]
    fn signs_go_both_ways() {
        use crate::world::{SignSide, SignText, read_block_entity, sign_entity, sign_lines};
        assert_eq!(sign_lines("one\ntwo", false), ["one", "two", "", ""]);
        let long = "aaaa bbbb cccc dddd eeee ffff";
        let lines = sign_lines(long, false);
        assert_eq!(lines[0], "aaaa bbbb cccc", "wrapped at a word");
        assert_eq!(lines[1], "dddd eeee ffff");
        assert_eq!(sign_lines("1\n2\n3\n4\n5", false), ["1", "2", "3", "4"]);
        let text = SignText {
            hanging: false,
            front: SignSide { lines: ["hello".into(), "x".repeat(40), String::new(), String::new()], color: "red".into(), glowing: true },
            back: SignSide::default(),
            waxed: true,
        };
        let packet = sign_entity([1, -5, 2], &text);
        let mut r = Reader::new(&packet);
        r.var_u32().unwrap();
        let (pos, tag) = read_block_entity(r.rest()).unwrap();
        assert_eq!(pos, [1, -5, 2]);
        assert_eq!(tag.get("id").and_then(Tag::as_str), Some("Sign"));
        let front = tag.get("FrontText").unwrap();
        assert_eq!(front.get("Text").and_then(Tag::as_str), Some(format!("hello\n{}", "x".repeat(14)).as_str()), "cut at 90 wide");
        assert_eq!(front.get("IgnoreLighting"), Some(&Tag::Byte(1)));
        assert_eq!(front.get("SignTextColor"), Some(&Tag::Int((11546150u32 | 0xff00_0000) as i32)));
        assert_eq!(tag.get("IsWaxed"), Some(&Tag::Byte(1)));
        assert_eq!(tag.get("BackText").and_then(|b| b.get("Text")).and_then(Tag::as_str), Some(""));
    }

    /// Boss bars carry the player's id only before 26.50; titles and particles read as written.
    #[test]
    fn boss_bars_and_titles_are_laid_out_per_version() {
        let old = crate::world::boss_event(proto::version(2168).unwrap(), 7, 0, "Boss", 0.5, 2, 1);
        let new = crate::world::boss_event(proto::version(2193).unwrap(), 7, 0, "Boss", 0.5, 2, 1);
        assert_eq!(old.len(), new.len() + 1, "the player's id (0, one byte)");
        let title = crate::world::set_title(2, "Hi", [10, 70, 20]);
        let mut r = Reader::new(&title);
        r.var_u32().unwrap();
        assert_eq!((r.var_i32().unwrap(), r.string().unwrap(), r.var_i32().unwrap()), (2, "Hi".to_string(), 10));
        let particle = crate::world::spawn_particle(0, [1.0, 2.0, 3.0], "minecraft:large_explosion");
        assert!(particle.ends_with(&[0]), "no molang variables");
    }

    /// Java's particles map to Bedrock's by registry id, spread around the point.
    #[test]
    fn particles_are_spread_as_java_asks() {
        assert_eq!(crate::world::java_particle(0), Some("minecraft:villager_angry"));
        assert_eq!(crate::world::java_particle(1), None, "block: drawn by Geyser itself");
        assert_eq!(crate::world::java_particle(9999), None);
        let mut seed = 1;
        let one = crate::world::java_particles(0, "minecraft:heart_particle", [0.0; 3], [1.0; 3], 0, &mut seed);
        assert_eq!(one.len(), 1);
        let many = crate::world::java_particles(0, "minecraft:heart_particle", [0.0; 3], [1.0; 3], 100, &mut seed);
        assert_eq!(many.len(), 16, "capped");
        assert_ne!(many[0], many[1], "spread");
    }

    /// Note blocks' notes from Java's states.
    #[test]
    fn note_blocks_know_their_note() {
        let first = (0..40000).find(|&s| crate::palette::java_note(s).is_some()).expect("note block states");
        assert_eq!(crate::palette::java_note(first), Some(0));
        assert_eq!(crate::palette::java_note(first + 2), Some(1));
        assert_eq!(crate::palette::java_note(first + 49), Some(24));
        assert_eq!(crate::palette::java_note(first + 50), Some(0), "the next instrument");
        assert_eq!(crate::palette::java_note(first + 1350), None);
        assert_eq!(crate::palette::java_block_name(first), Some("minecraft:noteblock"));
    }

    /// Paintings hang where Geyser hangs them, by Bedrock's motive.
    #[test]
    fn paintings_hang_as_geyser_hangs_them() {
        // Java sends a painting at its block's corner.
        let p = crate::world::add_painting(5, "minecraft:skull_and_roses", 3, [10.0, 64.0, 3.0]).unwrap();
        let mut r = Reader::new(&p);
        r.var_u32().unwrap();
        assert_eq!((r.var_i64().unwrap(), r.var_u64().unwrap()), (5, 5));
        let at = [r.f32_le().unwrap(), r.f32_le().unwrap(), r.f32_le().unwrap()];
        assert_eq!(at, [11.0, 65.0, 3.03125], "a 2x2 facing south");
        assert_eq!((r.var_i32().unwrap(), r.string().unwrap()), (0, "SkullAndRoses".to_string()));
        assert!(crate::world::add_painting(5, "mod:custom", 3, [0.0; 3]).is_none());
    }

    #[test]
    fn requests_read() {
        for v in proto::VERSIONS {
            let mut w = Writer::new();
            w.var_u32(1).var_i32(-3).var_u32(2);
            w.var_u32(12).u8(12).var_u32(7).u8(1);
            w.var_u32(0).u8(0).u8(64);
            for (t, s) in [(slot_type::CREATED_OUTPUT, 50), (slot_type::HOTBAR, 2)] {
                w.u8(t).bool(false).u8(s).u32_le(0);
            }
            w.var_u32(0).u32_le(u32::MAX);
            let reqs = read_requests(*v, &w.buf).unwrap();
            assert_eq!(
                reqs,
                vec![Request {
                    filters: Vec::new(),
                    id: -3,
                    actions: vec![
                        ReqAction::CraftCreative { net: 7, count: 1 },
                        ReqAction::Take { count: 64, from: slot(slot_type::CREATED_OUTPUT, 50), to: slot(slot_type::HOTBAR, 2) }
                    ]
                }]
            );
        }
    }

    #[test]
    fn worn_enchanted_tools_and_potions_keep_their_components_both_ways() {
        use horizon_protocol::item::{Component, Stack as JavaStack, component};
        let v = proto::VERSIONS[2];
        let it = for_version(v);
        let r = palette::for_version(v);
        let bedrock = |name: &str| r.items.iter().find(|i| i.name == name).unwrap().id;
        let java = |id: i16| it.java.iter().position(|k| k.as_ref().is_some_and(|k| k.id == id)).unwrap() as i32;
        let pick = java(bedrock("minecraft:diamond_pickaxe"));
        let efficiency = java_enchantment_id("efficiency").unwrap();
        let mut tool = JavaStack::new(pick, 1);
        tool.added.push((component::DAMAGE, Component::Int(37)));
        tool.added.push((component::ENCHANTMENTS, Component::Enchantments(vec![(efficiency, 5)])));
        let extra = patch::intern(&tool);
        assert_ne!(extra, 0);
        assert_eq!(patch::intern(&JavaStack { count: 1, ..tool.clone() }), extra, "the same components, the same id");
        let k = it.bedrock(pick).unwrap();
        let (aux, nbt) = it.bedrock_look(k, extra);
        assert_eq!(aux, k.damage);
        let tag = nbt::read_le(&nbt.unwrap()).unwrap();
        assert_eq!(tag.get("Damage"), Some(&Tag::Int(37)));
        let ench = tag.get("ench").and_then(Tag::as_list).unwrap();
        assert_eq!((ench[0].get("id"), ench[0].get("lvl")), (Some(&Tag::Short(15)), Some(&Tag::Short(5))));
        assert_eq!(damage_of(extra), 37);
        // One more wear is news for the client; the same stack again is not.
        let mut inv = Inventory::default();
        assert!(inv.set_java(Place::Inv(0), Some((pick, 1, extra))));
        assert!(!inv.set_java(Place::Inv(0), Some((pick, 1, extra))));
        let mut worn = tool.clone();
        worn.added[0] = (component::DAMAGE, Component::Int(38));
        assert!(inv.set_java(Place::Inv(0), Some((pick, 1, patch::intern(&worn)))));
        // A potion of swiftness (Java 13) is Bedrock's 14, and the creative menu's 14 is swiftness.
        let potion = java(bedrock("minecraft:potion"));
        let mut swift = JavaStack::new(potion, 1);
        swift.added.push((component::POTION_CONTENTS, Component::Potion { potion: Some(13), color: None, rest: Vec::new() }));
        assert_eq!(it.bedrock_look(it.bedrock(potion).unwrap(), patch::intern(&swift)).0, 14);
        let (back, back_extra) = it.java_stack_of(&Kind { id: bedrock("minecraft:potion"), damage: 14, block: 0, nbt: None }).unwrap();
        assert_eq!(back, potion);
        assert_eq!(back_extra, patch::intern(&swift));
        assert_eq!(patch::stack(potion, 3, back_extra).count, 3);
        // A creative move keeps the potion: the stack moved is the one set on Java.
        let mut inv = Inventory::default();
        inv.set_java(Place::Inv(0), Some((potion, 1, back_extra)));
        let req = Request {
            filters: Vec::new(),
            id: 1,
            actions: vec![ReqAction::Take { count: 1, from: ReqSlot { slot_type: slot_type::HOTBAR, slot: 0 }, to: ReqSlot { slot_type: slot_type::HOTBAR, slot: 1 } }],
        };
        inv.apply(&req, |_| None).unwrap();
        assert_eq!(inv.get(Place::Inv(1)).map(|s| (s.java, s.extra)), Some((potion, back_extra)));
    }
}
