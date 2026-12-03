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
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        let id = format!("minecraft:{}", path.file_stem().and_then(|s| s.to_str()).unwrap_or("recipe"));
        for r in parse(&id, &v, &item_ids, &tags) {
            out.push(Recipe { net: out.len() as u32 + 1, ..r });
        }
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
        _ => return Vec::new(),
    };
    // Every combination, the later parts varying fastest, until MAX_VARIANTS.
    let mut picks = vec![0usize; choices.len()];
    let mut out = Vec::new();
    loop {
        let inputs = layout.iter().map(|k| k.map(|k| choices[k][picks[k]])).collect();
        out.push(Recipe { net: 0, id: format!("{id}_{}", out.len()), shape, inputs, output: (out_item, count) });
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
    let (mut n_shaped, mut n_shapeless) = (0u32, 0u32);
    'recipes: for rec in recipes {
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
                Some((k, name)) => {
                    w.var_u32(1).string("name").string(name).var_i32(k.damage as i32).var_i32(1);
                }
            }
        }
        w.var_u32(1);
        items.write_instance_count(w, out, rec.output.1 as u16);
        w.i64_le(rec.net as i64).i64_le(0x4842_5243_5250_0000); // a stable uuid per recipe
        w.string("crafting_table");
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
        for _ in 0..9 {
            w.var_u32(0); // multi, shulker, chemistry, smithing, potion, container mixes, reducers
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
    recipes.get((net as usize).checked_sub(1)?).filter(|r| r.net == net).map(|r| r.output)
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
        println!("{} recipes, CraftingData {} bytes", recipes.len(), packet.len());
        assert!(recipes.len() > 1000);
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
