//! Java 26.3 compact/full block-state JSON codecs over a pinned registry.
use super::{BlockRegistry, BlockStateId};
use crate::compression::invalid;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

/// Property kinds accompany the imported state registry. Integer properties
/// parse Java decimal strings; enum and boolean properties use exact names.
pub struct BlockStateJsonCodec<'a> {
    registry: &'a BlockRegistry,
    integers: BTreeSet<(String, String)>,
    counts: BTreeMap<String, usize>,
}
impl<'a> BlockStateJsonCodec<'a> {
    pub fn new(
        registry: &'a BlockRegistry,
        integers: BTreeSet<(String, String)>,
    ) -> io::Result<Self> {
        for (block, property) in &integers {
            let state = registry
                .default_state(block)
                .and_then(|id| registry.state(id));
            if !state.is_some_and(|state| state.properties.contains_key(property)) {
                return Err(invalid("integer property is absent from block registry"));
            }
        }
        let mut counts = BTreeMap::new();
        for state in &registry.states {
            *counts.entry(state.name.clone()).or_insert(0) += 1;
        }
        Ok(Self {
            registry,
            integers,
            counts,
        })
    }
    /// `full` selects FULL_CODEC, which requires the object representation.
    /// Invalid/missing properties keep their defaults, as vanilla's codec does.
    pub fn decode(&self, json: &str, full: bool) -> io::Result<BlockStateId> {
        let value: Value = serde_json::from_str(json).map_err(|e| invalid(e.to_string()))?;
        let name = if !full && value.is_string() {
            value.as_str()
        } else {
            // The prepared 26.3 bundles name the object `id`; vanilla's own
            // data packs (and so 1.21.11's) use the NBT spelling.
            value
                .get("id")
                .or_else(|| value.get("Name"))
                .and_then(Value::as_str)
        }
        .ok_or_else(|| invalid("missing block identifier"))?;
        let (namespace, path) = name.split_once(':').unwrap_or(("minecraft", name));
        let name = format!(
            "{}:{path}",
            if namespace.is_empty() {
                "minecraft"
            } else {
                namespace
            }
        );
        let default = self
            .registry
            .default_state(&name)
            .ok_or_else(|| invalid("unknown block identifier"))?;
        let mut state = self.registry.state(default).unwrap().clone();
        if let Some(properties) = value
            .get("properties")
            .or_else(|| value.get("Properties"))
            .and_then(Value::as_object)
        {
            for (key, raw) in properties {
                if !state.properties.contains_key(key) {
                    continue;
                }
                let Some(value) = raw.as_str() else {
                    continue;
                };
                let candidate = if self.integers.contains(&(name.clone(), key.clone())) {
                    let Some(value) = java_integer(value) else {
                        continue;
                    };
                    value.to_string()
                } else {
                    value.to_owned()
                };
                let previous = state.properties.insert(key.clone(), candidate).unwrap();
                if self.registry.id(&state).is_none() {
                    state.properties.insert(key.clone(), previous);
                }
            }
        }
        self.registry
            .id(&state)
            .ok_or_else(|| invalid("block state is absent from registry"))
    }
    pub fn encode(&self, id: BlockStateId, full: bool) -> io::Result<String> {
        let state = self
            .registry
            .state(id)
            .ok_or_else(|| invalid("unknown block state ID"))?;
        let value = if !full && self.registry.default_state(&state.name) == Some(id) {
            Value::String(state.name.clone())
        } else if self.counts[&state.name] == 1 {
            serde_json::json!({"id":state.name})
        } else {
            serde_json::json!({"id":state.name,"properties":state.properties})
        };
        serde_json::to_string(&value).map_err(|e| invalid(e.to_string()))
    }
}

pub(crate) use horizon_core::text::parse_java_integer as java_integer;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DATA_VERSION, nbt::Tag};

    #[test]
    fn a_data_pack_block_state_uses_name_and_properties() {
        let registry = BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(DATA_VERSION)),
            (
                "states",
                Tag::List(vec![
                    Tag::compound([
                        ("id", Tag::String("minecraft:cave_vines".into())),
                        (
                            "properties",
                            Tag::compound([("berries", Tag::String("false".into()))]),
                        ),
                    ]),
                    Tag::compound([
                        ("id", Tag::String("minecraft:cave_vines".into())),
                        (
                            "properties",
                            Tag::compound([("berries", Tag::String("true".into()))]),
                        ),
                    ]),
                ]),
            ),
            (
                "defaults",
                Tag::compound([("minecraft:cave_vines", Tag::Int(0))]),
            ),
        ]))
        .unwrap();
        let codec = BlockStateJsonCodec::new(&registry, BTreeSet::new()).unwrap();
        assert_eq!(
            codec
                .decode(
                    r#"{"id":"minecraft:cave_vines","properties":{"berries":"true"}}"#,
                    true
                )
                .unwrap(),
            BlockStateId(1)
        );
        assert_eq!(
            codec
                .decode(
                    r#"{"Name":"minecraft:cave_vines","Properties":{"berries":"true"}}"#,
                    true
                )
                .unwrap(),
            BlockStateId(1)
        );
        assert_eq!(
            codec.decode(r#""minecraft:cave_vines""#, false).unwrap(),
            BlockStateId(0)
        );
    }
}
