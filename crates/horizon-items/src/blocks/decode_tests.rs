use super::*;

#[test]
fn shape_identity_and_geometry_match_the_value_loader() -> crate::Result<()> {
    let inputs = [
        "[]",
        "[ ]",
        "[[0,0,0,1,1,1]]",
        "[ [0, 0, 0, 1, 1, 1] ]",
        "[[0.0,0,0,1,1,1]]",
        "[[0e0,0,0,1,1,1]]",
        "[[-0.0,0,0,1,1,1]]",
        "[[0,0,0,1,1,1,7]]",
        "[[0,0,0,1,1,1,8]]",
        "[[1,null,\"2\"],true,{}]",
        "[[1,null,\"\\u0032\"],true,{}]",
        "[{\"z\":0,\"a\":1}]",
        "[{\"a\":1,\"z\":0}]",
        "[[18446744073709551615,-9223372036854775808,1e20]]",
        "[{\"a\":2,\"a\":1,\"z\":0}]",
    ];
    let values = inputs
        .iter()
        .map(|s| serde_json::from_str::<Value>(s))
        .collect::<Result<Vec<_>, _>>()?;
    // Value equality merges signed zero; the legacy string keys do not.
    let keys: Vec<_> = values.iter().map(Value::to_string).collect();
    let mut shapes = Shapes::default();
    let actual = inputs
        .iter()
        .map(|s| {
            shapes.intern(Some(serde_json::from_str::<&RawValue>(s)?), || {
                panic!("array fallback")
            })
        })
        .collect::<crate::Result<Vec<_>>>()?;
    for (i, value) in values.iter().enumerate() {
        let expected: Vec<[f64; 6]> = value
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| {
                let b = b.as_array()?;
                Some(std::array::from_fn(|i| {
                    b.get(i).and_then(Value::as_f64).unwrap_or(0.0)
                }))
            })
            .collect();
        // Bit comparisons include negative zero.
        assert_eq!(
            actual[i]
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            expected
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        );
        for j in 0..values.len() {
            assert_eq!(
                Arc::ptr_eq(&actual[i], &actual[j]),
                keys[i] == keys[j],
                "{i}, {j}"
            );
        }
    }
    for input in ["null", "false", "7", "{}", "\"shape\""] {
        let raw = serde_json::from_str(input)?;
        let a = shapes.intern(Some(raw), || vec![[7.0; 6]])?;
        let b = shapes.intern(Some(raw), || vec![[7.0; 6]])?;
        assert_eq!(&*a, &[[7.0; 6]]);
        assert!(!Arc::ptr_eq(&a, &b)); // Fallbacks were never interned.
    }
    Ok(())
}

#[test]
fn typed_fields_keep_defaults_duplicates_and_wrong_type_behavior() -> crate::Result<()> {
    let input = r#"{"states":[null,[],{"id":0,"id":2,"emission":4.5,"dampening":"15",
        "hardness":-0.0,"skylight_down":true,"offset":true,"outline_offset":"true",
        "item":42,"render_shape":false,"sound":{"volume":null,"pitch":2,"break":{"id":"a\u0062"},
        "step":false,"hit":{"id":2}},"outline":[[0,1]],"unknown":{"nested":true}}]}"#;
    let parsed: Gameplay<'_> = serde_json::from_str(input)?;
    let entries = parsed.states.0.unwrap();
    assert_eq!(entries[0].id, None);
    assert_eq!(entries[1].id, None);
    let e = &entries[2];
    assert_eq!(e.id, Some(2));
    assert_eq!(e.emission.as_f64(), Some(4.5));
    assert_eq!(e.dampening.as_f64().unwrap_or(0.0), 0.0);
    assert_eq!(e.hardness.as_f64().unwrap().to_bits(), (-0.0f64).to_bits());
    assert!(e.skylight_down && e.outline_offset.unwrap_or(e.offset));
    assert_eq!(e.item, None);
    assert_eq!(e.render_shape, None);
    assert_eq!((e.sound.volume, e.sound.pitch), (1.0, 2.0));
    assert_eq!(e.sound.r#break.id.as_deref(), Some("ab"));
    assert_eq!(e.sound.step.id, None);
    assert_eq!(e.sound.hit.id, None);
    assert_eq!(e.outline.unwrap().get(), "[[0,1]]");
    for input in ["null", "[]", "{}", r#"{"states":null}"#, r#"{"states":{}}"#] {
        let parsed: Gameplay<'_> = serde_json::from_str(input)?;
        assert!(parsed.states.0.is_none());
    }
    for input in [
        r#"{"states":["#,
        r#"{"states":[{"id":1e400}]}"#,
        "{} trailing",
        r#"{"unknown":1e400}"#,
    ] {
        let before = serde_json::from_str::<Value>(input).err().unwrap();
        let after = serde_json::from_str::<Gameplay<'_>>(input).err().unwrap();
        assert_eq!(before.classify(), after.classify());
    }
    Ok(())
}

#[test]
fn raw_shape_capture_keeps_original_json_errors() {
    let deep = format!("{}0{}", "[".repeat(130), "]".repeat(130));
    let inputs = [
        br#"{"states":[{"outline":[[1e400]],"outline":[]}]}"#.to_vec(),
        format!("{{\"states\":[{{\"outline\":{deep}}}]}}").into_bytes(),
        br#"{"states":[{"outline":[[0]]}]} trailing"#.to_vec(),
        b"{\"states\":[{\"outline\":[[\"\xff\"]]}]}".to_vec(),
    ];
    for input in inputs {
        let old = serde_json::from_slice::<Value>(&input).err().unwrap();
        let new = serde_json::from_slice::<Validate>(&input).err().unwrap();
        assert_eq!(
            (old.classify(), old.line(), old.column()),
            (new.classify(), new.line(), new.column())
        );
    }
}

#[test]
fn the_validation_error_still_fails_the_load_first() {
    // The typed decode reads this shape (raw), the validation pass rejects
    // its number, and the empty behaviour document would fail the load next.
    let facts = br#"{"states":[{"id":0,"outline":[[1e400]]}]}"#;
    let expected = serde_json::from_slice::<Value>(facts)
        .unwrap_err()
        .to_string();
    let root = std::env::temp_dir().join(format!("horizon-facts-validate-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("gameplay-facts.json"), facts).unwrap();
    let registry = horizon_world::registry::BlockRegistry::from_facts_json(
        &br#"{"states":[["minecraft:air",true,false,"","minecraft:air"]],"defaults":{"minecraft:air":0}}"#[..],
    )
    .unwrap();
    let expected = format!("{}: {expected}", root.join("gameplay-facts.json").display());
    for parallel in [false, true] {
        let error = super::super::BlockFacts::load_with_projection(
            &root,
            &registry,
            &Value::Null,
            parallel,
        )
        .err()
        .unwrap();
        assert_eq!(error.to_string(), expected, "parallel: {parallel}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_state_past_the_registry_has_airs_facts() {
    let registry = horizon_world::registry::BlockRegistry::from_facts_json(
        &br#"{"states":[["minecraft:air",true,false,"","minecraft:air"],["minecraft:stone",true,false,"","minecraft:stone"]],"defaults":{"minecraft:air":0,"minecraft:stone":1}}"#[..],
    )
    .unwrap();
    let root = std::env::temp_dir().join(format!("horizon-facts-unknown-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("gameplay-facts.json"),
        br#"{"states":[{"id":0},{"id":1}]}"#,
    )
    .unwrap();
    let behaviours = serde_json::json!({
        "states": [[0, 0], [0, 0]],
        "blocks": [
            {"name": "minecraft:air", "class": ["Block"]},
            {"name": "minecraft:stone", "class": ["Block"]},
        ],
    });
    let facts =
        super::super::BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();
    std::fs::remove_dir_all(&root).unwrap();

    let id = horizon_world::registry::BlockStateId;
    assert_eq!(&*facts.get(id(1)).name, "minecraft:stone");
    assert!(!facts.is_air(id(1)));
    assert_eq!(&*facts.get(id(2)).name, "minecraft:air");
    assert!(facts.is_air(id(2)));
}

/// `BlockState.shouldSpawnTerrainParticles()`: an export that names
/// `terrain_particles` off (`barrier`, `structure_void` in 1.21.11) suppresses
/// the break crumbs; a state without the field keeps them (the 26.3 default).
#[test]
fn no_terrain_particles_states_suppress_the_break_crumbs() {
    let registry = horizon_world::registry::BlockRegistry::from_facts_json(
        &br#"{"states":[["minecraft:air",true,false,"","minecraft:air"],["minecraft:stone",true,false,"","minecraft:stone"],["minecraft:barrier",true,false,"","minecraft:barrier"]],"defaults":{"minecraft:air":0,"minecraft:stone":1,"minecraft:barrier":2}}"#[..],
    )
    .unwrap();
    let root = std::env::temp_dir().join(format!("horizon-facts-crumbs-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // stone omits the field (defaults to true); barrier names it false.
    std::fs::write(
        root.join("gameplay-facts.json"),
        br#"{"states":[{"id":0},{"id":1},{"id":2,"terrain_particles":false}]}"#,
    )
    .unwrap();
    let behaviours = serde_json::json!({
        "states": [[0, 0], [0, 0], [0, 0]],
        "blocks": [
            {"name": "minecraft:air", "class": ["Block"]},
            {"name": "minecraft:stone", "class": ["Block"]},
            {"name": "minecraft:barrier", "class": ["BarrierBlock", "Block"]},
        ],
    });
    let facts =
        super::super::BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();
    std::fs::remove_dir_all(&root).unwrap();

    let id = horizon_world::registry::BlockStateId;
    assert!(facts.get(id(1)).terrain_particles, "stone keeps its crumbs");
    assert!(!facts.get(id(2)).terrain_particles, "barrier suppresses them");
}

/// The tables a 1.21.11 root prepared from the data generator reports holds, and the plains blocks carry the facts the mesher
/// and light tables read. Reads `.local/`; ignored like the other content
/// tests, so a machine without the reports skips it.
#[test]
#[ignore]
fn one_twenty_one_eleven_tables_decode_in_registry_order() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.local/horizon-client/1.21.11");
    if !root.join("gameplay-facts.json").exists() {
        return;
    }
    let facts_json = std::fs::read(root.join("facts.json")).unwrap();
    let (registry, _) =
        horizon_world::registry::BlockRegistry::from_facts_json_with_flags(&facts_json[..])
            .unwrap();
    assert_eq!(registry.len(), 29671);
    let behaviours: Value =
        serde_json::from_slice(&std::fs::read(root.join("block-behaviours.json")).unwrap())
            .unwrap();
    let facts =
        super::super::BlockFacts::load_with_behaviour_json(&root, &registry, &behaviours).unwrap();
    assert_eq!(facts.states.len(), registry.len());

    let state = |name: &str| {
        let id = registry.default_state(name).expect("state");
        facts.get(id)
    };
    assert_eq!(
        state("minecraft:grass_block").render_shape,
        super::super::RenderShape::Model
    );
    assert!(state("minecraft:grass_block").solid_render);
    assert_eq!(
        state("minecraft:water").render_shape,
        super::super::RenderShape::Invisible
    );
    assert_eq!(state("minecraft:water").fluid, super::super::Fluid::Water);
    assert!(!state("minecraft:water").full_collision);
    // `TintedGlassBlock.getLightBlock` returns 15: see-through, but no light.
    assert!(!state("minecraft:tinted_glass").can_occlude);
    assert_eq!(state("minecraft:tinted_glass").dampening, 15);
    // `Blocks.leavesProperties` calls `.noOcclusion()` for every leaf block and
    // `LeavesBlock.getLightBlock` returns 1, so a canopy dims the sky by one
    // instead of occluding like stone.
    assert!(!state("minecraft:oak_leaves").can_occlude);
    assert!(!state("minecraft:oak_leaves").solid_render);
    assert_eq!(state("minecraft:oak_leaves").dampening, 1);
    assert!(!state("minecraft:oak_leaves").skylight_down);
    assert!(state("minecraft:short_grass").skylight_down);
    assert!(!state("minecraft:short_grass").solid_render);
    // The tables name vanilla's offset function: short grass jitters on all
    // three axes (0.25 horizontal, 0.2 vertical), a flower only horizontally,
    // and a cobweb coral or mushroom, which pass for plants by shape, not at all.
    assert_eq!(state("minecraft:short_grass").max_offset(), Some((0.25, 0.2)));
    assert_eq!(state("minecraft:dandelion").max_offset(), Some((0.25, 0.0)));
    assert_eq!(
        state("minecraft:pointed_dripstone").max_offset(),
        Some((0.125, 0.0))
    );
    assert_eq!(state("minecraft:small_dripleaf").max_offset(), Some((0.25, 0.1)));
    assert_eq!(state("minecraft:tall_seagrass").max_offset(), Some((0.25, 0.0)));
    assert_eq!(state("minecraft:cobweb").max_offset(), None);
    assert_eq!(state("minecraft:tube_coral").max_offset(), None);
    assert_eq!(state("minecraft:red_mushroom").max_offset(), None);
    // A chest collides as the unit cube (`full_collision`) but its `getShape`
    // — the pick box and the volume `addDestroyBlockEffect` fills with crumbs
    // — is `Block.column(14, 0, 14)`, not the whole block. The old export gave
    // every `UNIT_SHAPE_TYPES` block the full cube for both, so the cursor and
    // the break particles covered the whole cell instead of the chest.
    assert!(state("minecraft:chest").full_collision);
    assert_eq!(
        &*state("minecraft:chest").outline,
        [[1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:skeleton_skull").outline,
        [[4.0 / 16.0, 0.0, 4.0 / 16.0, 12.0 / 16.0, 8.0 / 16.0, 12.0 / 16.0]]
    );
    // `CactusFlowerBlock.getShape = Block.column(14, 0, 12)`: the drawn model
    // is the diagonal `cross` template, so a model-derived outline is empty and
    // the flower could not be picked. The class box answers instead.
    assert_eq!(
        &*state("minecraft:cactus_flower").outline,
        [[1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 12.0 / 16.0, 15.0 / 16.0]]
    );
    // `DriedGhastBlock.SHAPE = Block.column(10, 10, 0, 10)` and
    // `CopperGolemStatueBlock.SHAPE = Block.column(10, 0, 14)`: block-entity
    // models draw them, so the class boxes, not the empty model, are the pick.
    assert_eq!(
        &*state("minecraft:dried_ghast").outline,
        [[3.0 / 16.0, 0.0, 3.0 / 16.0, 13.0 / 16.0, 10.0 / 16.0, 13.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:copper_golem_statue").outline,
        [[3.0 / 16.0, 0.0, 3.0 / 16.0, 13.0 / 16.0, 14.0 / 16.0, 13.0 / 16.0]]
    );
    // `SignBlock.getShape = Block.column(8, 0, 16)` and
    // `ChainBlock.SHAPES = rotateAllAxis(Block.cube(3, 3, 16))`: signs and chains
    // draw through block entities, so a model-derived outline was the full cube
    // and the cursor/break particles covered the whole cell.
    assert_eq!(
        &*state("minecraft:oak_sign").outline,
        [[4.0 / 16.0, 0.0, 4.0 / 16.0, 12.0 / 16.0, 1.0, 12.0 / 16.0]]
    );
    // `default_state` is `axis=y`, so the 3/16 bar runs the whole height.
    assert_eq!(
        &*state("minecraft:iron_chain").outline,
        [[6.5 / 16.0, 0.0, 6.5 / 16.0, 9.5 / 16.0, 1.0, 9.5 / 16.0]]
    );
    // Default ceiling hanging sign is `rotation=0`: the Z chains, not the cube
    // an empty block-entity model used to leave. A wall sign facing north is
    // the plank plus those chains.
    assert_eq!(
        &*state("minecraft:oak_hanging_sign").outline,
        [[1.0 / 16.0, 0.0, 7.0 / 16.0, 15.0 / 16.0, 10.0 / 16.0, 9.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:oak_wall_hanging_sign").outline,
        [
            [0.0, 14.0 / 16.0, 6.0 / 16.0, 1.0, 1.0, 10.0 / 16.0],
            [1.0 / 16.0, 0.0, 7.0 / 16.0, 15.0 / 16.0, 10.0 / 16.0, 9.0 / 16.0],
        ]
    );
    // `CopperChestBlock` inherits `ChestBlock.getShape`: full collision but the
    // 14-wide pick column, like a plain chest (not the cube an outside
    // `UNIT_SHAPE_TYPES` membership used to leave).
    assert!(state("minecraft:copper_chest").full_collision);
    assert_eq!(
        &*state("minecraft:copper_chest").outline,
        [[1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 14.0 / 16.0, 15.0 / 16.0]]
    );
    // `PlayerHeadBlock`/`WitherSkullBlock` inherit `SkullBlock.SHAPE`
    // (`column(8, 0, 8)`): full collision, the 8-cube pick box.
    assert!(state("minecraft:player_head").full_collision);
    assert_eq!(
        &*state("minecraft:player_head").outline,
        [[4.0 / 16.0, 0.0, 4.0 / 16.0, 12.0 / 16.0, 8.0 / 16.0, 12.0 / 16.0]]
    );
    // `EndPortalBlock`: full collision, `getShape = column(16, 6, 12)`.
    assert!(state("minecraft:end_portal").full_collision);
    assert_eq!(
        &*state("minecraft:end_portal").outline,
        [[0.0, 6.0 / 16.0, 0.0, 1.0, 12.0 / 16.0, 1.0]]
    );
    // `SweetBerryBushBlock` age 0 is `column(10, 0, 8)`; a plant, not a cube.
    assert!(!state("minecraft:sweet_berry_bush").full_collision);
    assert_eq!(
        &*state("minecraft:sweet_berry_bush").outline,
        [[3.0 / 16.0, 0.0, 3.0 / 16.0, 13.0 / 16.0, 8.0 / 16.0, 13.0 / 16.0]]
    );
    // `BubbleColumnBlock.getShape` is `Shapes.empty()`: never a pick target.
    assert!(state("minecraft:bubble_column").outline.is_empty());
    // `BaseTorchBlock.SHAPE = Block.column(4, 0, 10)`. The model stick is 2px,
    // so the pick used to miss the outer pixels of a standing torch.
    assert_eq!(
        &*state("minecraft:torch").outline,
        [[6.0 / 16.0, 0.0, 6.0 / 16.0, 10.0 / 16.0, 10.0 / 16.0, 10.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:redstone_torch").outline,
        [[6.0 / 16.0, 0.0, 6.0 / 16.0, 10.0 / 16.0, 10.0 / 16.0, 10.0 / 16.0]]
    );
    // `WallTorchBlock.SHAPES` (reused by `RedstoneWallTorchBlock`):
    // `rotateHorizontal(boxZ(5, 3, 13, 11, 16))`; facing north gives x 5..11.
    assert_eq!(
        &*state("minecraft:wall_torch").outline,
        [[5.0 / 16.0, 3.0 / 16.0, 11.0 / 16.0, 11.0 / 16.0, 13.0 / 16.0, 1.0]]
    );
    // Rotated models leave no axis-aligned element, so the pick used to miss
    // these. Defaults: amethyst faces up, dripstone tip up.
    assert_eq!(
        &*state("minecraft:sugar_cane").outline,
        [[2.0 / 16.0, 0.0, 2.0 / 16.0, 14.0 / 16.0, 1.0, 14.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:amethyst_cluster").outline,
        [[3.0 / 16.0, 0.0, 3.0 / 16.0, 13.0 / 16.0, 7.0 / 16.0, 13.0 / 16.0]]
    );
    assert_eq!(
        &*state("minecraft:pointed_dripstone").outline,
        [[5.0 / 16.0, 0.0, 5.0 / 16.0, 11.0 / 16.0, 11.0 / 16.0, 11.0 / 16.0]]
    );
    // `LadderBlock.SHAPES = rotateHorizontal(boxZ(16, 13, 16))`. The model is a
    // zero-thick plane, so the pick used to miss the 3-pixel slab.
    assert_eq!(
        &*state("minecraft:ladder").outline,
        [[0.0, 0.0, 13.0 / 16.0, 1.0, 1.0, 1.0]]
    );
    // `AttachedStemBlock.SHAPES = rotateHorizontal(boxZ(4, 0, 10, 0, 10))`.
    assert_eq!(
        &*state("minecraft:attached_melon_stem").outline,
        [[6.0 / 16.0, 0.0, 0.0, 10.0 / 16.0, 10.0 / 16.0, 10.0 / 16.0]]
    );
    // `BrewingStandBlock.SHAPE = or(column(2, 2, 14), column(14, 0, 2))`.
    assert_eq!(
        &*state("minecraft:brewing_stand").outline,
        [
            [7.0 / 16.0, 2.0 / 16.0, 7.0 / 16.0, 9.0 / 16.0, 14.0 / 16.0, 9.0 / 16.0],
            [1.0 / 16.0, 0.0, 1.0 / 16.0, 15.0 / 16.0, 2.0 / 16.0, 15.0 / 16.0],
        ]
    );
}
