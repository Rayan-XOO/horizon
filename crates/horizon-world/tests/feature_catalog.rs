use horizon_world::worldgen::{
    feature_catalog::FeatureCatalog, feature_graph::FeatureDefinition, tags::TagDefinitions,
};
use std::collections::BTreeMap;
fn map(values: &[(&str, &str)]) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
#[test]
fn canonical_duplicates_cycles_and_unknown_unselected_children_fail() {
    let tags = TagDefinitions::default();
    assert!(
        FeatureCatalog::from_resources(
            &map(&[
                ("a", r#"{"type":"no_op"}"#),
                ("minecraft:a", r#"{"type":"no_op"}"#)
            ]),
            &BTreeMap::new(),
            &tags
        )
        .is_err()
    );
    let features = map(&[
        (
            "horizon:loop",
            r#"{"type":"sequence","features":["horizon:loop"]}"#,
        ),
        ("horizon:unused", r#"{"type":"not_implemented"}"#),
    ]);
    let placed = map(&[(
        "horizon:loop",
        r#"{"feature":"horizon:loop","placement":[]}"#,
    )]);
    let catalog = FeatureCatalog::from_resources(&features, &placed, &tags).unwrap();
    assert!(catalog.feature(r#""horizon:loop""#).is_err());
    assert!(catalog.placed_feature(r#""horizon:loop""#).is_err());
    assert!(catalog.feature(r#"{"type":"no_op"}"#).is_ok());
    assert!(catalog.feature(r#"{"type":"weighted_random_selector","features":[{"data":"horizon:missing","weight":0}]}"#).is_err());
}
#[test]
fn shared_reference_expansion_is_bounded_before_building_a_large_tree() {
    let leaf = r#"{"feature":{"type":"no_op"},"placement":[]}"#;
    let branch = format!(
        r#"{{"type":"sequence","features":[{}]}}"#,
        vec![r#""horizon:leaf""#; 8192].join(",")
    );
    let features = BTreeMap::from([("horizon:branch".into(), branch)]);
    let placed = map(&[
        ("horizon:leaf", leaf),
        (
            "horizon:branch",
            r#"{"feature":"horizon:branch","placement":[]}"#,
        ),
    ]);
    let catalog =
        FeatureCatalog::from_resources(&features, &placed, &TagDefinitions::default()).unwrap();
    let root = format!(
        r#"{{"type":"sequence","features":[{}]}}"#,
        [r#""horizon:branch""#; 9].join(",")
    );
    assert!(catalog.feature(&root).is_err());
}

#[test]
fn legacy_flower_patches_resolve_their_placed_feature_reference() {
    let catalog = FeatureCatalog::from_resources(
        &map(&[("horizon:leaf", r#"{"type":"no_op"}"#)]),
        &map(&[(
            "horizon:placed_leaf",
            r#"{"feature":"horizon:leaf","placement":[]}"#,
        )]),
        &TagDefinitions::default(),
    )
    .unwrap();
    for kind in ["random_patch", "flower", "no_bonemeal_flower"] {
        let definition =
            format!(r#"{{"type":"{kind}","tries":7,"feature":"horizon:placed_leaf"}}"#);
        assert!(matches!(
            catalog.feature(&definition).unwrap(),
            FeatureDefinition::RandomPatch { tries: 7, .. }
        ));
    }
}
