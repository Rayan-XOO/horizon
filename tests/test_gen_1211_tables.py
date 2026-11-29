import json
from pathlib import Path
import tempfile
import unittest

from tools import gen_1211_tables as tables


class BlockTagBundleTests(unittest.TestCase):
    def test_ocean_floor_stops_at_solid_blocks_below_liquids(self):
        with tempfile.TemporaryDirectory() as directory:
            kinds = {
                "minecraft:stone": "minecraft:block",
                "minecraft:oak_leaves": "minecraft:leaves",
                "minecraft:water": "minecraft:liquid",
                "minecraft:lava": "minecraft:liquid",
            }
            full = {name: kind != "minecraft:liquid" for name, kind in kinds.items()}
            tags = tables.block_tag_bundle(Path(directory), kinds, kinds, full)

        self.assertEqual(
            json.loads(tags["minecraft:blocks_motion_in_heightmap"])["values"],
            ["minecraft:oak_leaves", "minecraft:stone"],
        )
        self.assertEqual(
            json.loads(tags["minecraft:blocks_motion_in_heightmap_no_leaves"])["values"],
            ["minecraft:stone"],
        )

    def test_chorus_uses_end_stone_for_its_native_support(self):
        with tempfile.TemporaryDirectory() as directory:
            blocks = {"minecraft:end_stone": {}, "minecraft:stone": {}}
            kinds = dict.fromkeys(blocks, "minecraft:block")
            full = dict.fromkeys(blocks, True)
            tags = tables.block_tag_bundle(Path(directory), blocks, kinds, full)

        for name in ("supports_chorus_plant", "supports_chorus_flower"):
            self.assertEqual(
                json.loads(tags[f"minecraft:{name}"])["values"],
                ["minecraft:end_stone"],
            )

    def test_seagrass_excludes_magma_from_its_native_support(self):
        with tempfile.TemporaryDirectory() as directory:
            blocks = {"minecraft:magma_block": {}, "minecraft:stone": {}}
            kinds = dict.fromkeys(blocks, "minecraft:block")
            full = dict.fromkeys(blocks, True)
            tags = tables.block_tag_bundle(Path(directory), blocks, kinds, full)

        self.assertEqual(
            json.loads(tags["minecraft:cannot_support_seagrass"])["values"],
            ["minecraft:magma_block"],
        )

    def test_bamboo_uses_the_legacy_planting_and_podzol_tags(self):
        with tempfile.TemporaryDirectory() as directory:
            data = Path(directory)
            tags = data / "minecraft/tags/block"
            tags.mkdir(parents=True)
            native_tags = {
                "bamboo_plantable_on": ["#minecraft:dirt", "minecraft:gravel"],
                "dirt": ["minecraft:grass_block", "minecraft:mud"],
            }
            for name, values in native_tags.items():
                (tags / f"{name}.json").write_text(json.dumps({"values": values}), encoding="utf-8")
            bundle = tables.block_tag_bundle(data, [], {}, {})

        for name, target in (
            ("supports_bamboo", "bamboo_plantable_on"),
            ("beneath_bamboo_podzol_replaceable", "dirt"),
        ):
            self.assertEqual(
                json.loads(bundle[f"minecraft:{name}"])["values"],
                [f"#minecraft:{target}"],
            )
        for name, values in native_tags.items():
            self.assertEqual(json.loads(bundle[f"minecraft:{name}"])["values"], values)


class FeatureBundleTests(unittest.TestCase):
    def test_configured_feature_ids_join_the_existing_command_registries(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "command-registries.json"
            component_registry = "minecraft:data_component_type"
            feature_registry = "minecraft:worldgen/feature"
            commands = {
                "by_registry": {
                    component_registry: {"ids": ["minecraft:potion_contents"]},
                    feature_registry: {"ids": ["minecraft:old"], "tags": ["test:plants"]},
                },
                "persistent_components": ["minecraft:potion_contents"],
            }
            path.write_text(json.dumps(commands), encoding="utf-8")
            tables.write_feature_command_ids(root, ["test:caves/plant", "minecraft:chorus_plant"])
            result = json.loads(path.read_text(encoding="utf-8"))
        self.assertEqual(result["persistent_components"], commands["persistent_components"])
        self.assertEqual(result["by_registry"][component_registry], commands["by_registry"][component_registry])
        self.assertEqual(result["by_registry"][feature_registry], {
            "ids": ["minecraft:chorus_plant", "test:caves/plant"],
            "tags": ["test:plants"],
        })

    def test_legacy_root_system_checks_only_the_tree_column(self):
        places = {"feature": "minecraft:azalea_tree", "placement": []}
        result = tables.feature_definition({
            "type": "minecraft:root_system",
            "config": {"feature": places, "required_vertical_space_for_tree": 3},
        })
        self.assertEqual(result, {
            "type": "minecraft:root_system",
            "feature": places,
            "required_vertical_space_for_tree": 3,
            "level_test_distance": 0,
            "max_level_deviation": 0,
            "stop_at_surface": False,
        })

    def test_legacy_ice_spike_keeps_its_ground_and_replaceable_blocks(self):
        source = {"type": "minecraft:ice_spike", "config": {}}
        self.assertEqual(tables.feature_definition(source), {
            "type": "minecraft:spike",
            "state": "minecraft:packed_ice",
            "can_place_on": {"type": "minecraft:matching_blocks", "blocks": "minecraft:snow_block"},
            "can_replace": {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
                {"type": "minecraft:matching_blocks", "blocks": ["minecraft:snow_block", "minecraft:ice"]},
            ]},
        })

    def test_legacy_pointed_dripstone_preserves_the_nested_feature_probabilities(self):
        source = {"type": "minecraft:simple_random_selector", "config": {"features": [{
            "feature": {"type": "minecraft:pointed_dripstone", "config": {
                "chance_of_taller_dripstone": 0.4,
                "chance_of_directional_spread": 0.6,
                "chance_of_spread_radius2": 0.3,
                "chance_of_spread_radius3": 0.2,
            }},
            "placement": [],
        }]}}
        self.assertEqual(tables.feature_definition(source), {
            "type": "minecraft:simple_random_selector", "features": [{
                "feature": {
                    "type": "minecraft:speleothem",
                    "base_block": "minecraft:dripstone_block",
                    "pointed_block": "minecraft:pointed_dripstone",
                    "replaceable_blocks": "#minecraft:dripstone_replaceable_blocks",
                    "chance_of_taller_generation": 0.4,
                    "chance_of_directional_spread": 0.6,
                    "chance_of_spread_radius2": 0.3,
                    "chance_of_spread_radius3": 0.2,
                },
                "placement": [],
            }],
        })

    def test_legacy_lake_keeps_its_grid_origin_and_protected_blocks(self):
        fluid = {"type": "minecraft:simple_state_provider", "state": {"Name": "minecraft:lava"}}
        barrier = {"type": "minecraft:simple_state_provider", "state": {"Name": "minecraft:stone"}}
        source = {"type": "minecraft:lake", "config": {"fluid": fluid, "barrier": barrier}}
        result = tables.feature_definition(source)
        self.assertEqual(result, {"type": "minecraft:sequence", "features": [{
            "feature": {
                "type": "minecraft:lake",
                "fluid": {**fluid, "type": "minecraft:simple"},
                "barrier": {**barrier, "type": "minecraft:simple"},
                "can_place_feature": {"type": "minecraft:true"},
                "can_replace_with_air_or_fluid": {"type": "minecraft:not", "predicate": {
                    "type": "minecraft:matching_block_tag", "tag": "minecraft:features_cannot_replace",
                }},
                "can_replace_with_barrier": {"type": "minecraft:not", "predicate": {
                    "type": "minecraft:matching_block_tag", "tag": "minecraft:lava_pool_stone_cannot_replace",
                }},
            },
            "placement": [{"type": "minecraft:offset", "x": 8, "y": 0, "z": 8}],
        }]})

    def test_legacy_huge_mushrooms_use_dirt_or_mushroom_ground(self):
        for kind in ("huge_red_mushroom", "huge_brown_mushroom"):
            with self.subTest(kind=kind):
                source = {"type": f"minecraft:{kind}", "config": {"foliage_radius": 2}}
                self.assertEqual(tables.feature_definition(source), {
                    "type": f"minecraft:{kind}",
                    "foliage_radius": 2,
                    "can_place_on": {"type": "minecraft:any_of", "predicates": [
                        {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
                        {"type": "minecraft:matching_block_tag", "tag": "minecraft:mushroom_grow_block"},
                    ]},
                })

    def test_forest_rocks_use_the_existing_blob_with_legacy_ground_tags(self):
        state = {"Name": "minecraft:mossy_cobblestone"}
        feature = {"type": "minecraft:forest_rock", "config": {"state": state}}
        self.assertEqual(tables.feature_definition(feature), {
            "type": "minecraft:block_blob",
            "state": state,
            "can_place_on": {"type": "minecraft:all_of", "predicates": [
                {"type": "minecraft:not", "predicate": {
                    "type": "minecraft:matching_blocks",
                    "blocks": ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"],
                }},
                {"type": "minecraft:any_of", "predicates": [
                    {"type": "minecraft:matching_block_tag", "tag": "minecraft:dirt"},
                    {"type": "minecraft:matching_block_tag", "tag": "minecraft:base_stone_overworld"},
                ]},
            ]},
        })

    def test_legacy_noise_providers_preserve_their_octaves_and_normalization(self):
        noise = {"firstOctave": -3, "amplitudes": [1.0, 0.0, 0.25]}
        expected_noise = {
            "base_octave": -3,
            "amplitude_modifiers": [1.0, 0.0, 0.25],
            "octave_count": 3,
            "normalize": "legacy",
        }
        for kind in ("noise", "noise_threshold", "dual_noise"):
            with self.subTest(kind=kind):
                before = {"type": f"minecraft:{kind}_provider", "noise": noise, "seed": 2345}
                after = {"type": f"minecraft:{kind}", "noise": expected_noise, "seed": 2345}
                if kind == "dual_noise":
                    before["slow_noise"] = {"firstOctave": -10, "amplitudes": [1.0]}
                    after["slow_noise"] = {
                        "base_octave": -10,
                        "amplitude_modifiers": [1.0],
                        "octave_count": 1,
                        "normalize": "legacy",
                    }
                self.assertEqual(tables.feature_definition(before), after)

    def test_random_offset_places_xz_spread_on_both_horizontal_axes(self):
        spread = {"type": "minecraft:uniform", "min_inclusive": -2, "max_inclusive": 3}
        feature = {
            "feature": "minecraft:disk_grass",
            "placement": [
                {"type": "minecraft:random_offset", "xz_spread": spread, "y_spread": -1},
                {"type": "minecraft:biome"},
            ],
        }
        self.assertEqual(tables.feature_definition(feature), {
            "feature": "minecraft:disk_grass",
            "placement": [
                {"type": "minecraft:offset", "x": spread, "y": -1, "z": spread},
                {"type": "minecraft:biome"},
            ],
        })

    def test_powered_block_keeps_all_six_vanilla_signal_levels(self):
        # PoweredBlock in the real 1.21.11 jar emits 15 in all six directions.
        physics = {"signal_source": True, "weak": 0xFFFFFF, "strong": 0}
        self.assertEqual(tables.behaviour_state(True, True, physics, air=False),
                         [63, 9, 0, 0, False, 0xFFFFFF, 0])
        self.assertEqual(tables.behaviour_state(False, False, {}, air=False), [0, 0])

    def test_air_is_distinct_from_other_non_solid_blocks_in_behaviour_rows(self):
        # StateFacts reads the AIR bit from the behaviour row for world-surface heights.
        self.assertEqual(tables.behaviour_state(False, False, {}, air=True), [0, 2])
        self.assertEqual(tables.behaviour_state(False, False, {}, air=False), [0, 0])

    def test_seagrass_live_survival_receives_its_base_classes_and_fluid(self):
        self.assertEqual(
            tables.TYPE_CLASSES["minecraft:seagrass"],
            ["SeagrassBlock", "VegetationBlock", "Block"],
        )
        self.assertEqual(
            tables.TYPE_CLASSES["minecraft:tall_seagrass"],
            ["TallSeagrassBlock", "DoublePlantBlock", "VegetationBlock", "Block"],
        )
        for name, properties, expected in (
            ("water", {"level": "0"}, [2, 8, False]),
            ("water", {"level": "3"}, [1, 5, False]),
            ("water", {"level": "8"}, [1, 8, True]),
            ("tall_seagrass", {"half": "lower"}, [2, 8, False]),
            ("tall_seagrass", {"half": "upper"}, [2, 8, False]),
            ("seagrass", {}, [2, 8, False]),
        ):
            with self.subTest(name=name, properties=properties):
                fluid = tables.seagrass_fluid_state(f"minecraft:{name}", properties)
                self.assertEqual(
                    tables.behaviour_state(False, name != "water", {}, air=False, fluid=fluid)[2:5],
                    expected,
                )

    def test_interactive_block_types_use_level_dispatch_classes(self):
        expected_classes = {
            "minecraft:enchantment_table": ["EnchantingTableBlock", "Block"],
            "minecraft:shulker_box": ["ShulkerBoxBlock", "Block"],
        }
        for block_type, classes in expected_classes.items():
            with self.subTest(block_type=block_type):
                self.assertEqual(tables.TYPE_CLASSES.get(block_type), classes)

    def test_configured_feature_config_reaches_the_engine_decoder(self):
        ore = {
            "type": "minecraft:ore",
            "config": {"size": 9, "targets": [{"state": {"Name": "minecraft:iron_ore"}}]},
        }
        self.assertEqual(tables.feature_definition(ore), {
            "type": "minecraft:ore", "size": 9,
            "targets": [{"state": {"Name": "minecraft:iron_ore"}}],
        })
        self.assertIn("config", ore)

    def test_disk_rule_provider_keeps_its_fallback_and_ordered_rules(self):
        source = {"type": "minecraft:disk", "config": {"state_provider": {
            "fallback": {"type": "minecraft:simple_state_provider", "state": {"Name": "minecraft:sand"}},
            "rules": [{"if_true": {"type": "minecraft:matching_blocks", "blocks": "minecraft:air", "offset": [0, -1, 0]},
                       "then": {"type": "minecraft:simple_state_provider", "state": {"Name": "minecraft:sandstone"}}}]
        }}}
        result = tables.feature_definition(source)["state_provider"]
        self.assertEqual(result, {
            "type": "minecraft:rule_based",
            "fallback": {"type": "minecraft:simple", "state": {"Name": "minecraft:sand"}},
            "rules": [{"if_true": {"type": "minecraft:matching_blocks", "blocks": "minecraft:air", "offset": [0, -1, 0]},
                       "then": {"type": "minecraft:simple", "state": {"Name": "minecraft:sandstone"}}}]
        })
        self.assertNotIn("type", source["config"]["state_provider"])

    def test_nested_feature_providers_use_the_engine_codec_names(self):
        source = {"type": "minecraft:random_patch", "config": {
            "feature": {"feature": {"type": "minecraft:simple_block", "config": {
                "to_place": {"type": "minecraft:weighted_state_provider", "entries": [
                    {"data": {"Name": "minecraft:poppy"}, "weight": 2},
                    {"data": {"Name": "minecraft:dandelion"}, "weight": 1},
                ]},
            }}, "placement": []},
        }}
        result = tables.feature_definition(source)
        feature = result["feature"]["feature"]
        self.assertEqual(feature, {"type": "minecraft:simple_block", "to_place": {
            "type": "minecraft:weighted", "entries": [
                {"data": {"Name": "minecraft:poppy"}, "weight": 2},
                {"data": {"Name": "minecraft:dandelion"}, "weight": 1},
            ],
        }})
        self.assertIn("config", source["config"]["feature"]["feature"])

    def test_spring_fluid_state_keeps_its_falling_property(self):
        result = tables.feature_definition({"type": "minecraft:spring_feature", "config": {
            "state": {"Name": "minecraft:water", "Properties": {"falling": "true"}},
            "rock_count": 4,
        }})
        self.assertEqual(result, {"type": "minecraft:spring_feature",
                                 "state": {"id": "minecraft:water", "properties": {"falling": "true"}},
                                 "rock_count": 4})

    def test_legacy_tree_dirt_provider_keeps_its_placement_condition(self):
        dirt = {"type": "minecraft:simple_state_provider", "state": {"Name": "minecraft:dirt"}}
        source = {"type": "minecraft:tree", "config": {"dirt_provider": dirt}}
        expected_provider = {"type": "minecraft:simple", "state": {"Name": "minecraft:dirt"}}
        self.assertEqual(tables.feature_definition(source)["below_trunk_provider"], {
            "type": "minecraft:rule_based",
            "rules": [{"if_true": {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:not", "predicate": {
                    "type": "minecraft:matching_block_tag", "tag": "minecraft:dirt",
                }},
                {"type": "minecraft:matching_blocks", "blocks": [
                    "minecraft:grass_block", "minecraft:mycelium",
                ]},
            ]}, "then": expected_provider}],
        })
        source["config"]["force_dirt"] = True
        self.assertEqual(tables.feature_definition(source)["below_trunk_provider"], expected_provider)


def empty_cells():
    return [[[False] * 16 for _ in range(16)] for _ in range(16)]


def fill(cells, low, high):
    for x in range(low[0], high[0]):
        for y in range(low[1], high[1]):
            for z in range(low[2], high[2]):
                cells[x][y][z] = True


class StateSelectionTests(unittest.TestCase):
    def test_a_variant_is_selected_by_every_property_it_names(self):
        blockstates = {
            "variants": {
                "facing=east,half=bottom": {"model": "east_bottom"},
                "facing=west,half=bottom": {"model": "west_bottom"},
                "facing=east,half=top": {"model": "east_top"},
            }
        }
        entries = tables.state_entries(
            blockstates, {"facing": "east", "half": "bottom", "waterlogged": "false"}
        )
        self.assertEqual(entries, [{"model": "east_bottom"}])

    def test_multipart_parts_follow_their_conditions(self):
        blockstates = {
            "multipart": [
                {"apply": {"model": "post"}},
                {
                    "when": {"north": "true"},
                    "apply": [{"model": "north", "y": 0}, {"model": "north2", "y": 180}],
                },
                {"when": {"OR": [{"north": "true"}, {"south": "true"}]}, "apply": {"model": "side"}},
            ]
        }
        entries = tables.state_entries(blockstates, {"north": "true", "south": "false"})
        self.assertEqual(
            entries,
            [{"model": "post"}, {"model": "north", "y": 0}, {"model": "north2", "y": 180},
             {"model": "side"}],
        )
        entries = tables.state_entries(blockstates, {"north": "false", "south": "false"})
        self.assertEqual(entries, [{"model": "post"}])

    def test_an_unmatched_variant_and_condition_select_nothing(self):
        blockstates = {
            "variants": {"facing=north": {"model": "north"}},
            "multipart": [{"when": {"east": "true"}, "apply": {"model": "east"}}],
        }
        self.assertEqual(tables.state_entries(blockstates, {"facing": "south"}), [])


class RotationTests(unittest.TestCase):
    def test_a_quarter_turn_moves_the_west_half_to_the_north_half(self):
        self.assertEqual(
            tables._rotated_box([0.0, 0.0, 0.0, 0.5, 1.0, 1.0], 0, 90),
            [0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
        )

    def test_two_quarter_turns_are_a_half_turn(self):
        box = [0.25, 0.0, 0.0, 0.75, 1.0, 1.0]
        turned = tables._rotated_box(box, 0, 180)
        self.assertEqual(turned, [0.25, 0.0, 0.0, 0.75, 1.0, 1.0])
        self.assertEqual(tables._rotated_box(box, 0, 360), box)


class CompressedGridTests(unittest.TestCase):
    def test_a_bottom_slab_keeps_only_its_own_step_planes(self):
        cells = empty_cells()
        fill(cells, [0, 0, 0], [16, 8, 16])
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.0, 1.0], [0.0, 0.5], [0.0, 1.0]])
        self.assertEqual(occupied, [1])

    def test_a_full_cube_is_one_cell(self):
        cells = empty_cells()
        fill(cells, [0, 0, 0], [16, 16, 16])
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.0, 1.0]] * 3)
        self.assertEqual(occupied, [1])

    def test_empty_borders_are_trimmed_and_the_geometry_is_kept(self):
        cells = empty_cells()
        fill(cells, [2, 0, 0], [6, 4, 16])
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.125, 0.375], [0.0, 0.25], [0.0, 1.0]])
        self.assertEqual(occupied, [1])

    def test_a_stair_keeps_its_lower_and_upper_planes(self):
        cells = empty_cells()
        fill(cells, [0, 0, 0], [16, 8, 16])
        fill(cells, [0, 8, 8], [16, 16, 16])
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.0, 1.0], [0.0, 0.5, 1.0], [0.0, 0.5, 1.0]])
        self.assertEqual(occupied, [1, 1, 0, 1])

    def test_an_empty_grid_has_no_shape(self):
        self.assertIsNone(tables.compressed_grid(empty_cells()))


class PerStateFactsTests(unittest.TestCase):
    def test_a_slabs_half_state_is_not_full_though_the_block_has_a_full_variant(self):
        bottom = empty_cells()
        fill(bottom, [0, 0, 0], [16, 8, 16])
        self.assertFalse(tables.state_is_full(bottom, True))
        double = empty_cells()
        fill(double, [0, 0, 0], [16, 16, 16])
        self.assertTrue(tables.state_is_full(double, False))

    def test_a_state_without_a_blockstate_file_keeps_the_blocks_answer(self):
        self.assertTrue(tables.state_is_full(None, True))
        self.assertFalse(tables.state_is_full(None, False))

    def test_a_full_cube_keeps_the_unit_outline_the_client_picks_against(self):
        # A full-cube state's outline is the unit cube: a pick ray needs a
        # face to enter, and an empty outline answered "no block".
        for kind in ("stone", "grass_block", "dirt", "oak_planks"):
            with self.subTest(kind=kind):
                self.assertEqual(
                    tables.outline_for_state(kind, {"snowy": "false"}, True),
                    [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
                )

class SoundTests(unittest.TestCase):
    def test_each_sound_type_carries_five_events_and_a_volume_and_pitch(self):
        for name, (volume, pitch, events) in tables.SOUND_TYPES.items():
            with self.subTest(type=name):
                self.assertEqual(len(events), 5)
                self.assertGreater(volume, 0.0)
                self.assertGreater(pitch, 0.0)
                self.assertTrue(all(event and ":" not in event or event.startswith("minecraft:") for event in events))

    def test_a_block_takes_its_own_sound_type_and_the_rest_fall_back_to_stone(self):
        self.assertEqual(tables.sound_entry("minecraft:oak_planks")["break"], {"id": "block.wood.break"})
        self.assertEqual(tables.sound_entry("minecraft:grass_block")["step"], {"id": "block.grass.step"})
        self.assertEqual(tables.sound_entry("minecraft:mud")["place"], {"id": "block.mud.place"})
        self.assertEqual(tables.sound_entry("minecraft:stone")["hit"], {"id": "block.stone.hit"})
        self.assertEqual(tables.sound_entry("minecraft:bricks")["break"], {"id": "block.stone.break"})

    def test_the_anvil_keeps_its_quiet_volume_and_water_is_silent(self):
        self.assertEqual(tables.SOUND_TYPES["ANVIL"][0], 0.3)
        self.assertEqual(tables.sound_entry("minecraft:anvil")["volume"], 0.3)
        self.assertEqual(tables.sound_entry("minecraft:water")["break"], {"id": "intentionally_empty"})

    def test_panes_and_stems_use_the_sound_types_of_the_1_21_11_blocks(self):
        glass = ["block.glass.break", "block.glass.step", "block.glass.place", "block.glass.hit", "block.glass.fall"]
        wood = ["block.wood.break", "block.wood.step", "block.wood.place", "block.wood.hit", "block.wood.fall"]
        hard_crop = ["block.wood.break", "block.wood.step", "item.crop.plant", "block.wood.hit", "block.wood.fall"]
        expected = {
            "glass_pane": glass,
            "white_stained_glass_pane": glass,
            "pumpkin_stem": hard_crop,
            "melon_stem": hard_crop,
            "attached_pumpkin_stem": wood,
            "attached_melon_stem": wood,
            "pumpkin": wood,
            "melon": wood,
        }
        events = ("break", "step", "place", "hit", "fall")
        for name, ids in expected.items():
            with self.subTest(block=name):
                sound = tables.sound_entry("minecraft:" + name)
                self.assertEqual([sound[event]["id"] for event in events], ids)


class FamilyCollisionTests(unittest.TestCase):
    def test_ladder_collision_reaches_three_pixels_from_its_support(self):
        name = "minecraft:ladder"
        directions = {
            "north": [[0.0, 1.0], [0.0, 1.0], [0.8125, 1.0]],
            "east": [[0.0, 0.1875], [0.0, 1.0], [0.0, 1.0]],
            "south": [[0.0, 1.0], [0.0, 1.0], [0.0, 0.1875]],
            "west": [[0.8125, 1.0], [0.0, 1.0], [0.0, 1.0]],
        }
        states = [(name, {"facing": facing, "waterlogged": "false"}) for facing in directions]
        shapes, cached = tables.collision_shapes(
            states, {name: False}, {name: name}, None, None, None, None
        )
        for (facing, coords), index in zip(directions.items(), cached, strict=True):
            with self.subTest(facing=facing):
                self.assertGreater(index, 1)
                self.assertEqual(shapes[index], tables.grid_shape(coords, [1]))

    def test_a_fence_post_and_its_arm_are_one_and_a_half_blocks_tall(self):
        cells = tables.fence_collision(
            {"north": "true", "south": "false", "east": "false", "west": "false"}
        )
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.375, 0.625], [0.0, 1.5], [0.0, 0.625]])
        self.assertEqual(occupied, [1])

    def test_a_wall_post_is_one_and_a_half_blocks_tall(self):
        cells = tables.wall_collision(
            {"north": "none", "south": "none", "east": "none", "west": "none"}
        )
        coords, occupied = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.25, 0.75], [0.0, 1.5], [0.25, 0.75]])
        self.assertEqual(occupied, [1])

    def test_a_closed_gate_blocks_its_whole_width_and_an_open_one_not(self):
        closed = tables.gate_collision({"open": "false", "facing": "north"})
        coords, occupied = tables.compressed_grid(closed)
        self.assertEqual(coords, [[0.0, 1.0], [0.0, 1.5], [0.375, 0.625]])
        self.assertEqual(occupied, [1])
        self.assertIsNone(
            tables.compressed_grid(tables.gate_collision({"open": "true"}))
        )

    def test_a_gate_along_the_other_axis_is_thin_in_x(self):
        cells = tables.gate_collision({"open": "false", "facing": "east"})
        coords, _ = tables.compressed_grid(cells)
        self.assertEqual(coords, [[0.375, 0.625], [0.0, 1.5], [0.0, 1.0]])


class FamilyTests(unittest.TestCase):
    def test_plants_are_walked_through(self):
        for kind in [
            "minecraft:flower",
            "minecraft:sapling",
            "minecraft:grass",
            "minecraft:torch",
            "minecraft:crop",
            "minecraft:mushroom",
            "minecraft:vine",
        ]:
            with self.subTest(kind=kind):
                self.assertIn(kind, tables.NO_COLLISION_TYPES)

    # `BlockBehaviour` gives these the unit cube for `getShape` whatever their
    # model draws, so a bed or a chest must occlude and collide like a cube
    # (its `getShape` outline, narrower than the cube, is
    # `unit_shape_get_shape`'s job, see UnitShapeOutlineTests).
    def test_entity_bodies_take_the_unit_cube_shape(self):
        for kind in ("minecraft:bed", "minecraft:chest", "minecraft:trapped_chest",
                     "minecraft:ender_chest", "minecraft:copper_chest",
                     "minecraft:shulker_box",
                     "minecraft:banner", "minecraft:wall_banner", "minecraft:skull",
                     "minecraft:wall_skull", "minecraft:decorated_pot"):
            with self.subTest(kind=kind):
                self.assertIn(kind, tables.UNIT_SHAPE_TYPES)
        for kind in ("minecraft:pitcher_crop", "minecraft:moving_piston", "minecraft:wall",
                     "minecraft:standing_sign"):
            with self.subTest(kind=kind):
                self.assertNotIn(kind, tables.UNIT_SHAPE_TYPES)

    def test_furniture_keeps_its_model_shape(self):
        for kind in [
            "minecraft:slab",
            "minecraft:stair",
            "minecraft:fence",
            "minecraft:wall",
            "minecraft:door",
            "minecraft:trapdoor",
        ]:
            with self.subTest(kind=kind):
                self.assertNotIn(kind, tables.NO_COLLISION_TYPES)


class UnitShapeOutlineTests(unittest.TestCase):
    """`UNIT_SHAPE_TYPES` blocks collide as the unit cube, but `getShape` (the
    pick box and the destroy-particle volume) is the class's own box from
    `Block.box`/`Block.column`/`Block.boxZ`, turned to the facing. The values
    below are those boxes computed from the 1.21.11 sources, not this code."""

    def test_a_bed_has_two_posts_on_the_connected_side(self):
        # `BedBlock.SHAPES` is the mattress, a 3 px post at (0, 0) and its
        # 90-degree rotation at (13, 0), rotated to the connected direction.
        # For a north-facing head the posts sit at x=0 and x=13 on z=0.
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:bed",
                {"facing": "north", "part": "head", "occupied": "false"},
            ),
            [
                [0.0, 0.0, 0.0, 3 / 16, 9 / 16, 3 / 16],
                [13 / 16, 0.0, 0.0, 1.0, 9 / 16, 3 / 16],
                [0.0, 3 / 16, 3 / 16, 1.0, 9 / 16, 1.0],
                [3 / 16, 3 / 16, 0.0, 13 / 16, 9 / 16, 3 / 16],
            ],
        )
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:bed",
                {"facing": "north", "part": "foot", "occupied": "true"},
            ),
            [
                [0.0, 0.0, 13 / 16, 3 / 16, 9 / 16, 1.0],
                [13 / 16, 0.0, 13 / 16, 1.0, 9 / 16, 1.0],
                [0.0, 3 / 16, 0.0, 1.0, 9 / 16, 13 / 16],
                [3 / 16, 3 / 16, 13 / 16, 13 / 16, 9 / 16, 1.0],
            ],
        )

    def test_a_single_chest_is_the_14_wide_14_tall_box(self):
        # `ChestBlock.SHAPE = Block.column(14, 0, 14)`.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:chest", {"type": "single"}),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 14 / 16, 15 / 16]],
        )

    def test_trapped_and_copper_chests_share_the_chest_box(self):
        # `TrappedChestBlock extends ChestBlock` and `CopperChestBlock` inherits
        # `ChestBlock.getShape`; a single one is the same 14/14 column, not the
        # unit cube the model-less fallback used to give (a full-cube cursor
        # outline and crumbs).
        for kind in ("minecraft:trapped_chest", "minecraft:copper_chest"):
            with self.subTest(kind=kind):
                self.assertEqual(
                    tables.unit_shape_get_shape(kind, {"type": "single"}),
                    [[1 / 16, 0.0, 1 / 16, 15 / 16, 14 / 16, 15 / 16]],
                )

    def test_an_ender_chest_is_the_14_wide_14_tall_column(self):
        # `EnderChestBlock.SHAPE = Block.column(14, 0, 14)`: a single box, never
        # a double half.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:ender_chest", {}),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 14 / 16, 15 / 16]],
        )

    def test_a_left_half_of_a_north_chest_fills_its_east_side(self):
        # `getConnectedDirection(LEFT) = facing.getClockWise()`: north -> east;
        # `HALF_SHAPES = rotateHorizontal(boxZ(14, 0, 14, 0, 15))` fills the
        # side the connected chest sits on, so a left(north) half reaches x=1.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:chest", {"type": "left", "facing": "north"}),
            [[1 / 16, 0.0, 1 / 16, 1.0, 14 / 16, 15 / 16]],
        )

    def test_a_right_half_of_a_north_chest_fills_its_west_side(self):
        # `getCounterClockWise()`: north -> west, so the half reaches x=0.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:chest", {"type": "right", "facing": "north"}),
            [[0.0, 0.0, 1 / 16, 15 / 16, 14 / 16, 15 / 16]],
        )

    def test_a_banner_is_its_8_wide_post(self):
        # `BannerBlock.SHAPE = Block.column(8, 0, 16)`, rotation-invariant.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:banner", {"rotation": "0"}),
            [[4 / 16, 0.0, 4 / 16, 12 / 16, 1.0, 12 / 16]],
        )

    def test_a_north_wall_banner_sits_on_its_north_face(self):
        # `WallBannerBlock.SHAPES = rotateHorizontal(boxZ(16, 0, 12.5, 14, 16))`
        # = box(0, 0, 14/16, 1, 12.5/16, 1); facing north keeps it as written.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:wall_banner", {"facing": "north"}),
            [[0.0, 0.0, 14 / 16, 1.0, 12.5 / 16, 1.0]],
        )

    def test_an_east_wall_banner_sits_on_its_east_face(self):
        # A quarter clockwise about the center turns the north box's z edge
        # into the east box's x edge: box(0, 0, 0, 1/8, 12.5/16, 1).
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:wall_banner", {"facing": "east"}),
            [[0.0, 0.0, 0.0, 0.125, 12.5 / 16, 1.0]],
        )

    def test_a_floor_skull_is_its_8_cube_and_a_piglin_head_its_10_cube(self):
        # `SkullBlock.SHAPE = column(8, 0, 8)`, `SHAPE_PIGLIN = column(10, 0, 8)`.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:skull", {}),
            [[4 / 16, 0.0, 4 / 16, 12 / 16, 8 / 16, 12 / 16]],
        )
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:skull", {}, "minecraft:piglin_head"),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 8 / 16, 13 / 16]],
        )

    def test_player_and_wither_heads_pick_as_their_8_cube(self):
        # `PlayerHeadBlock`/`WitherSkullBlock` inherit `SkullBlock.SHAPE`
        # (`column(8, 0, 8)`); the type-only lookup must find it by name.
        for name in ("minecraft:player_head", "minecraft:wither_skeleton_skull"):
            self.assertEqual(
                tables.unit_shape_get_shape("minecraft:player_head", {}, name),
                [[4 / 16, 0.0, 4 / 16, 12 / 16, 8 / 16, 12 / 16]],
                name,
            )

    def test_a_wall_head_picks_as_boxz_8_8_16_on_its_face(self):
        # `WallSkullBlock.SHAPES = rotateHorizontal(boxZ(8, 8, 16))`.
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:player_wall_head", {"facing": "north"}, "minecraft:player_wall_head"
            ),
            [[4 / 16, 4 / 16, 8 / 16, 12 / 16, 12 / 16, 1.0]],
        )

    def test_a_piglin_wall_head_is_10_wide_on_its_face(self):
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:piglinwallskull",
                {"facing": "north"},
                "minecraft:piglin_wall_head",
            ),
            [[3 / 16, 4 / 16, 8 / 16, 13 / 16, 12 / 16, 1.0]],
        )
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:piglinwallskull",
                {"facing": "east"},
                "minecraft:piglin_wall_head",
            ),
            [[0.0, 4 / 16, 3 / 16, 0.5, 12 / 16, 13 / 16]],
        )

    def test_a_copper_chest_picks_as_the_14_wide_chest_column(self):
        # `CopperChestBlock` inherits `ChestBlock.SHAPE = column(14, 0, 14)`.
        self.assertEqual(
            tables.unit_shape_get_shape(
                "minecraft:weathering_copper_chest",
                {"type": "single", "facing": "north"},
                "minecraft:copper_chest",
            ),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 14 / 16, 15 / 16]],
        )

    def test_an_end_portal_picks_as_its_16_by_6_column(self):
        # `EndPortalBlock.SHAPE = Block.column(16, 6, 12)`.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:end_portal", {}, "minecraft:end_portal"),
            [[0.0, 6 / 16, 0.0, 1.0, 12 / 16, 1.0]],
        )

    def test_a_sweet_berry_bush_picks_by_its_growth_stage(self):
        # `SweetBerryBushBlock.getShape`: age 0 `column(10, 0, 8)`, ripe the
        # unit block, otherwise `column(14, 0, 16)`.
        self.assertEqual(
            tables.class_pick_shape("minecraft:sweet_berry_bush", {"age": "0"}),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 8 / 16, 13 / 16]],
        )
        self.assertEqual(
            tables.class_pick_shape("minecraft:sweet_berry_bush", {"age": "3"}),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )
        self.assertEqual(
            tables.class_pick_shape("minecraft:sweet_berry_bush", {"age": "2"}),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 1.0, 15 / 16]],
        )

    def test_a_torchflower_crop_grows_its_6_wide_column(self):
        # `TorchflowerCropBlock.SHAPES = boxes(1, column(6, 0, 6 + age * 4))`.
        self.assertEqual(
            tables.class_pick_shape("minecraft:torchflower_crop", {"age": "0"}),
            [[5 / 16, 0.0, 5 / 16, 11 / 16, 6 / 16, 11 / 16]],
        )
        self.assertEqual(
            tables.class_pick_shape("minecraft:torchflower_crop", {"age": "1"}),
            [[5 / 16, 0.0, 5 / 16, 11 / 16, 10 / 16, 11 / 16]],
        )

    def test_bubble_column_and_moving_piston_have_no_pick_shape(self):
        # `BubbleColumnBlock`/`MovingPistonBlock.getShape` are `Shapes.empty()`.
        self.assertEqual(tables.class_pick_shape("minecraft:bubble_column", {}), [])

    def test_a_floor_torch_picks_as_a_4_wide_column(self):
        # `BaseTorchBlock.SHAPE = Block.column(4, 0, 10)`. The model stick is
        # 2px (`column(2, 0, 10)`), so without this the outer pixels miss.
        for name in (
            "minecraft:torch",
            "minecraft:soul_torch",
            "minecraft:copper_torch",
            "minecraft:redstone_torch",
        ):
            self.assertEqual(
                tables.class_pick_shape(name, {}),
                [[6 / 16, 0.0, 6 / 16, 10 / 16, 10 / 16, 10 / 16]],
                name,
            )

    def test_a_wall_torch_points_out_of_its_face(self):
        # `WallTorchBlock.SHAPES = rotateHorizontal(boxZ(5, 3, 13, 11, 16))`
        # = box(5/16, 3/16, 11/16, 11/16, 13/16, 1); facing north keeps it.
        for name in (
            "minecraft:wall_torch",
            "minecraft:soul_wall_torch",
            "minecraft:copper_wall_torch",
            "minecraft:redstone_wall_torch",
        ):
            self.assertEqual(
                tables.class_pick_shape(name, {"facing": "north"}),
                [[5 / 16, 3 / 16, 11 / 16, 11 / 16, 13 / 16, 1.0]],
                name,
            )

    def test_a_ladder_sits_on_the_wall_it_faces(self):
        # `LadderBlock.SHAPES = rotateHorizontal(Block.boxZ(16, 13, 16))`
        # = box(0, 0, 13, 16, 16, 16). North keeps the written box; one
        # clockwise turn puts the 3-pixel slab on the east face.
        self.assertEqual(
            tables.class_pick_shape("minecraft:ladder", {"facing": "north"}),
            [[0.0, 0.0, 13 / 16, 1.0, 1.0, 1.0]],
        )
        self.assertEqual(
            tables.class_pick_shape("minecraft:ladder", {"facing": "east"}),
            [[0.0, 0.0, 0.0, 3 / 16, 1.0, 1.0]],
        )

    def test_an_attached_stem_points_at_its_fruit(self):
        # `AttachedStemBlock.SHAPES = rotateHorizontal(boxZ(4, 0, 10, 0, 10))`
        # = box(6, 0, 0, 10, 10, 10) when facing north.
        for name in ("minecraft:attached_melon_stem", "minecraft:attached_pumpkin_stem"):
            self.assertEqual(
                tables.class_pick_shape(name, {"facing": "north"}),
                [[6 / 16, 0.0, 0.0, 10 / 16, 10 / 16, 10 / 16]],
                name,
            )

    def test_a_brewing_stand_is_the_rod_and_base_not_its_bottles(self):
        # `BrewingStandBlock.SHAPE = or(column(2, 2, 14), column(14, 0, 2))`.
        self.assertEqual(
            tables.class_pick_shape("minecraft:brewing_stand", {"has_bottle_0": "true"}),
            [
                [7 / 16, 2 / 16, 7 / 16, 9 / 16, 14 / 16, 9 / 16],
                [1 / 16, 0.0, 1 / 16, 15 / 16, 2 / 16, 15 / 16],
            ],
        )

    def test_a_decorated_pot_is_the_14_wide_full_height_box(self):
        # `DecoratedPotBlock.SHAPE = Block.column(14, 0, 16)`.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:decorated_pot", {}),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 1.0, 15 / 16]],
        )

    def test_a_shulker_box_picks_as_a_full_cube(self):
        # `ShulkerBoxBlock.getShape` is `Shapes.block()` when closed.
        self.assertEqual(
            tables.unit_shape_get_shape("minecraft:shulker_box", {"facing": "up"}),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )

    def test_a_cactus_flower_picks_as_its_14_by_12_column(self):
        # `CactusFlowerBlock.getShape = Block.column(14.0, 0.0, 12.0)`. Its model
        # is the diagonal `cross` template, whose axis-aligned box would cover
        # the whole block; the pick ray and break particles use this column.
        self.assertEqual(
            tables.outline_for_state("minecraft:cactus_flower", {}, False, []),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 12 / 16, 15 / 16]],
        )

    def test_a_rotated_cross_picks_as_its_class_shape(self):
        # `Block.column(width, y0, y1)` is box(8-width/2, y0, ..., 8+width/2, y1)
        # in pixels. A cross model has no axis-aligned element, so without this
        # the outline is empty and the block cannot be targeted.
        def column(width, y0, y1):
            half = width / 32.0
            return [[0.5 - half, y0 / 16.0, 0.5 - half, 0.5 + half, y1 / 16.0, 0.5 + half]]

        cases = {
            # FlowerBlock, SaplingBlock, TallGrassBlock, MushroomBlock.
            "minecraft:dandelion": column(6, 0, 10),
            "minecraft:oak_sapling": column(12, 0, 12),
            "minecraft:short_grass": column(12, 0, 13),
            "minecraft:red_mushroom": column(6, 0, 6),
            # TallFlowerBlock does not override getShape: Shapes.block().
            "minecraft:sunflower": [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        }
        for name, shape in cases.items():
            self.assertEqual(
                tables.outline_for_state(name, {}, False, []), shape, name
            )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pale_hanging_moss", {"tip": "true"}, False, []
            ),
            column(14, 2, 16),
        )
        # A real model box still wins: the class shape is only the empty-cross fallback.
        model = [[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]
        self.assertEqual(
            tables.outline_for_state("minecraft:dandelion", {}, False, model), model
        )

    def test_a_dried_ghast_picks_as_its_10_wide_10_tall_body(self):
        # `DriedGhastBlock.SHAPE = Block.column(10.0, 10.0, 0.0, 10.0)`; the
        # block-entity model box is empty, so the class box answers.
        self.assertEqual(
            tables.outline_for_state("minecraft:dried_ghast", {}, False, []),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 10 / 16, 13 / 16]],
        )

    def test_a_copper_golem_statue_picks_as_its_10_wide_14_tall_column(self):
        # `CopperGolemStatueBlock.SHAPE = Block.column(10.0, 0.0, 14.0)` for the
        # base and every weathering variant.
        for kind in (
            "minecraft:copper_golem_statue",
            "minecraft:weathering_copper_golem_statue",
        ):
            with self.subTest(kind=kind):
                self.assertEqual(
                    tables.outline_for_state(kind, {}, False, []),
                    [[3 / 16, 0.0, 3 / 16, 13 / 16, 14 / 16, 13 / 16]],
                )

    def test_a_standing_sign_picks_as_its_8_wide_post(self):
        # `SignBlock.getShape = Block.column(8, 0, 16)`, rotation-invariant.
        self.assertEqual(
            tables.outline_for_state("minecraft:standing_sign", {"rotation": "0"}, False, []),
            [[4 / 16, 0.0, 4 / 16, 12 / 16, 1.0, 12 / 16]],
        )

    def test_a_north_wall_sign_sits_on_its_north_face(self):
        # `WallSignBlock.SHAPES = rotateHorizontal(boxZ(16, 4.5, 12.5, 14, 16))`
        # = box(0, 4.5/16, 14/16, 1, 12.5/16, 1); facing north keeps it.
        self.assertEqual(
            tables.outline_for_state("minecraft:wall_sign", {"facing": "north"}, False, []),
            [[0.0, 4.5 / 16, 14 / 16, 1.0, 12.5 / 16, 1.0]],
        )

    def test_a_chain_picks_as_its_3_wide_bar_along_its_axis(self):
        # `ChainBlock.SHAPES = rotateAllAxis(Block.cube(3, 3, 16))`: a 3/16 bar
        # the whole length of the block's `axis`.
        self.assertEqual(
            tables.outline_for_state("minecraft:chain", {"axis": "y"}, False, []),
            [[6.5 / 16, 0.0, 6.5 / 16, 9.5 / 16, 1.0, 9.5 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:chain", {"axis": "x"}, False, []),
            [[0.0, 6.5 / 16, 6.5 / 16, 1.0, 9.5 / 16, 9.5 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:chain", {"axis": "z"}, False, []),
            [[6.5 / 16, 6.5 / 16, 0.0, 9.5 / 16, 9.5 / 16, 1.0]],
        )

    def test_a_ceiling_hanging_sign_picks_as_its_chains_or_the_default_column(self):
        # `CeilingHangingSignBlock.getShape`: cardinal segments are
        # `rotateHorizontal(column(14, 2, 0, 10))`; the rest is `column(10, 0, 16)`.
        chains_z = [[1 / 16, 0.0, 7 / 16, 15 / 16, 10 / 16, 9 / 16]]
        chains_x = [[7 / 16, 0.0, 1 / 16, 9 / 16, 10 / 16, 15 / 16]]
        default = [[3 / 16, 0.0, 3 / 16, 13 / 16, 1.0, 13 / 16]]
        for rotation, shape in (("0", chains_z), ("8", chains_z), ("4", chains_x), ("12", chains_x)):
            self.assertEqual(
                tables.outline_for_state(
                    "minecraft:ceiling_hanging_sign",
                    {"rotation": rotation, "attached": "true"},
                    False,
                    [],
                ),
                shape,
                rotation,
            )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:ceiling_hanging_sign", {"rotation": "1"}, False, []
            ),
            default,
        )

    def test_a_wall_hanging_sign_picks_as_its_plank_and_chains(self):
        # `WallHangingSignBlock.SHAPES`: plank `column(16, 4, 14, 16)` union
        # chains `column(14, 2, 0, 10)`, then `rotateHorizontalAxis`.
        north = [
            [1 / 16, 0.0, 7 / 16, 15 / 16, 10 / 16, 9 / 16],
            [0.0, 14 / 16, 6 / 16, 1.0, 1.0, 10 / 16],
        ]
        east = [
            [7 / 16, 0.0, 1 / 16, 9 / 16, 10 / 16, 15 / 16],
            [6 / 16, 14 / 16, 0.0, 10 / 16, 1.0, 1.0],
        ]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall_hanging_sign", {"facing": "north"}, False, []
            ),
            north,
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall_hanging_sign", {"facing": "south"}, False, []
            ),
            north,
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall_hanging_sign", {"facing": "east"}, False, []
            ),
            east,
        )

    def test_a_rotated_model_without_boxes_picks_as_its_class_shape(self):
        # These models are rotated elements, so `outline_boxes` skips them and
        # the pick ray used to miss the block. The expected boxes are the
        # `Block.column` / `boxZ` formulas, not the generator's helpers.
        def column(width, y0, y1):
            half = width / 32.0
            return [[0.5 - half, y0 / 16.0, 0.5 - half, 0.5 + half, y1 / 16.0, 0.5 + half]]

        self.assertEqual(
            tables.outline_for_state("minecraft:sugar_cane", {}, False, []),
            column(12, 0, 16),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:kelp", {}, False, []),
            column(16, 0, 9),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:kelp_plant", {}, False, []),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:coral_plant", {}, False, []),
            column(12, 0, 15),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:coral_fan", {}, False, []),
            column(12, 0, 4),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:weeping_vines", {}, False, []),
            column(8, 9, 16),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:twisting_vines", {}, False, []),
            column(8, 0, 15),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:cave_vines_plant", {}, False, []),
            column(14, 0, 16),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:bamboo_sapling", {}, False, []),
            column(8, 0, 12),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:conduit", {}, False, []),
            [[5 / 16, 5 / 16, 5 / 16, 11 / 16, 11 / 16, 11 / 16]],
        )
        # WallTorchBlock.boxZ(5, 3, 13, 11, 16) kept for facing north.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall_torch", {"facing": "north"}, False, []
            ),
            [[5.5 / 16, 3 / 16, 11 / 16, 10.5 / 16, 13 / 16, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:redstone_wall_torch", {"facing": "east"}, False, []
            ),
            [[0.0, 3 / 16, 5.5 / 16, 5 / 16, 13 / 16, 10.5 / 16]],
        )
        # BaseCoralWallFanBlock.boxZ(16, 8, 5, 16) sits on the facing's wall.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:coral_wall_fan", {"facing": "north"}, False, []
            ),
            [[0.0, 4 / 16, 5 / 16, 1.0, 12 / 16, 1.0]],
        )
        # BigDripleafStemBlock: column(6, 0, 16) shifted 0.25 toward facing.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:big_dripleaf_stem", {"facing": "north"}, False, []
            ),
            [[5 / 16, 0.0, 9 / 16, 11 / 16, 1.0, 15 / 16]],
        )
        # StemBlock: column(2, 0, 2 + age*2). Age 0 is 2 tall, age 7 is 16.
        self.assertEqual(
            tables.outline_for_state("minecraft:stem", {"age": "0"}, False, []),
            column(2, 0, 2),
        )
        self.assertEqual(
            tables.outline_for_state("minecraft:stem", {"age": "7"}, False, []),
            column(2, 0, 16),
        )
        # Hanging propagule uses SHAPE_MIN_Y[age]; a planted one is age 4.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:mangrove_propagule",
                {"hanging": "true", "age": "0"},
                False,
                [],
            ),
            column(2, 13, 16),
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:mangrove_propagule", {"hanging": "false", "age": "0"}, False, []
            ),
            column(2, 0, 16),
        )
        # PointedDripstoneBlock: tip down starts at y=5, tip up ends at y=11.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pointed_dripstone",
                {"thickness": "tip", "vertical_direction": "down"},
                False,
                [],
            ),
            column(6, 5, 16),
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pointed_dripstone",
                {"thickness": "tip", "vertical_direction": "up"},
                False,
                [],
            ),
            column(6, 0, 11),
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pointed_dripstone", {"thickness": "base"}, False, []
            ),
            column(12, 0, 16),
        )
        # AmethystClusterBlock facing up is boxZ(width, 16-height, 16) turned
        # onto the floor: a centered column of that height.
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:amethyst_cluster", {"facing": "up"}, False, []
            ),
            column(10, 0, 7),
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:small_amethyst_bud", {"facing": "down"}, False, []
            ),
            column(8, 13, 16),
        )
        # `StructureVoidBlock.SHAPE = Block.cube(6)` = box(5, 5, 5, 11, 11, 11).
        # The block is invisible, so the model path used to leave the outline empty.
        self.assertEqual(
            tables.outline_for_state("minecraft:structure_void", {}, False, []),
            [[5 / 16, 5 / 16, 5 / 16, 11 / 16, 11 / 16, 11 / 16]],
        )


class MovementCoefficientTests(unittest.TestCase):
    """The physics blocks carry vanilla's coefficients, per the 26.3 export."""

    def test_honey_and_soul_sand_slow_and_honey_damps_jumps(self):
        self.assertEqual(tables.SPEED_FACTOR["minecraft:honey_block"], 0.4)
        self.assertEqual(tables.JUMP_FACTOR["minecraft:honey_block"], 0.5)
        self.assertEqual(tables.SPEED_FACTOR["minecraft:soul_sand"], 0.4)

    def test_ice_family_is_slippery(self):
        self.assertEqual(tables.FRICTION["minecraft:ice"], 0.98)
        self.assertEqual(tables.FRICTION["minecraft:packed_ice"], 0.98)
        self.assertEqual(tables.FRICTION["minecraft:blue_ice"], 0.989)
        self.assertEqual(tables.FRICTION["minecraft:frosted_ice"], 0.98)
        self.assertEqual(tables.FRICTION["minecraft:slime_block"], 0.8)

    def test_slime_and_beds_bounce_and_beds_soften_falls(self):
        self.assertEqual(tables.BOUNCE["minecraft:slime_block"], 1.0)
        self.assertEqual(len(tables.BOUNCE), 17)
        for color in ("white", "red", "black", "light_blue"):
            bed = f"minecraft:{color}_bed"
            self.assertEqual(tables.BOUNCE[bed], 0.75)
            self.assertEqual(tables.FALL_DISTANCE_REDUCTION[bed], 0.5)
        self.assertEqual(tables.BOUNCE.get("minecraft:honey_block", 0.0), 0.0)

    def test_every_coefficient_table_names_a_known_block_shape(self):
        # No stray names: each entry must end in a real 1.21.11 block suffix.
        for entry in (
            list(tables.SPEED_FACTOR) + list(tables.JUMP_FACTOR)
            + list(tables.BOUNCE) + list(tables.FALL_DISTANCE_REDUCTION)
            + list(tables.FRICTION)
        ):
            self.assertTrue(entry.startswith("minecraft:"), entry)


class PlayerAttributeTests(unittest.TestCase):
    """The player's own attributes, as 1.21.11 gives them."""

    def test_the_third_person_camera_pulls_back_four_blocks(self):
        self.assertEqual(tables.PLAYER_ATTRIBUTES["minecraft:camera_distance"], 4.0)


class EmissionTests(unittest.TestCase):
    """Light emission the server report does not carry."""

    def test_a_light_block_shines_its_own_level(self):
        self.assertEqual(
            tables.state_emission("minecraft:light", "minecraft:light", {"level": "15"}), 15
        )
        self.assertEqual(
            tables.state_emission("minecraft:light", "minecraft:light", {"level": "0"}), 0
        )

    def test_a_named_lamp_still_reads_the_emission_table(self):
        self.assertEqual(
            tables.state_emission("minecraft:block", "minecraft:glowstone", {}), 15
        )
        self.assertEqual(tables.state_emission("minecraft:block", "minecraft:stone", {}), 0)


class MapColorTests(unittest.TestCase):
    """Re-running the table tool over a prepared root keeps exported map colors."""

    def _facts(self, states):
        import json, tempfile
        from pathlib import Path

        handle = tempfile.NamedTemporaryFile(
            "w", suffix=".json", delete=False, encoding="utf-8"
        )
        json.dump({"states": states}, handle)
        handle.close()
        return Path(handle.name)

    def test_a_preserved_export_keeps_its_map_colors(self):
        path = self._facts([
            {"id": 0, "map_color": None},
            {"id": 1, "map_color": 8368696},
            {"id": 2, "map_color": 0},
        ])
        self.assertEqual(tables.preserved_map_colors(path, 3), [None, 8368696, None])
        path.unlink()

    def test_a_missing_or_bad_export_leaves_every_state_blank(self):
        from pathlib import Path
        self.assertEqual(
            tables.preserved_map_colors(Path("/nonexistent/facts.json"), 2), [None, None]
        )


class BlockOffsetTests(unittest.TestCase):
    # The exact `Properties.offsetType(OffsetType.X..)` calls in 1.21.11
    # `Blocks`: a block whose type used to pass as a plant (mushroom, coral,
    # sea pickle, azalea, bush, ...) must not jitter, while `bamboo` and
    # `tall_seagrass` do though their type is not a plant type.
    def test_xyz_blocks_are_exactly_vanillas_vertical_jitter(self):
        for name in ("short_grass", "fern", "tall_dry_grass", "short_dry_grass", "small_dripleaf"):
            self.assertEqual(tables.block_offset_kind(f"minecraft:{name}"), "xyz", name)
        for name in ("red_mushroom", "tube_coral", "sea_pickle", "azalea", "bush", "cactus_flower"):
            self.assertIsNone(tables.block_offset_kind(f"minecraft:{name}"), name)

    def test_xz_blocks_jitter_horizontally_but_not_vertically(self):
        for name in ("dandelion", "poppy", "tall_grass", "bamboo", "tall_seagrass", "hanging_roots"):
            self.assertEqual(tables.block_offset_kind(f"minecraft:{name}"), "xz", name)


class StateModelFullTests(unittest.TestCase):
    # `state_model_is_full` answers the question `state_is_full` cannot: does
    # the model rise solidly over its own footprint, or fill every cell of the
    # block? A wall post is a 4x4 column that `state_is_full` never calls full.
    def _post(self):
        cells = [[[False] * 16 for _ in range(16)] for _ in range(16)]
        for x in range(6, 10):
            for y in range(16):
                for z in range(6, 10):
                    cells[x][y][z] = True
        return cells

    def test_a_solid_post_fills_its_footprint_though_not_every_cell(self):
        cells = self._post()
        self.assertFalse(tables.state_is_full(cells, True))
        self.assertTrue(tables.cells_fill_their_footprint(cells))

    def test_an_empty_or_hollow_shape_is_not_full(self):
        empty = [[[False] * 16 for _ in range(16)] for _ in range(16)]
        self.assertFalse(tables.cells_fill_their_footprint(empty))
        # A raised post (its bottom rows empty) floats: the sky reaches the
        # ground under it, so vanilla's `isShapeFullBlock` is false.
        floating = self._post()
        for x in range(6, 10):
            for z in range(6, 10):
                floating[x][0][z] = False
        self.assertFalse(tables.cells_fill_their_footprint(floating))

    # `ShapeUtil.blockShapeOccludesSky` lets the sky down over an empty shape
    # (as air does) and over a 1/16-thin one; only a shape that is neither
    # flat nor a full block closes the sky. A shulker box's shell is thin, a
    # wall post is not flat.
    def _shape(self, boxes, footprint=None):
        cells = [[[False] * 16 for _ in range(16)] for _ in range(16)]
        for (x, z) in footprint or ():
            for y in range(16):
                cells[x][y][z] = True
        return cells, boxes

    def test_a_flat_shape_or_an_empty_one_never_occludes_the_sky(self):
        for cells, boxes in (
            (self._shape([])[0], []),
            self._shape([[1 / 16, 0.0, 1 / 16, 1.0, 0.0, 1 / 16]]),
        ):
            flat, full = tables.shape_sky(cells, boxes)
            self.assertTrue(flat)
            self.assertFalse(flat and full)

    def test_a_post_is_neither_flat_nor_a_full_block_so_it_passes_the_sky(self):
        # A 4x4 post's footprint is full but the block is not: `shape_sky`
        # reports full only for a shape that fills every cell.
        post = [[0.25, 0.0, 0.25, 0.75, 1.0, 0.75]]
        flat, full = tables.shape_sky(self._shape(post, [(x, z) for x in range(6, 10) for z in range(6, 10)]), post)
        self.assertFalse(flat)
        self.assertFalse(full)


class OcclusionTests(unittest.TestCase):
    # `.noOcclusion()` blocks draw a full cube yet keep an empty occlusion
    # shape: registering them as solid culls the faces of the blocks beside
    # them (holes/see-through glass) and dims light like stone.
    def test_no_occlusion_full_cubes_never_occlude_or_block_light(self):
        cases = [
            ("minecraft:transparent", "minecraft:glass"),
            ("minecraft:stained_glass", "minecraft:white_stained_glass"),
            ("minecraft:ice", "minecraft:ice"),
            ("minecraft:slime", "minecraft:slime_block"),
            ("minecraft:honey", "minecraft:honey_block"),
            ("minecraft:weathering_copper_grate", "minecraft:copper_grate"),
            ("minecraft:waterlogged_transparent", "minecraft:waxed_copper_grate"),
            # `Blocks.BEACON`/`SPAWNER`/`TRIAL_SPAWNER`/`VAULT`/`TEST_INSTANCE_BLOCK`
            # each call `.noOcclusion()` on their own registration even though
            # their model fills the cube: culling a neighbour's face against
            # them hides it with nothing drawn there (a hole).
            ("minecraft:beacon", "minecraft:beacon"),
            ("minecraft:spawner", "minecraft:spawner"),
            ("minecraft:trial_spawner", "minecraft:trial_spawner"),
            ("minecraft:vault", "minecraft:vault"),
            ("minecraft:test_instance", "minecraft:test_instance_block"),
        ]
        # `TransparentBlock` (and `StainedGlassBlock` under it) is the only
        # see-through cube that passes the sky straight down; the rest dim it.
        propagates = {"minecraft:transparent", "minecraft:stained_glass"}
        for kind, name in cases:
            can_occlude, solid_render, dampening, sky = tables.occlusion_facts(
                kind, name, True, False, False
            )
            self.assertFalse(can_occlude, name)
            self.assertFalse(solid_render, name)
            self.assertLessEqual(dampening, 1, name)
            if kind in propagates:
                self.assertEqual(dampening, 0, name)
                self.assertTrue(sky, name)
            else:
                self.assertEqual(dampening, 1, name)
                self.assertFalse(sky, name)

    # Every 1.21.11 leaf block is built by `Blocks.leavesProperties`, which
    # calls `.noOcclusion()`; `LeavesBlock.getLightBlock` then returns 1 and
    # its full collision shape keeps `propagatesSkylightDown` false. Marking a
    # leaf solid would dim the sky under a canopy like stone.
    def test_every_leaf_block_dims_the_sky_by_one_and_never_occludes(self):
        for kind in ("minecraft:tinted_particle_leaves",
                     "minecraft:untinted_particle_leaves",
                     "minecraft:mangrove_leaves"):
            for name in ("minecraft:oak_leaves", "minecraft:cherry_leaves",
                         "minecraft:mangrove_leaves"):
                self.assertEqual(
                    tables.occlusion_facts(kind, name, True, False, True),
                    (False, False, 1, False),
                    (kind, name),
                )

    # `TintedGlassBlock.getLightBlock` returns 15 and denies sky light even
    # though it is see-through like glass: it must block light, not dim it by
    # one.
    def test_tinted_glass_blocks_all_light_without_occluding(self):
        self.assertEqual(
            tables.occlusion_facts(
                "minecraft:tinted_glass", "minecraft:tinted_glass", True, False, False
            ),
            (False, False, 15, False),
        )

    def test_an_opaque_full_cube_still_occludes(self):
        self.assertEqual(
            tables.occlusion_facts("minecraft:block", "minecraft:stone", True, False, False),
            (True, True, 15, False),
        )

    def test_a_partial_model_never_occludes_like_a_full_cube(self):
        # A bottom slab: not full, not liquid -> propagates sky light by default.
        self.assertEqual(
            tables.occlusion_facts("minecraft:slab", "minecraft:oak_slab", False, False, False),
            (False, False, 0, True),
        )

    # `CactusBlock` draws a full 16x16 down/up element (so its top and bottom
    # cull faces work) but its shape is `Block.column(14, ...)`: it is narrower
    # than the block, so it never occludes. `classify` must read past the model's
    # full bounding box and report the block as not full with the 14/16 box;
    # treating it as solid culls the side faces of every block it touches.
    def test_a_full_model_over_a_narrow_shape_is_not_a_full_cube(self):
        self.assertIn("minecraft:cactus", tables.MODEL_FULL_SHAPE_PARTIAL)
        box = tables.MODEL_FULL_SHAPE_PARTIAL["minecraft:cactus"]
        self.assertEqual(box, [1 / 16, 0.0, 1 / 16, 15 / 16, 1.0, 15 / 16])
        # Not full -> never occludes, and the sky passes through beside it.
        self.assertEqual(
            tables.occlusion_facts("minecraft:cactus", "minecraft:cactus", False, False, False),
            (False, False, 0, True),
        )
        # And it keeps the vanilla `randomTicks()` and `strength(0.4)` it needs
        # to grow, rather than being mistaken for a replaceable plant.
        self.assertIn("minecraft:cactus", tables.RANDOM_TICK_NAMES)
        self.assertEqual(tables.HARDNESS.get("minecraft:cactus"), 0.4)

    # `WallBlock.propagatesSkylightDown` returns `!WATERLOGGED`, so a dry wall
    # of any shape passes the sky straight down, while a waterlogged wall takes
    # `BlockBehaviour`'s default and only denies it under a full model. Treating
    # the post as an opaque full cube dims the sky under every wall column.
    # Each family overrides `propagatesSkylightDown`; the two flag families
    # keep `BlockBehaviour`'s default only when the flag denies the sky.
    def test_shaped_families_answer_their_own_flags_and_their_own_shape(self):
        # A dry wall passes the sky whatever its shape; a waterlogged one only
        # over a shape that does not occlude.
        self.assertEqual(
            tables.shaped_skylight("minecraft:wall", {"waterlogged": "false"}, (False, False)),
            (0, True),
        )
        self.assertEqual(
            tables.shaped_skylight("minecraft:wall", {"waterlogged": "true"}, (False, True)),
            (1, False),
        )
        self.assertEqual(
            tables.shaped_skylight("minecraft:wall", {"waterlogged": "true"}, (False, False)),
            (0, True),
        )
        # Signs follow `!WATERLOGGED`, hanging signs have no flag.
        for kind in ("minecraft:standing_sign", "minecraft:wall_sign"):
            self.assertEqual(
                tables.shaped_skylight(kind, {"waterlogged": "false"}, (False, False)), (0, True)
            )
        self.assertEqual(
            tables.shaped_skylight("minecraft:ceiling_hanging_sign", {}, (False, False)), (0, True)
        )
        # A shape that occludes the sky (not flat and a full block) closes it;
        # a post (not full) lets it down.
        self.assertEqual(
            tables.shaped_skylight("minecraft:ceiling_hanging_sign", {}, (False, True)), (1, False)
        )
        self.assertEqual(
            tables.shaped_skylight("minecraft:ceiling_hanging_sign", {}, (False, False)), (0, True)
        )
        # `ShulkerBoxBlock.propagatesSkylightDown` is always false.
        self.assertEqual(
            tables.shaped_skylight("minecraft:shulker_box", {"facing": "north"}, None), (1, False)
        )

    def test_entity_bodies_use_their_vanilla_occlusion_and_light_flags(self):
        cases = {
            "minecraft:bed": (False, False, 0, True),
            "minecraft:banner": (False, False, 0, True),
            "minecraft:wall_banner": (False, False, 0, True),
            "minecraft:skull": (False, False, 0, True),
            "minecraft:wall_skull": (True, False, 0, True),
            "minecraft:chest": (True, False, 1, False),
            "minecraft:copper_chest": (True, False, 1, False),
            "minecraft:shulker_box": (False, False, 1, False),
            "minecraft:decorated_pot": (False, False, 1, False),
            "minecraft:end_portal": (False, False, 0, True),
        }
        for kind, expected in cases.items():
            with self.subTest(kind=kind):
                self.assertEqual(tables.entity_occlusion_facts(kind), expected)
        self.assertEqual(
            tables.entity_occlusion_facts("minecraft:chest", {"waterlogged": "false"}),
            (True, False, 0, True),
        )

    def test_entity_occlusion_shape_uses_the_class_box_not_the_unit_cube(self):
        chest = tables.unit_shape_cells("minecraft:chest", {"type": "single"}, "minecraft:chest")
        self.assertFalse(chest[0][8][8])
        self.assertTrue(chest[8][8][8])
        self.assertFalse(tables.state_is_full(chest, False))
        shulker = tables.unit_shape_cells(
            "minecraft:shulker_box", {"facing": "up"}, "minecraft:shulker_box"
        )
        self.assertTrue(tables.state_is_full(shulker, False))

    def test_render_rule_matches_vanilla_skip_rendering_by_type(self):
        # `SkipRendering` answers 26.3's exporter from each block's class. A
        # glass block hides a face shared with another glass block; a pane and
        # a set of bars hide a shared face only when their joining shape lines
        # up; leaves, fluids and mangrove roots have their own rule.
        self.assertEqual(tables.render_rule("minecraft:transparent"), "same_block")
        self.assertEqual(tables.render_rule("minecraft:stained_glass"), "same_block")
        self.assertEqual(tables.render_rule("minecraft:ice"), "same_block")
        self.assertEqual(tables.render_rule("minecraft:half_transparent"), "same_block")
        self.assertEqual(tables.render_rule("minecraft:iron_bars"), "bars")
        self.assertEqual(tables.render_rule("minecraft:stained_glass_pane"), "bars")
        self.assertEqual(tables.render_rule("minecraft:tinted_particle_leaves"), "leaves")
        self.assertEqual(tables.render_rule("minecraft:liquid"), "liquid")
        self.assertEqual(tables.render_rule("minecraft:mangrove_roots"), "mangrove_roots")
        self.assertEqual(tables.render_rule("minecraft:block"), "never")
        # Blue ice draws a full cube but is `.noOcclusion()` like ice: it never
        # hides a neighbour's face.
        self.assertIn("minecraft:half_transparent", tables.NO_OCCLUSION_TYPES)

    def test_a_wall_lets_the_sky_through_unless_it_is_a_waterlogged_post(self):
        self.assertIn("minecraft:wall", tables.WATERLOGGED_SKYLIGHT_TYPES)
        self.assertIn("minecraft:wall", tables.NON_FULL_TYPES)
        # A waterlogged `up=true` post: full model -> it occludes and dims the
        # sky like the stone it is made of, but never passes the sky down.
        post = tables.occlusion_facts(
            "minecraft:wall", "minecraft:cobblestone_wall", True, False, False
        )
        self.assertEqual(post, (True, True, 15, False))


class WallPickShapeTests(unittest.TestCase):
    def test_a_wall_outline_uses_the_class_post_and_side_heights(self):
        sides = {"north": "none", "east": "none", "south": "none", "west": "none"}
        post = [[0.25, 0.0, 0.25, 0.75, 1.0, 0.75]]
        self.assertEqual(tables.wall_pick_shape({**sides, "up": "true"}), post)
        self.assertEqual(tables.wall_pick_shape({**sides, "up": "false"}), [])
        west_low = {**sides, "up": "false", "west": "low"}
        expected = [[0.0, 0.0, 5 / 16, 11 / 16, 14 / 16, 11 / 16]]
        self.assertEqual(tables.wall_pick_shape(west_low), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall", west_low, False, [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
            ),
            expected,
        )
        north_tall = {**sides, "up": "true", "north": "tall"}
        self.assertEqual(
            tables.wall_pick_shape(north_tall),
            post + [[5 / 16, 0.0, 0.0, 11 / 16, 1.0, 11 / 16]],
        )


class UnionOutlineTests(unittest.TestCase):
    def test_a_wall_post_splits_its_low_side_around_the_post(self):
        properties = {
            "north": "none",
            "east": "none",
            "south": "none",
            "up": "true",
            "west": "low",
        }
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:wall",
                properties,
                False,
                [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
                "minecraft:cobblestone_wall",
            ),
            [
                [0.0, 0.0, 5 / 16, 12 / 16, 14 / 16, 11 / 16],
                [4 / 16, 0.0, 4 / 16, 12 / 16, 1.0, 5 / 16],
                [4 / 16, 0.0, 11 / 16, 12 / 16, 1.0, 12 / 16],
                [4 / 16, 14 / 16, 5 / 16, 12 / 16, 1.0, 11 / 16],
            ],
        )

    def test_overlapping_model_elements_merge_into_vanilla_boxes(self):
        properties = {
            "facing": "north",
            "half": "top",
            "shape": "straight",
            "waterlogged": "true",
        }
        raw = [
            [0.0, 0.5, 0.0, 1.0, 1.0, 1.0],
            [0.0, 0.0, 0.0, 1.0, 0.5, 0.5],
        ]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:oak_stairs",
                properties,
                False,
                raw,
                "minecraft:oak_stairs",
            ),
            [
                [0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
                [0.0, 0.5, 0.5, 1.0, 1.0, 1.0],
            ],
        )

    def test_a_shelf_pick_shape_ignores_chains_and_power(self):
        expected = [
            [0.0, 0.0, 11 / 16, 1.0, 4 / 16, 1.0],
            [0.0, 4 / 16, 13 / 16, 1.0, 1.0, 1.0],
            [0.0, 12 / 16, 11 / 16, 1.0, 1.0, 13 / 16],
        ]
        for powered, chain in (("true", "unconnected"), ("false", "left")):
            with self.subTest(powered=powered, chain=chain):
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:shelf",
                        {
                            "facing": "north",
                            "powered": powered,
                            "side_chain": chain,
                            "waterlogged": "false",
                        },
                        False,
                        [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
                        "minecraft:oak_shelf",
                    ),
                    expected,
                )

    def test_a_bed_pick_shape_turns_with_its_connected_direction(self):
        head_north = [
            [0.0, 0.0, 0.0, 3 / 16, 9 / 16, 3 / 16],
            [13 / 16, 0.0, 0.0, 1.0, 9 / 16, 3 / 16],
            [0.0, 3 / 16, 3 / 16, 1.0, 9 / 16, 1.0],
            [3 / 16, 3 / 16, 0.0, 13 / 16, 9 / 16, 3 / 16],
        ]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:bed",
                {"facing": "north", "part": "head", "occupied": "false"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 0.5625, 1.0]],
                "minecraft:white_bed",
            ),
            head_north,
        )
        foot_east = [
            [0.0, 0.0, 0.0, 3 / 16, 9 / 16, 3 / 16],
            [0.0, 0.0, 13 / 16, 3 / 16, 9 / 16, 1.0],
            [0.0, 3 / 16, 3 / 16, 1.0, 9 / 16, 13 / 16],
            [3 / 16, 3 / 16, 0.0, 1.0, 9 / 16, 3 / 16],
            [3 / 16, 3 / 16, 13 / 16, 1.0, 9 / 16, 1.0],
        ]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:bed",
                {"facing": "east", "part": "foot", "occupied": "false"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 0.5625, 1.0]],
                "minecraft:white_bed",
            ),
            foot_east,
        )


class MultifacePickShapeTests(unittest.TestCase):
    def test_a_multiface_outline_uses_one_sixteenth_face_per_direction(self):
        sides = {
            "down": "false",
            "east": "false",
            "north": "false",
            "south": "false",
            "up": "false",
            "west": "false",
        }
        north = {**sides, "north": "true"}
        expected = [[0.0, 0.0, 0.0, 1.0, 1.0, 1 / 16]]
        self.assertEqual(tables.multiface_pick_shape(north), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:multiface",
                north,
                False,
                [[0.0, 0.0, 1 / 160, 1.0, 1.0, 1 / 160]],
                "minecraft:resin_clump",
            ),
            expected,
        )
        up = {**sides, "up": "true"}
        self.assertEqual(
            tables.multiface_pick_shape(up), [[0.0, 15 / 16, 0.0, 1.0, 1.0, 1.0]]
        )
        self.assertEqual(
            tables.multiface_pick_shape(sides), [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        )


class FenceGatePickShapeTests(unittest.TestCase):
    def test_a_gate_outline_is_the_four_pixel_panel_not_its_posts(self):
        north = {"facing": "north", "in_wall": "false", "open": "false"}
        self.assertEqual(
            tables.gate_pick_shape(north), [[0.0, 0.0, 6 / 16, 1.0, 1.0, 10 / 16]]
        )
        west_wall = {"facing": "west", "in_wall": "true", "open": "true"}
        expected = [[6 / 16, 0.0, 0.0, 10 / 16, 13 / 16, 1.0]]
        self.assertEqual(tables.gate_pick_shape(west_wall), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:fence_gate",
                west_wall,
                False,
                [[0.875, 0.125, 0.4375, 1.0, 0.8125, 0.5625]],
                "minecraft:oak_fence_gate",
            ),
            expected,
        )


class BarsPickShapeTests(unittest.TestCase):
    def test_a_bars_outline_is_a_two_pixel_core_plus_connected_arms(self):
        no_sides = {
            "north": "false",
            "east": "false",
            "south": "false",
            "west": "false",
        }
        core = [[7 / 16, 0.0, 7 / 16, 9 / 16, 1.0, 9 / 16]]
        self.assertEqual(tables.bars_pick_shape(no_sides), core)
        east = {**no_sides, "east": "true"}
        expected = core + [[0.5, 0.0, 7 / 16, 1.0, 1.0, 9 / 16]]
        self.assertEqual(tables.bars_pick_shape(east), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:iron_bars",
                east,
                False,
                [[7 / 16, 0.0, 7 / 16, 9 / 16, 1.0, 9 / 16]],
                "minecraft:iron_bars",
            ),
            [[7 / 16, 0.0, 7 / 16, 1.0, 1.0, 9 / 16]],
        )


class FirePickShapeTests(unittest.TestCase):
    def test_a_fire_outline_is_one_plate_per_burning_face(self):
        cold = {"north": "false", "east": "false", "south": "false", "west": "false", "up": "false"}
        plate = [[0.0, 0.0, 0.0, 1.0, 1 / 16, 1.0]]
        self.assertEqual(tables.fire_pick_shape(cold), plate)
        up = {**cold, "up": "true"}
        self.assertEqual(
            tables.fire_pick_shape(up), [[0.0, 15 / 16, 0.0, 1.0, 1.0, 1.0]]
        )
        north = {**cold, "north": "true"}
        facing = [[0.0, 0.0, 0.0, 1.0, 1.0, 1 / 16]]
        self.assertEqual(tables.fire_pick_shape(north), facing)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:fire",
                north,
                False,
                [[0.0, 0.0, 1 / 160, 1.0, 1.4, 1 / 160]],
                "minecraft:fire",
            ),
            facing,
        )
        self.assertEqual(tables.fire_pick_shape({}), plate)


class RedstoneWirePickShapeTests(unittest.TestCase):
    def test_a_wire_outline_is_its_center_plate_and_connected_runs(self):
        sides = {"north": "none", "east": "none", "south": "none", "west": "none"}
        center = [[3 / 16, 0.0, 3 / 16, 13 / 16, 1 / 16, 13 / 16]]
        self.assertEqual(tables.redstone_wire_pick_shape(sides), center)
        east_side = {**sides, "east": "side"}
        east_run = [[0.5, 0.0, 3 / 16, 1.0, 1 / 16, 13 / 16]]
        self.assertEqual(tables.redstone_wire_pick_shape(east_side), center + east_run)
        west_up = {**sides, "west": "up"}
        self.assertEqual(
            tables.redstone_wire_pick_shape(west_up),
            center
            + [[0.0, 0.0, 3 / 16, 0.5, 1 / 16, 13 / 16]]
            + [[0.0, 0.0, 3 / 16, 1 / 16, 1.0, 13 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:redstone_wire",
                east_side,
                False,
                [[0.5 / 16, 0.0, 1 / 160, 1.0, 1.4, 1 / 160]],
                "minecraft:redstone_wire",
            ),
            [[3 / 16, 0.0, 3 / 16, 1.0, 1 / 16, 13 / 16]],
        )


class TripwirePickShapeTests(unittest.TestCase):
    def test_an_attached_string_sits_above_the_floor(self):
        self.assertEqual(
            tables.tripwire_pick_shape({"attached": "true"}),
            [[0.0, 1 / 16, 0.0, 1.0, 2.5 / 16, 1.0]],
        )
        self.assertEqual(
            tables.tripwire_pick_shape({"attached": "false"}),
            [[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:tripwire",
                {"attached": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:tripwire",
            ),
            [[0.0, 1 / 16, 0.0, 1.0, 2.5 / 16, 1.0]],
        )


class BigDripleafPickShapeTests(unittest.TestCase):
    def test_the_leaf_disappears_only_at_full_tilt(self):
        north_stem = [5 / 16, 0.0, 9 / 16, 11 / 16, 13 / 16, 15 / 16]
        self.assertEqual(
            tables.big_dripleaf_pick_shape({"facing": "north", "tilt": "NONE"}),
            [[0.0, 11 / 16, 0.0, 1.0, 15 / 16, 1.0], north_stem],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:big_dripleaf",
                {"facing": "north", "tilt": "FULL", "waterlogged": "false"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:big_dripleaf",
            ),
            [north_stem],
        )
        self.assertIn(
            [9 / 16, 0.0, 5 / 16, 15 / 16, 13 / 16, 11 / 16],
            tables.big_dripleaf_pick_shape({"facing": "west", "tilt": "PARTIAL"}),
        )


class TurtleEggPickShapeTests(unittest.TestCase):
    def test_a_single_egg_has_its_own_box(self):
        self.assertEqual(
            tables.turtle_egg_pick_shape({"eggs": "1"}),
            [[3 / 16, 0.0, 3 / 16, 12 / 16, 7 / 16, 12 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:turtle_egg",
                {"eggs": "3", "hatch": "2"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:turtle_egg",
            ),
            [[1 / 16, 0.0, 1 / 16, 15 / 16, 7 / 16, 15 / 16]],
        )


class LecternPickShapeTests(unittest.TestCase):
    def test_a_lectern_desk_rises_above_the_block(self):
        boxes = tables.lectern_pick_shape({"facing": "north"})
        self.assertIn([0.0, 14 / 16, 9.666667 / 16, 1.0, 18 / 16, 14 / 16], boxes)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:lectern",
                {"facing": "north", "has_book": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:lectern",
            ),
            [
                [0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0],
                [4 / 16, 2 / 16, 4 / 16, 12 / 16, 14 / 16, 12 / 16],
                [0.0, 10 / 16, 1 / 16, 4 / 16, 14 / 16, 16 / 48],
                [4 / 16, 10 / 16, 1 / 16, 1.0, 14 / 16, 4 / 16],
                [12 / 16, 10 / 16, 4 / 16, 1.0, 14 / 16, 16 / 48],
                [0.0, 12 / 16, 16 / 48, 4 / 16, 1.0, 29 / 48],
                [12 / 16, 12 / 16, 16 / 48, 1.0, 1.0, 29 / 48],
                [0.0, 14 / 16, 29 / 48, 1.0, 18 / 16, 14 / 16],
                [4 / 16, 14 / 16, 16 / 48, 12 / 16, 1.0, 29 / 48],
            ],
        )


class SegmentPickShapeTests(unittest.TestCase):
    def test_three_segments_span_the_whole_block(self):
        self.assertEqual(
            tables.segment_pick_shape(
                "minecraft:flower_bed", {"facing": "north", "flower_amount": "2"}
            ),
            [[0.0, 0.0, 0.0, 0.5, 3 / 16, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:leaf_litter",
                {"facing": "west", "segment_amount": "3"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:leaf_litter",
            ),
            [[0.0, 0.0, 0.0, 1.0, 1 / 16, 1.0]],
        )


class SmallDripleafPickShapeTests(unittest.TestCase):
    def test_a_small_dripleaf_picks_its_twelve_pixel_column(self):
        plate = [[2 / 16, 0.0, 2 / 16, 14 / 16, 13 / 16, 14 / 16]]
        self.assertEqual(tables.small_dripleaf_pick_shape({}), plate)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:small_dripleaf",
                {"facing": "east", "waterlogged": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:small_dripleaf",
            ),
            plate,
        )


class LeverPickShapeTests(unittest.TestCase):
    def test_a_lever_base_is_six_pixels_deep_on_every_face(self):
        self.assertEqual(
            tables.lever_pick_shape({"face": "floor", "facing": "north"}),
            [[5 / 16, 0.0, 4 / 16, 11 / 16, 6 / 16, 12 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:lever",
                {"face": "wall", "facing": "west", "powered": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:lever",
            ),
            [[10 / 16, 4 / 16, 5 / 16, 1.0, 12 / 16, 11 / 16]],
        )


class TripwireHookPickShapeTests(unittest.TestCase):
    def test_a_hook_reaches_six_pixels_from_its_wall(self):
        self.assertEqual(
            tables.tripwire_hook_pick_shape({"facing": "north"}),
            [[5 / 16, 0.0, 10 / 16, 11 / 16, 10 / 16, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:trip_wire_hook",
                {"facing": "west", "attached": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:tripwire_hook",
            ),
            [[10 / 16, 0.0, 5 / 16, 1.0, 10 / 16, 11 / 16]],
        )


class ButtonPickShapeTests(unittest.TestCase):
    def test_a_button_reaches_two_pixels_out_of_its_face(self):
        self.assertEqual(
            tables.button_pick_shape({"face": "floor", "facing": "north"}),
            [[5 / 16, 0.0, 6 / 16, 11 / 16, 2 / 16, 10 / 16]],
        )
        self.assertEqual(
            tables.button_pick_shape(
                {"face": "wall", "facing": "north", "powered": "true"}
            ),
            [[5 / 16, 6 / 16, 15 / 16, 11 / 16, 10 / 16, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:button",
                {"face": "wall", "facing": "east"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:stone_button",
            ),
            [[0.0, 6 / 16, 5 / 16, 2 / 16, 10 / 16, 11 / 16]],
        )


class CandlePickShapeTests(unittest.TestCase):
    def test_more_candles_change_the_pick_box(self):
        self.assertEqual(
            tables.candle_pick_shape({"candles": "1"}),
            [[7 / 16, 0.0, 7 / 16, 9 / 16, 6 / 16, 9 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:candle",
                {"candles": "3", "lit": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:white_candle",
            ),
            [[5 / 16, 0.0, 6 / 16, 10 / 16, 6 / 16, 11 / 16]],
        )


class RailPickShapeTests(unittest.TestCase):
    def test_an_ascending_rail_picks_the_taller_plate(self):
        self.assertEqual(
            tables.rail_pick_shape({"shape": "north_south"}),
            [[0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0]],
        )
        self.assertEqual(
            tables.rail_pick_shape({"shape": "ascending_east"}),
            [[0.0, 0.0, 0.0, 1.0, 8 / 16, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:powered_rail",
                {"shape": "ascending_north"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:powered_rail",
            ),
            [[0.0, 0.0, 0.0, 1.0, 8 / 16, 1.0]],
        )


class LightningRodPickShapeTests(unittest.TestCase):
    def test_a_rod_is_four_pixels_wide_along_its_facing_axis(self):
        cases = {
            "up": [[6 / 16, 0.0, 6 / 16, 10 / 16, 1.0, 10 / 16]],
            "east": [[0.0, 6 / 16, 6 / 16, 1.0, 10 / 16, 10 / 16]],
            "north": [[6 / 16, 6 / 16, 0.0, 10 / 16, 10 / 16, 1.0]],
        }
        for facing, plate in cases.items():
            with self.subTest(facing=facing):
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:weathering_lightning_rod",
                        {"facing": facing},
                        False,
                        [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                        "minecraft:lightning_rod",
                    ),
                    plate,
                )


class FencePickShapeTests(unittest.TestCase):
    def test_a_fence_picks_its_post_and_full_height_arms(self):
        post = [[6 / 16, 0.0, 6 / 16, 10 / 16, 1.0, 10 / 16]]
        self.assertEqual(tables.fence_pick_shape({}), post)
        self.assertEqual(
            tables.fence_pick_shape({"north": "true"}),
            post + [[6 / 16, 0.0, 0.0, 10 / 16, 1.0, 8 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:fence",
                {"east": "true", "waterlogged": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:oak_fence",
            ),
            [[6 / 16, 0.0, 6 / 16, 1.0, 1.0, 10 / 16]],
        )


class BellPickShapeTests(unittest.TestCase):
    def test_a_floor_bell_is_a_facing_plate_and_a_ceiling_bell_has_a_hanger(self):
        self.assertEqual(
            tables.bell_pick_shape({"attachment": "floor", "facing": "north"}),
            [[0.0, 0.0, 4 / 16, 1.0, 1.0, 12 / 16]],
        )
        self.assertEqual(
            tables.bell_pick_shape({"attachment": "floor", "facing": "west"}),
            [[4 / 16, 0.0, 0.0, 12 / 16, 1.0, 1.0]],
        )
        ceiling = tables.bell_pick_shape({"attachment": "ceiling", "facing": "east"})
        self.assertIn([7 / 16, 13 / 16, 7 / 16, 9 / 16, 1.0, 9 / 16], ceiling)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:bell",
                {"attachment": "floor", "facing": "south", "powered": "false"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:bell",
            ),
            [[0.0, 0.0, 4 / 16, 1.0, 1.0, 12 / 16]],
        )


class CampfirePickShapeTests(unittest.TestCase):
    def test_every_campfire_variant_picks_the_low_plate(self):
        plate = [[0.0, 0.0, 0.0, 1.0, 7 / 16, 1.0]]
        for kind in ("minecraft:campfire", "minecraft:soul_campfire"):
            for properties in ({"lit": "false"}, {"lit": "true", "waterlogged": "true"}):
                with self.subTest(kind=kind, properties=properties):
                    self.assertEqual(
                        tables.outline_for_state(
                            "minecraft:campfire",
                            properties,
                            False,
                            [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                            kind,
                        ),
                        plate,
                    )


class ScaffoldingPickShapeTests(unittest.TestCase):
    def test_a_stable_scaffold_picks_its_top_plate_and_corner_posts(self):
        top = [0.0, 14 / 16, 0.0, 1.0, 1.0, 1.0]
        self.assertEqual(
            sorted(tuple(box) for box in tables.scaffolding_pick_shape({"bottom": "false"})),
            sorted(
                tuple(box)
                for box in [
                    top,
                    [0.0, 0.0, 0.0, 2 / 16, 1.0, 2 / 16],
                    [14 / 16, 0.0, 0.0, 1.0, 1.0, 2 / 16],
                    [0.0, 0.0, 14 / 16, 2 / 16, 1.0, 1.0],
                    [14 / 16, 0.0, 14 / 16, 1.0, 1.0, 1.0],
                ]
            ),
        )
        bottom = tables.scaffolding_pick_shape({"bottom": "true"})
        self.assertIn([0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0], bottom)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:scaffolding",
                {"bottom": "false"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:scaffolding",
            ),
            [
                [0.0, 0.0, 0.0, 2 / 16, 1.0, 2 / 16],
                [0.0, 0.0, 14 / 16, 2 / 16, 1.0, 1.0],
                [14 / 16, 0.0, 0.0, 1.0, 1.0, 2 / 16],
                [14 / 16, 0.0, 14 / 16, 1.0, 1.0, 1.0],
                [0.0, 14 / 16, 2 / 16, 1.0, 1.0, 14 / 16],
                [2 / 16, 14 / 16, 0.0, 14 / 16, 1.0, 2 / 16],
                [2 / 16, 14 / 16, 14 / 16, 14 / 16, 1.0, 1.0],
            ],
        )


class VinePickShapeTests(unittest.TestCase):
    def test_attached_faces_are_plates_and_an_empty_vine_is_a_cube(self):
        cube = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        self.assertEqual(tables.vine_pick_shape({}), cube)
        self.assertEqual(
            tables.vine_pick_shape({"east": "true"}),
            [[15 / 16, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:vine",
                {"north": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:vine",
            ),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1 / 16]],
        )


class PipePickShapeTests(unittest.TestCase):
    def test_a_chorus_plant_picks_its_core_and_connected_arms(self):
        core = [[3 / 16, 3 / 16, 3 / 16, 13 / 16, 13 / 16, 13 / 16]]
        self.assertEqual(tables.pipe_pick_shape({}), core)
        down = {**dict.fromkeys(("north", "east", "south", "west", "up"), "false"), "down": "true"}
        self.assertEqual(
            tables.pipe_pick_shape(down),
            core + [[3 / 16, 0.0, 3 / 16, 13 / 16, 8 / 16, 13 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:chorus_plant",
                down,
                False,
                [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]],
                "minecraft:chorus_plant",
            ),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 13 / 16, 13 / 16]],
        )


class DiodePickShapeTests(unittest.TestCase):
    def test_a_comparator_shares_the_diode_plate(self):
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:comparator",
                {"facing": "east", "mode": "subtract", "powered": "true"},
                False,
                [[0.375, 0.0625, 0.375, 0.625, 0.125, 0.625]],
                "minecraft:comparator",
            ),
            [[0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0]],
        )

    def test_every_repeater_variant_picks_the_two_pixel_plate(self):
        plate = [[0.0, 0.0, 0.0, 1.0, 2 / 16, 1.0]]
        for properties in (
            {"delay": "1", "facing": "north", "locked": "false", "powered": "false"},
            {"delay": "4", "facing": "east", "locked": "true", "powered": "true"},
        ):
            with self.subTest(properties=properties):
                self.assertEqual(tables.diode_pick_shape(properties), plate)
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:repeater",
                        properties,
                        False,
                        [[0.375, 0.0625, 0.375, 0.625, 0.125, 0.625]],
                        "minecraft:repeater",
                    ),
                    plate,
                )


class HugeMushroomPickShapeTests(unittest.TestCase):
    def test_every_cap_shape_is_still_a_full_cube_to_pick(self):
        cube = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        plates = [
            [0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
            [1.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            [0.0, 1.0, 0.0, 1.0, 1.0, 1.0],
        ]
        for name in (
            "minecraft:brown_mushroom_block",
            "minecraft:red_mushroom_block",
            "minecraft:mushroom_stem",
        ):
            with self.subTest(name=name):
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:huge_mushroom",
                        {"down": "false", "up": "false"},
                        False,
                        plates,
                        name,
                    ),
                    cube,
                )


class SculkShriekerPickShapeTests(unittest.TestCase):
    def test_a_shrieker_picks_as_the_unit_cube_in_every_state(self):
        cube = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        for can_summon in ("true", "false"):
            for shrieking in ("true", "false"):
                for waterlogged in ("true", "false"):
                    properties = {
                        "can_summon": can_summon,
                        "shrieking": shrieking,
                        "waterlogged": waterlogged,
                    }
                    with self.subTest(**properties):
                        self.assertEqual(
                            tables.outline_for_state(
                                "minecraft:sculk_shrieker",
                                properties,
                                False,
                                [[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]],
                                "minecraft:sculk_shrieker",
                            ),
                            cube,
                        )


class PistonPickShapeTests(unittest.TestCase):
    def test_an_extended_piston_is_a_plate_on_its_facing_side(self):
        self.assertEqual(
            tables.piston_pick_shape(
                "minecraft:piston_base", {"extended": "false", "facing": "up"}
            ),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )
        self.assertEqual(
            tables.piston_pick_shape(
                "minecraft:piston_base", {"extended": "true", "facing": "north"}
            ),
            [[0.0, 0.0, 0.25, 1.0, 1.0, 1.0]],
        )
        up = [[0.0, 0.0, 0.0, 1.0, 0.75, 1.0]]
        self.assertEqual(
            tables.piston_pick_shape(
                "minecraft:piston_base", {"extended": "true", "facing": "up"}
            ),
            up,
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:piston_base",
                {"extended": "true", "facing": "up"},
                False,
                [[0.0, 0.25, 0.0, 1.0, 1.0, 1.0]],
                "minecraft:piston",
            ),
            up,
        )

    def test_a_piston_head_keeps_its_stem_up_to_the_block_face(self):
        short = tables.piston_pick_shape(
            "minecraft:piston_head", {"facing": "north", "short": "true"}
        )
        self.assertEqual(
            short,
            [[0.0, 0.0, 0.0, 1.0, 1.0, 0.25],
             [6 / 16, 6 / 16, 0.25, 10 / 16, 10 / 16, 1.0]],
        )
        long = tables.piston_pick_shape(
            "minecraft:piston_head", {"facing": "north", "short": "false"}
        )
        self.assertEqual(long[1], [6 / 16, 6 / 16, 0.25, 10 / 16, 10 / 16, 1.25])
        up = tables.piston_pick_shape(
            "minecraft:piston_head", {"facing": "up", "short": "true"}
        )
        self.assertEqual(
            up,
            [[0.0, 0.75, 0.0, 1.0, 1.0, 1.0],
             [6 / 16, 0.0, 6 / 16, 10 / 16, 0.75, 10 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:piston_head",
                {"facing": "up", "short": "true"},
                False,
                [[0.0, 0.0, 0.0, 1.0, 0.25, 1.0]],
                "minecraft:piston_head",
            ),
            [
                [6 / 16, 0.0, 6 / 16, 10 / 16, 1.0, 10 / 16],
                [0.0, 12 / 16, 0.0, 6 / 16, 1.0, 1.0],
                [6 / 16, 12 / 16, 0.0, 1.0, 1.0, 6 / 16],
                [6 / 16, 12 / 16, 10 / 16, 1.0, 1.0, 1.0],
                [10 / 16, 12 / 16, 6 / 16, 1.0, 1.0, 10 / 16],
            ],
        )


class CropPickShapeTests(unittest.TestCase):
    def test_crops_pick_as_growing_full_width_columns(self):
        families = (
            ("minecraft:crop", "minecraft:wheat", {0: 2, 7: 16}),
            ("minecraft:carrot", "minecraft:carrots", {0: 2, 7: 9}),
            ("minecraft:potato", "minecraft:potatoes", {0: 2, 7: 9}),
            ("minecraft:beetroot", "minecraft:beetroots", {0: 2, 3: 8}),
            ("minecraft:nether_wart", "minecraft:nether_wart", {0: 5, 3: 14}),
        )
        for kind, name, heights in families:
            for age, top in heights.items():
                properties = {"age": str(age)}
                expected = [[0.0, 0.0, 0.0, 1.0, top / 16, 1.0]]
                with self.subTest(kind=kind, age=age):
                    self.assertEqual(tables.crop_pick_shape(kind, properties), expected)
                    self.assertEqual(
                        tables.outline_for_state(
                            kind,
                            properties,
                            False,
                            [[0.25, 0.0, 0.25, 0.75, 0.9, 0.75]],
                            name,
                        ),
                        expected,
                    )


class MossyCarpetPickShapeTests(unittest.TestCase):
    def test_a_mossy_carpet_outline_is_its_base_and_wall_strips(self):
        sides = {"north": "none", "east": "none", "south": "none", "west": "none"}
        base = [[0.0, 0.0, 0.0, 1.0, 1 / 16, 1.0]]
        low = {**sides, "bottom": "true", "west": "low"}
        self.assertEqual(
            tables.mossy_carpet_pick_shape(low),
            base + [[0.0, 0.0, 0.0, 1 / 16, 10 / 16, 1.0]],
        )
        tall = {**sides, "bottom": "false", "north": "tall"}
        expected = [[0.0, 0.0, 0.0, 1.0, 1.0, 1 / 16]]
        self.assertEqual(tables.mossy_carpet_pick_shape(tall), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:mossy_carpet",
                tall,
                False,
                [[0.5 / 16, 0.0, 1 / 160, 1.0, 1.4, 1 / 160]],
                "minecraft:pale_moss_carpet",
            ),
            expected,
        )
        self.assertEqual(
            tables.mossy_carpet_pick_shape({**sides, "bottom": "false"}),
            [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
        )


class FlowerPotPickShapeTests(unittest.TestCase):
    def test_a_pot_picks_as_the_six_pixel_column_for_every_potted_block(self):
        expected = [
            [5.0 / 16, 0.0, 5.0 / 16, 11.0 / 16, 6.0 / 16, 11.0 / 16]
        ]
        model = [
            [5.0 / 16, 0.0, 5.0 / 16, 6.0 / 16, 6.0 / 16, 11.0 / 16],
            [10.0 / 16, 0.0, 5.0 / 16, 11.0 / 16, 6.0 / 16, 11.0 / 16],
            [6.0 / 16, 0.0, 6.0 / 16, 10.0 / 16, 4.0 / 16, 10.0 / 16],
        ]
        for kind in (
            "minecraft:flower_pot",
            "minecraft:potted_oak_sapling",
            "minecraft:potted_torchflower",
            "minecraft:potted_azalea_bush",
        ):
            with self.subTest(kind=kind):
                self.assertEqual(tables.flower_pot_pick_shape(), expected)
                self.assertTrue(tables.is_flower_pot(kind))
                self.assertEqual(
                    tables.outline_for_state(kind, {}, False, model, kind),
                    expected,
                )
        self.assertFalse(tables.is_flower_pot("minecraft:azalea_bush"))


class EndRodPickShapeTests(unittest.TestCase):
    def test_an_end_rod_picks_as_one_rod_along_its_facing_axis(self):
        thin = 6.0 / 16
        thick = 10.0 / 16
        z_axis = [[thin, thin, 0.0, thick, thick, 1.0]]
        x_axis = [[0.0, thin, thin, 1.0, thick, thick]]
        y_axis = [[thin, 0.0, thin, thick, 1.0, thick]]
        expected = {
            "north": z_axis,
            "south": z_axis,
            "east": x_axis,
            "west": x_axis,
            "up": y_axis,
            "down": y_axis,
        }
        model = [
            [7.0 / 16, 7.0 / 16, 0.0, 9.0 / 16, 9.0 / 16, 1.0],
            [6.0 / 16, 6.0 / 16, 0.0, 10.0 / 16, 10.0 / 16, 2.0 / 16],
        ]
        for facing, shape in expected.items():
            properties = {"facing": facing}
            with self.subTest(facing=facing):
                self.assertEqual(tables.end_rod_pick_shape(properties), shape)
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:end_rod",
                        properties,
                        False,
                        model,
                        "minecraft:end_rod",
                    ),
                    shape,
                )


class ChorusFlowerPickShapeTests(unittest.TestCase):
    def test_a_chorus_flower_picks_as_a_unit_cube_at_every_age(self):
        expected = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        model = [
            [0.125, 0.875, 0.125, 0.875, 1.0, 0.875],
            [0.0, 0.125, 0.125, 0.125, 0.875, 0.875],
            [0.125, 0.0, 0.125, 0.875, 0.875, 0.875],
        ]
        for age in range(6):
            properties = {"age": str(age)}
            with self.subTest(age=age):
                self.assertEqual(tables.chorus_flower_pick_shape(), expected)
                self.assertEqual(
                    tables.outline_for_state(
                        "minecraft:chorus_flower",
                        properties,
                        False,
                        model,
                        "minecraft:chorus_flower",
                    ),
                    expected,
                )


class GrindstonePickShapeTests(unittest.TestCase):
    def test_a_wall_grindstone_mirrors_the_model_to_vanilla_facing(self):
        model = [
            [0.75, 0.375, 0.0, 0.875, 0.625, 0.4375],
            [0.125, 0.375, 0.0, 0.25, 0.625, 0.4375],
            [0.75, 0.3125, 0.4375, 0.875, 0.6875, 0.8125],
            [0.125, 0.3125, 0.4375, 0.25, 0.6875, 0.8125],
            [0.25, 0.125, 0.25, 0.75, 0.875, 1.0],
        ]
        expected = [
            [0.25, 0.125, 0.0, 0.75, 0.875, 0.75],
            [0.125, 0.3125, 0.1875, 0.25, 0.6875, 0.5625],
            [0.75, 0.3125, 0.1875, 0.875, 0.6875, 0.5625],
            [0.125, 0.375, 0.5625, 0.25, 0.625, 1.0],
            [0.75, 0.375, 0.5625, 0.875, 0.625, 1.0],
        ]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:grindstone",
                {"face": "wall", "facing": "north"},
                False,
                model,
                "minecraft:grindstone",
            ),
            expected,
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:grindstone",
                {"face": "floor", "facing": "north"},
                False,
                model,
                "minecraft:grindstone",
            ),
            [
                [0.25, 0.125, 0.25, 0.75, 0.875, 1.0],
                [0.125, 0.3125, 0.4375, 0.25, 0.6875, 0.8125],
                [0.75, 0.3125, 0.4375, 0.875, 0.6875, 0.8125],
                [0.125, 0.375, 0.0, 0.25, 0.625, 0.4375],
                [0.75, 0.375, 0.0, 0.875, 0.625, 0.4375],
            ],
        )
        east = [[0.0, 0.1, 0.2, 0.3, 0.9, 0.6]]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:grindstone",
                {"face": "wall", "facing": "east"},
                False,
                east,
                "minecraft:grindstone",
            ),
            [[0.7, 0.1, 0.2, 1.0, 0.9, 0.6]],
        )


class CauldronPickShapeTests(unittest.TestCase):
    def test_the_liquid_is_not_part_of_a_cauldrons_pick_shape(self):
        shells = [
            [0.0, 0.1875, 0.25, 1.0, 0.25, 0.75],
            [0.875, 0.25, 0.25, 1.0, 1.0, 0.75],
        ]
        liquid = [0.125, 0.25, 0.125, 0.875, 0.5625, 0.875]
        for kind, name, properties in (
            ("minecraft:cauldron", "minecraft:cauldron", {}),
            ("minecraft:layered_cauldron", "minecraft:water_cauldron", {"level": "1"}),
            ("minecraft:layered_cauldron", "minecraft:powder_snow_cauldron", {"level": "2"}),
            ("minecraft:lava_cauldron", "minecraft:lava_cauldron", {}),
        ):
            with self.subTest(name=name):
                outline = tables.outline_for_state(
                    kind,
                    properties,
                    False,
                    shells + [liquid],
                    name,
                )
                self.assertEqual(len(outline), 15)
                for box in shells:
                    self.assertIn(box, outline)
                self.assertNotIn(liquid, outline)


class DragonEggAndPowderSnowPickShapeTests(unittest.TestCase):
    def test_the_model_is_not_the_pick_shape_for_these_two_blocks(self):
        egg_model = [
            [0.375, 0.9375, 0.375, 0.625, 1.0, 0.625],
            [0.1875, 0.0, 0.1875, 0.8125, 0.8125, 0.8125],
        ]
        egg = [[1.0 / 16, 0.0, 1.0 / 16, 15.0 / 16, 1.0, 15.0 / 16]]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:dragon_egg", {}, False, egg_model, "minecraft:dragon_egg"
            ),
            egg,
        )

        snow_model = [[0.0, 0.0, 0.0, 1.0, 0.000125, 1.0]]
        snow = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:powder_snow", {}, False, snow_model, "minecraft:powder_snow"
            ),
            snow,
        )


class FrogspawnPickShapeTests(unittest.TestCase):
    def test_frogspawn_picks_as_the_one_and_a_half_pixel_base(self):
        expected = [[0.0, 0.0, 0.0, 1.0, 1.5 / 16, 1.0]]
        model = [[0.0, 0.015625, 0.0, 1.0, 0.015625, 1.0]]
        self.assertEqual(tables.frogspawn_pick_shape(), expected)
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:frogspawn", {}, False, model, "minecraft:frogspawn"
            ),
            expected,
        )


class ClassShapeOutlineTests(unittest.TestCase):
    """Shapes whose Java class overrides the drawn model in 1.21.11."""

    def test_a_wall_torch_bracket_is_five_pixels_wide(self):
        expected = [[11 / 32, 3 / 16, 11 / 16, 21 / 32, 13 / 16, 1.0]]
        for kind in ("minecraft:wall_torch", "minecraft:redstone_wall_torch"):
            with self.subTest(kind=kind):
                self.assertEqual(
                    tables.outline_for_state(
                        kind, {"facing": "north"}, False, [], kind
                    ),
                    expected,
                )

    def test_a_bamboo_stalk_shape_follows_its_leaves(self):
        model = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:bamboo_stalk",
                {"leaves": "small"},
                False,
                model,
                "minecraft:bamboo",
            ),
            [[5 / 16, 0.0, 5 / 16, 11 / 16, 1.0, 11 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:bamboo_stalk",
                {"leaves": "large"},
                False,
                model,
                "minecraft:bamboo",
            ),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 1.0, 13 / 16]],
        )

    def test_a_pitcher_crop_grows_into_the_upper_half(self):
        model = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pitcher_crop",
                {"age": "0", "half": "upper"},
                False,
                model,
                "minecraft:pitcher_crop",
            ),
            [],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pitcher_crop",
                {"age": "4", "half": "lower"},
                False,
                model,
                "minecraft:pitcher_crop",
            ),
            [[3 / 16, -1 / 16, 3 / 16, 13 / 16, 1.0, 13 / 16]],
        )
        self.assertEqual(
            tables.outline_for_state(
                "minecraft:pitcher_crop",
                {"age": "4", "half": "upper"},
                False,
                model,
                "minecraft:pitcher_crop",
            ),
            [[3 / 16, 0.0, 3 / 16, 13 / 16, 15 / 16, 13 / 16]],
        )

    def test_small_plant_shapes_come_from_their_classes(self):
        model = [[0.0, 0.0, 0.0, 1.0, 1 / 160, 1.0]]
        cases = [
            (
                "minecraft:seagrass",
                {},
                [[1 / 8, 0.0, 1 / 8, 7 / 8, 3 / 4, 7 / 8]],
            ),
            (
                "minecraft:tall_seagrass",
                {"half": "upper"},
                [[1 / 8, 0.0, 1 / 8, 7 / 8, 1.0, 7 / 8]],
            ),
            (
                "minecraft:waterlily",
                {},
                [[1 / 16, 0.0, 1 / 16, 15 / 16, 1.5 / 16, 15 / 16]],
            ),
            (
                "minecraft:spore_blossom",
                {},
                [[1 / 8, 13 / 16, 1 / 8, 7 / 8, 1.0, 7 / 8]],
            ),
            (
                "minecraft:mangrove_roots",
                {},
                [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
            ),
            (
                "minecraft:sea_pickle",
                {"pickles": "1"},
                [[3 / 8, 0.0, 3 / 8, 5 / 8, 3 / 8, 5 / 8]],
            ),
            (
                "minecraft:sea_pickle",
                {"pickles": "4"},
                [[1 / 8, 0.0, 1 / 8, 7 / 8, 7 / 16, 7 / 8]],
            ),
        ]
        for kind, properties, expected in cases:
            with self.subTest(kind=kind, properties=properties):
                self.assertEqual(
                    tables.outline_for_state(kind, properties, False, model, kind),
                    expected,
                )

    def test_an_azalea_has_a_stem_under_its_full_top(self):
        expected = [
            [3 / 8, 0.0, 3 / 8, 5 / 8, 1.0, 5 / 8],
            [0.0, 0.5, 0.0, 3 / 8, 1.0, 1.0],
            [3 / 8, 0.5, 0.0, 1.0, 1.0, 3 / 8],
            [3 / 8, 0.5, 5 / 8, 1.0, 1.0, 1.0],
            [5 / 8, 0.5, 3 / 8, 1.0, 1.0, 5 / 8],
        ]
        for kind in ("minecraft:azalea", "minecraft:flowering_azalea"):
            with self.subTest(kind=kind):
                self.assertEqual(
                    tables.outline_for_state(kind, {}, False, [], kind), expected
                )


if __name__ == "__main__":
    unittest.main()
