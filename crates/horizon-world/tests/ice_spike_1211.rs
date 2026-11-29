use horizon_world::registry::BlockRegistry;
use horizon_world::worldgen::block_feature::FeatureBlockBindings;
use std::collections::{BTreeMap, BTreeSet};

#[test]
#[ignore]
fn ice_spike_decodes_from_real_1211_json() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.local/horizon-client/1.21.11");
    if !root.join("facts.json").exists() {
        return;
    }
    let facts = std::fs::read(root.join("facts.json")).unwrap();
    let (registry, _) =
        BlockRegistry::from_facts_json_with_flags(&facts[..]).unwrap();
    let dirt = [
        "minecraft:dirt",
        "minecraft:grass_block",
        "minecraft:podzol",
        "minecraft:coarse_dirt",
        "minecraft:mycelium",
        "minecraft:rooted_dirt",
        "minecraft:moss_block",
        "minecraft:mud",
        "minecraft:muddy_mangrove_roots",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect::<Vec<_>>();
    let tags = BTreeMap::from([("minecraft:dirt".to_string(), dirt)]);
    let bindings =
        FeatureBlockBindings::with_tags(&registry, BTreeSet::new(), &tags).unwrap();
    let json = r#"{"type":"minecraft:ice_spike","config":{}}"#;
    let feature = horizon_world::worldgen::ice_spike::IceSpikeFeature::from_json(json, &bindings);
    assert!(feature.is_ok(), "ice_spike decode: {:?}", feature.err());
    let bad = r#"{"type":"minecraft:forest_rock","config":{}}"#;
    assert!(
        horizon_world::worldgen::ice_spike::IceSpikeFeature::from_json(bad, &bindings).is_err(),
        "the type guard rejects another feature's JSON"
    );
}
