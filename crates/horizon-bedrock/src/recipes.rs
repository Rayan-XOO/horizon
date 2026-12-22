//! Crafting recipes for Bedrock clients, built from the Java server's own recipe files.
//!
//! A Bedrock client only shows a crafting result for recipes the server sent it in
//! CraftingData. The bridge reads the Java data pack the server runs (`recipe/*.json` and
//! `tags/item/*.json` under `data/minecraft`, plus `registries.json` for item ids) from a
//! directory given at start, and never ships Mojang's files itself. Java stays authoritative:
//! taking the result is a click on Java's result slot, and the server decides what comes out.

use crate::items::{Items, Kind};
use crate::palette::Registry;
use crate::io::Writer;
use crate::proto::{self, Version};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub const CRAFTING_DATA: u32 = 52;

/// The most recipes one Java recipe becomes when its slots take several items.
const MAX_VARIANTS: usize = 64;

/// Where a recipe is made, and what Java needs to know to make it.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Station {
    #[default]
    Crafting,
    /// A stonecutter's: the Java recipe's place among the stonecutter recipes (registration
    /// order). Java's button is its place among those that take the input item.
    Stonecutter(u16),
    /// A smithing table's upgrade: template and addition; `inputs` holds the base.
    Smithing { template: i32, addition: i32 },
    /// Armour trims: one recipe of item tags the client knows itself (as Geyser sent before
    /// 1.21.2), with no items of its own.
    Trim,
}

/// One crafting recipe, in Java items.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    /// Bedrock's recipe network id (index + 1).
    pub net: u32,
    pub id: String,
    /// Width and height for a shaped recipe; None: shapeless.
    pub shape: Option<(u8, u8)>,
    /// Shaped: one cell per slot, row by row (None: empty). Shapeless: the ingredients.
    pub inputs: Vec<Option<i32>>,
    /// Java item and count.
    pub output: (i32, u8),
    pub station: Station,
}

/// The recipes of a Java data directory (the one holding `data/minecraft`, or that folder
/// itself), with each choice of items in a slot as its own recipe.
pub fn load(dir: &Path) -> Result<Vec<Recipe>, String> {
    let base = if dir.join("data/minecraft").is_dir() { dir.join("data/minecraft") } else { dir.to_path_buf() };
    let registries = std::fs::read_to_string(dir.join("registries.json"))
        .or_else(|_| std::fs::read_to_string(base.join("registries.json")))
        .map_err(|e| format!("registries.json: {e}"))?;
    let registries: Value = serde_json::from_str(&registries).map_err(|e| format!("registries.json: {e}"))?;
    let mut item_ids = HashMap::new();
    for (name, v) in registries["minecraft:item"]["entries"].as_object().ok_or("no minecraft:item in registries.json")? {
        if let Some(id) = v["protocol_id"].as_i64() {
            item_ids.insert(name.clone(), id as i32);
        }
    }
    let mut tags: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(entries) = std::fs::read_dir(base.join("tags/item")) {
        for e in entries.flatten() {
            let path = e.path();
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
            let values = v["values"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().or_else(|| x["id"].as_str()).map(str::to_owned)).collect()).unwrap_or_default();
            tags.insert(format!("minecraft:{name}"), values);
        }
    }
    let mut files: Vec<_> = std::fs::read_dir(base.join("recipe")).map_err(|e| format!("recipe/: {e}"))?.flatten().map(|e| e.path()).collect();
    files.sort();
    let mut out = Vec::new();
    // Stonecutter recipes so far: Java lists them in this order (path, then namespace).
    let mut cut = 0u16;
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        let id = format!("minecraft:{}", path.file_stem().and_then(|s| s.to_str()).unwrap_or("recipe"));
        let stonecutting = v["type"] == "minecraft:stonecutting";
        for r in parse(&id, &v, &item_ids, &tags) {
            if r.station == Station::Trim && out.iter().any(|o: &Recipe| o.station == Station::Trim) {
                continue; // one is enough: it covers every template
            }
            let station = if stonecutting { Station::Stonecutter(cut) } else { r.station.clone() };
            out.push(Recipe { net: out.len() as u32 + 1, station, ..r });
        }
        cut += u16::from(stonecutting);
    }
    Ok(out)
}

/// The items an ingredient stands for: an item, a `#tag`, or a list of those.
fn ingredient(v: &Value, ids: &HashMap<String, i32>, tags: &HashMap<String, Vec<String>>) -> Vec<i32> {
    fn names(v: &Value, tags: &HashMap<String, Vec<String>>, out: &mut Vec<String>, depth: u8) {
        match v {
            Value::String(s) => match s.strip_prefix('#') {
                Some(tag) if depth < 8 => {
                    for t in tags.get(tag).into_iter().flatten() {
                        names(&Value::String(t.clone()), tags, out, depth + 1);
                    }
                }
                Some(_) => {}
                None => out.push(s.clone()),
            },
            Value::Array(a) => a.iter().for_each(|x| names(x, tags, out, depth)),
            Value::Object(o) => {
                if let Some(x) = o.get("item").or_else(|| o.get("id")) {
                    names(x, tags, out, depth);
                } else if let Some(t) = o.get("tag").and_then(|t| t.as_str()) {
                    names(&Value::String(format!("#{t}")), tags, out, depth);
                }
            }
            _ => {}
        }
    }
    let mut n = Vec::new();
    names(v, tags, &mut n, 0);
    let mut out: Vec<i32> = n.iter().filter_map(|s| ids.get(s).copied()).collect();
    out.dedup();
    out
}

/// One Java recipe as Bedrock-sized recipes: every key (shaped) or ingredient (shapeless) with
/// several items becomes one recipe per item, up to `MAX_VARIANTS` in all.
fn parse(id: &str, v: &Value, ids: &HashMap<String, i32>, tags: &HashMap<String, Vec<String>>) -> Vec<Recipe> {
    if v["type"] == "minecraft:smithing_trim" {
        return vec![Recipe { net: 0, id: "minecraft:smithing_armor_trim".into(), shape: None, inputs: Vec::new(), output: (0, 1), station: Station::Trim }];
    }
    let Some(result) = v["result"]["id"].as_str().or_else(|| v["result"]["item"].as_str()).or_else(|| v["result"].as_str()) else { return Vec::new() };
    let Some(&out_item) = ids.get(result) else { return Vec::new() };
    let count = v["result"]["count"].as_u64().unwrap_or(1).clamp(1, 64) as u8;
    // Choices: one list of items per variable part, and how to lay them out.
    let (choices, layout, shape): (Vec<Vec<i32>>, Vec<Option<usize>>, Option<(u8, u8)>) = match v["type"].as_str() {
        Some("minecraft:crafting_shaped") => {
            let Some(pattern) = v["pattern"].as_array() else { return Vec::new() };
            let rows: Vec<Vec<char>> = pattern.iter().filter_map(|r| r.as_str()).map(|r| r.chars().collect()).collect();
            let (h, w) = (rows.len(), rows.iter().map(Vec::len).max().unwrap_or(0));
            if h == 0 || w == 0 || h > 3 || w > 3 {
                return Vec::new();
            }
            let mut keys: Vec<char> = Vec::new();
            let mut choices = Vec::new();
            let mut layout = Vec::new();
            for row in &rows {
                for x in 0..w {
                    let c = row.get(x).copied().unwrap_or(' ');
                    if c == ' ' {
                        layout.push(None);
                        continue;
                    }
                    let k = match keys.iter().position(|&k| k == c) {
                        Some(k) => k,
                        None => {
                            let items = ingredient(&v["key"][c.to_string()], ids, tags);
                            if items.is_empty() {
                                return Vec::new();
                            }
                            keys.push(c);
                            choices.push(items);
                            keys.len() - 1
                        }
                    };
                    layout.push(Some(k));
                }
            }
            (choices, layout, Some((w as u8, h as u8)))
        }
        Some("minecraft:crafting_shapeless") => {
            let Some(list) = v["ingredients"].as_array() else { return Vec::new() };
            let choices: Vec<Vec<i32>> = list.iter().map(|i| ingredient(i, ids, tags)).collect();
            if choices.is_empty() || choices.len() > 9 || choices.iter().any(Vec::is_empty) {
                return Vec::new();
            }
            let layout = (0..choices.len()).map(Some).collect();
            (choices, layout, None)
        }
        Some("minecraft:stonecutting") => {
            let items = ingredient(&v["ingredient"], ids, tags);
            if items.is_empty() {
                return Vec::new();
            }
            (vec![items], vec![Some(0)], None)
        }
        // Template, base, addition; made into Station::Smithing below.
        Some("minecraft:smithing_transform") => {
            let choices: Vec<Vec<i32>> = ["template", "base", "addition"].iter().map(|k| ingredient(&v[*k], ids, tags)).collect();
            if choices.iter().any(Vec::is_empty) {
                return Vec::new();
            }
            (choices, vec![Some(0), Some(1), Some(2)], None)
        }
        _ => return Vec::new(),
    };
    let smithing = v["type"] == "minecraft:smithing_transform";
    // Every combination, the later parts varying fastest, until MAX_VARIANTS.
    let mut picks = vec![0usize; choices.len()];
    let mut out = Vec::new();
    loop {
        let inputs: Vec<Option<i32>> = layout.iter().map(|k| k.map(|k| choices[k][picks[k]])).collect();
        let (inputs, station) = match inputs[..] {
            [Some(template), base, Some(addition)] if smithing => (vec![base], Station::Smithing { template, addition }),
            _ => (inputs, Station::Crafting),
        };
        out.push(Recipe { net: 0, id: format!("{id}_{}", out.len()), shape, inputs, output: (out_item, count), station });
        if out.len() >= MAX_VARIANTS {
            break;
        }
        let mut i = choices.len();
        loop {
            if i == 0 {
                return out;
            }
            i -= 1;
            picks[i] += 1;
            if picks[i] < choices[i].len() {
                break;
            }
            picks[i] = 0;
        }
    }
    out
}

/// CraftingData (26.40+) with the recipes whose items all exist on this Bedrock version.
pub fn crafting_data(recipes: &[Recipe], items: &Items, r: &Registry) -> Vec<u8> {
    let names: HashMap<i16, &str> = r.items.iter().map(|i| (i.id, i.name.as_str())).collect();
    let kind = |java: i32| -> Option<(&Kind, &str)> {
        let k = items.bedrock(java)?;
        Some((k, names.get(&k.id)?))
    };
    let mut shaped = Writer::new();
    let mut shapeless = Writer::new();
    let mut smithing = Writer::new();
    let mut trims = Writer::new();
    let (mut n_shaped, mut n_shapeless, mut n_smithing, mut n_trims) = (0u32, 0u32, 0u32, 0u32);
    let descriptor = |w: &mut Writer, k: &Kind, name: &str| {
        w.var_u32(1).string("name").string(name).var_i32(k.damage as i32).var_i32(1);
    };
    'recipes: for rec in recipes {
        match rec.station {
            Station::Trim => {
                // ITEM_TAG descriptors: template, base, addition.
                trims.string(&rec.id);
                for tag in ["minecraft:trim_templates", "minecraft:trimmable_armors", "minecraft:trim_materials"] {
                    trims.var_u32(1).string("item_tag").string(tag).var_i32(32767).var_i32(1);
                }
                trims.string("smithing_table").var_u32(rec.net);
                n_trims += 1;
                continue;
            }
            Station::Smithing { template, addition } => {
                let (Some(out), Some(t), Some(b), Some(a)) = (kind(rec.output.0), kind(template), rec.inputs.first().copied().flatten().and_then(kind), kind(addition)) else { continue };
                smithing.string(&rec.id);
                for (k, name) in [t, b, a] {
                    descriptor(&mut smithing, k, name);
                }
                items.write_instance_count(&mut smithing, out.0, rec.output.1 as u16);
                smithing.string("smithing_table").var_u32(rec.net);
                n_smithing += 1;
                continue;
            }
            Station::Crafting | Station::Stonecutter(_) => {}
        }
        let Some((out, _)) = kind(rec.output.0) else { continue };
        let mut inputs = Vec::with_capacity(rec.inputs.len());
        for i in &rec.inputs {
            match i {
                None => inputs.push(None),
                Some(java) => match kind(*java) {
                    Some(k) => inputs.push(Some(k)),
                    None => continue 'recipes,
                },
            }
        }
        let w = if rec.shape.is_some() { &mut shaped } else { &mut shapeless };
        w.string(&rec.id);
        if let Some((width, height)) = rec.shape {
            w.var_i32(width as i32).var_i32(height as i32);
        }
        w.var_u32(inputs.len() as u32);
        for i in &inputs {
            match i {
                None => {
                    w.var_u32(0).var_i32(32767).var_i32(0); // empty descriptor, no count
                }
                Some((k, name)) => descriptor(w, k, name),
            }
        }
        w.var_u32(1);
        items.write_instance_count(w, out, rec.output.1 as u16);
        w.i64_le(rec.net as i64).i64_le(0x4842_5243_5250_0000); // a stable uuid per recipe
        w.string(if matches!(rec.station, Station::Stonecutter(_)) { "stonecutter" } else { "crafting_table" });
        w.var_i32(0); // priority
        if rec.shape.is_some() {
            w.bool(true); // assume symmetry
            n_shaped += 1;
        } else {
            n_shapeless += 1;
        }
        w.bool(true).var_i32(0).bool(false); // unlocking requirement: none
        w.var_u32(rec.net);
    }
    proto::packet(CRAFTING_DATA, |w| {
        w.var_u32(n_shaped);
        w.bytes(&shaped.buf);
        w.var_u32(n_shapeless);
        w.bytes(&shapeless.buf);
        for _ in 0..4 {
            w.var_u32(0); // multi, shulker, shapeless and shaped chemistry
        }
        w.var_u32(n_smithing);
        w.bytes(&smithing.buf);
        w.var_u32(n_trims);
        w.bytes(&trims.buf);
        for _ in 0..3 {
            w.var_u32(0); // potion and container mixes, material reducers
        }
        w.bool(true); // clean recipes
    })
}

static LOADED: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
static PACKETS: [std::sync::OnceLock<Vec<u8>>; 3] = [const { std::sync::OnceLock::new() }; 3];

/// Loads the recipes once, from `HORIZON_JAVA_DATA` (default `java-data`); none when the data
/// is missing, and then Bedrock players simply cannot craft.
pub fn global() -> &'static [Recipe] {
    LOADED.get_or_init(|| {
        let (dir, _) = crate::java_data();
        match load(&dir) {
            Ok(r) => {
                log::info!("recipes: {} from {}", r.len(), dir.display());
                r
            }
            Err(e) => {
                log::info!("recipes: none ({}: {e})", dir.display());
                Vec::new()
            }
        }
    })
}

/// The CraftingData packet for a version, built once.
pub fn packet_for(v: Version) -> &'static [u8] {
    PACKETS[version_key(v)].get_or_init(|| crafting_data(global(), crate::items::for_version(v), crate::palette::for_version(v)))
}

/// The output (Java item, count) of a recipe by its network id.
pub fn output(recipes: &[Recipe], net: u32) -> Option<(i32, u8)> {
    get(recipes, net).map(|r| r.output)
}

pub fn get(recipes: &[Recipe], net: u32) -> Option<&Recipe> {
    recipes.get((net as usize).checked_sub(1)?).filter(|r| r.net == net)
}

/// Java's stonecutter button for a recipe and the item in the input slot: its place among the
/// stonecutter recipes that take that item (Java's list for the input, in recipe order).
pub fn stonecutter_button(recipes: &[Recipe], net: u32, input: i32) -> Option<i32> {
    let Station::Stonecutter(order) = get(recipes, net)?.station else { return None };
    if get(recipes, net)?.inputs.first() != Some(&Some(input)) {
        return None;
    }
    let mut before: Vec<u16> = recipes
        .iter()
        .filter_map(|r| match r.station {
            Station::Stonecutter(o) if o < order && r.inputs.first() == Some(&Some(input)) => Some(o),
            _ => None,
        })
        .collect();
    before.dedup();
    Some(before.len() as i32)
}

pub const TRIM_DATA: u32 = 302;

/// TrimData for the loaded Java data, built once: none without a trim recipe.
pub fn trim_packet() -> Option<&'static [u8]> {
    static PACKET: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    PACKET
        .get_or_init(|| {
            if !global().iter().any(|r| r.station == Station::Trim) {
                return None;
            }
            trim_data(&crate::java_data().0)
        })
        .as_deref()
}

/// TrimData: the trim patterns and materials of the Java data (the vanilla ones the client
/// knows the looks of), which a client needs before it shows a trimmed result.
pub fn trim_data(dir: &Path) -> Option<Vec<u8>> {
    let base = if dir.join("data/minecraft").is_dir() { dir.join("data/minecraft") } else { dir.to_path_buf() };
    let stems = |sub: &str| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(base.join(sub)).into_iter().flatten().flatten().filter_map(|e| e.path().file_stem()?.to_str().map(str::to_owned)).collect();
        v.sort();
        v
    };
    let patterns = stems("trim_pattern");
    // Bedrock's colour codes and items for the vanilla materials.
    const MATERIALS: [(&str, &str, &str); 11] = [
        ("quartz", "§h", "quartz"),
        ("iron", "§i", "iron_ingot"),
        ("netherite", "§j", "netherite_ingot"),
        ("redstone", "§m", "redstone"),
        ("copper", "§n", "copper_ingot"),
        ("gold", "§p", "gold_ingot"),
        ("emerald", "§q", "emerald"),
        ("diamond", "§s", "diamond"),
        ("lapis", "§t", "lapis_lazuli"),
        ("amethyst", "§u", "amethyst_shard"),
        ("resin", "§v", "resin_brick"),
    ];
    let materials: Vec<_> = stems("trim_material").into_iter().filter_map(|m| MATERIALS.iter().find(|x| x.0 == m)).collect();
    if patterns.is_empty() || materials.is_empty() {
        return None;
    }
    Some(proto::packet(TRIM_DATA, |w| {
        w.var_u32(patterns.len() as u32);
        for p in &patterns {
            w.string(&format!("minecraft:{p}_armor_trim_smithing_template")).string(p);
        }
        w.var_u32(materials.len() as u32);
        for (id, color, item) in &materials {
            w.string(id).string(color).string(&format!("minecraft:{item}"));
        }
    }))
}

/// The loom's patterns that need no pattern item, in Java's order (the tag
/// `#minecraft:no_item_required`): Java's loom buttons, with no pattern item in.
pub fn loom_patterns() -> &'static [String] {
    static PATTERNS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let (dir, _) = crate::java_data();
        let base = if dir.join("data/minecraft").is_dir() { dir.join("data/minecraft") } else { dir };
        std::fs::read_to_string(base.join("tags/banner_pattern/no_item_required.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["values"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()))
            .unwrap_or_default()
    })
}

/// Bedrock's banner pattern ids and Java's (Geyser's BannerPattern table).
const BANNER_PATTERNS: [(&str, &str); 43] = [
    ("b", "base"),
    ("bl", "square_bottom_left"),
    ("br", "square_bottom_right"),
    ("tl", "square_top_left"),
    ("tr", "square_top_right"),
    ("bs", "stripe_bottom"),
    ("ts", "stripe_top"),
    ("ls", "stripe_left"),
    ("rs", "stripe_right"),
    ("cs", "stripe_center"),
    ("ms", "stripe_middle"),
    ("drs", "stripe_downright"),
    ("dls", "stripe_downleft"),
    ("ss", "small_stripes"),
    ("cr", "cross"),
    ("sc", "straight_cross"),
    ("bt", "triangle_bottom"),
    ("tt", "triangle_top"),
    ("bts", "triangles_bottom"),
    ("tts", "triangles_top"),
    ("ld", "diagonal_left"),
    ("rd", "diagonal_up_right"),
    ("lud", "diagonal_up_left"),
    ("rud", "diagonal_right"),
    ("mc", "circle"),
    ("mr", "rhombus"),
    ("vh", "half_vertical"),
    ("hh", "half_horizontal"),
    ("vhr", "half_vertical_right"),
    ("hhb", "half_horizontal_bottom"),
    ("bo", "border"),
    ("cbo", "curly_border"),
    ("gra", "gradient"),
    ("gru", "gradient_up"),
    ("bri", "bricks"),
    ("glb", "globe"),
    ("cre", "creeper"),
    ("sku", "skull"),
    ("flo", "flower"),
    ("moj", "mojang"),
    ("pig", "piglin"),
    ("flw", "flow"),
    ("gus", "guster"),
];

/// Java's loom button for a Bedrock pattern id. With a pattern item in, Java offers that
/// item's pattern alone: button 0.
pub fn loom_button(patterns: &[String], bedrock: &str, pattern_item: bool) -> Option<i32> {
    let (_, java) = BANNER_PATTERNS.iter().find(|(b, _)| *b == bedrock)?;
    if pattern_item {
        return Some(0);
    }
    let java = format!("minecraft:{java}");
    patterns.iter().position(|p| *p == java).map(|i| i as i32)
}

pub fn version_key(v: Version) -> usize {
    crate::palette::data_set(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> HashMap<String, i32> {
        [("minecraft:oak_planks", 1), ("minecraft:spruce_planks", 2), ("minecraft:crafting_table", 3), ("minecraft:stick", 4), ("minecraft:coal", 5), ("minecraft:charcoal", 6), ("minecraft:torch", 7)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect()
    }

    #[test]
    fn shaped_with_a_tag_becomes_one_recipe_per_item() {
        let tags = HashMap::from([("minecraft:planks".to_owned(), vec!["minecraft:oak_planks".to_owned(), "minecraft:spruce_planks".to_owned()])]);
        let v: Value = serde_json::from_str(r###"{"type":"minecraft:crafting_shaped","key":{"#":"#minecraft:planks"},"pattern":["##","##"],"result":{"id":"minecraft:crafting_table"}}"###).unwrap();
        let r = parse("minecraft:crafting_table", &v, &ids(), &tags);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].shape, Some((2, 2)));
        assert_eq!(r[0].inputs, vec![Some(1); 4]);
        assert_eq!(r[1].inputs, vec![Some(2); 4]);
        assert_eq!(r[0].output, (3, 1));
    }

    #[test]
    fn torch_keeps_empty_cells_and_counts() {
        let v: Value = serde_json::from_str(r###"{"type":"minecraft:crafting_shaped","key":{"#":"minecraft:stick","X":["minecraft:coal","minecraft:charcoal"]},"pattern":["X","#"],"result":{"count":4,"id":"minecraft:torch"}}"###).unwrap();
        let r = parse("minecraft:torch", &v, &ids(), &HashMap::new());
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].inputs, vec![Some(6), Some(4)]);
        assert_eq!(r[1].output, (7, 4));
        assert_eq!(r[0].shape, Some((1, 2)));
    }

    /// The server's own data: how many recipes, how big the packet.
    #[test]
    #[ignore]
    fn real_data() {
        let dir = std::env::var("HORIZON_JAVA_DATA").expect("HORIZON_JAVA_DATA=dir");
        let recipes = load(Path::new(&dir)).unwrap();
        let ver = proto::version(2225).unwrap();
        let packet = crafting_data(&recipes, crate::items::for_version(ver), crate::palette::for_version(ver));
        let cut = recipes.iter().filter(|r| matches!(r.station, Station::Stonecutter(_))).count();
        let smith = recipes.iter().filter(|r| matches!(r.station, Station::Smithing { .. })).count();
        let trims = trim_data(Path::new(&dir)).map_or(0, |t| t.len());
        println!("{} recipes ({cut} stonecutter, {smith} smithing), CraftingData {} bytes, TrimData {trims} bytes", recipes.len(), packet.len());
        assert!(recipes.len() > 1000);
        assert!(cut > 200 && smith >= 8 && trims > 0);
        assert_eq!(recipes.iter().filter(|r| r.station == Station::Trim).count(), 1);
    }

    #[test]
    fn stonecutter_buttons_count_the_recipes_for_the_input() {
        let ids: HashMap<String, i32> = [("minecraft:stone", 1), ("minecraft:andesite", 2), ("minecraft:stone_slab", 3), ("minecraft:stone_stairs", 4), ("minecraft:andesite_slab", 5), ("minecraft:netherite_upgrade_smithing_template", 6), ("minecraft:diamond_sword", 7), ("minecraft:netherite_ingot", 8), ("minecraft:netherite_sword", 9)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        let tags = HashMap::new();
        let cut = |input: &str, out: &str| serde_json::from_str::<Value>(&format!(r#"{{"type":"minecraft:stonecutting","ingredient":"{input}","result":{{"id":"{out}","count":2}}}}"#)).unwrap();
        let mut recipes = Vec::new();
        for (order, (input, out)) in [("minecraft:andesite", "minecraft:andesite_slab"), ("minecraft:stone", "minecraft:stone_slab"), ("minecraft:stone", "minecraft:stone_stairs")].iter().enumerate() {
            for r in parse("minecraft:c", &cut(input, out), &ids, &tags) {
                recipes.push(Recipe { net: recipes.len() as u32 + 1, station: Station::Stonecutter(order as u16), ..r });
            }
        }
        assert_eq!(stonecutter_button(&recipes, 1, 2), Some(0));
        assert_eq!(stonecutter_button(&recipes, 2, 1), Some(0));
        assert_eq!(stonecutter_button(&recipes, 3, 1), Some(1));
        assert_eq!(stonecutter_button(&recipes, 3, 2), None, "not this input's");
        assert_eq!(output(&recipes, 3), Some((4, 2)));
        let smith: Value = serde_json::from_str(r#"{"type":"minecraft:smithing_transform","template":"minecraft:netherite_upgrade_smithing_template","base":"minecraft:diamond_sword","addition":"minecraft:netherite_ingot","result":{"id":"minecraft:netherite_sword"}}"#).unwrap();
        let r = parse("minecraft:s", &smith, &ids, &tags);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].inputs.clone(), r[0].station.clone(), r[0].output), (vec![Some(7)], Station::Smithing { template: 6, addition: 8 }, (9, 1)));
    }

    #[test]
    fn loom_buttons_follow_the_tag() {
        let patterns = vec!["minecraft:square_bottom_left".to_owned(), "minecraft:stripe_bottom".to_owned()];
        assert_eq!(loom_button(&patterns, "bs", false), Some(1));
        assert_eq!(loom_button(&patterns, "cre", false), None);
        assert_eq!(loom_button(&patterns, "cre", true), Some(0));
        assert_eq!(loom_button(&patterns, "nope", true), None);
    }

    #[test]
    fn crafting_data_writes_for_every_version() {
        let tags = HashMap::new();
        let v: Value = serde_json::from_str(r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:coal","minecraft:stick"],"result":{"id":"minecraft:torch"}}"#).unwrap();
        let mut recipes = parse("minecraft:t", &v, &ids(), &tags);
        recipes[0].net = 1;
        for p in [2168, 2193, 2225] {
            let ver = proto::version(p).unwrap();
            let packet = crafting_data(&recipes, crate::items::for_version(ver), crate::palette::for_version(ver));
            assert!(packet.len() > 10);
        }
    }
}
