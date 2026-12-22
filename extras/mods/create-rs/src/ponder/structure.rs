//! A scene's blocks, read at run time from Create's own structure file (`assets/create/ponder/<path>.nbt`, which the
//! `[[jar]]` layer serves from the player's jar), and the block state and model files the scene player reads them with.
//! The package's scene files hold only the storyboard and the structure's path. The rules are
//! `create_kinetics::rules::ponder_structure`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;

use create_kinetics::rules::ponder_structure::{self as rules, Change, Properties, Spec, State, Structure};
use create_kinetics::rules::schematic_nbt;

use crate::compat::{
    Host,
    serde_json::{self, Map, Value},
};

use super::scene::Pos;

/// Create's structure file `assets/create/ponder/<path>.nbt`: gzip around a structure's NBT.
pub fn load(host: &dyn Host, path: &str) -> Option<Structure> {
    let bytes = host.client_resources().read(&format!("assets/create/ponder/{path}.nbt"))?;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(bytes.as_slice()).take(64 * 1024 * 1024).read_to_end(&mut raw).ok()?;
    let (_, root) = schematic_nbt::read(&raw).ok()?;
    Structure::read(&root)
}

/// Create's block state and model files, read once each: what a property cycles through, and the models a block the
/// game has no state for is drawn with.
pub struct BlockFiles<'a> {
    host: &'a dyn Host,
    files: RefCell<BTreeMap<String, Option<Value>>>,
    /// Each block state file's `variants` keys in the file's order: the game's `serde_json` sorts an object's keys, and
    /// a property cycles through its values, and a variant is picked among equals, in the order the file names them.
    variant_keys: RefCell<BTreeMap<String, Vec<String>>>,
}

impl<'a> BlockFiles<'a> {
    pub fn new(host: &'a dyn Host) -> Self {
        Self { host, files: RefCell::default(), variant_keys: RefCell::default() }
    }

    /// `assets/create/<kind>/<name>.json`, None when there is no such file.
    fn json(&self, kind: &str, name: &str) -> Option<Value> {
        let path = format!("assets/create/{kind}/{name}.json");
        if let Some(known) = self.files.borrow().get(&path) {
            return known.clone();
        }
        let value = self.host.client_resources().read(&path).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        self.files.borrow_mut().insert(path, value.clone());
        value
    }

    fn blockstate(&self, id: &str) -> Option<Value> {
        self.json("blockstates", id.strip_prefix("create:")?)
    }

    /// The `variants` keys of block `id`'s state file, in the file's order.
    fn variant_keys(&self, id: &str) -> Vec<String> {
        if let Some(known) = self.variant_keys.borrow().get(id) {
            return known.clone();
        }
        let keys = id
            .strip_prefix("create:")
            .and_then(|name| self.host.client_resources().read(&format!("assets/create/blockstates/{name}.json")))
            .and_then(|bytes| member_keys(&bytes, "variants"))
            .unwrap_or_default();
        self.variant_keys.borrow_mut().insert(id.to_owned(), keys.clone());
        keys
    }

    /// The values `key` of block `id` cycles through (`rules::ponder_structure::values`).
    pub fn values(&self, id: &str, key: &str) -> Vec<String> {
        let keys = self.variant_keys(id);
        let declared = (!keys.is_empty()).then(|| rules::declared_values(keys.iter().map(String::as_str), key));
        rules::values(key, declared)
    }

    /// A model the scene can draw on its own: it exists, has no custom loader, and neither has any parent of Create's.
    fn supported(&self, name: &str) -> bool {
        let Some(model) = self.json("models", name) else { return false };
        if model.get("loader").is_some() {
            return false;
        }
        match model.get("parent").and_then(Value::as_str).and_then(|parent| parent.strip_prefix("create:")) {
            Some(parent) => self.supported(parent),
            None => true,
        }
    }

    /// The models (name without `create:`, x and y turns) Create's block state file gives the state: the most
    /// specific variant that matches, then every multipart case that does.
    pub fn models(&self, (id, props): &State) -> Vec<(String, f32, f32)> {
        let Some(asset) = self.blockstate(id) else { return Vec::new() };
        let mut candidates: Vec<&Value> = Vec::new();
        if let Some(variants) = asset.get("variants").and_then(Value::as_object) {
            let order = self.variant_keys(id);
            let mut sorted: Vec<(&String, &Value)> = variants.iter().collect();
            sorted.sort_by_key(|(spec, _)| order.iter().position(|known| known == *spec).unwrap_or(usize::MAX));
            sorted.sort_by_key(|(spec, _)| std::cmp::Reverse(spec.matches('=').count()));
            let found = sorted.into_iter().find(|(spec, _)| {
                spec.split(',').filter(|pair| !pair.is_empty()).all(|pair| {
                    let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                    matches(props, key, &Value::String(value.to_owned()))
                })
            });
            candidates.extend(found.map(|(_, model)| model));
        }
        if let Some(parts) = asset.get("multipart").and_then(Value::as_array) {
            for part in parts {
                let when = part.get("when").and_then(Value::as_object);
                if when.is_none_or(|when| check(when, props))
                    && let Some(apply) = part.get("apply")
                {
                    candidates.push(apply);
                }
            }
        }
        candidates
            .into_iter()
            .filter_map(|model| {
                let model = model.as_array().map_or(Some(model), |list| list.first())?;
                let name = model.get("model")?.as_str()?.strip_prefix("create:")?;
                let turn = |axis| model.get(axis).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                self.supported(name).then(|| (name.to_owned(), turn("x"), turn("y")))
            })
            .collect()
    }
}

/// The keys of the object `field` of a JSON document's top-level object, in the order the document writes them.
fn member_keys(json: &[u8], field: &str) -> Option<Vec<String>> {
    let mut scan = Scan { bytes: json, at: 0 };
    scan.expect(b'{')?;
    loop {
        let key = scan.string()?;
        scan.expect(b':')?;
        if key == field {
            scan.expect(b'{')?;
            let mut keys = Vec::new();
            if scan.peek()? == b'}' {
                return Some(keys);
            }
            loop {
                keys.push(scan.string()?);
                scan.expect(b':')?;
                scan.skip_value()?;
                match scan.next()? {
                    b',' => continue,
                    b'}' => return Some(keys),
                    _ => return None,
                }
            }
        }
        scan.skip_value()?;
        if scan.next()? != b',' {
            return None;
        }
    }
}

/// Just enough of a JSON reader to walk an object's keys in order.
struct Scan<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Scan<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.bytes.get(self.at)?.is_ascii_whitespace() {
            self.at += 1;
        }
        self.bytes.get(self.at).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.at += 1;
        Some(byte)
    }

    fn expect(&mut self, byte: u8) -> Option<()> {
        (self.next()? == byte).then_some(())
    }

    /// A string, its escapes left as they are (a block state key has none).
    fn string(&mut self) -> Option<String> {
        self.expect(b'"')?;
        let start = self.at;
        loop {
            match *self.bytes.get(self.at)? {
                b'\\' => self.at += 2,
                b'"' => break,
                _ => self.at += 1,
            }
        }
        let text = String::from_utf8(self.bytes.get(start..self.at)?.to_vec()).ok();
        self.at += 1;
        text
    }

    fn skip_value(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => self.string().map(drop),
            b'{' | b'[' => {
                let mut depth = 0usize;
                loop {
                    match self.peek()? {
                        b'"' => {
                            self.string()?;
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => depth -= 1,
                        _ => {}
                    }
                    self.at += 1;
                    if depth == 0 {
                        return Some(());
                    }
                }
            }
            _ => {
                while !matches!(self.peek()?, b',' | b'}' | b']') {
                    self.at += 1;
                }
                Some(())
            }
        }
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A block state file's condition on one property: one of the `|`-separated values, ignoring case.
fn matches(props: &Properties, key: &str, wanted: &Value) -> bool {
    let have = props.get(key).map_or(String::new(), |value| value.to_lowercase());
    text(wanted).to_lowercase().split('|').any(|option| option == have)
}

/// A multipart `when`: every property matches, `OR` any of its cases, `AND` all of them.
fn check(conditions: &Map<String, Value>, props: &Properties) -> bool {
    conditions.iter().all(|(key, value)| {
        let cases = || value.as_array().into_iter().flatten().filter_map(Value::as_object);
        match key.as_str() {
            "OR" => cases().any(|case| check(case, props)),
            "AND" => cases().all(|case| check(case, props)),
            _ => matches(props, key, value),
        }
    })
}

fn positions(value: Option<&Value>) -> Option<Vec<Pos>> {
    value?
        .as_array()?
        .iter()
        .map(|pos| {
            let pos = pos.as_array()?;
            Some([pos.first()?.as_i64()? as i32, pos.get(1)?.as_i64()? as i32, pos.get(2)?.as_i64()? as i32])
        })
        .collect()
}

fn properties(value: Option<&Value>) -> Option<Properties> {
    value?.as_object()?.iter().map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned()))).collect()
}

/// A storyboard row that changes a block, as a [`Change`]: `update`, `properties`, `block` or `restore`.
fn change(row: &[Value]) -> Option<Change> {
    let at = positions(row.get(2));
    Some(match row.get(1)?.as_str()? {
        "update" => Change::Update {
            positions: at?,
            id: row.get(3).and_then(Value::as_str).filter(|id| !id.is_empty()).map(str::to_owned),
            props: row
                .get(4)?
                .as_object()?
                .iter()
                .map(|(key, spec)| {
                    let spec = match spec {
                        Value::Object(from) => Spec::From {
                            key: from.get("from")?.as_str()?.to_owned(),
                            opposite: from.get("opposite").and_then(Value::as_bool).unwrap_or(false),
                            add: from.get("add").and_then(Value::as_i64).unwrap_or(0) as i32,
                        },
                        other => Spec::Value(text(other)),
                    };
                    Some((key.clone(), spec))
                })
                .collect::<Option<_>>()?,
        },
        "properties" => Change::Properties {
            positions: at?,
            props: row.get(3)?.as_object()?.iter().map(|(key, value)| (key.clone(), value.as_str().map(str::to_owned))).collect(),
        },
        "block" => Change::Block { positions: at?, state: (row.get(3)?.as_str()?.to_owned(), properties(row.get(4))?) },
        "restore" => Change::Restore { positions: at? },
        _ => return None,
    })
}

fn block_row(tick: &Value, positions: &[Pos], (id, props): &State) -> Vec<Value> {
    let positions = positions.iter().map(|pos| Value::Array(pos.iter().map(|&v| Value::from(v)).collect())).collect();
    let props = props.iter().map(|(key, value)| (key.clone(), Value::String(value.clone()))).collect();
    vec![tick.clone(), Value::from("block"), Value::Array(positions), Value::from(id.as_str()), Value::Object(props)]
}

/// The storyboard with its `update` and `properties` rows resolved against the structure's blocks into `block` rows
/// (`rules::ponder_structure::expand`); every other row as it was.
pub fn expand(structure: &Structure, files: &BlockFiles<'_>, rows: Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    let blocks: Vec<(Pos, State)> = structure
        .blocks
        .iter()
        .filter_map(|&(pos, state)| Some((pos, structure.palette.get(state)?.clone())))
        .collect();
    let mut changes = Vec::new();
    let mut slots = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        if let Some(change) = change(row) {
            changes.push(change);
            slots.push(n);
        }
    }
    let mut resolved: BTreeMap<usize, Vec<Change>> =
        slots.into_iter().zip(rules::expand(&blocks, changes, &|id, key| files.values(id, key))).collect();
    let mut out = Vec::with_capacity(rows.len());
    for (n, row) in rows.into_iter().enumerate() {
        let is_edit = matches!(row.get(1).and_then(Value::as_str), Some("update" | "properties"));
        match resolved.remove(&n) {
            Some(changes) if is_edit => {
                let tick = row.first().cloned().unwrap_or(Value::from(0));
                for change in changes {
                    if let Change::Block { positions, state } = change {
                        out.push(block_row(&tick, &positions, &state));
                    }
                }
            }
            // A row that couldn't be read is dropped, as the decoder would drop it.
            None if is_edit => {}
            _ => out.push(row),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(pairs: &[(&str, &str)]) -> Properties {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn object(json: &str) -> Map<String, Value> {
        serde_json::from_str::<Value>(json).unwrap().as_object().unwrap().clone()
    }

    #[test]
    fn a_multipart_condition_reads_alternatives_and_booleans() {
        let lit = props(&[("powered", "true"), ("facing", "north")]);
        assert!(check(&object(r#"{"powered": true, "facing": "north|south"}"#), &lit));
        assert!(!check(&object(r#"{"powered": "false"}"#), &lit));
        assert!(check(&object(r#"{"OR": [{"facing": "east"}, {"facing": "north"}]}"#), &lit));
        assert!(!check(&object(r#"{"AND": [{"facing": "north"}, {"powered": false}]}"#), &lit));
        assert!(check(&object(r#"{"axis": ""}"#), &lit), "a property the block lacks reads as empty");
    }

    #[test]
    fn an_edit_row_is_read_with_its_specs() {
        let row: Vec<Value> = serde_json::from_str(
            r#"[20, "update", [[2, 2, 1]], "create:sail_frame", {"facing": {"from": "facing", "opposite": true}, "level": "1"}]"#,
        )
        .unwrap();
        let Some(Change::Update { positions, id, props }) = change(&row) else { panic!("not an update") };
        assert_eq!(positions, vec![[2, 2, 1]]);
        assert_eq!(id.as_deref(), Some("create:sail_frame"));
        assert_eq!(
            props,
            vec![
                ("facing".to_owned(), Spec::From { key: "facing".into(), opposite: true, add: 0 }),
                ("level".to_owned(), Spec::Value("1".into())),
            ]
        );
        let row: Vec<Value> = serde_json::from_str(r#"[3, "properties", [[1, 1, 2]], {"top_shaft": null, "axis": "x"}]"#).unwrap();
        let Some(Change::Properties { props, .. }) = change(&row) else { panic!("not a properties row") };
        assert_eq!(props, vec![("axis".to_owned(), Some("x".to_owned())), ("top_shaft".to_owned(), None)]);
    }

    #[test]
    fn variant_keys_come_in_the_files_order() {
        let json = br#"{"x": [1, {"a": "}"}], "variants": {"facing=up,on=\"x\"": {"model": "a"}, "facing=down": [{"y": 90}], "b": 1}}"#;
        assert_eq!(member_keys(json, "variants").unwrap(), vec![r#"facing=up,on=\"x\""#, "facing=down", "b"]);
        assert_eq!(member_keys(br#"{"variants": {}}"#, "variants").unwrap(), Vec::<String>::new());
        assert_eq!(member_keys(br#"{"multipart": []}"#, "variants"), None);
    }

    #[test]
    fn a_block_row_is_what_the_decoder_reads() {
        let row = block_row(&Value::from(7), &[[1, 2, 3]], &("create:shaft".to_owned(), props(&[("axis", "y")])));
        assert_eq!(serde_json::to_string(&Value::Array(row)).unwrap(), r#"[7,"block",[[1,2,3]],"create:shaft",{"axis":"y"}]"#);
    }
}
