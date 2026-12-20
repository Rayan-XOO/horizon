//! Fluid definitions exported from the pinned game's registry, validated at load.
use crate::fluid::FluidState;
use std::{
    collections::{BTreeMap, HashMap},
    fmt, io,
};

/// Why prepared fluid definitions cannot be loaded.
#[derive(Debug)]
pub enum FluidDefinitionLoadError {
    /// The preparation predates this export.
    Missing,
    /// An entry, property, value or default is malformed.
    Invalid,
}
impl fmt::Display for FluidDefinitionLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "fluid_state_definitions {self:?}: re-run horizon-prepare"
        )
    }
}
impl std::error::Error for FluidDefinitionLoadError {}

/// One world fluid's validated definition and decoded default.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FluidDefinition {
    /// Legal serialized values, in property-name order.
    pub properties: Vec<(String, Vec<String>)>,
    /// Decoded once, never reparsed by API queries.
    pub default: FluidState,
}

/// Decode the full export against the same registry; never publish a partial table.
pub fn load(
    value: &serde_json::Value,
    fluids: &[&str],
) -> io::Result<HashMap<String, FluidDefinition>> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Export {
        properties: BTreeMap<String, Vec<String>>,
        default: serde_json::Value,
    }
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            FluidDefinitionLoadError::Invalid,
        )
    };
    // Resources prepared before the export existed (Android 0.4.9.2 resources, output
    // version 4) have no `fluid_state_definitions`. The phone cannot run the Java
    // exporters again, so the vanilla table, which never changes between preparations
    // of the same game, is filled in here instead of refusing to start.
    let vanilla;
    let value = if value.get("fluid_state_definitions").is_none() && is_vanilla_registry(fluids) {
        vanilla = vanilla_definitions(value);
        &vanilla
    } else {
        value
    };
    let entries = value
        .get("fluid_state_definitions")
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                FluidDefinitionLoadError::Missing,
            )
        })?
        .as_object()
        .ok_or_else(invalid)?;
    if entries.len() != fluids.len() {
        return Err(invalid());
    }
    fluids
        .iter()
        .map(|&id| {
            let export: Export =
                serde_json::from_value(entries.get(id).ok_or_else(invalid)?.clone())
                    .map_err(|_| invalid())?;
            let default = decode_exact(&export.default).ok_or_else(invalid)?;
            if default.kind().name() != id {
                return Err(invalid());
            }
            let defaults = export
                .default
                .get("properties")
                .and_then(serde_json::Value::as_object);
            if defaults.map_or(0, |p| p.len()) != export.properties.len() {
                return Err(invalid());
            }
            for (name, values) in &export.properties {
                if values.is_empty()
                    || values
                        .iter()
                        .enumerate()
                        .any(|(i, v)| values[..i].contains(v))
                    || !defaults
                        .and_then(|p| p.get(name))
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|v| values.iter().any(|allowed| allowed == v))
                {
                    return Err(invalid());
                }
                for value in values {
                    let mut candidate = export.default.clone();
                    candidate["properties"][name] = value.clone().into();
                    decode_exact(&candidate).ok_or_else(invalid)?;
                }
            }
            Ok((
                id.to_owned(),
                FluidDefinition {
                    properties: export.properties.into_iter().collect(),
                    default,
                },
            ))
        })
        .collect()
}

fn is_vanilla_registry(fluids: &[&str]) -> bool {
    fluids
        .iter()
        .copied()
        .eq(crate::fluid::FluidKind::ALL.iter().map(|k| k.name()))
}

/// `behaviour` with the vanilla `fluid_state_definitions` the exporter writes: the empty
/// fluid has no properties, every other fluid has `falling` (false by default), and the
/// flowing fluids also have `level` 1..=8 (1 by default).
fn vanilla_definitions(behaviour: &serde_json::Value) -> serde_json::Value {
    use crate::fluid::{FluidKind, FluidState};
    let mut definitions = serde_json::Map::new();
    for kind in FluidKind::ALL {
        let flowing = matches!(kind, FluidKind::FlowingWater | FluidKind::FlowingLava);
        let default = FluidState::new(kind, if flowing { 1 } else { 8 }, false)
            .to_json()
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .unwrap_or(serde_json::Value::Null);
        let mut properties = serde_json::Map::new();
        if default.get("properties").is_some() {
            properties.insert("falling".into(), serde_json::json!(["false", "true"]));
            if flowing {
                properties.insert(
                    "level".into(),
                    serde_json::json!((1..=8).map(|i| i.to_string()).collect::<Vec<_>>()),
                );
            }
        }
        definitions.insert(
            kind.name().into(),
            serde_json::json!({ "properties": properties, "default": default }),
        );
    }
    let mut out = behaviour.clone();
    if let Some(object) = out.as_object_mut() {
        object.insert(
            "fluid_state_definitions".into(),
            serde_json::Value::Object(definitions),
        );
    }
    out
}

// The engine codec is lenient; preparation metadata must roundtrip exactly.
fn decode_exact(value: &serde_json::Value) -> Option<FluidState> {
    let state = FluidState::from_json(&value.to_string()).ok()?;
    let canonical: serde_json::Value = serde_json::from_str(&state.to_json().ok()?).ok()?;
    (canonical == *value).then_some(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_exact_and_errors_are_typed() {
        let mut value = serde_json::json!({"fluid_state_definitions":{"minecraft:water":{"properties":{"falling":["true","false"]},"default":{"id":"minecraft:water","properties":{"falling":"true"}}}}});
        let definitions = load(&value, &["minecraft:water"]).unwrap();
        assert!(definitions["minecraft:water"].default.is_source());
        assert!(definitions["minecraft:water"].default.falling());
        let cached = postcard::to_allocvec(&definitions).unwrap();
        let restored: HashMap<String, FluidDefinition> = postcard::from_bytes(&cached).unwrap();
        assert_eq!(
            restored["minecraft:water"].default,
            definitions["minecraft:water"].default
        );
        assert_eq!(
            restored["minecraft:water"].properties,
            definitions["minecraft:water"].properties
        );
        for properties in [
            serde_json::json!({"falling": []}),
            serde_json::json!({"falling": ["true", "true"]}),
            serde_json::json!({"falling": ["true", "bad"]}),
        ] {
            let mut malformed = value.clone();
            malformed["fluid_state_definitions"]["minecraft:water"]["properties"] = properties;
            assert!(load(&malformed, &["minecraft:water"]).is_err());
        }
        assert!(load(&value, &["minecraft:lava"]).is_err());
        for malformed in [
            serde_json::json!({"id":"water","properties":{"falling":"true"}}),
            serde_json::json!({"id":"minecraft:water","properties":{"falling":"bad"}}),
            serde_json::json!({"id":"minecraft:lava","properties":{"falling":"true"}}),
        ] {
            value["fluid_state_definitions"]["minecraft:water"]["default"] = malformed;
            let error = load(&value, &["minecraft:water"]).unwrap_err();
            assert!(matches!(
                error
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<FluidDefinitionLoadError>()),
                Some(FluidDefinitionLoadError::Invalid)
            ));
        }
        let error = load(&serde_json::json!({}), &[]).unwrap_err();
        assert!(matches!(
            error
                .get_ref()
                .and_then(|e| e.downcast_ref::<FluidDefinitionLoadError>()),
            Some(FluidDefinitionLoadError::Missing)
        ));
    }

    #[test]
    fn old_preparations_without_the_export_get_the_vanilla_table() {
        let fluids: Vec<&str> = crate::fluid::FluidKind::ALL.iter().map(|k| k.name()).collect();
        let definitions = load(&serde_json::json!({"fluids": fluids}), &fluids).unwrap();
        assert_eq!(definitions.len(), 5);
        assert!(definitions["minecraft:empty"].properties.is_empty());
        assert_eq!(
            definitions["minecraft:water"].properties,
            vec![("falling".to_string(), vec!["false".to_string(), "true".to_string()])]
        );
        assert_eq!(
            definitions["minecraft:flowing_lava"].properties[1],
            ("level".to_string(), (1..=8).map(|i| i.to_string()).collect::<Vec<_>>())
        );
        assert!(definitions["minecraft:lava"].default.is_source());
        assert!(!definitions["minecraft:lava"].default.falling());
    }
}
