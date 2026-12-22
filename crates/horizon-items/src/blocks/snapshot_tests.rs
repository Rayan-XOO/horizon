use super::*;
use std::fs;

/// A per-test folder, removed when the test ends even on a failed assert.
struct FixtureDir(std::path::PathBuf);
impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_dir(name: &str) -> FixtureDir {
    FixtureDir(std::env::temp_dir().join(format!(
        "horizon-facts-snapshot-{name}-{}",
        std::process::id()
    )))
}

fn stamps(root: &Path) -> snapshots::SourceStamps {
    snapshots::source_stamps(root).unwrap()
}

/// A small resource folder: air, stone, two water levels and a waterlogged
/// sign, with shared and distinct outlines, class chains, a wood type and a
/// sign's default text.
fn fixture(dir: &Path) -> (BlockRegistry, serde_json::Value) {
    let registry = BlockRegistry::from_facts_json(
        &br#"{"states":[
            ["minecraft:air",true,false,"Block{minecraft:air}",{"id":"minecraft:air"}],
            ["minecraft:stone",false,false,"Block{minecraft:stone}",{"id":"minecraft:stone"}],
            ["minecraft:water",false,true,"Block{minecraft:water}[level=0]",{"id":"minecraft:water","properties":{"level":"0"}}],
            ["minecraft:water",false,true,"Block{minecraft:water}[level=3]",{"id":"minecraft:water","properties":{"level":"3"}}],
            ["minecraft:oak_sign",false,true,"Block{minecraft:oak_sign}[waterlogged=true]",{"id":"minecraft:oak_sign","properties":{"waterlogged":"true"}}]
        ],"defaults":{"minecraft:air":0,"minecraft:stone":1,"minecraft:water":2,"minecraft:oak_sign":4}}"#[..],
    )
    .unwrap();
    fs::create_dir_all(dir.join("data/minecraft/tags/fluid")).unwrap();
    fs::write(dir.join("data/minecraft/tags/fluid/water.json"), "{}").unwrap();
    for file in ["facts.json", "block-tags.json", "cached-collision.nbt"] {
        fs::write(dir.join(file), file).unwrap();
    }
    let sound = r#"{"volume":0.8,"pitch":1.25,"break":{"id":"minecraft:block.stone.break"},"step":{"id":"minecraft:block.stone.step"},"place":{"id":"minecraft:block.stone.place"},"hit":{"id":"minecraft:block.stone.hit"},"fall":{"id":"minecraft:block.stone.fall"}}"#;
    let gameplay = format!(
        r#"{{"states":[
        {{"id":0,"skylight_down":true,"render_shape":"INVISIBLE","replaceable":true,"outline":[],"outline_edges":[],"friction":0.6,"item":"minecraft:air"}},
        {{"id":1,"hardness":1.5,"requires_tool":true,"can_occlude":true,"solid_render":true,"full_collision":true,"map_color":7368816,"friction":0.6,"explosion_resistance":6.0,"item":"minecraft:stone","sound":{sound}}},
        {{"id":2,"dampening":1,"replaceable":true,"render_shape":"INVISIBLE","outline":[],"friction":0.6,"explosion_resistance":100.0}},
        {{"id":3,"dampening":1,"replaceable":true,"render_shape":"INVISIBLE","outline":[],"friction":0.6,"explosion_resistance":100.0,"random_ticks":true}},
        {{"id":4,"emission":3,"block_entity":true,"render_shape":"ENTITYBLOCK_ANIMATED","offset":true,"outline":[[0.25,0,0.25,0.75,1,0.75]],"friction":0.6,"item":"minecraft:oak_sign","pick_item":"minecraft:oak_sign","sound":{sound}}}
        ]}}"#
    );
    fs::write(dir.join("gameplay-facts.json"), gameplay).unwrap();
    let behaviours = serde_json::json!({
        "states": [[0, 0], [63, 1], [0, 0], [0, 0], [0, 0]],
        "blocks": [
            {"name": "minecraft:air", "class": ["AirBlock", "Block"]},
            {"name": "minecraft:stone", "class": ["Block"]},
            {"name": "minecraft:water", "class": ["LiquidBlock", "Block"]},
            {"name": "minecraft:oak_sign", "class": ["StandingSignBlock", "SignBlock", "Block"],
             "fields": {"type": {"name": "oak"}, "sign_text_color": 15, "sign_text_glow": true}},
        ],
    });
    fs::write(dir.join("block-behaviours.json"), behaviours.to_string()).unwrap();
    (registry, behaviours)
}

fn shown(facts: &BlockFacts) -> String {
    let mut woods: Vec<_> = facts.woods.iter().collect();
    woods.sort();
    let mut texts: Vec<_> = facts.sign_texts.iter().collect();
    texts.sort_by_key(|(block, _)| Arc::clone(block));
    format!("{:?} {:?} {woods:?} {texts:?}", facts.states, facts.air)
}

#[test]
fn snapshot_restores_the_loaded_facts_and_misses_on_changed_sources() {
    let base = fixture_dir("");
    let (root, cache) = (base.0.join("resources"), base.0.join(".horizon-cache"));
    let (registry, behaviours) = fixture(&root);
    let stamps_before = stamps(&root);
    let fresh = BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();
    assert!(load_in(&cache, &root, &registry).is_none());

    store_in(&cache, &root, &registry, &fresh, &stamps_before).unwrap();
    let restored = load_in(&cache, &root, &registry).expect("snapshot hit");
    assert_eq!(shown(&restored), shown(&fresh));
    // The fluid columns are read again, not kept.
    let water = restored.get(BlockStateId(3));
    assert_eq!((water.fluid, water.fluid_level), (Fluid::Water, 5));
    assert!(restored.get(BlockStateId(4)).waterlogged);
    assert!(fs::read_dir(&root).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".bin")
    }));

    // A changed source is another key: the loader runs again.
    fs::write(root.join("block-tags.json"), "changed").unwrap();
    assert!(load_in(&cache, &root, &registry).is_none());
}

/// A source changed between the stamps and the store (a preparation
/// overlapping the load): nothing is written, so the facts cannot be
/// restored later under the changed sources' key.
#[test]
fn snapshot_store_skips_the_write_when_sources_changed_since_the_load() {
    let base = fixture_dir("changed");
    let (root, cache) = (base.0.join("resources"), base.0.join(".horizon-cache"));
    let (registry, behaviours) = fixture(&root);
    let stamps_before = stamps(&root);
    let fresh = BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();

    fs::write(root.join("block-tags.json"), "changed under the load").unwrap();
    assert!(store_in(&cache, &root, &registry, &fresh, &stamps_before).is_err());
    assert!(load_in(&cache, &root, &registry).is_none());
}

#[test]
fn background_snapshot_is_written_once_writes_are_awaited() {
    let base = fixture_dir("background");
    let (root, cache) = (base.0.join("resources"), base.0.join(".horizon-cache"));
    let (registry, behaviours) = fixture(&root);
    let registry: &'static BlockRegistry = Box::leak(Box::new(registry));
    let stamps_before = stamps(&root);
    let fresh = BlockFacts::load_with_behaviour_json(&root, registry, &behaviours).unwrap();

    store_in_background(&cache, &root, registry, &fresh, &stamps_before).unwrap();
    wait_for_writes();
    let restored = load_in(&cache, &root, registry).expect("snapshot hit after waiting");
    assert_eq!(shown(&restored), shown(&fresh));
}

#[test]
fn snapshot_restore_rejects_an_air_that_is_not_the_registrys_air() {
    let base = fixture_dir("air");
    let root = base.0.join("resources");
    let (registry, behaviours) = fixture(&root);
    let fresh = BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();
    let mut snapshot = Snapshot::capture(&fresh);
    snapshot.air = registry.len() as u32;
    assert!(snapshot.restore(&registry).is_err());
}
